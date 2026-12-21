// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::ConnectInfo,
    http::Request,
    routing::post,
};
use rhemon_api::server::{BODY_IDLE_TIMEOUT, HEADER_READ_TIMEOUT, serve};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
    task::JoinHandle,
};

const TIMEOUT_MARGIN: Duration = Duration::from_secs(5);

struct TestServer {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

async fn echo_peer(ConnectInfo(peer): ConnectInfo<SocketAddr>, body: Bytes) -> String {
    format!("{} {}", peer.ip(), body.len())
}

async fn start_server() -> TestServer {
    start_server_with(Router::new().route("/echo", post(echo_peer))).await
}

async fn start_server_with(router: Router) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel();
    let task = tokio::spawn(serve(listener, router, async {
        stopped.await.ok();
    }));
    TestServer {
        address,
        stop,
        task,
    }
}

async fn read_until_closed(stream: &mut TcpStream) -> String {
    let mut received = Vec::new();
    let mut buffer = [0; 1024];
    loop {
        match stream.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => received.extend_from_slice(&buffer[..read]),
        }
    }
    String::from_utf8_lossy(&received).into_owned()
}

#[tokio::test]
async fn serves_requests_with_the_client_address() {
    let server = start_server().await;
    let mut stream = TcpStream::connect(server.address).await.unwrap();

    stream
        .write_all(b"POST /echo HTTP/1.1\r\nHost: rhemon\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello")
        .await
        .unwrap();
    let response = read_until_closed(&mut stream).await;

    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.ends_with("127.0.0.1 5"), "{response}");
    server.stop.send(()).unwrap();
    server.task.await.unwrap();
}

#[tokio::test]
async fn closes_connections_whose_headers_arrive_too_slowly() {
    let server = start_server().await;
    let mut stream = TcpStream::connect(server.address).await.unwrap();
    let started = Instant::now();

    stream
        .write_all(b"POST /echo HTTP/1.1\r\nHost: rhemon\r\n")
        .await
        .unwrap();
    let response = tokio::time::timeout(
        HEADER_READ_TIMEOUT + TIMEOUT_MARGIN,
        read_until_closed(&mut stream),
    )
    .await;

    assert!(response.is_ok(), "the connection stayed open");
    assert!(started.elapsed() >= HEADER_READ_TIMEOUT - Duration::from_secs(1));
}

#[tokio::test]
async fn ends_requests_whose_body_stalls() {
    let server = start_server().await;
    let mut stream = TcpStream::connect(server.address).await.unwrap();
    let started = Instant::now();

    stream
        .write_all(b"POST /echo HTTP/1.1\r\nHost: rhemon\r\nContent-Length: 10\r\n\r\nhel")
        .await
        .unwrap();
    let response = tokio::time::timeout(
        BODY_IDLE_TIMEOUT + TIMEOUT_MARGIN,
        read_until_closed(&mut stream),
    )
    .await
    .unwrap();

    assert!(response.starts_with("HTTP/1.1 4"), "{response}");
    assert!(started.elapsed() >= BODY_IDLE_TIMEOUT - Duration::from_secs(1));
}

#[tokio::test]
async fn refuses_http2_connections() {
    let server = start_server().await;
    let mut stream = TcpStream::connect(server.address).await.unwrap();

    stream
        .write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")
        .await
        .unwrap();
    let response = tokio::time::timeout(TIMEOUT_MARGIN, read_until_closed(&mut stream))
        .await
        .unwrap();

    assert!(!response.contains("HTTP/2"), "{response}");
}

#[tokio::test]
async fn finishes_open_requests_before_shutting_down() {
    let (started, mut handler_started) = mpsc::channel(1);
    let router = Router::new().route(
        "/slow",
        post(move |request: Request<Body>| async move {
            started.send(()).await.ok();
            let body = to_bytes(request.into_body(), usize::MAX).await.unwrap();
            format!("{}", body.len())
        }),
    );
    let server = start_server_with(router).await;
    let mut stream = TcpStream::connect(server.address).await.unwrap();
    stream
        .write_all(b"POST /slow HTTP/1.1\r\nHost: rhemon\r\nContent-Length: 5\r\n\r\nhe")
        .await
        .unwrap();
    handler_started.recv().await.unwrap();

    server.stop.send(()).unwrap();
    stream.write_all(b"llo").await.unwrap();
    let response = read_until_closed(&mut stream).await;

    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.ends_with("\r\n\r\n5"), "{response}");
    tokio::time::timeout(TIMEOUT_MARGIN, server.task)
        .await
        .unwrap()
        .unwrap();
    assert!(TcpStream::connect(server.address).await.is_err());
}

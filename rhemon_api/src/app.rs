// SPDX-License-Identifier: AGPL-3.0-only

use axum::{Router, body::Body, http::Request, middleware};
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, RequestId, SetRequestIdLayer},
    trace::{DefaultOnResponse, TraceLayer},
};
use tracing::{Level, Span};

use crate::{
    account_export, accounts, articles, drafts, error::ApiError, health, instance, media,
    permissions, redactions, reports, state::AppState, system_status,
};

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .merge(health::routes())
        .merge(accounts::routes())
        .merge(account_export::routes())
        .merge(articles::routes())
        .merge(drafts::routes())
        .merge(instance::routes())
        .merge(permissions::routes())
        .merge(media::routes())
        .merge(redactions::routes())
        .merge(reports::routes())
        .merge(system_status::routes())
        .fallback(respond_not_found)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            instance::guard_private_instance,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            accounts::authenticate_bots,
        ))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(make_request_span)
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .with_state(state)
}

async fn respond_not_found() -> ApiError {
    ApiError::NotFound
}

fn make_request_span(request: &Request<Body>) -> Span {
    let request_id = request
        .extensions()
        .get::<RequestId>()
        .and_then(|id| id.header_value().to_str().ok())
        .unwrap_or_default();

    tracing::info_span!(
        "request",
        method = %request.method(),
        path = %request.uri().path(),
        request_id,
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::http::StatusCode;
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::{
        client_ip::TrustedProxies,
        config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    };

    const UNREACHABLE_DATABASE_URL: &str = "postgres://rhemon@127.0.0.1:1/rhemon";

    fn router_without_database() -> Router {
        let db = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(1))
            .connect_lazy(UNREACHABLE_DATABASE_URL)
            .unwrap();
        build_router(AppState::new(
            db,
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &SessionConfig::default(),
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        ))
    }

    async fn send_get(router: Router, path: &str) -> (StatusCode, Option<String>, Value) {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = router.oneshot(request).await.unwrap();
        let status = response.status();
        let request_id = response
            .headers()
            .get("x-request-id")
            .map(|value| value.to_str().unwrap().to_owned());
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, request_id, serde_json::from_slice(&body).unwrap())
    }

    #[tokio::test]
    async fn liveness_reports_ok() {
        let (status, _, body) = send_get(router_without_database(), "/health/live").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "status": "ok" }));
    }

    #[tokio::test]
    async fn readiness_fails_without_database() {
        let (status, _, body) = send_get(router_without_database(), "/health/ready").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"]["code"], "database_unavailable");
    }

    #[tokio::test]
    async fn gated_routes_fail_closed_without_settings() {
        let (status, _, body) = send_get(router_without_database(), "/api/v1/articles").await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["error"]["code"], "internal_error");
    }

    #[tokio::test]
    async fn readiness_fails_after_a_takedown_register_mismatch() {
        let mismatch = crate::redactions::RegisterMismatch::default();
        mismatch.set();
        let db = PgPoolOptions::new()
            .connect_lazy(UNREACHABLE_DATABASE_URL)
            .unwrap();
        let state = AppState::new(
            db,
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &SessionConfig::default(),
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        )
        .with_register_mismatch(mismatch);

        let (status, _, body) = send_get(build_router(state), "/health/ready").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"]["code"], "redaction_register_mismatch");
    }

    #[tokio::test]
    async fn readiness_fails_after_a_background_task_stopped() {
        let db = PgPoolOptions::new()
            .connect_lazy(UNREACHABLE_DATABASE_URL)
            .unwrap();
        let state = AppState::new(
            db,
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &SessionConfig::default(),
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        );
        let tasks = state.background_tasks().clone();
        tasks.spawn("returning", async {});
        tasks.supervise().await;

        let (status, _, body) = send_get(build_router(state), "/health/ready").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"]["code"], "background_task_stopped");
        tasks.abort_all();
    }

    #[tokio::test]
    async fn unknown_route_returns_error_code() {
        let (status, _, body) = send_get(router_without_database(), "/does-not-exist").await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"]["code"], "not_found");
    }

    #[tokio::test]
    async fn responses_carry_request_id() {
        let (_, request_id, _) = send_get(router_without_database(), "/health/live").await;

        assert!(request_id.is_some_and(|id| !id.is_empty()));
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

mod index;
mod query;
mod space;
mod structure;

use std::{fs, time::Duration};

use opensearch::{
    Error as ClientError, OpenSearch as Client,
    auth::Credentials,
    cert::{Certificate, CertificateValidation},
    http::{
        Method, StatusCode,
        headers::HeaderMap,
        request::JsonBody,
        response::Response,
        transport::{SingleNodeConnectionPool, TransportBuilder},
    },
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use uuid::Uuid;

use self::structure::CURRENT_STRUCTURE;
use super::{SearchEngineError, SearchEngineSetupError};
use crate::config::OpenSearchConfig;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const BLOCKED_INDEX: &str = "cluster_block_exception";
const MISSING_INDEX: &str = "index_not_found_exception";
const CANCELED_SEARCH: &str = "task_cancelled_exception";

pub(super) struct OpenSearch {
    client: Client,
    index_prefix: String,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: Value,
}

impl OpenSearch {
    pub(super) fn new(config: &OpenSearchConfig) -> Result<Self, SearchEngineSetupError> {
        let mut transport =
            TransportBuilder::new(SingleNodeConnectionPool::new(config.url.clone()))
                .disable_proxy()
                .timeout(REQUEST_TIMEOUT);
        if let Some(credentials) = &config.credentials {
            transport = transport.auth(Credentials::Basic(
                credentials.username.clone(),
                credentials.password.clone(),
            ));
        }
        if let Some(path) = &config.ca_certificate {
            let pem = fs::read(path).map_err(SearchEngineSetupError::Certificate)?;
            let certificate = Certificate::from_pem(&pem)
                .map_err(|_| SearchEngineSetupError::InvalidCertificate)?;
            transport = transport.cert_validation(CertificateValidation::Full(certificate));
        }
        let transport = transport
            .build()
            .map_err(|error| SearchEngineSetupError::Client(Box::new(error)))?;
        Ok(Self {
            client: Client::new(transport),
            index_prefix: format!("{}-articles-v", config.index_prefix),
        })
    }

    pub(super) fn generate_index_name(&self) -> String {
        format!(
            "{}{}-{}",
            self.index_prefix,
            CURRENT_STRUCTURE.version,
            Uuid::now_v7().simple()
        )
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        parameters: &[(&str, &str)],
        body: Option<Value>,
        timeout: Duration,
    ) -> Result<Response, SearchEngineError> {
        let response = self
            .client
            .send(
                method,
                path,
                HeaderMap::new(),
                Some(parameters),
                body.map(JsonBody::new),
                Some(timeout),
            )
            .await
            .map_err(client_error)?;
        accept_success(response).await
    }
}

async fn accept_success(response: Response) -> Result<Response, SearchEngineError> {
    let status = response.status_code();
    if status.is_success() {
        return Ok(response);
    }
    let reason = match response.json::<ErrorResponse>().await {
        Ok(ErrorResponse { error }) => error_type(&error),
        Err(_) => String::new(),
    };
    Err(response_error(status, reason))
}

async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T, SearchEngineError> {
    response.json().await.map_err(client_error)
}

fn error_type(error: &Value) -> String {
    error["root_cause"][0]["type"]
        .as_str()
        .or_else(|| error["type"].as_str())
        .unwrap_or_default()
        .to_owned()
}

fn response_error(status: StatusCode, reason: String) -> SearchEngineError {
    match (status, reason.as_str()) {
        (StatusCode::NOT_FOUND, MISSING_INDEX) => SearchEngineError::MissingIndex,
        (_, BLOCKED_INDEX) => SearchEngineError::Blocked,
        (StatusCode::TOO_MANY_REQUESTS, _) | (_, CANCELED_SEARCH) => SearchEngineError::Busy,
        _ => SearchEngineError::Failed {
            status: status.as_u16(),
            reason,
        },
    }
}

fn client_error(error: ClientError) -> SearchEngineError {
    if error.is_timeout() {
        SearchEngineError::Busy
    } else {
        SearchEngineError::Unavailable(Box::new(error))
    }
}

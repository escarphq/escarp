// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    extract::{FromRequestParts, MatchedPath, Request, State},
    http::{HeaderName, HeaderValue, header::CACHE_CONTROL, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::{InstanceAccess, is_admitted, public_routes::requires_admission, read_settings};
use crate::{
    accounts::{BotPrincipal, CurrentSession, IdentityId},
    error::ApiError,
    state::AppState,
};

const PRIVATE_NO_STORE: HeaderValue = HeaderValue::from_static("private, no-store");
const CROSS_ORIGIN_RESOURCE_POLICY: HeaderName =
    HeaderName::from_static("cross-origin-resource-policy");
const SAME_ORIGIN: HeaderValue = HeaderValue::from_static("same-origin");

pub(crate) async fn guard_private_instance(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let gated = request
        .extensions()
        .get::<MatchedPath>()
        .is_some_and(|path| requires_admission(request.method(), path.as_str()));
    if !gated {
        return next.run(request).await;
    }

    let response = match read_settings(&state.db).await {
        Ok(settings) if settings.access == InstanceAccess::Public => {
            return next.run(request).await;
        }
        Ok(_) => match authorize_visitor(&state, request).await {
            Ok(request) => next.run(request).await,
            Err(error) => error.into_response(),
        },
        Err(error) => ApiError::internal(error).into_response(),
    };
    forbid_sharing(response)
}

async fn authorize_visitor(state: &AppState, request: Request) -> Result<Request, ApiError> {
    let (mut parts, body) = request.into_parts();
    let responsible_account = match parts.extensions.get::<BotPrincipal>() {
        Some(principal) => principal.owner,
        None => visiting_account(&mut parts, state).await?,
    };
    if !is_admitted(&state.db, responsible_account)
        .await
        .map_err(ApiError::internal)?
    {
        return Err(ApiError::forbidden(
            "instance_access_required",
            "this instance is private and the account has not been admitted",
        ));
    }
    Ok(Request::from_parts(parts, body))
}

async fn visiting_account(parts: &mut Parts, state: &AppState) -> Result<IdentityId, ApiError> {
    let CurrentSession(session) =
        <CurrentSession as FromRequestParts<AppState>>::from_request_parts(parts, state).await?;
    Ok(session.user_id)
}

fn forbid_sharing(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(CACHE_CONTROL, PRIVATE_NO_STORE);
    if headers.contains_key(CROSS_ORIGIN_RESOURCE_POLICY) {
        headers.insert(CROSS_ORIGIN_RESOURCE_POLICY, SAME_ORIGIN);
    }
    response
}

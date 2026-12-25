// SPDX-License-Identifier: AGPL-3.0-only

use std::net::{IpAddr, SocketAddr};

use axum::{
    extract::{ConnectInfo, FromRequestParts, MatchedPath, Request, State},
    http::{
        HeaderMap, HeaderName, HeaderValue,
        header::{AUTHORIZATION, VARY},
        request::Parts,
    },
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::{
    BotPrincipal,
    principal::{TokenAuthentication, authenticate_token},
    routes::{BotAccess, bot_access},
};
use crate::{
    accounts::{ContributorSession, IdentityId, sessions::AuthenticatedSession},
    error::ApiError,
    rate_limit::RateQuota,
    state::AppState,
};

const BEARER_SCHEME: &str = "bearer";
const RATE_LIMIT_LIMIT: HeaderName = HeaderName::from_static("ratelimit-limit");
const RATE_LIMIT_REMAINING: HeaderName = HeaderName::from_static("ratelimit-remaining");
const RATE_LIMIT_RESET: HeaderName = HeaderName::from_static("ratelimit-reset");

pub(crate) async fn authenticate_bots(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let authorizations = request.headers().get_all(AUTHORIZATION);
    let Some(authorization) = authorizations.iter().find(|value| is_bearer(value)) else {
        return next.run(request).await;
    };
    if authorizations.iter().count() > 1 || state.sessions.cookie.read(request.headers()).is_some()
    {
        return ApiError::invalid_request(
            "ambiguous_credentials",
            "send either a session cookie or a single bearer token",
        )
        .into_response();
    }
    let presented = presented_token(authorization).map(str::to_owned);
    let target = BotTarget {
        peer: request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(peer)| peer.ip()),
        access: request
            .extensions()
            .get::<MatchedPath>()
            .and_then(|route| bot_access(request.method(), route.as_str())),
        headers: request.headers().clone(),
    };
    match admit_bot(&state, target, presented.as_deref()).await {
        Ok((principal, quota)) => {
            request.extensions_mut().insert(principal);
            let mut response = next.run(request).await;
            describe_quota(response.headers_mut(), quota);
            response
                .headers_mut()
                .append(VARY, HeaderValue::from_name(AUTHORIZATION));
            response
        }
        Err(error) => error.into_response(),
    }
}

struct BotTarget {
    peer: Option<IpAddr>,
    access: Option<BotAccess>,
    headers: HeaderMap,
}

async fn admit_bot(
    state: &AppState,
    target: BotTarget,
    presented: Option<&str>,
) -> Result<(BotPrincipal, RateQuota), ApiError> {
    let peer = target
        .peer
        .ok_or_else(|| ApiError::internal(MissingPeerAddress))?;
    let client = state
        .trusted_proxies
        .resolve_client_ip(peer, &target.headers);
    state
        .bots
        .check_rejected_tokens(client)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })?;
    let authentication = match presented {
        Some(presented) => authenticate_token(&state.db, presented, state.bots.rules_version())
            .await
            .map_err(ApiError::internal)?,
        None => TokenAuthentication::Rejected,
    };
    let principal = match authentication {
        TokenAuthentication::Authenticated(principal) => principal,
        TokenAuthentication::Inactive => {
            return Err(ApiError::forbidden(
                "bot_inactive",
                "the bot is paused, disabled or retired",
            ));
        }
        TokenAuthentication::Rejected => {
            state.bots.record_rejected_token(client);
            return Err(ApiError::InvalidBearerToken);
        }
    };

    let quota = state
        .bots
        .record_request(&principal, target.access == Some(BotAccess::Search))
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })?;
    let access = target
        .access
        .ok_or_else(|| ApiError::forbidden("bot_not_permitted", "bots cannot use this endpoint"))?;
    if let BotAccess::Write(capability) = access
        && !principal.holds(capability)
    {
        return Err(ApiError::forbidden(
            "missing_capability",
            format!(
                "the token or the bot lacks the capability {}",
                capability.key()
            ),
        ));
    }
    if matches!(access, BotAccess::Write(_)) && !principal.rules_accepted {
        return Err(ApiError::forbidden(
            "bot_rules_outdated",
            "the owner of the bot must accept the current bot rules first",
        ));
    }
    Ok((principal, quota))
}

fn is_bearer(authorization: &HeaderValue) -> bool {
    authorization.to_str().is_ok_and(|value| {
        value
            .split_once(' ')
            .map_or(value, |(scheme, _)| scheme)
            .eq_ignore_ascii_case(BEARER_SCHEME)
    })
}

fn presented_token(authorization: &HeaderValue) -> Option<&str> {
    let (scheme, token) = authorization.to_str().ok()?.split_once(' ')?;
    scheme.eq_ignore_ascii_case(BEARER_SCHEME).then_some(token)
}

fn describe_quota(headers: &mut HeaderMap, quota: RateQuota) {
    let reset = quota.reset_after.as_secs() + u64::from(quota.reset_after.subsec_nanos() > 0);
    headers.insert(RATE_LIMIT_LIMIT, HeaderValue::from(quota.limit));
    headers.insert(RATE_LIMIT_REMAINING, HeaderValue::from(quota.remaining));
    headers.insert(RATE_LIMIT_RESET, HeaderValue::from(reset));
}

#[derive(Debug, thiserror::Error)]
#[error("the request carries no peer address")]
struct MissingPeerAddress;

pub(crate) enum Contributor {
    Account(AuthenticatedSession),
    Bot(BotPrincipal),
}

impl Contributor {
    pub(crate) fn responsible_account(&self) -> IdentityId {
        match self {
            Self::Account(session) => session.user_id,
            Self::Bot(principal) => principal.owner,
        }
    }
}

impl FromRequestParts<AppState> for Contributor {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        if let Some(principal) = parts.extensions.get::<BotPrincipal>() {
            return Ok(Self::Bot(principal.clone()));
        }
        let ContributorSession(session) =
            ContributorSession::from_request_parts(parts, state).await?;
        Ok(Self::Account(session))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_bearer_credentials() {
        let token = "rbt_0123";
        assert_eq!(
            presented_token(&HeaderValue::from_static("Bearer rbt_0123")),
            Some(token)
        );
        assert_eq!(
            presented_token(&HeaderValue::from_static("bearer rbt_0123")),
            Some(token)
        );
        assert_eq!(
            presented_token(&HeaderValue::from_static("Basic cmJ0XzAxMjM=")),
            None
        );
        assert_eq!(presented_token(&HeaderValue::from_static("Bearer")), None);
        assert!(is_bearer(&HeaderValue::from_static("Bearer")));
        assert!(is_bearer(&HeaderValue::from_static("bEaReR rbt_0123")));
        assert!(!is_bearer(&HeaderValue::from_static("Basic cmJ0XzAxMjM=")));
        assert!(!is_bearer(&HeaderValue::from_static("Bearerish rbt_0123")));
    }
}

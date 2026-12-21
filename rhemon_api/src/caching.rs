// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_NONE_MATCH},
    },
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::ApiError;

const PUBLIC_CACHE_CONTROL: HeaderValue = HeaderValue::from_static("public, max-age=60");
const REVALIDATED_CACHE_CONTROL: HeaderValue = HeaderValue::from_static("public, no-cache");
const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");
const JSON_CONTENT_TYPE: HeaderValue = HeaderValue::from_static("application/json");
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

pub(crate) async fn forbid_storing_responses(mut response: Response) -> Response {
    response.headers_mut().insert(CACHE_CONTROL, NO_STORE);
    response
}

pub(crate) fn respond_with_public_json(
    request_headers: &HeaderMap,
    value: &impl Serialize,
) -> Result<Response, ApiError> {
    respond_with_json(request_headers, value, PUBLIC_CACHE_CONTROL)
}

pub(crate) fn respond_with_revalidated_json(
    request_headers: &HeaderMap,
    value: &impl Serialize,
) -> Result<Response, ApiError> {
    respond_with_json(request_headers, value, REVALIDATED_CACHE_CONTROL)
}

fn respond_with_json(
    request_headers: &HeaderMap,
    value: &impl Serialize,
    cache_control: HeaderValue,
) -> Result<Response, ApiError> {
    let body = serde_json::to_vec(value).map_err(ApiError::internal)?;
    let entity_tag = entity_tag(&body);
    let not_modified = matches_any_entity_tag(request_headers, &entity_tag);
    let entity_tag = HeaderValue::try_from(entity_tag).map_err(ApiError::internal)?;
    let headers = [(CACHE_CONTROL, cache_control), (ETAG, entity_tag)];

    if not_modified {
        return Ok((StatusCode::NOT_MODIFIED, headers).into_response());
    }
    Ok((headers, [(CONTENT_TYPE, JSON_CONTENT_TYPE)], body).into_response())
}

fn entity_tag(body: &[u8]) -> String {
    let digest = Sha256::digest(body);
    let mut tag = String::with_capacity(digest.len() * 2 + 2);
    tag.push('"');
    for byte in digest {
        tag.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        tag.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
    }
    tag.push('"');
    tag
}

fn matches_any_entity_tag(request_headers: &HeaderMap, entity_tag: &str) -> bool {
    request_headers
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|candidate| {
            candidate == "*" || candidate.strip_prefix("W/").unwrap_or(candidate) == entity_tag
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAG: &str = "\"abc\"";

    fn if_none_match(values: &[&'static str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(IF_NONE_MATCH, HeaderValue::from_static(value));
        }
        headers
    }

    #[test]
    fn entity_tags_are_quoted_sha256_digests() {
        assert_eq!(
            entity_tag(b""),
            "\"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\""
        );
    }

    #[test]
    fn matches_listed_weak_and_wildcard_entity_tags() {
        for values in [
            &["\"abc\""][..],
            &["\"other\", \"abc\""],
            &["\"other\"", "\"abc\""],
            &["W/\"abc\""],
            &["*"],
        ] {
            assert!(matches_any_entity_tag(&if_none_match(values), TAG));
        }
    }

    #[test]
    fn ignores_missing_and_different_entity_tags() {
        for values in [&[][..], &["\"other\""], &["abc"], &["\"abc"]] {
            assert!(!matches_any_entity_tag(&if_none_match(values), TAG));
        }
    }
}

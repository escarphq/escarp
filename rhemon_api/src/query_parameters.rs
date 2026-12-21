// SPDX-License-Identifier: AGPL-3.0-only

use crate::error::ApiError;

pub(crate) fn parse_optional_parameter<T>(
    value: Option<&str>,
    parse: impl Fn(&str) -> Option<T>,
    rule: &'static str,
) -> Result<Option<T>, ApiError> {
    value
        .map(|value| parse(value).ok_or_else(|| ApiError::invalid_request("invalid_query", rule)))
        .transpose()
}

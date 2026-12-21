// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json,
    extract::{
        Query,
        rejection::{JsonRejection, QueryRejection},
    },
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    accounts::{is_blank_character, is_spoofing_character},
    error::{ApiError, ErrorDetails},
    pagination::PageSize,
};

const MAX_REASON_CHARACTERS: usize = 1000;
const MAX_NOTE_CHARACTERS: usize = 5000;
const MAX_REASON_LINES: usize = 20;
const MAX_NOTE_LINES: usize = 100;
const MAX_FRACTION_DIGITS: usize = 6;

macro_rules! utc_timestamp {
    ($column:expr) => {
        concat!(
            "to_char(",
            $column,
            " AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')"
        )
    };
}

pub(crate) use utc_timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActorReference {
    pub id: Uuid,
    pub username: String,
}

impl ActorReference {
    pub(crate) fn from_columns(id: Option<Uuid>, username: Option<String>) -> Option<Self> {
        id.zip(username).map(|(id, username)| Self { id, username })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeField {
    Reason,
    InternalNote,
    ExpiresAt,
}

impl NoticeField {
    fn name(self) -> &'static str {
        match self {
            Self::Reason => "reason",
            Self::InternalNote => "internal_note",
            Self::ExpiresAt => "expires_at",
        }
    }

    pub(crate) fn reject(self, code: &'static str) -> ApiError {
        let message = match self {
            Self::Reason => "reason must be plain text with 1 to 1000 characters",
            Self::InternalNote => "internal_note must be plain text with 1 to 5000 characters",
            Self::ExpiresAt => "expires_at must be a future time such as 2030-01-31T12:00:00Z",
        };
        let mut details = ErrorDetails::new();
        details.insert("field".to_owned(), self.name().into());
        ApiError::invalid_request_with_details(code, message, details)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NoticeRequest {
    reason: String,
    internal_note: Option<String>,
    expires_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModerationNotice {
    pub(crate) reason: String,
    pub(crate) internal_note: Option<String>,
    expires_at: Option<String>,
}

impl ModerationNotice {
    pub(crate) fn parse(request: NoticeRequest) -> Result<Self, NoticeField> {
        if let Some(expires_at) = &request.expires_at
            && !is_complete_timestamp(expires_at)
        {
            return Err(NoticeField::ExpiresAt);
        }
        Ok(Self {
            reason: parse_text(&request.reason, MAX_REASON_CHARACTERS, MAX_REASON_LINES)
                .ok_or(NoticeField::Reason)?,
            internal_note: parse_internal_note(request.internal_note.as_deref())?,
            expires_at: request.expires_at,
        })
    }

    pub(crate) fn expires_at(&self) -> Option<&str> {
        self.expires_at.as_deref()
    }

    pub(crate) async fn expires_in_future(
        &self,
        connection: &mut PgConnection,
    ) -> Result<bool, sqlx::Error> {
        match &self.expires_at {
            Some(expires_at) => is_future_timestamp(connection, expires_at).await,
            None => Ok(true),
        }
    }
}

pub(crate) async fn is_future_timestamp(
    connection: &mut PgConnection,
    timestamp: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT CASE
             WHEN pg_input_is_valid($1::text, 'timestamptz')
             THEN $1::text::timestamptz > clock_timestamp() + interval '1 second'
             ELSE false
         END",
    )
    .bind(timestamp)
    .fetch_one(connection)
    .await
}

pub(crate) fn parse_internal_note(note: Option<&str>) -> Result<Option<String>, NoticeField> {
    note.map(|note| {
        parse_text(note, MAX_NOTE_CHARACTERS, MAX_NOTE_LINES).ok_or(NoticeField::InternalNote)
    })
    .transpose()
}

pub(crate) fn parse_text(input: &str, max_characters: usize, max_lines: usize) -> Option<String> {
    let normalized = input.replace("\r\n", "\n");
    let text = normalized.trim();
    let disallowed = |character: char| {
        (character.is_control() && character != '\n') || is_spoofing_character(character)
    };
    if text.chars().any(disallowed)
        || text.chars().all(is_blank_character)
        || text.chars().count() > max_characters
        || text.lines().count() > max_lines
    {
        return None;
    }
    Some(text.to_owned())
}

pub(crate) fn is_complete_timestamp(input: &str) -> bool {
    let Some((date, time)) = input.split_once('T') else {
        return false;
    };
    let Some(offset_start) = time.find(['Z', '+', '-']) else {
        return false;
    };
    let (time, offset) = time.split_at(offset_start);
    let (time, fraction) = match time.split_once('.') {
        Some((time, fraction)) => (time, Some(fraction)),
        None => (time, None),
    };
    has_digit_groups(date, '-', &[4, 2, 2])
        && has_digit_groups(time, ':', &[2, 2, 2])
        && fraction.is_none_or(|fraction| {
            (1..=MAX_FRACTION_DIGITS).contains(&fraction.len()) && is_numeric(fraction)
        })
        && (offset == "Z" || has_digit_groups(&offset[1..], ':', &[2, 2]))
}

fn is_numeric(input: &str) -> bool {
    input.bytes().all(|byte| byte.is_ascii_digit())
}

fn has_digit_groups(input: &str, separator: char, lengths: &[usize]) -> bool {
    let groups: Vec<&str> = input.split(separator).collect();
    groups.len() == lengths.len()
        && groups
            .iter()
            .zip(lengths)
            .all(|(group, length)| group.len() == *length && is_numeric(group))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StateFilter {
    Active,
    All,
}

impl StateFilter {
    fn parse(state: Option<&str>) -> Option<Self> {
        match state {
            None | Some("active") => Some(Self::Active),
            Some("all") => Some(Self::All),
            Some(_) => None,
        }
    }

    pub(crate) fn active_only(self) -> bool {
        self == Self::Active
    }
}

#[derive(Deserialize)]
pub(crate) struct HistoryQuery {
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct ListQuery {
    state: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct PageRequest {
    pub(crate) before: Option<Uuid>,
    size: PageSize,
}

impl PageRequest {
    pub fn largest(before: Option<Uuid>) -> Self {
        Self {
            before,
            size: PageSize::LARGEST,
        }
    }

    pub(crate) fn parse(cursor: Option<&str>, limit: Option<&str>) -> Result<Self, ApiError> {
        let before = cursor.map(Uuid::try_parse).transpose().map_err(|_| {
            ApiError::invalid_request(
                "invalid_cursor",
                "cursor must be a value returned as next_cursor",
            )
        })?;
        let size = PageSize::parse(limit)
            .map_err(|error| ApiError::invalid_request("invalid_limit", error))?;
        Ok(Self { before, size })
    }

    pub(crate) fn fetch_limit(self) -> i64 {
        i64::from(self.size.get()) + 1
    }

    pub(crate) fn truncate<T>(self, items: &mut Vec<T>, id: impl Fn(&T) -> Uuid) -> Option<Uuid> {
        let size = usize::from(self.size.get());
        if items.len() <= size {
            return None;
        }
        items.truncate(size);
        items.last().map(id)
    }
}

pub(crate) fn parse_history_query(
    query: Result<Query<HistoryQuery>, QueryRejection>,
) -> Result<PageRequest, ApiError> {
    let query = read_query(query)?;
    PageRequest::parse(query.cursor.as_deref(), query.limit.as_deref())
}

pub(crate) fn parse_list_query(
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<(StateFilter, PageRequest), ApiError> {
    let query = read_query(query)?;
    let state = StateFilter::parse(query.state.as_deref())
        .ok_or_else(|| ApiError::invalid_request("invalid_query", "state must be active or all"))?;
    let page = PageRequest::parse(query.cursor.as_deref(), query.limit.as_deref())?;
    Ok((state, page))
}

pub(crate) fn read_query<T>(query: Result<Query<T>, QueryRejection>) -> Result<T, ApiError> {
    query.map(|Query(query)| query).map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })
}

pub(crate) fn read_moderation_body<T: DeserializeOwned>(
    body: Result<Json<T>, JsonRejection>,
    expected: &str,
) -> Result<T, ApiError> {
    body.map(|Json(body)| body).map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            format!("request body must be a JSON object with {expected}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(
        reason: &str,
        note: Option<&str>,
        expiry: Option<&str>,
    ) -> Result<ModerationNotice, NoticeField> {
        ModerationNotice::parse(NoticeRequest {
            reason: reason.to_owned(),
            internal_note: note.map(str::to_owned),
            expires_at: expiry.map(str::to_owned),
        })
    }

    #[test]
    fn normalizes_notices() {
        let notice = parse(
            "  First\r\nSecond ",
            Some(" Note "),
            Some("2030-01-31T10:00:00Z"),
        )
        .unwrap();

        assert_eq!(notice.reason, "First\nSecond");
        assert_eq!(notice.internal_note.as_deref(), Some("Note"));
        assert_eq!(notice.expires_at(), Some("2030-01-31T10:00:00Z"));
    }

    #[test]
    fn names_the_invalid_field() {
        let long_reason = "a".repeat(MAX_REASON_CHARACTERS + 1);
        let long_note = "a".repeat(MAX_NOTE_CHARACTERS + 1);
        let many_lines = "a\n".repeat(MAX_REASON_LINES + 1);
        for reason in [
            "",
            " \u{200B}",
            "bad\u{202E}",
            "tab\there",
            "null\0",
            long_reason.as_str(),
            many_lines.as_str(),
        ] {
            assert_eq!(
                parse(reason, None, None),
                Err(NoticeField::Reason),
                "{reason:?}"
            );
        }
        for note in ["", "\u{2066}hidden", long_note.as_str()] {
            assert_eq!(
                parse("Reason", Some(note), None),
                Err(NoticeField::InternalNote)
            );
        }
        assert_eq!(
            parse("Reason", None, Some("tomorrow")),
            Err(NoticeField::ExpiresAt)
        );
    }

    #[test]
    fn accepts_only_complete_timestamps_with_an_offset() {
        for input in [
            "2030-01-31T10:00:00Z",
            "2030-01-31T10:00:00.123456Z",
            "2030-01-31T10:00:00+02:00",
            "2030-01-31T10:00:00-05:30",
        ] {
            assert!(is_complete_timestamp(input), "{input}");
        }
        for input in [
            "",
            "infinity",
            "2030-01-31",
            "2030-01-31T10:00:00",
            "2030-01-31 10:00:00Z",
            "2030-01-31T10:00Z",
            "2030-01-31T10:00:00.Z",
            "2030-01-31T10:00:00.1234567Z",
            "2030-01-31T10:00:00Zulu",
            "2030-01-31T10:00:00+0200",
            "2030-01-31T10:00:00+\u{e4}:00",
            "20300-01-31T10:00:00Z",
            "2030-01-31T10:00:00Z BC",
        ] {
            assert!(!is_complete_timestamp(input), "{input}");
        }
    }
}

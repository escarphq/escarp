// SPDX-License-Identifier: AGPL-3.0-only

use uuid::Uuid;

use crate::accounts::Username;

const HYPHENATED_UUID_LENGTH: usize = 36;
const MAX_FRACTION_DIGITS: usize = 6;

#[derive(Debug, Default)]
pub(crate) struct AuditFilter {
    pub(crate) actor: Option<ActorFilter>,
    pub(crate) action: Option<ActionFilter>,
    pub(crate) target_type: Option<TargetType>,
    pub(crate) target_id: Option<Uuid>,
    pub(crate) from: Option<UtcTimestamp>,
    pub(crate) until: Option<UtcTimestamp>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ActorFilter {
    Id(Uuid),
    Username(Username),
}

impl ActorFilter {
    pub(crate) fn parse(input: &str) -> Option<Self> {
        if input.len() == HYPHENATED_UUID_LENGTH {
            return Uuid::try_parse(input).ok().map(Self::Id);
        }
        Username::parse(input).ok().map(Self::Username)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ActionFilter {
    Exact(String),
    Domain(String),
}

impl ActionFilter {
    pub(crate) fn parse(input: &str) -> Option<Self> {
        if let Some(domain) = input.strip_suffix(".*") {
            return is_key_segment(domain).then(|| Self::Domain(domain.to_owned()));
        }
        let is_action = input.contains('.') && input.split('.').all(is_key_segment);
        is_action.then(|| Self::Exact(input.to_owned()))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TargetType(String);

impl TargetType {
    pub(crate) fn parse(input: &str) -> Option<Self> {
        is_key_segment(input).then(|| Self(input.to_owned()))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_key_segment(segment: &str) -> bool {
    segment.starts_with(|character: char| character.is_ascii_lowercase())
        && segment
            .chars()
            .all(|character| character.is_ascii_lowercase() || character == '_')
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UtcTimestamp(String);

impl UtcTimestamp {
    pub(crate) fn parse(input: &str) -> Option<Self> {
        let (date, time) = input.strip_suffix('Z')?.split_once('T')?;
        let (time, fraction) = match time.split_once('.') {
            Some((time, fraction)) => (time, Some(fraction)),
            None => (time, None),
        };
        let has_valid_fraction = fraction.is_none_or(|digits| {
            (1..=MAX_FRACTION_DIGITS).contains(&digits.len())
                && digits.bytes().all(|digit| digit.is_ascii_digit())
        });
        let [year, month, day] = parse_numbers(date, '-', [4, 2, 2])?;
        let [hour, minute, second] = parse_numbers(time, ':', [2, 2, 2])?;
        let is_valid = has_valid_fraction
            && year >= 1
            && (1..=days_in_month(year, month)?).contains(&day)
            && hour <= 23
            && minute <= 59
            && second <= 59;
        is_valid.then(|| Self(input.to_owned()))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

fn parse_numbers(input: &str, separator: char, lengths: [usize; 3]) -> Option<[u16; 3]> {
    let mut parts = input.split(separator);
    let mut numbers = [0; 3];
    for (number, length) in numbers.iter_mut().zip(lengths) {
        let part = parts.next().filter(|part| {
            part.len() == length && part.bytes().all(|digit| digit.is_ascii_digit())
        })?;
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

fn days_in_month(year: u16, month: u16) -> Option<u16> {
    let is_leap_year =
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 if is_leap_year => Some(29),
        2 => Some(28),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_actor_ids_from_usernames() {
        let id = Uuid::now_v7();

        assert_eq!(
            ActorFilter::parse(&id.to_string()),
            Some(ActorFilter::Id(id))
        );
        for username in ["Alice", &"a".repeat(32)] {
            assert_eq!(
                ActorFilter::parse(username),
                Some(ActorFilter::Username(Username::parse(username).unwrap()))
            );
        }
        assert_eq!(ActorFilter::parse("not a name"), None);
        assert_eq!(ActorFilter::parse(&"-".repeat(36)), None);
    }

    #[test]
    fn parses_exact_actions_and_domains() {
        assert_eq!(
            ActionFilter::parse("report.case_viewed"),
            Some(ActionFilter::Exact("report.case_viewed".to_owned()))
        );
        assert_eq!(
            ActionFilter::parse("report.*"),
            Some(ActionFilter::Domain("report".to_owned()))
        );
        for input in [
            "", "*", ".*", "report", "report.", "report.%", "Role.*", "a.b.*", "a*.*",
        ] {
            assert_eq!(ActionFilter::parse(input), None, "{input}");
        }
    }

    #[test]
    fn accepts_only_existing_utc_times() {
        for input in [
            "2026-12-21T09:30:00Z",
            "2028-02-29T23:59:59.123Z",
            "2000-02-29T00:00:00.000001Z",
        ] {
            assert_eq!(
                UtcTimestamp::parse(input),
                Some(UtcTimestamp(input.to_owned()))
            );
        }
        for input in [
            "now",
            "2026-12-21",
            "2026-12-21T09:30:00",
            "2026-12-21T09:30:00+01:00",
            "2026-12-21 09:30:00Z",
            "2026-02-29T00:00:00Z",
            "2100-02-29T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-00-01T00:00:00Z",
            "2026-01-00T00:00:00Z",
            "0000-01-01T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:60:00Z",
            "2026-01-01T00:00:60Z",
            "2026-01-01T00:00:00.Z",
            "2026-01-01T00:00:00.1234567Z",
            "2026-1-01T00:00:00Z",
            "+026-01-01T00:00:00Z",
        ] {
            assert_eq!(UtcTimestamp::parse(input), None, "{input}");
        }
    }
}

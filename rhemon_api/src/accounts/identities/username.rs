// SPDX-License-Identifier: AGPL-3.0-only

const MIN_USERNAME_LENGTH: usize = 3;
const MAX_USERNAME_LENGTH: usize = 32;

const RESERVED_USERNAMES: &[&str] = &[
    "abuse",
    "admin",
    "administrator",
    "anonymous",
    "api",
    "escarp",
    "help",
    "mod",
    "moderator",
    "noreply",
    "null",
    "official",
    "postmaster",
    "rhemon",
    "root",
    "security",
    "staff",
    "support",
    "system",
    "undefined",
    "webmaster",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Username(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UsernameError {
    #[error("username may only contain lowercase letters, digits, underscores and periods")]
    InvalidCharacter,
    #[error("username must be between 3 and 32 characters long")]
    InvalidLength,
    #[error("username must not start or end with a period")]
    LeadingOrTrailingPeriod,
    #[error("username must not contain consecutive periods")]
    ConsecutivePeriods,
    #[error("username is reserved")]
    Reserved,
}

impl Username {
    pub fn parse(input: &str) -> Result<Self, UsernameError> {
        let username = input.to_ascii_lowercase();

        if !username.chars().all(is_username_character) {
            return Err(UsernameError::InvalidCharacter);
        }
        if !(MIN_USERNAME_LENGTH..=MAX_USERNAME_LENGTH).contains(&username.len()) {
            return Err(UsernameError::InvalidLength);
        }
        if username.starts_with('.') || username.ends_with('.') {
            return Err(UsernameError::LeadingOrTrailingPeriod);
        }
        if username.contains("..") {
            return Err(UsernameError::ConsecutivePeriods);
        }

        Ok(Self(username))
    }

    pub fn parse_for_registration(input: &str) -> Result<Self, UsernameError> {
        let username = Self::parse(input)?;
        if is_reserved_username(username.as_str()) {
            return Err(UsernameError::Reserved);
        }
        Ok(username)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_username_character(character: char) -> bool {
    character.is_ascii_lowercase() || character.is_ascii_digit() || matches!(character, '_' | '.')
}

fn is_reserved_username(username: &str) -> bool {
    let without_separators: String = username
        .chars()
        .filter(|character| !matches!(character, '_' | '.'))
        .collect();
    RESERVED_USERNAMES.contains(&without_separators.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_usernames() {
        for input in [
            "abc",
            "jane.doe",
            "jane_doe",
            "user42",
            "a.b_c.d",
            &"a".repeat(32),
        ] {
            assert_eq!(Username::parse(input).unwrap().as_str(), input);
        }
    }

    #[test]
    fn normalizes_to_lowercase() {
        assert_eq!(Username::parse("Jane.Doe").unwrap().as_str(), "jane.doe");
    }

    #[test]
    fn rejects_invalid_lengths() {
        for input in ["", "ab", &"a".repeat(33)] {
            assert_eq!(Username::parse(input), Err(UsernameError::InvalidLength));
        }
    }

    #[test]
    fn rejects_invalid_characters() {
        for input in [
            "jane doe",
            "jane-doe",
            "jäne",
            "jane@doe",
            "日本語",
            "jane😀",
        ] {
            assert_eq!(Username::parse(input), Err(UsernameError::InvalidCharacter));
        }
    }

    #[test]
    fn rejects_leading_and_trailing_periods() {
        for input in [".jane", "jane.", ".jane."] {
            assert_eq!(
                Username::parse(input),
                Err(UsernameError::LeadingOrTrailingPeriod)
            );
        }
    }

    #[test]
    fn rejects_consecutive_periods() {
        assert_eq!(
            Username::parse("jane..doe"),
            Err(UsernameError::ConsecutivePeriods)
        );
    }

    #[test]
    fn rejects_reserved_usernames() {
        for input in [
            "admin",
            "Administrator",
            "system",
            "escarp",
            "rhemon",
            "support",
            "api",
            "root",
        ] {
            assert_eq!(
                Username::parse_for_registration(input),
                Err(UsernameError::Reserved)
            );
        }
    }

    #[test]
    fn rejects_reserved_usernames_with_separators() {
        for input in ["ad.min", "_root_", "e.s.c.a.r.p", "rhe_mon"] {
            assert_eq!(
                Username::parse_for_registration(input),
                Err(UsernameError::Reserved)
            );
        }
    }

    #[test]
    fn parses_reserved_usernames_of_existing_accounts() {
        for input in ["rhemon", "rhe.mon", "escarp"] {
            assert_eq!(Username::parse(input).unwrap().as_str(), input);
        }
    }

    #[test]
    fn allows_usernames_containing_reserved_words() {
        assert!(Username::parse_for_registration("rootbeer").is_ok());
        assert!(Username::parse_for_registration("api_docs_fan").is_ok());
    }
}

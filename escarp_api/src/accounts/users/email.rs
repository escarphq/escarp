// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use email_address::Options;

const MAX_EMAIL_ADDRESS_LENGTH: usize = 254;

/// A validated email address that keeps the address as entered and a
/// normalized form used for uniqueness.
///
/// Normalization lowercases the local part and converts the domain to
/// lowercase ASCII (IDNA). Provider-specific rules such as removing dots
/// or `+tags` are not applied because they differ between providers.
#[derive(Clone, PartialEq, Eq)]
pub struct EmailAddress {
    address: String,
    normalized: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EmailAddressError {
    #[error("email address is invalid")]
    Invalid,
    #[error("email address must not be longer than 254 characters")]
    TooLong,
}

impl EmailAddress {
    pub fn parse(input: &str) -> Result<Self, EmailAddressError> {
        let address = input.trim();

        if address.len() > MAX_EMAIL_ADDRESS_LENGTH {
            return Err(EmailAddressError::TooLong);
        }

        let options = Options::default()
            .without_display_text()
            .without_domain_literal()
            .with_required_tld();
        let parsed = email_address::EmailAddress::parse_with_options(address, options)
            .map_err(|_| EmailAddressError::Invalid)?;
        let domain =
            idna::domain_to_ascii(parsed.domain()).map_err(|_| EmailAddressError::Invalid)?;
        let normalized = format!("{}@{domain}", parsed.local_part().to_lowercase());

        if normalized.len() > MAX_EMAIL_ADDRESS_LENGTH {
            return Err(EmailAddressError::TooLong);
        }

        Ok(Self {
            address: address.to_owned(),
            normalized,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.address
    }

    pub fn normalized(&self) -> &str {
        &self.normalized
    }
}

// Email addresses are personal data and must not end up in logs.
impl fmt::Debug for EmailAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EmailAddress(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_original_and_normalizes_case() {
        let email = EmailAddress::parse(" Jane.Doe@Example.COM ").unwrap();

        assert_eq!(email.as_str(), "Jane.Doe@Example.COM");
        assert_eq!(email.normalized(), "jane.doe@example.com");
    }

    #[test]
    fn converts_international_domains_to_ascii() {
        let email = EmailAddress::parse("leser@Bücher.de").unwrap();

        assert_eq!(email.as_str(), "leser@Bücher.de");
        assert_eq!(email.normalized(), "leser@xn--bcher-kva.de");
    }

    #[test]
    fn keeps_provider_specific_characters() {
        let email = EmailAddress::parse("jane.doe+escarp@example.com").unwrap();

        assert_eq!(email.normalized(), "jane.doe+escarp@example.com");
    }

    #[test]
    fn rejects_invalid_addresses() {
        for input in [
            "",
            "jane",
            "jane@",
            "@example.com",
            "jane@localhost",
            "jane doe@example.com",
            "jane..doe@example.com",
            "Jane <jane@example.com>",
            "jane@[127.0.0.1]",
            "jane@exa mple.com",
        ] {
            assert_eq!(
                EmailAddress::parse(input),
                Err(EmailAddressError::Invalid),
                "{input}"
            );
        }
    }

    #[test]
    fn rejects_overlong_addresses() {
        let input = format!("{}@{}.com", "a".repeat(64), "b".repeat(190));

        assert_eq!(EmailAddress::parse(&input), Err(EmailAddressError::TooLong));
    }

    #[test]
    fn redacts_debug_output() {
        let email = EmailAddress::parse("jane@example.com").unwrap();

        assert!(!format!("{email:?}").contains("jane"));
    }
}

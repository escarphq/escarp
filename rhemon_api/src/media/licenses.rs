// SPDX-License-Identifier: AGPL-3.0-only

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaLicense {
    Cc0,
    CcBy,
    CcBySa,
    PublicDomain,
}

impl MediaLicense {
    pub const ALL: [Self; 4] = [Self::Cc0, Self::CcBy, Self::CcBySa, Self::PublicDomain];

    pub fn key(self) -> &'static str {
        match self {
            Self::Cc0 => "CC0-1.0",
            Self::CcBy => "CC-BY-4.0",
            Self::CcBySa => "CC-BY-SA-4.0",
            Self::PublicDomain => "public-domain",
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Self::Cc0 => "https://creativecommons.org/publicdomain/zero/1.0/",
            Self::CcBy => "https://creativecommons.org/licenses/by/4.0/",
            Self::CcBySa => "https://creativecommons.org/licenses/by-sa/4.0/",
            Self::PublicDomain => "https://creativecommons.org/publicdomain/mark/1.0/",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|license| license.key() == key)
    }

    pub(super) fn requires_creator(self) -> bool {
        matches!(self, Self::CcBy | Self::CcBySa)
    }

    pub(super) fn requires_source(self) -> bool {
        matches!(self, Self::PublicDomain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_catalog_keys() {
        for license in MediaLicense::ALL {
            assert_eq!(MediaLicense::parse(license.key()), Some(license));
        }
        assert_eq!(MediaLicense::parse("cc-by-4.0"), None);
        assert_eq!(MediaLicense::parse("All rights reserved"), None);
    }
}

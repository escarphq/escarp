// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Badge {
    Founder,
    Staff,
    Developer,
    Moderator,
    Bot,
    FoundingContributor,
    EarlyContributor,
    FoundingDeveloper,
    AlphaTester,
    BetaTester,
    DistinguishedContributor,
    StudioCreator,
    Researcher,
    WidgetDeveloper,
    Translator,
    Supporter,
    Patron,
    FoundingSupporter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BadgeCategory {
    Official,
    Historical,
    Community,
    Supporter,
}

impl Badge {
    pub const ALL: [Self; 18] = [
        Self::Founder,
        Self::Staff,
        Self::Developer,
        Self::Moderator,
        Self::Bot,
        Self::FoundingContributor,
        Self::EarlyContributor,
        Self::FoundingDeveloper,
        Self::AlphaTester,
        Self::BetaTester,
        Self::DistinguishedContributor,
        Self::StudioCreator,
        Self::Researcher,
        Self::WidgetDeveloper,
        Self::Translator,
        Self::Supporter,
        Self::Patron,
        Self::FoundingSupporter,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Founder => "founder",
            Self::Staff => "staff",
            Self::Developer => "developer",
            Self::Moderator => "moderator",
            Self::Bot => "bot",
            Self::FoundingContributor => "founding_contributor",
            Self::EarlyContributor => "early_contributor",
            Self::FoundingDeveloper => "founding_developer",
            Self::AlphaTester => "alpha_tester",
            Self::BetaTester => "beta_tester",
            Self::DistinguishedContributor => "distinguished_contributor",
            Self::StudioCreator => "studio_creator",
            Self::Researcher => "researcher",
            Self::WidgetDeveloper => "widget_developer",
            Self::Translator => "translator",
            Self::Supporter => "supporter",
            Self::Patron => "patron",
            Self::FoundingSupporter => "founding_supporter",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|badge| badge.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Founder => "Founder",
            Self::Staff => "Staff",
            Self::Developer => "Developer",
            Self::Moderator => "Moderator",
            Self::Bot => "Bot",
            Self::FoundingContributor => "Founding Contributor",
            Self::EarlyContributor => "Early Contributor",
            Self::FoundingDeveloper => "Founding Developer",
            Self::AlphaTester => "Alpha Tester",
            Self::BetaTester => "Beta Tester",
            Self::DistinguishedContributor => "Distinguished Contributor",
            Self::StudioCreator => "Studio Creator",
            Self::Researcher => "Researcher",
            Self::WidgetDeveloper => "Widget Developer",
            Self::Translator => "Translator",
            Self::Supporter => "Supporter",
            Self::Patron => "Patron",
            Self::FoundingSupporter => "Founding Supporter",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Founder => "Founded Escarp.",
            Self::Staff => "Member of the Escarp team.",
            Self::Developer => "Develops the Escarp software as part of the Escarp team.",
            Self::Moderator => "Moderates content and discussions on Escarp.",
            Self::Bot => "Automated account operated by a developer.",
            Self::FoundingContributor => "Contributed to Escarp before its public launch.",
            Self::EarlyContributor => "Contributed during the early public phase of Escarp.",
            Self::FoundingDeveloper => "Helped build the first version of the Escarp software.",
            Self::AlphaTester => "Tested Escarp during its alpha phase.",
            Self::BetaTester => "Tested Escarp during its beta phase.",
            Self::DistinguishedContributor => {
                "Recognized by the community for exceptional contributions."
            }
            Self::StudioCreator => "Recognized for outstanding article designs made in Studio.",
            Self::Researcher => "Recognized for thorough research and careful sourcing.",
            Self::WidgetDeveloper => "Develops widgets for Escarp articles.",
            Self::Translator => "Helps translate Escarp into other languages.",
            Self::Supporter => "Supports Escarp financially.",
            Self::Patron => "Supports Escarp financially on a sustained basis.",
            Self::FoundingSupporter => "Supported Escarp financially from the beginning.",
        }
    }

    pub fn category(self) -> BadgeCategory {
        match self {
            Self::Founder | Self::Staff | Self::Developer | Self::Moderator | Self::Bot => {
                BadgeCategory::Official
            }
            Self::FoundingContributor
            | Self::EarlyContributor
            | Self::FoundingDeveloper
            | Self::AlphaTester
            | Self::BetaTester => BadgeCategory::Historical,
            Self::DistinguishedContributor
            | Self::StudioCreator
            | Self::Researcher
            | Self::WidgetDeveloper
            | Self::Translator => BadgeCategory::Community,
            Self::Supporter | Self::Patron | Self::FoundingSupporter => BadgeCategory::Supporter,
        }
    }

    pub fn is_official(self) -> bool {
        self.category() == BadgeCategory::Official
    }

    pub fn is_permanent(self) -> bool {
        self.category() == BadgeCategory::Historical
    }

    pub fn is_awardable(self) -> bool {
        self != Self::Bot
    }
}

impl Serialize for Badge {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.key())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn keys_are_unique_and_round_trip() {
        let keys: BTreeSet<&str> = Badge::ALL.into_iter().map(Badge::key).collect();

        assert_eq!(keys.len(), Badge::ALL.len());
        for badge in Badge::ALL {
            assert_eq!(Badge::parse(badge.key()), Some(badge));
            assert!(!badge.name().is_empty());
            assert!(badge.description().ends_with('.'));
        }
        assert_eq!(Badge::parse("Founder"), None);
        assert_eq!(Badge::parse("founder "), None);
    }

    #[test]
    fn keys_match_the_stored_format() {
        for badge in Badge::ALL {
            let key = badge.key();
            assert!(key.starts_with(|character: char| character.is_ascii_lowercase()));
            assert!(
                key.chars()
                    .all(|character| character.is_ascii_lowercase() || character == '_')
            );
        }
    }

    #[test]
    fn lists_badges_in_display_order() {
        assert!(Badge::ALL.is_sorted());
        let categories: Vec<BadgeCategory> = Badge::ALL.into_iter().map(Badge::category).collect();
        let mut grouped = categories.clone();
        grouped.dedup();

        assert_eq!(
            grouped,
            [
                BadgeCategory::Official,
                BadgeCategory::Historical,
                BadgeCategory::Community,
                BadgeCategory::Supporter
            ]
        );
    }

    #[test]
    fn derives_the_bot_badge_instead_of_awarding_it() {
        assert!(!Badge::Bot.is_awardable());
        assert!(
            Badge::ALL
                .into_iter()
                .filter(|badge| !badge.is_awardable())
                .count()
                == 1
        );
    }

    #[test]
    fn only_historical_badges_are_permanent() {
        for badge in Badge::ALL {
            assert_eq!(
                badge.is_permanent(),
                badge.category() == BadgeCategory::Historical
            );
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;

use crate::error::ApiError;

const CONTENT_LANGUAGES: [&str; 198] = [
    "aa", "ab", "ae", "af", "ak", "am", "an", "ar", "as", "av", "ay", "az", "ba", "be", "bg", "bi",
    "bm", "bn", "bo", "br", "bs", "ca", "ce", "ch", "co", "cr", "cs", "cu", "cv", "cy", "da", "de",
    "de-AT", "de-CH", "de-DE", "dv", "dz", "ee", "el", "en", "en-GB", "en-US", "eo", "es",
    "es-419", "es-ES", "et", "eu", "fa", "ff", "fi", "fil", "fj", "fo", "fr", "fr-CA", "fr-FR",
    "fy", "ga", "gd", "gl", "gn", "gu", "gv", "ha", "he", "hi", "ho", "hr", "ht", "hu", "hy", "hz",
    "ia", "id", "ie", "ig", "ii", "ik", "io", "is", "it", "iu", "ja", "jv", "ka", "kg", "ki", "kj",
    "kk", "kl", "km", "kn", "ko", "kr", "ks", "ku", "kv", "kw", "ky", "la", "lb", "lg", "li", "ln",
    "lo", "lt", "lu", "lv", "mg", "mh", "mi", "mk", "ml", "mn", "mr", "ms", "mt", "my", "na", "nb",
    "nd", "ne", "ng", "nl", "nn", "nr", "nv", "ny", "oc", "oj", "om", "or", "os", "pa", "pa-Arab",
    "pi", "pl", "ps", "pt", "pt-BR", "pt-PT", "qu", "rm", "rn", "ro", "ru", "rw", "sa", "sc", "sd",
    "se", "sg", "si", "sk", "sl", "sm", "sn", "so", "sq", "sr-Cyrl", "sr-Latn", "ss", "st", "su",
    "sv", "sw", "ta", "te", "tg", "th", "ti", "tk", "tn", "to", "tr", "ts", "tt", "tw", "ty", "ug",
    "uk", "ur", "uz", "uz-Cyrl", "uz-Latn", "ve", "vi", "vo", "wa", "wo", "xh", "yi", "yo", "za",
    "zh-Hans", "zh-Hant", "zu",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ContentLanguage(&'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("language must be und or a supported BCP 47 language tag")]
pub struct ContentLanguageError;

impl ContentLanguage {
    pub const UNDETERMINED: Self = Self("und");

    pub fn parse(input: &str) -> Result<Self, ContentLanguageError> {
        CONTENT_LANGUAGES
            .into_iter()
            .chain([Self::UNDETERMINED.0])
            .find(|language| language.eq_ignore_ascii_case(input))
            .map(Self)
            .ok_or(ContentLanguageError)
    }

    pub(crate) fn from_stored(stored: &str) -> Self {
        Self::parse(stored).unwrap_or(Self::UNDETERMINED)
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }
}

pub(crate) fn parse_requested_language(input: &str) -> Result<ContentLanguage, ApiError> {
    ContentLanguage::parse(input)
        .map_err(|error| ApiError::invalid_request("invalid_language", error))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentLanguageFilter(Vec<&'static str>);

impl ContentLanguageFilter {
    pub fn parse(input: &str) -> Result<Self, ContentLanguageError> {
        let languages: Vec<&str> = CONTENT_LANGUAGES
            .into_iter()
            .chain([ContentLanguage::UNDETERMINED.0])
            .filter(|language| {
                language.eq_ignore_ascii_case(input)
                    || primary_language(language).eq_ignore_ascii_case(input)
            })
            .collect();
        if languages.is_empty() {
            return Err(ContentLanguageError);
        }
        Ok(Self(languages))
    }

    pub(crate) fn languages(&self) -> &[&'static str] {
        &self.0
    }
}

fn primary_language(language: &str) -> &str {
    language.split('-').next().unwrap_or(language)
}

pub(crate) fn parse_language_filter(
    input: Option<&str>,
) -> Result<Option<ContentLanguageFilter>, ApiError> {
    input
        .map(ContentLanguageFilter::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_language", error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::articles::{ArticleSlug, ArticleSlugError};

    #[test]
    fn lists_languages_once_in_canonical_order() {
        assert!(CONTENT_LANGUAGES.is_sorted_by(|first, second| first < second));
    }

    #[test]
    fn matches_the_documented_languages() {
        let documented: Vec<&str> = include_str!("../../rhemon_docs/openapi.yaml")
            .lines()
            .skip_while(|line| *line != "    ContentLanguage:")
            .skip_while(|line| line.trim() != "enum:")
            .skip(1)
            .map_while(|line| line.trim().strip_prefix("- \"")?.strip_suffix('"'))
            .collect();
        let supported: Vec<&str> = [ContentLanguage::UNDETERMINED.as_str()]
            .into_iter()
            .chain(CONTENT_LANGUAGES)
            .collect();

        assert_eq!(documented, supported);
    }

    #[test]
    fn parses_languages_regardless_of_case() {
        for (input, expected) in [
            ("de", "de"),
            ("EN", "en"),
            ("zh-hant", "zh-Hant"),
            ("pt-br", "pt-BR"),
            ("es-419", "es-419"),
            ("SR-LATN", "sr-Latn"),
            ("und", "und"),
        ] {
            assert_eq!(ContentLanguage::parse(input).unwrap().as_str(), expected);
        }
    }

    #[test]
    fn rejects_unsupported_languages() {
        for input in [
            "", "xx", "zh", "sr", "no", "en-XX", "pt-br-x", "iw", "english", " de",
        ] {
            assert_eq!(ContentLanguage::parse(input), Err(ContentLanguageError));
        }
    }

    #[test]
    fn filters_include_the_variants_of_a_main_language_only() {
        for (input, expected) in [
            ("de", vec!["de", "de-AT", "de-CH", "de-DE"]),
            ("DE-at", vec!["de-AT"]),
            ("fi", vec!["fi"]),
            ("pa", vec!["pa", "pa-Arab"]),
            ("zh", vec!["zh-Hans", "zh-Hant"]),
            ("sr", vec!["sr-Cyrl", "sr-Latn"]),
            ("und", vec!["und"]),
        ] {
            assert_eq!(
                ContentLanguageFilter::parse(input).unwrap().languages(),
                expected
            );
        }
        for input in ["", "d", "xx", "de-", "de-XX", "-AT", "AT", "zh-Han"] {
            assert_eq!(
                ContentLanguageFilter::parse(input),
                Err(ContentLanguageError),
                "{input}"
            );
        }
    }

    #[test]
    fn reserves_every_language_as_a_slug_of_new_articles() {
        for language in CONTENT_LANGUAGES
            .into_iter()
            .chain([ContentLanguage::UNDETERMINED.as_str()])
        {
            assert_eq!(
                ArticleSlug::parse_for_new_article(&language.to_ascii_lowercase()),
                Err(ArticleSlugError::Reserved),
                "{language}"
            );
        }
        for input in ["german", "de-language", "xx"] {
            assert!(ArticleSlug::parse_for_new_article(input).is_ok(), "{input}");
        }
    }

    #[test]
    fn reads_unsupported_stored_languages_as_undetermined() {
        assert_eq!(
            ContentLanguage::from_stored("xx"),
            ContentLanguage::UNDETERMINED
        );
        assert_eq!(ContentLanguage::from_stored("de").as_str(), "de");
    }
}

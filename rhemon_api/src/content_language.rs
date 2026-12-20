// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;

use crate::error::ApiError;

const CONTENT_LANGUAGES: [&str; 635] = [
    "aa", "aae", "ab", "ace", "ach", "ada", "ady", "ae", "aeb", "af", "agq", "ain", "ak", "akz",
    "ale", "aln", "alt", "am", "ami", "an", "ann", "anp", "ar", "arn", "aro", "arp", "arq", "ars",
    "arw", "ary", "arz", "as", "asa", "ast", "atj", "av", "avk", "awa", "ay", "az", "az-Arab",
    "ba", "bal", "ban", "bar", "bas", "bax", "bbc", "bbj", "be", "bej", "bem", "bew", "bez", "bfd",
    "bfq", "bg", "bgc", "bgn", "bho", "bi", "bik", "bin", "bjn", "bkm", "bla", "blk", "blo", "blt",
    "bm", "bn", "bo", "bpy", "bqi", "br", "bra", "brh", "brx", "bs", "bss", "bua", "bug", "bum",
    "byn", "byv", "ca", "cad", "car", "cay", "cch", "ccp", "cdo", "ce", "ceb", "cgg", "ch", "chk",
    "chm", "cho", "chp", "chr", "chy", "cic", "cim", "ckb", "clc", "co", "cps", "cr", "crg", "crh",
    "crj", "crk", "crl", "crm", "crs", "cs", "csb", "csw", "cu", "cv", "cy", "da", "dag", "dak",
    "dar", "dav", "de", "de-AT", "de-CH", "de-DE", "del", "den", "dga", "dgr", "din", "dje", "doi",
    "dsb", "dtp", "dua", "dv", "dyo", "dyu", "dz", "dzg", "ebu", "ee", "efi", "egl", "eka", "el",
    "en", "en-GB", "en-US", "eo", "es", "es-419", "es-ES", "esu", "et", "eu", "ewo", "ext", "fa",
    "fa-AF", "fan", "ff", "fi", "fil", "fit", "fj", "fo", "fon", "fr", "fr-CA", "fr-FR", "frc",
    "frp", "frr", "frs", "fur", "fy", "ga", "gaa", "gag", "gan", "gay", "gba", "gbz", "gcf", "gcr",
    "gd", "gil", "gl", "glk", "gn", "gon", "gor", "grb", "gsw", "gu", "guc", "gur", "guw", "guz",
    "gv", "gwi", "ha", "hai", "hak", "haw", "hax", "he", "hi", "hif", "hil", "hmn", "hnj", "ho",
    "hr", "hrx", "hsb", "hsn", "ht", "hu", "hup", "hur", "hy", "hyw", "hz", "ia", "iba", "ibb",
    "id", "ie", "ig", "igl", "ii", "ik", "ikt", "ilo", "inh", "io", "is", "it", "iu", "izh", "ja",
    "jam", "jbo", "jgo", "jmc", "jut", "jv", "ka", "kaa", "kab", "kac", "kaj", "kam", "kbd", "kbl",
    "kbp", "kcg", "kde", "kea", "ken", "kfo", "kg", "kgp", "kha", "khq", "khw", "ki", "kiu", "kj",
    "kjh", "kk", "kkj", "kl", "kln", "km", "kmb", "kn", "ko", "koi", "kok", "kos", "kpe", "kr",
    "krc", "kri", "krj", "krl", "kru", "ks", "ksb", "ksf", "ksh", "ku", "kum", "kus", "kut", "kv",
    "kw", "kwk", "kxv", "ky", "la", "lad", "lad-Latn", "lag", "lah", "lam", "lb", "lbe", "lez",
    "lfn", "lg", "li", "lij", "lil", "liv", "lkt", "lld", "lmo", "ln", "lo", "lol", "lou", "loz",
    "lrc", "lsm", "lt", "ltg", "lu", "lua", "lun", "luo", "lus", "luy", "lv", "lzz", "mad", "maf",
    "mag", "mai", "mak", "man", "mas", "mde", "mdf", "mdr", "men", "mer", "mfe", "mg", "mgh",
    "mgo", "mh", "mi", "mic", "min", "mk", "ml", "mn", "mnc", "mni", "mnw", "moe", "moh", "mos",
    "mr", "mrj", "ms", "mt", "mua", "mus", "mwl", "mwr", "mwv", "my", "mye", "myv", "mzn", "na",
    "nan", "nap", "naq", "nb", "nd", "nds", "ne", "new", "ng", "nia", "niu", "njo", "nl", "nmg",
    "nn", "nnh", "nog", "nov", "nqo", "nr", "nrf", "nso", "nus", "nv", "ny", "nym", "nyn", "nyo",
    "nzi", "oc", "oj", "ojb", "ojc", "ojs", "ojw", "oka", "olo", "om", "or", "os", "osa", "pa",
    "pa-Arab", "pag", "pam", "pap", "pau", "pcd", "pcm", "pdc", "pdt", "pfl", "pi", "pis", "pl",
    "pms", "pnt", "pon", "pqm", "prg", "ps", "pt", "pt-BR", "pt-PT", "pwn", "qu", "quc", "qug",
    "raj", "rap", "rar", "rcf", "rgn", "rhg", "rif", "rm", "rn", "ro", "rof", "rom", "rsk", "rtm",
    "ru", "rue", "rug", "rup", "rw", "rwk", "sa", "sad", "sah", "saq", "sas", "sat", "saz", "sba",
    "sbp", "sc", "scn", "sco", "sd", "sdc", "sdh", "se", "see", "seh", "sei", "sel", "ses", "sg",
    "sgs", "shi", "shn", "shu", "si", "sid", "sjd", "sk", "skr", "sl", "slh", "sli", "sly", "sm",
    "sma", "smj", "smn", "sms", "sn", "snk", "so", "sq", "sr-Cyrl", "sr-Latn", "srn", "srr", "ss",
    "ssy", "st", "stq", "str", "su", "suk", "sus", "sv", "sw", "swb", "syr", "szl", "szy", "ta",
    "tab", "tay", "tce", "tcy", "tdd", "te", "tem", "teo", "ter", "tet", "tg", "tgx", "th", "tht",
    "ti", "tig", "tiv", "tk", "tkl", "tkr", "tlh", "tli", "tly", "tmh", "tn", "to", "tog", "tok",
    "tpi", "tr", "tru", "trv", "trw", "ts", "tsd", "tsi", "tt", "ttm", "ttt", "tum", "tvl", "tw",
    "twq", "ty", "tyv", "tzm", "udm", "ug", "uk", "umb", "ur", "uz", "uz-Cyrl", "uz-Latn", "vai",
    "ve", "vec", "vep", "vi", "vls", "vmf", "vmw", "vo", "vot", "vro", "vun", "wa", "wae", "wal",
    "war", "was", "wbp", "wo", "wuu", "xal", "xh", "xmf", "xnr", "xog", "yao", "yap", "yav", "ybb",
    "yi", "yo", "yrl", "yue", "za", "zap", "zea", "zen", "zgh", "zh-Hans", "zh-Hant", "zu", "zun",
    "zza",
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
            ("NDS", "nds"),
            ("lad-latn", "lad-Latn"),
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
            ("lad", vec!["lad", "lad-Latn"]),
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

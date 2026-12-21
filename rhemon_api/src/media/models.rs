// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt::{self, Write};

use serde::{Deserialize, Serialize, Serializer};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct MediaId(Uuid);

impl MediaId {
    pub(crate) fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn parse(input: &str) -> Option<Self> {
        Uuid::try_parse(input).ok().map(Self)
    }

    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for MediaId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl fmt::Display for MediaId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0.hyphenated(), formatter)
    }
}

impl Serialize for MediaId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaStatus {
    Uploading,
    Pending,
    Processing,
    Ready,
    Failed,
    Removed,
}

impl MediaStatus {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Uploading => "uploading",
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Ready => "ready",
            Self::Failed => "failed",
            Self::Removed => "removed",
        }
    }

    pub(super) fn parse(value: &str) -> Option<Self> {
        match value {
            "uploading" => Some(Self::Uploading),
            "pending" => Some(Self::Pending),
            "processing" => Some(Self::Processing),
            "ready" => Some(Self::Ready),
            "failed" => Some(Self::Failed),
            "removed" => Some(Self::Removed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaVisibility {
    Unpublished,
    Public,
}

impl MediaVisibility {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Unpublished => "unpublished",
            Self::Public => "public",
        }
    }

    pub(super) fn parse(value: &str) -> Option<Self> {
        match value {
            "unpublished" => Some(Self::Unpublished),
            "public" => Some(Self::Public),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RemovalReason {
    Copyright,
    Illegal,
    Privacy,
    Other,
}

impl RemovalReason {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        [Self::Copyright, Self::Illegal, Self::Privacy, Self::Other]
            .into_iter()
            .find(|reason| reason.as_str() == value)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Copyright => "copyright",
            Self::Illegal => "illegal",
            Self::Privacy => "privacy",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Webp,
}

impl ImageFormat {
    const SIGNATURE_LENGTH: usize = 12;

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    pub fn from_content_type(value: &str) -> Option<Self> {
        let essence = value.split(';').next().unwrap_or_default().trim();
        [Self::Jpeg, Self::Png, Self::Webp]
            .into_iter()
            .find(|format| essence.eq_ignore_ascii_case(format.content_type()))
    }

    pub(super) fn signature_length() -> usize {
        Self::SIGNATURE_LENGTH
    }

    pub(super) fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.len() >= Self::SIGNATURE_LENGTH
            && bytes.starts_with(b"RIFF")
            && &bytes[8..12] == b"WEBP"
        {
            Some(Self::Webp)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VariantName {
    Small,
    Medium,
    Large,
}

impl VariantName {
    pub(super) const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|name| name.as_str() == value)
    }

    pub(super) fn max_edge(self) -> u32 {
        match self {
            Self::Small => 320,
            Self::Medium => 1280,
            Self::Large => 2560,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariantFormat {
    Jpeg,
    Webp,
}

impl VariantFormat {
    pub(super) fn for_source(source: ImageFormat) -> Self {
        match source {
            ImageFormat::Jpeg => Self::Jpeg,
            ImageFormat::Png | ImageFormat::Webp => Self::Webp,
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Checksum([u8; 32]);

impl Checksum {
    pub(super) fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    pub(super) fn from_digest(digest: Sha256) -> Self {
        Self(digest.finalize().into())
    }

    pub(super) fn from_slice(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    pub(super) fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(self) -> String {
        let mut hex = String::with_capacity(self.0.len() * 2);
        for byte in self.0 {
            let _ = write!(hex, "{byte:02x}");
        }
        hex
    }
}

impl Serialize for Checksum {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attribution {
    pub description: String,
    pub creator: String,
    pub source_url: Option<String>,
    pub license: Option<String>,
    pub license_url: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MediaVariant {
    pub name: VariantName,
    pub content_type: &'static str,
    pub width: u32,
    pub height: u32,
    pub byte_size: u64,
    #[serde(skip)]
    pub checksum: Checksum,
}

#[derive(Debug, Clone, Serialize)]
pub struct Media {
    pub id: MediaId,
    #[serde(skip)]
    pub owner_id: crate::accounts::IdentityId,
    pub status: MediaStatus,
    pub visibility: MediaVisibility,
    pub content_type: Option<&'static str>,
    pub byte_size: u64,
    pub sha256: Option<Checksum>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub attribution: Attribution,
    #[serde(skip)]
    pub variants: Vec<MediaVariant>,
    pub failure: Option<String>,
    pub created_at: String,
    pub released_at: Option<String>,
    pub published_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_supported_signatures() {
        assert_eq!(
            ImageFormat::sniff(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(ImageFormat::Jpeg)
        );
        assert_eq!(
            ImageFormat::sniff(b"\x89PNG\r\n\x1a\n\0\0\0\r"),
            Some(ImageFormat::Png)
        );
        assert_eq!(
            ImageFormat::sniff(b"RIFF\x10\0\0\0WEBPVP8 "),
            Some(ImageFormat::Webp)
        );
        assert_eq!(ImageFormat::sniff(b"RIFF\x10\0\0\0WAVE"), None);
        assert_eq!(ImageFormat::sniff(b"<svg xmlns="), None);
        assert_eq!(ImageFormat::sniff(b"GIF89a"), None);
    }

    #[test]
    fn reads_content_types_with_parameters() {
        assert_eq!(
            ImageFormat::from_content_type("IMAGE/PNG; charset=binary"),
            Some(ImageFormat::Png)
        );
        assert_eq!(ImageFormat::from_content_type("image/svg+xml"), None);
        assert_eq!(ImageFormat::from_content_type("image/gif"), None);
    }

    #[test]
    fn encodes_checksums_as_lowercase_hex() {
        assert_eq!(
            Checksum::of(b"").to_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}

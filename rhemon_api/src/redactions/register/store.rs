// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, path::Path as FilePath, sync::Arc, time::Duration};

use axum::body::Bytes;
use futures_util::TryStreamExt;
use object_store::{
    ObjectStore, ObjectStoreExt, PutMode, PutOptions, PutPayload, aws::AmazonS3Builder,
    local::LocalFileSystem, path::Path, prefix::PrefixStore,
};
use uuid::Uuid;

use crate::config::{RedactionRegisterConfig, RedactionRegisterLocation};

const ENTRY_DIRECTORY: &str = "redaction-register";
const IDENTITY_FILE: &str = "identity.json";
const ENTRY_EXTENSION: &str = ".json";
const MEDIA_REMOVAL_PREFIX: &str = "media-removal-";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryKind {
    Redaction,
    MediaRemoval,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Redaction => "redaction",
            Self::MediaRemoval => "media_removal",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Redaction, Self::MediaRemoval]
            .into_iter()
            .find(|kind| kind.as_str() == value)
    }

    fn file_prefix(self) -> &'static str {
        match self {
            Self::Redaction => "",
            Self::MediaRemoval => MEDIA_REMOVAL_PREFIX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EntryRef {
    pub kind: EntryKind,
    pub id: Uuid,
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterSetupError {
    #[error("failed to create the takedown register directory: {0}")]
    Directory(#[source] std::io::Error),
    #[error("failed to configure the takedown register: {0}")]
    Store(#[source] object_store::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterError {
    #[error("the takedown register is not reachable: {0}")]
    Unreachable(#[source] object_store::Error),
    #[error("the takedown register object {0} cannot be read")]
    Malformed(Uuid),
    #[error("the takedown register identity cannot be read")]
    MalformedIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryWrite {
    Written,
    Identical,
    Different,
}

#[derive(Clone)]
pub struct RedactionRegister {
    store: Arc<dyn ObjectStore>,
    retention: Duration,
}

impl fmt::Debug for RedactionRegister {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RedactionRegister")
    }
}

fn entry_path(entry: EntryRef) -> Path {
    Path::from(format!(
        "{ENTRY_DIRECTORY}/{}{}{ENTRY_EXTENSION}",
        entry.kind.file_prefix(),
        entry.id
    ))
}

fn parse_entry_name(name: &str) -> Option<EntryRef> {
    let stem = name.strip_suffix(ENTRY_EXTENSION)?;
    let (kind, id) = match stem.strip_prefix(MEDIA_REMOVAL_PREFIX) {
        Some(id) => (EntryKind::MediaRemoval, id),
        None => (EntryKind::Redaction, stem),
    };
    Some(EntryRef {
        kind,
        id: Uuid::try_parse(id).ok()?,
    })
}

fn identity_path() -> Path {
    Path::from(format!("{ENTRY_DIRECTORY}/{IDENTITY_FILE}"))
}

impl RedactionRegister {
    pub fn from_config(config: &RedactionRegisterConfig) -> Result<Self, RegisterSetupError> {
        let store: Arc<dyn ObjectStore> = match &config.location {
            RedactionRegisterLocation::Local { directory } => local_store(directory)?,
            RedactionRegisterLocation::S3(config) => {
                let storage = &config.storage;
                let mut builder = AmazonS3Builder::new()
                    .with_bucket_name(&storage.bucket)
                    .with_region(&storage.region)
                    .with_access_key_id(&storage.access_key_id)
                    .with_secret_access_key(&storage.secret_access_key)
                    .with_virtual_hosted_style_request(storage.virtual_hosted_style);
                if let Some(endpoint) = &storage.endpoint {
                    builder = builder
                        .with_allow_http(endpoint.starts_with("http://"))
                        .with_endpoint(endpoint);
                }
                let s3 = builder.build().map_err(RegisterSetupError::Store)?;
                if config.prefix.is_empty() {
                    Arc::new(s3)
                } else {
                    Arc::new(PrefixStore::new(s3, config.prefix.as_str()))
                }
            }
        };
        Ok(Self {
            store,
            retention: config.retention,
        })
    }

    pub fn local(directory: &FilePath, retention: Duration) -> Result<Self, RegisterSetupError> {
        Ok(Self {
            store: local_store(directory)?,
            retention,
        })
    }

    pub fn retention(&self) -> Duration {
        self.retention
    }

    pub async fn put_entry(
        &self,
        entry: EntryRef,
        body: Bytes,
    ) -> Result<EntryWrite, RegisterError> {
        self.put_once(&entry_path(entry), body).await
    }

    pub async fn put_identity(&self, register_id: Uuid) -> Result<EntryWrite, RegisterError> {
        let body = serde_json::json!({ "version": 1, "register_id": register_id });
        let bytes = serde_json::to_vec(&body).map_err(|_| RegisterError::MalformedIdentity)?;
        self.put_once(&identity_path(), Bytes::from(bytes)).await
    }

    async fn put_once(&self, path: &Path, body: Bytes) -> Result<EntryWrite, RegisterError> {
        let options = PutOptions {
            mode: PutMode::Create,
            ..PutOptions::default()
        };
        match self
            .store
            .put_opts(path, PutPayload::from(body.clone()), options)
            .await
        {
            Ok(_) => Ok(EntryWrite::Written),
            Err(object_store::Error::AlreadyExists { .. }) => {
                let existing = self
                    .read_path(path)
                    .await?
                    .ok_or(RegisterError::MalformedIdentity)?;
                Ok(if existing == body {
                    EntryWrite::Identical
                } else {
                    EntryWrite::Different
                })
            }
            Err(error) => Err(RegisterError::Unreachable(error)),
        }
    }

    async fn read_path(&self, path: &Path) -> Result<Option<Bytes>, RegisterError> {
        match self.store.get(path).await {
            Ok(object) => object
                .bytes()
                .await
                .map(Some)
                .map_err(RegisterError::Unreachable),
            Err(object_store::Error::NotFound { .. }) => Ok(None),
            Err(error) => Err(RegisterError::Unreachable(error)),
        }
    }

    pub async fn read_entry(&self, entry: EntryRef) -> Result<Option<Bytes>, RegisterError> {
        self.read_path(&entry_path(entry)).await
    }

    pub async fn read_identity(&self) -> Result<Option<Uuid>, RegisterError> {
        let Some(bytes) = self.read_path(&identity_path()).await? else {
            return Ok(None);
        };
        let value: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| RegisterError::MalformedIdentity)?;
        value
            .get("register_id")
            .and_then(serde_json::Value::as_str)
            .and_then(|text| Uuid::try_parse(text).ok())
            .map(Some)
            .ok_or(RegisterError::MalformedIdentity)
    }

    pub async fn list_entries(&self) -> Result<Vec<EntryRef>, RegisterError> {
        let prefix = Path::from(ENTRY_DIRECTORY);
        let objects: Vec<_> = self
            .store
            .list(Some(&prefix))
            .try_collect()
            .await
            .map_err(RegisterError::Unreachable)?;
        let mut entries: Vec<EntryRef> = objects
            .iter()
            .filter_map(|object| parse_entry_name(object.location.filename()?))
            .collect();
        entries.sort_unstable();
        Ok(entries)
    }

    pub async fn holds_objects(&self) -> Result<bool, RegisterError> {
        let mut listing = self.store.list(None);
        let first = listing
            .try_next()
            .await
            .map_err(RegisterError::Unreachable)?;
        Ok(first.is_some())
    }
}

fn local_store(directory: &FilePath) -> Result<Arc<dyn ObjectStore>, RegisterSetupError> {
    std::fs::create_dir_all(directory).map_err(RegisterSetupError::Directory)?;
    let store = LocalFileSystem::new_with_prefix(directory)
        .map_err(RegisterSetupError::Store)?
        .with_automatic_cleanup(true);
    Ok(Arc::new(store))
}

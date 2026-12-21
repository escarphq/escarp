// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    fmt,
    path::{Path as FilePath, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use axum::body::Bytes;
use futures_util::TryStreamExt;
use object_store::{
    BackoffConfig, ClientOptions, ObjectStore, ObjectStoreExt, PutMode, PutOptions, PutPayload,
    RetryConfig, aws::AmazonS3Builder, local::LocalFileSystem, path::Path, prefix::PrefixStore,
};
use uuid::Uuid;

use crate::config::{RedactionRegisterConfig, RedactionRegisterLocation};

const ENTRY_DIRECTORY: &str = "redaction-register";
const IDENTITY_FILE: &str = "identity.json";
const ENTRY_EXTENSION: &str = ".json";
const MEDIA_REMOVAL_PREFIX: &str = "media-removal-";
const COMMENT_REMOVAL_PREFIX: &str = "comment-removal-";
const S3_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const S3_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const S3_MAX_RETRIES: usize = 2;
const S3_RETRY_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryKind {
    Redaction,
    MediaRemoval,
    CommentRemoval,
}

impl EntryKind {
    pub(super) const ALL: [Self; 3] = [Self::Redaction, Self::MediaRemoval, Self::CommentRemoval];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Redaction => "redaction",
            Self::MediaRemoval => "media_removal",
            Self::CommentRemoval => "comment_removal",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    fn file_prefix(self) -> &'static str {
        match self {
            Self::Redaction => "",
            Self::MediaRemoval => MEDIA_REMOVAL_PREFIX,
            Self::CommentRemoval => COMMENT_REMOVAL_PREFIX,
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
    #[error(
        "the takedown register directory {} does not exist or is not a directory; create or \
         mount it before starting",
        .0.display()
    )]
    DirectoryMissing(PathBuf),
    #[error("failed to configure the takedown register: {0}")]
    Store(#[source] object_store::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterError {
    #[error("the takedown register is not reachable: {0}")]
    Unreachable(#[source] object_store::Error),
    #[error("the takedown register object {0} cannot be read")]
    Malformed(Uuid),
    #[error("the takedown register directory is not available")]
    DirectoryUnavailable,
    #[error("the takedown register identity cannot be read")]
    MalformedIdentity,
    #[error("the takedown register holds an unrecognised object: {0}")]
    UnrecognisedObject(String),
}

#[derive(Debug, Clone, Copy)]
pub struct ListedEntry {
    pub entry: EntryRef,
    pub modified: SystemTime,
}

#[derive(Debug, Clone, Default)]
pub struct EntryListing {
    pub entries: Vec<ListedEntry>,
    pub unrecognised: Vec<String>,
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
    directory: Option<PathBuf>,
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
    let (kind, id) = [EntryKind::MediaRemoval, EntryKind::CommentRemoval]
        .into_iter()
        .find_map(|kind| Some((kind, stem.strip_prefix(kind.file_prefix())?)))
        .unwrap_or((EntryKind::Redaction, stem));
    Some(EntryRef {
        kind,
        id: Uuid::try_parse(id).ok()?,
    })
}

fn parse_entry_path(location: &Path) -> Option<EntryRef> {
    let mut parts = location.parts();
    let directory = parts.next()?;
    let name = parts.next()?;
    if parts.next().is_some() || directory.as_ref() != ENTRY_DIRECTORY {
        return None;
    }
    let entry = parse_entry_name(name.as_ref())?;
    (entry_path(entry) == *location).then_some(entry)
}

fn identity_path() -> Path {
    Path::from(format!("{ENTRY_DIRECTORY}/{IDENTITY_FILE}"))
}

impl RedactionRegister {
    pub fn from_config(config: &RedactionRegisterConfig) -> Result<Self, RegisterSetupError> {
        let directory = match &config.location {
            RedactionRegisterLocation::Local { directory } => Some(directory.clone()),
            RedactionRegisterLocation::S3(_) => None,
        };
        let store: Arc<dyn ObjectStore> = match &config.location {
            RedactionRegisterLocation::Local { directory } => local_store(directory)?,
            RedactionRegisterLocation::S3(config) => {
                let storage = &config.storage;
                let mut builder = AmazonS3Builder::new()
                    .with_bucket_name(&storage.bucket)
                    .with_region(&storage.region)
                    .with_access_key_id(&storage.access_key_id)
                    .with_secret_access_key(&storage.secret_access_key)
                    .with_virtual_hosted_style_request(storage.virtual_hosted_style)
                    .with_retry(RetryConfig {
                        backoff: BackoffConfig::default(),
                        max_retries: S3_MAX_RETRIES,
                        retry_timeout: S3_RETRY_TIMEOUT,
                    })
                    .with_client_options(
                        ClientOptions::new()
                            .with_timeout(S3_REQUEST_TIMEOUT)
                            .with_connect_timeout(S3_CONNECT_TIMEOUT),
                    );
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
            directory,
            retention: config.retention,
        })
    }

    pub fn local(directory: &FilePath, retention: Duration) -> Result<Self, RegisterSetupError> {
        Ok(Self {
            store: local_store(directory)?,
            directory: Some(directory.to_path_buf()),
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

    fn ensure_directory(&self) -> Result<(), RegisterError> {
        match &self.directory {
            Some(directory) if !directory.is_dir() => Err(RegisterError::DirectoryUnavailable),
            _ => Ok(()),
        }
    }

    async fn read_path(&self, path: &Path) -> Result<Option<Bytes>, RegisterError> {
        self.ensure_directory()?;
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

    pub async fn list_entry_listing(&self) -> Result<EntryListing, RegisterError> {
        self.ensure_directory()?;
        let objects: Vec<_> = self
            .store
            .list(None)
            .try_collect()
            .await
            .map_err(RegisterError::Unreachable)?;
        let identity = identity_path();
        let mut listing = EntryListing::default();
        for object in objects {
            if object.location == identity {
                continue;
            }
            match parse_entry_path(&object.location) {
                Some(entry) => listing.entries.push(ListedEntry {
                    entry,
                    modified: object.last_modified.into(),
                }),
                None => listing.unrecognised.push(object.location.to_string()),
            }
        }
        listing.entries.sort_unstable_by_key(|listed| listed.entry);
        listing.unrecognised.sort_unstable();
        Ok(listing)
    }

    pub async fn list_entry_details(&self) -> Result<Vec<ListedEntry>, RegisterError> {
        let listing = self.list_entry_listing().await?;
        match listing.unrecognised.into_iter().next() {
            Some(path) => Err(RegisterError::UnrecognisedObject(path)),
            None => Ok(listing.entries),
        }
    }

    pub async fn list_entries(&self) -> Result<Vec<EntryRef>, RegisterError> {
        Ok(self
            .list_entry_details()
            .await?
            .into_iter()
            .map(|listed| listed.entry)
            .collect())
    }

    pub async fn holds_objects(&self) -> Result<bool, RegisterError> {
        self.ensure_directory()?;
        let mut listing = self.store.list(None);
        let first = listing
            .try_next()
            .await
            .map_err(RegisterError::Unreachable)?;
        Ok(first.is_some())
    }
}

fn local_store(directory: &FilePath) -> Result<Arc<dyn ObjectStore>, RegisterSetupError> {
    if !directory.is_dir() {
        return Err(RegisterSetupError::DirectoryMissing(
            directory.to_path_buf(),
        ));
    }
    let store = LocalFileSystem::new_with_prefix(directory)
        .map_err(RegisterSetupError::Store)?
        .with_automatic_cleanup(true)
        .with_fsync(true);
    Ok(Arc::new(store))
}

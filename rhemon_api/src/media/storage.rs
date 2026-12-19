// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    fmt,
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::body::{Body, Bytes};
use object_store::{
    ObjectStore, ObjectStoreExt, PutPayload, aws::AmazonS3Builder, local::LocalFileSystem,
    path::Path,
};

use super::{
    MediaId,
    blobs::{BlobGeneration, BlobKey},
};
use crate::config::{MediaStorageConfig, S3StorageConfig};

const STAGING_PREFIX: &str = "staging";
const BLOB_PREFIX: &str = "blobs";
const FORMER_MEDIA_DIRECTORY: &str = "/var/lib/escarp/media";

#[derive(Debug, thiserror::Error)]
pub enum StorageSetupError {
    #[error("failed to create the media directory: {0}")]
    Directory(#[source] std::io::Error),
    #[error("failed to configure the media storage: {0}")]
    Store(#[source] object_store::Error),
    #[error(
        "{} exists, but the media directory is {}; mount the existing files at the media directory",
        .former.display(),
        .configured.display()
    )]
    FormerDirectory {
        former: PathBuf,
        configured: PathBuf,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("the stored object does not exist")]
    NotFound,
    #[error("the stored object is larger than expected")]
    TooLarge,
    #[error("media storage failed: {0}")]
    Store(#[source] object_store::Error),
}

impl From<object_store::Error> for StorageError {
    fn from(error: object_store::Error) -> Self {
        match error {
            object_store::Error::NotFound { .. } => Self::NotFound,
            error => Self::Store(error),
        }
    }
}

#[derive(Clone)]
pub struct MediaStorage {
    store: Arc<dyn ObjectStore>,
}

impl fmt::Debug for MediaStorage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("MediaStorage")
    }
}

pub(super) struct StagedObject {
    pub(super) media_id: MediaId,
    pub(super) age: Duration,
}

pub(super) struct BlobStream {
    pub(super) body: Body,
    pub(super) size: u64,
}

fn reject_former_directory(
    former: &std::path::Path,
    configured: &std::path::Path,
) -> Result<(), StorageSetupError> {
    if former == configured || !former.exists() {
        return Ok(());
    }
    Err(StorageSetupError::FormerDirectory {
        former: former.to_owned(),
        configured: configured.to_owned(),
    })
}

impl MediaStorage {
    pub fn from_config(config: &MediaStorageConfig) -> Result<Self, StorageSetupError> {
        match config {
            MediaStorageConfig::Local { directory } => {
                reject_former_directory(std::path::Path::new(FORMER_MEDIA_DIRECTORY), directory)?;
                Self::local(directory)
            }
            MediaStorageConfig::S3(config) => Self::s3(config),
        }
    }

    pub fn local(directory: &std::path::Path) -> Result<Self, StorageSetupError> {
        std::fs::create_dir_all(directory).map_err(StorageSetupError::Directory)?;
        let store = LocalFileSystem::new_with_prefix(directory)
            .map_err(StorageSetupError::Store)?
            .with_automatic_cleanup(true);
        Ok(Self {
            store: Arc::new(store),
        })
    }

    pub fn s3(config: &S3StorageConfig) -> Result<Self, StorageSetupError> {
        let mut builder = AmazonS3Builder::new()
            .with_bucket_name(&config.bucket)
            .with_region(&config.region)
            .with_access_key_id(&config.access_key_id)
            .with_secret_access_key(&config.secret_access_key)
            .with_virtual_hosted_style_request(config.virtual_hosted_style);
        if let Some(endpoint) = &config.endpoint {
            builder = builder
                .with_allow_http(endpoint.starts_with("http://"))
                .with_endpoint(endpoint);
        }
        let store = builder.build().map_err(StorageSetupError::Store)?;
        Ok(Self {
            store: Arc::new(store),
        })
    }

    pub(super) async fn put_staging(&self, id: MediaId, data: Bytes) -> Result<(), StorageError> {
        self.store
            .put(&staging_path(id), PutPayload::from(data))
            .await?;
        Ok(())
    }

    pub(super) async fn read_staging(&self, id: MediaId, max: u64) -> Result<Bytes, StorageError> {
        let object = self.store.get(&staging_path(id)).await?;
        if object.meta.size > max {
            return Err(StorageError::TooLarge);
        }
        Ok(object.bytes().await?)
    }

    pub(super) async fn delete_staging(&self, id: MediaId) -> Result<(), StorageError> {
        match self.store.delete(&staging_path(id)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(error) => Err(StorageError::Store(error)),
        }
    }

    pub(super) async fn list_staging(&self) -> Result<Vec<StagedObject>, StorageError> {
        use futures_util::TryStreamExt;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let objects: Vec<_> = self
            .store
            .list(Some(&Path::from(STAGING_PREFIX)))
            .try_collect()
            .await?;
        Ok(objects
            .into_iter()
            .filter_map(|object| {
                let media_id = object.location.filename().and_then(MediaId::parse)?;
                let modified = u64::try_from(object.last_modified.timestamp_millis()).unwrap_or(0);
                Some(StagedObject {
                    media_id,
                    age: now.saturating_sub(Duration::from_millis(modified)),
                })
            })
            .collect())
    }

    pub(super) async fn put_blob(&self, blob: BlobKey, data: Bytes) -> Result<(), StorageError> {
        self.store
            .put(&blob_path(blob), PutPayload::from(data))
            .await?;
        Ok(())
    }

    pub(super) async fn delete_blob(&self, blob: BlobKey) -> Result<(), StorageError> {
        match self.store.delete(&blob_path(blob)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(error) => Err(StorageError::Store(error)),
        }
    }

    pub(super) async fn open_blob(&self, blob: BlobKey) -> Result<BlobStream, StorageError> {
        let object = self.store.get(&blob_path(blob)).await?;
        let size = object.meta.size;
        Ok(BlobStream {
            body: Body::from_stream(object.into_stream()),
            size,
        })
    }
}

fn staging_path(id: MediaId) -> Path {
    Path::from(format!("{STAGING_PREFIX}/{id}"))
}

fn blob_path(blob: BlobKey) -> Path {
    let hex = blob.checksum.to_hex();
    let shard = &hex[..2];
    if blob.generation == BlobGeneration::LEGACY {
        Path::from(format!("{BLOB_PREFIX}/{shard}/{hex}"))
    } else {
        Path::from(format!("{BLOB_PREFIX}/{shard}/{hex}-{}", blob.generation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::Checksum;

    #[test]
    fn rejects_files_mounted_at_the_former_directory() {
        let existing = std::env::temp_dir();
        let other = existing.join("rhemon-media");
        let missing = existing.join("missing-media-directory");

        assert!(matches!(
            reject_former_directory(&existing, &other),
            Err(StorageSetupError::FormerDirectory { .. })
        ));
        assert!(reject_former_directory(&existing, &existing).is_ok());
        assert!(reject_former_directory(&missing, &other).is_ok());
    }

    #[test]
    fn derives_paths_from_ids_and_blob_keys() {
        let id = MediaId::parse("0193e5d2-4f6a-7c00-8000-000000000001").unwrap();
        let checksum = Checksum::of(b"");

        assert_eq!(
            staging_path(id).as_ref(),
            "staging/0193e5d2-4f6a-7c00-8000-000000000001"
        );
        assert_eq!(
            blob_path(BlobKey::legacy(checksum)).as_ref(),
            "blobs/e3/e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            blob_path(BlobKey::with_generation(checksum, id.as_uuid())).as_ref(),
            "blobs/e3/e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\
             -0193e5d2-4f6a-7c00-8000-000000000001"
        );
    }
}

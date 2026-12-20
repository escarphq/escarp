// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;

use opensearch::http::Method;
use serde::Deserialize;

use super::{OpenSearch, REQUEST_TIMEOUT, read_json};
use crate::articles::search::SearchEngineError;

const RESERVED_SHARE_OF_DISK: u64 = 20;

#[derive(Deserialize)]
struct IndexStatistics {
    #[serde(rename = "_all")]
    all: AllShards,
}

#[derive(Deserialize)]
struct AllShards {
    primaries: ShardStatistics,
}

#[derive(Deserialize)]
struct ShardStatistics {
    store: StoreStatistics,
}

#[derive(Deserialize)]
struct StoreStatistics {
    size_in_bytes: u64,
}

#[derive(Deserialize)]
struct NodeStatistics {
    nodes: BTreeMap<String, Node>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(default)]
    roles: Vec<String>,
    fs: FileSystem,
}

#[derive(Deserialize)]
struct FileSystem {
    total: Disk,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Disk {
    total_in_bytes: u64,
    available_in_bytes: u64,
}

impl Disk {
    fn can_hold(self, bytes: u64) -> bool {
        let reserved = self.total_in_bytes / RESERVED_SHARE_OF_DISK;
        self.available_in_bytes >= bytes.saturating_add(reserved)
    }
}

impl OpenSearch {
    pub(in crate::articles::search) async fn ensure_space_for_copy(
        &self,
        name: &str,
    ) -> Result<(), SearchEngineError> {
        let measured = match self.list_data_disks().await {
            Ok(disks) => self.measure_index(name).await.map(|size| (disks, size)),
            Err(error) => Err(error),
        };
        let (disks, size) = match measured {
            Ok(measured) => measured,
            Err(SearchEngineError::Failed { status, .. }) => {
                tracing::info!(status, "the disk space for the search index is unknown");
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        let required_bytes = size.saturating_add(size / 2);
        if disks.is_empty() || disks.into_iter().any(|disk| disk.can_hold(required_bytes)) {
            return Ok(());
        }
        Err(SearchEngineError::InsufficientSpace { required_bytes })
    }

    async fn list_data_disks(&self) -> Result<Vec<Disk>, SearchEngineError> {
        let response = self
            .request(Method::Get, "_nodes/stats/fs", &[], None, REQUEST_TIMEOUT)
            .await?;
        let statistics: NodeStatistics = read_json(response).await?;
        Ok(statistics
            .nodes
            .into_values()
            .filter(|node| node.roles.iter().any(|role| role == "data"))
            .map(|node| node.fs.total)
            .collect())
    }

    async fn measure_index(&self, name: &str) -> Result<u64, SearchEngineError> {
        let path = format!("{name}/_stats/store");
        let response = self
            .request(Method::Get, &path, &[], None, REQUEST_TIMEOUT)
            .await?;
        let statistics: IndexStatistics = read_json(response).await?;
        Ok(statistics.all.primaries.store.size_in_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_share_of_the_disk_free() {
        let disk = Disk {
            total_in_bytes: 1_000,
            available_in_bytes: 250,
        };

        assert!(disk.can_hold(200));
        assert!(!disk.can_hold(201));
        assert!(!disk.can_hold(u64::MAX));
    }
}

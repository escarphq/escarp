// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, HashMap};

use opensearch::{
    BulkOperation, BulkParts,
    http::{Method, StatusCode},
    params::VersionType,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    MISSING_INDEX, OpenSearch, REQUEST_TIMEOUT, accept_success, client_error, error_type,
    read_json, response_error, structure::IndexStructure,
};
use crate::articles::search::{
    SearchEngineError,
    engine::{IndexHandle, IndexedArticle, RejectedArticle},
};

const TYPICAL_TITLE_TERMS: u32 = 4;
const TYPICAL_HEADING_TERMS: u32 = 30;
const TYPICAL_BODY_TERMS: u32 = 800;
const MAX_INDEXED_PREFIX_CHARACTERS: u32 = 5;
const BUILDING_REFRESH_INTERVAL: &str = "30s";
const SEARCHED_REFRESH_INTERVAL: &str = "1s";
const EXISTING_INDEX: &str = "resource_already_exists_exception";
const VERSION_CONFLICT: &str = "version_conflict_engine_exception";
const CLOSED_INDEX: &str = "index_closed_exception";

#[derive(Deserialize)]
struct BulkResponse {
    items: Vec<BulkItem>,
}

#[derive(Deserialize)]
struct BulkItem {
    index: BulkItemResult,
}

#[derive(Deserialize)]
struct BulkItemResult {
    status: u16,
    #[serde(default)]
    error: Value,
}

#[derive(Deserialize)]
struct HighestVersionResponse {
    aggregations: HighestVersionAggregations,
}

#[derive(Deserialize)]
struct HighestVersionAggregations {
    highest: HighestVersion,
}

#[derive(Deserialize)]
struct HighestVersion {
    value: Option<f64>,
}

#[derive(Deserialize)]
struct StoredVersionsResponse {
    docs: Vec<StoredVersion>,
}

#[derive(Deserialize)]
struct StoredVersion {
    #[serde(rename = "_id")]
    id: Uuid,
    #[serde(rename = "_version")]
    version: Option<i64>,
    #[serde(default)]
    error: Value,
}

impl OpenSearch {
    pub(in crate::articles::search) async fn create_index(
        &self,
        name: &str,
    ) -> Result<(), SearchEngineError> {
        let mut definition = index_definition();
        definition["aliases"] = json!({ write_alias(name): {} });
        match self
            .request(Method::Put, name, &[], Some(definition), REQUEST_TIMEOUT)
            .await
        {
            Err(SearchEngineError::Failed { reason, .. }) if reason == EXISTING_INDEX => Ok(()),
            other => other.map(drop),
        }
    }

    pub(in crate::articles::search) async fn delete_index(
        &self,
        name: &str,
    ) -> Result<(), SearchEngineError> {
        match self
            .request(Method::Delete, name, &[], None, REQUEST_TIMEOUT)
            .await
        {
            Err(SearchEngineError::MissingIndex) => Ok(()),
            other => other.map(drop),
        }
    }

    pub(in crate::articles::search) async fn has_index(
        &self,
        name: &str,
    ) -> Result<bool, SearchEngineError> {
        let path = format!("{name}/_alias");
        match self
            .request(Method::Get, &path, &[], None, REQUEST_TIMEOUT)
            .await
        {
            Ok(_) => Ok(true),
            Err(SearchEngineError::MissingIndex) => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(in crate::articles::search) async fn prepare_for_search(
        &self,
        name: &str,
    ) -> Result<(), SearchEngineError> {
        self.request(
            Method::Put,
            &format!("{name}/_settings"),
            &[],
            Some(json!({ "index": { "refresh_interval": SEARCHED_REFRESH_INTERVAL } })),
            REQUEST_TIMEOUT,
        )
        .await?;
        self.refresh_index(name).await
    }

    async fn refresh_index(&self, name: &str) -> Result<(), SearchEngineError> {
        self.request(
            Method::Post,
            &format!("{name}/_refresh"),
            &[],
            None,
            REQUEST_TIMEOUT,
        )
        .await
        .map(drop)
    }

    pub(in crate::articles::search) async fn list_index_names(
        &self,
    ) -> Result<Vec<String>, SearchEngineError> {
        let path = format!("{}*/_alias", self.index_prefix);
        let response = self
            .request(Method::Get, &path, &[], None, REQUEST_TIMEOUT)
            .await?;
        let indexes: BTreeMap<String, Value> = read_json(response).await?;
        Ok(indexes.into_keys().collect())
    }

    pub(in crate::articles::search) async fn find_versions(
        &self,
        name: &str,
        articles: &[Uuid],
    ) -> Result<HashMap<Uuid, i64>, SearchEngineError> {
        if articles.is_empty() {
            return Ok(HashMap::new());
        }
        let response = self
            .request(
                Method::Post,
                &format!("{name}/_mget"),
                &[("_source", "false")],
                Some(json!({ "ids": articles })),
                REQUEST_TIMEOUT,
            )
            .await?;
        let response: StoredVersionsResponse = read_json(response).await?;
        let mut versions = HashMap::with_capacity(articles.len());
        for document in response.docs {
            if !document.error.is_null() {
                let reason = error_type(&document.error);
                let status = if reason == MISSING_INDEX {
                    StatusCode::NOT_FOUND
                } else {
                    StatusCode::INTERNAL_SERVER_ERROR
                };
                return Err(response_error(status, reason));
            }
            if let Some(version) = document.version {
                versions.insert(document.id, version);
            }
        }
        Ok(versions)
    }

    pub(in crate::articles::search) async fn find_highest_version(
        &self,
        name: &str,
    ) -> Result<i64, SearchEngineError> {
        self.refresh_index(name).await?;
        let response = self
            .request(
                Method::Post,
                &format!("{name}/_search"),
                &[("allow_partial_search_results", "false")],
                Some(json!({
                    "size": 0,
                    "track_total_hits": false,
                    "aggs": { "highest": { "max": { "field": "search_version" } } }
                })),
                REQUEST_TIMEOUT,
            )
            .await?;
        let response: HighestVersionResponse = read_json(response).await?;
        Ok(response.aggregations.highest.value.unwrap_or_default() as i64)
    }

    pub(in crate::articles::search) async fn write_articles(
        &self,
        index: &IndexHandle,
        articles: &[IndexedArticle],
    ) -> Result<Vec<RejectedArticle>, SearchEngineError> {
        if articles.is_empty() {
            return Ok(Vec::new());
        }
        let structure =
            IndexStructure::find(&index.structure).ok_or(SearchEngineError::UnsupportedIndex)?;
        let write_alias = write_alias(&index.name);
        let operations: Vec<BulkOperation<Value>> = articles
            .iter()
            .map(|article| {
                BulkOperation::index(index_source(article, &structure))
                    .id(article.article_id.as_uuid().to_string())
                    .index(write_alias.as_str())
                    .version(article.search_version)
                    .version_type(VersionType::ExternalGte)
                    .into()
            })
            .collect();
        let response = self
            .client
            .bulk(BulkParts::None)
            .require_alias(true)
            .body(operations)
            .send()
            .await
            .map_err(client_error)?;
        let response: BulkResponse = read_json(accept_success(response).await?).await?;

        let mut rejected = Vec::new();
        for (article, BulkItem { index: result }) in articles.iter().zip(response.items) {
            let status =
                StatusCode::from_u16(result.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            if status.is_success() {
                continue;
            }
            let reason = error_type(&result.error);
            if reason == VERSION_CONFLICT {
                continue;
            }
            if status != StatusCode::BAD_REQUEST || reason == CLOSED_INDEX {
                return Err(response_error(status, reason));
            }
            rejected.push(RejectedArticle {
                article_id: article.article_id,
                reason,
            });
        }
        Ok(rejected)
    }
}

fn write_alias(name: &str) -> String {
    format!("{name}-write")
}

fn index_source(article: &IndexedArticle, structure: &IndexStructure) -> Value {
    let entry = &article.entry;
    let mut source = json!({
        "article_id": article.article_id,
        "search_version": article.search_version,
        "title_text": entry.title_text,
        "title_key": entry.title_key,
        "title_terms": entry.title_terms,
        "heading_terms": entry.heading_terms,
        "body_terms": entry.body_terms,
        "alternative_terms": entry.alternative_terms,
        "body_text": entry.body_text,
    });
    if structure.has_languages {
        source["language"] = json!(article.language);
    }
    source
}

fn index_definition() -> Value {
    json!({
        "settings": {
            "index": {
                "number_of_shards": 1,
                "auto_expand_replicas": "0-1",
                "refresh_interval": BUILDING_REFRESH_INTERVAL,
                "similarity": {
                    "title": corpus_independent_similarity(TYPICAL_TITLE_TERMS),
                    "heading": corpus_independent_similarity(TYPICAL_HEADING_TERMS),
                    "body": corpus_independent_similarity(TYPICAL_BODY_TERMS)
                }
            }
        },
        "mappings": {
            "dynamic": "strict",
            "_source": { "includes": ["search_version", "body_text"] },
            "properties": {
                "article_id": { "type": "keyword" },
                "search_version": { "type": "long" },
                "language": { "type": "keyword" },
                "title_text": { "type": "keyword" },
                "title_key": { "type": "keyword" },
                "title_terms": terms_field("title"),
                "heading_terms": terms_field("heading"),
                "body_terms": terms_field("body"),
                "alternative_terms": terms_field("heading"),
                "body_text": { "type": "text", "index": false, "norms": false }
            }
        }
    })
}

fn terms_field(similarity: &str) -> Value {
    json!({
        "type": "text",
        "analyzer": "whitespace",
        "index_options": "freqs",
        "index_prefixes": { "min_chars": 1, "max_chars": MAX_INDEXED_PREFIX_CHARACTERS },
        "similarity": similarity
    })
}

fn corpus_independent_similarity(typical_terms: u32) -> Value {
    json!({
        "type": "scripted",
        "script": {
            "source": format!(
                "double frequency = doc.freq; \
                 double length = 0.25 + 0.75 * doc.length / {typical_terms}.0; \
                 return query.boost * frequency / (frequency + 1.2 * length);"
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use rhemon_core::document::Document;
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::articles::{
        ArticleId,
        search::{entry::SearchEntry, opensearch::structure::CURRENT_STRUCTURE},
    };

    const FINGERPRINT_OF_STRUCTURE_2: &str =
        "77a8e5a57bf7d5e37817b3221addab6ab6fb5b49f23434d3499d214a4dc096e0";

    fn sample_article() -> IndexedArticle {
        let document = json!({
            "schema": 1,
            "root": "00000000-0000-7000-8000-000000000001",
            "nodes": {
                "00000000-0000-7000-8000-000000000001": {
                    "type": "article",
                    "children": [
                        "00000000-0000-7000-8000-000000000002",
                        "00000000-0000-7000-8000-000000000003"
                    ]
                },
                "00000000-0000-7000-8000-000000000002": {
                    "type": "heading",
                    "content": [{ "type": "text", "text": "Über Straßen & Ångström" }]
                },
                "00000000-0000-7000-8000-000000000003": {
                    "type": "text",
                    "blocks": [{
                        "type": "paragraph",
                        "id": "00000000-0000-7000-8000-000000000004",
                        "content": [{
                            "type": "text",
                            "text": "l'été 東京都 서울특별시 Москва نص ไทย C++ 3,14 don't"
                        }]
                    }]
                }
            },
            "sources": {}
        });
        let document = Document::from_slice(document.to_string().as_bytes()).unwrap();
        IndexedArticle {
            article_id: ArticleId::from(Uuid::from_u128(1)),
            search_version: 1,
            language: "de".to_owned(),
            entry: SearchEntry::from_document(&document),
        }
    }

    #[test]
    fn a_changed_index_content_needs_a_new_structure_version() {
        let content = json!([
            index_definition(),
            index_source(&sample_article(), &CURRENT_STRUCTURE)
        ]);
        let fingerprint: String = Sha256::digest(content.to_string())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();

        assert_eq!(CURRENT_STRUCTURE.version, 2);
        assert_eq!(fingerprint, FINGERPRINT_OF_STRUCTURE_2);
    }

    #[test]
    fn writes_only_fields_the_structure_knows() {
        let article = sample_article();
        let previous = IndexStructure::find("opensearch-1").unwrap();

        assert_eq!(index_source(&article, &CURRENT_STRUCTURE)["language"], "de");
        assert!(index_source(&article, &previous).get("language").is_none());
    }
}

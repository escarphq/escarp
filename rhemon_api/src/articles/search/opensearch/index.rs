// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;

use opensearch::{
    BulkOperation, BulkParts,
    http::{Method, StatusCode},
    params::VersionType,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    OpenSearch, REQUEST_TIMEOUT, accept_success, client_error, error_type, read_json,
    response_error,
};
use crate::articles::search::{
    SearchEngineError,
    engine::{IndexedArticle, RejectedArticle},
};

const TYPICAL_TITLE_TERMS: u32 = 4;
const TYPICAL_HEADING_TERMS: u32 = 30;
const TYPICAL_BODY_TERMS: u32 = 800;
const MAX_INDEXED_PREFIX_CHARACTERS: u32 = 5;
const EXISTING_INDEX: &str = "resource_already_exists_exception";
const VERSION_CONFLICT: &str = "version_conflict_engine_exception";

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

    pub(in crate::articles::search) async fn activate_index(
        &self,
        name: &str,
    ) -> Result<Vec<String>, SearchEngineError> {
        let replaced: Vec<String> = self
            .list_active_indexes()
            .await?
            .into_iter()
            .filter(|active| active != name)
            .collect();
        let mut actions: Vec<Value> = replaced
            .iter()
            .map(|active| json!({ "remove": { "index": active, "alias": self.alias } }))
            .collect();
        actions.push(json!({ "add": { "index": name, "alias": self.alias } }));
        self.request(
            Method::Post,
            "_aliases",
            &[],
            Some(json!({ "actions": actions })),
            REQUEST_TIMEOUT,
        )
        .await?;
        Ok(replaced)
    }

    pub(in crate::articles::search) async fn is_active_index(
        &self,
        name: &str,
    ) -> Result<bool, SearchEngineError> {
        let active = self.list_active_indexes().await?;
        Ok(active.iter().any(|active| active == name))
    }

    async fn list_active_indexes(&self) -> Result<Vec<String>, SearchEngineError> {
        let path = format!("_alias/{}", self.alias);
        let aliases: BTreeMap<String, Value> = match self
            .request(Method::Get, &path, &[], None, REQUEST_TIMEOUT)
            .await
        {
            Ok(response) => read_json(response).await?,
            Err(SearchEngineError::Failed { status, .. })
                if status == StatusCode::NOT_FOUND.as_u16() =>
            {
                BTreeMap::new()
            }
            Err(error) => return Err(error),
        };
        Ok(aliases.into_keys().collect())
    }

    pub(in crate::articles::search) async fn find_highest_version(
        &self,
        name: &str,
    ) -> Result<i64, SearchEngineError> {
        self.request(
            Method::Post,
            &format!("{name}/_refresh"),
            &[],
            None,
            REQUEST_TIMEOUT,
        )
        .await?;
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
        name: &str,
        articles: &[IndexedArticle],
    ) -> Result<Vec<RejectedArticle>, SearchEngineError> {
        if articles.is_empty() {
            return Ok(Vec::new());
        }
        let write_alias = write_alias(name);
        let operations: Vec<BulkOperation<Value>> = articles
            .iter()
            .map(|article| {
                BulkOperation::index(index_source(article))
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
            if status != StatusCode::BAD_REQUEST {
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

fn index_source(article: &IndexedArticle) -> Value {
    let entry = &article.entry;
    json!({
        "article_id": article.article_id,
        "search_version": article.search_version,
        "language": article.language,
        "title_text": entry.title_text,
        "title_key": entry.title_key,
        "title_terms": entry.title_terms,
        "heading_terms": entry.heading_terms,
        "body_terms": entry.body_terms,
        "alternative_terms": entry.alternative_terms,
        "body_text": entry.body_text,
    })
}

fn index_definition() -> Value {
    json!({
        "settings": {
            "index": {
                "number_of_shards": 1,
                "auto_expand_replicas": "0-1",
                "refresh_interval": "1s",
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

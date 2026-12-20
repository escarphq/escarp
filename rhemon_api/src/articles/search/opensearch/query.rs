// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use opensearch::http::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{OpenSearch, read_json, structure::IndexStructure};
use crate::articles::search::{
    ArticleSearch, SearchCursor, SearchEngineError,
    engine::{IndexHandle, SearchHit},
    query::SearchTerm,
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const SEARCH_TIMEOUT: &str = "2s";
const CANCEL_AFTER: &str = "3s";
const SAME_TITLE_TEXT_BOOST: f32 = 1024.0;
const SAME_TITLE_WORDS_BOOST: f32 = 768.0;
const TITLE_START_BOOST: f32 = 512.0;
const TITLE_MATCH_BOOST: f32 = 256.0;
const PREFIX_WEIGHT: f32 = 0.2;
const TERM_FIELDS: [(&str, f32); 4] = [
    ("title_terms", 4.0),
    ("heading_terms", 2.0),
    ("body_terms", 1.0),
    ("alternative_terms", 0.5),
];

#[derive(Deserialize)]
struct SearchResponse {
    timed_out: bool,
    hits: Hits,
}

#[derive(Deserialize)]
struct Hits {
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    #[serde(rename = "_source")]
    source: HitSource,
    sort: (f32, Uuid),
}

#[derive(Deserialize)]
struct HitSource {
    search_version: i64,
    body_text: String,
}

impl OpenSearch {
    pub(in crate::articles::search) async fn search_articles(
        &self,
        index: &IndexHandle,
        search: &ArticleSearch,
        after: Option<SearchCursor>,
        limit: usize,
    ) -> Result<Vec<SearchHit>, SearchEngineError> {
        let structure =
            IndexStructure::find(&index.structure).ok_or(SearchEngineError::UnsupportedIndex)?;
        if search.language.is_some() && !structure.has_languages {
            return Err(SearchEngineError::UnsupportedSearch);
        }
        let mut body = json!({
            "size": limit,
            "timeout": SEARCH_TIMEOUT,
            "track_total_hits": false,
            "sort": [{ "_score": "desc" }, { "article_id": "asc" }],
            "query": search_query(search)
        });
        if let Some(cursor) = after {
            body["search_after"] = json!([cursor.rank, cursor.article_id]);
        }
        let response = self
            .request(
                Method::Post,
                &format!("{}/_search", index.name),
                &[
                    ("allow_partial_search_results", "false"),
                    ("cancel_after_time_interval", CANCEL_AFTER),
                ],
                Some(body),
                REQUEST_TIMEOUT,
            )
            .await?;
        let response: SearchResponse = read_json(response).await?;
        if response.timed_out {
            return Err(SearchEngineError::Busy);
        }
        Ok(response
            .hits
            .hits
            .into_iter()
            .map(|hit| SearchHit {
                article_id: hit.sort.1,
                search_version: hit.source.search_version,
                rank: hit.sort.0,
                body_text: hit.source.body_text,
            })
            .collect())
    }
}

fn search_query(search: &ArticleSearch) -> Value {
    let mut alternatives = vec![json!({ "dis_max": { "queries": title_queries(search) } })];
    if !search.terms.is_empty() {
        let every_term: Vec<Value> = search.terms.iter().map(term_query).collect();
        alternatives.push(json!({ "bool": { "must": every_term } }));
    }
    let mut query = json!({ "bool": { "should": alternatives, "minimum_should_match": 1 } });
    if let Some(language) = &search.language {
        query["bool"]["filter"] = json!({ "terms": { "language": language.languages() } });
    }
    query
}

fn title_queries(search: &ArticleSearch) -> Vec<Value> {
    let mut queries = vec![
        constant(
            json!({ "term": { "title_text": search.title_text } }),
            SAME_TITLE_TEXT_BOOST,
        ),
        constant(
            json!({ "prefix": { "title_text": search.title_text } }),
            TITLE_MATCH_BOOST,
        ),
    ];
    if !search.title_key.is_empty() {
        let title_key = &search.title_key;
        queries.extend([
            constant(
                json!({ "term": { "title_key": title_key } }),
                SAME_TITLE_WORDS_BOOST,
            ),
            constant(
                json!({ "prefix": { "title_key": format!("{title_key} ") } }),
                TITLE_START_BOOST,
            ),
            constant(
                json!({ "prefix": { "title_key": title_key } }),
                TITLE_MATCH_BOOST,
            ),
        ]);
    }
    if !search.terms.is_empty() {
        let every_term: Vec<Value> = search
            .terms
            .iter()
            .map(|term| field_match("title_terms", term))
            .collect();
        queries.push(constant(
            json!({ "bool": { "filter": every_term } }),
            TITLE_MATCH_BOOST,
        ));
    }
    queries
}

fn term_query(term: &SearchTerm) -> Value {
    let mut alternatives = Vec::with_capacity(TERM_FIELDS.len() * 2);
    for (field, weight) in TERM_FIELDS {
        alternatives.push(json!({ "term": { field: { "value": term.text, "boost": weight } } }));
        if term.prefix {
            alternatives.push(constant(field_match(field, term), weight * PREFIX_WEIGHT));
        }
    }
    json!({ "bool": { "should": alternatives, "minimum_should_match": 1 } })
}

fn field_match(field: &str, term: &SearchTerm) -> Value {
    if term.prefix {
        json!({ "prefix": { field: term.text } })
    } else {
        json!({ "term": { field: term.text } })
    }
}

fn constant(filter: Value, boost: f32) -> Value {
    json!({ "constant_score": { "filter": filter, "boost": boost } })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX_SEARCH_TERMS: f32 = 16.0;

    #[test]
    fn text_relevance_never_outweighs_a_title_match() {
        let weights: f32 = TERM_FIELDS.iter().map(|(_, weight)| weight).sum();
        let highest_relevance = weights * (1.0 + PREFIX_WEIGHT) * MAX_SEARCH_TERMS;

        assert!(highest_relevance < TITLE_MATCH_BOOST);
        for boosts in [
            TITLE_MATCH_BOOST,
            TITLE_START_BOOST,
            SAME_TITLE_WORDS_BOOST,
            SAME_TITLE_TEXT_BOOST,
        ]
        .windows(2)
        {
            assert!(boosts[0] + highest_relevance < boosts[1]);
        }
    }

    #[test]
    fn compares_symbols_with_titles_only() {
        let query = search_query(&ArticleSearch::parse("!!!").unwrap());

        assert_eq!(
            query["bool"]["should"],
            json!([{ "dis_max": { "queries": [
                constant(json!({ "term": { "title_text": "!!!" } }), SAME_TITLE_TEXT_BOOST),
                constant(json!({ "prefix": { "title_text": "!!!" } }), TITLE_MATCH_BOOST)
            ] } }])
        );
    }
}

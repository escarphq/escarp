// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    fs,
    path::{Path, PathBuf},
};

use rhemon_core::document::{Document, DocumentError, DocumentKind, ValidationLevel};
use serde_json::{Map, Value};

const CONTRACT_SUFFIX: &str = ".contract.json";

fn reader_fixtures_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rhemon_app/src/lib/fixtures/documents")
}

fn list_reader_fixtures() -> Vec<PathBuf> {
    let mut fixtures: Vec<PathBuf> = fs::read_dir(reader_fixtures_directory())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_str().unwrap();
            name.ends_with(".json") && !name.ends_with(CONTRACT_SUFFIX)
        })
        .collect();
    fixtures.sort();
    fixtures
}

fn contract_path(fixture: &Path) -> PathBuf {
    let stem = fixture.file_stem().unwrap().to_str().unwrap();
    fixture.with_file_name(format!("{stem}{CONTRACT_SUFFIX}"))
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn parse_fixture(path: &Path) -> Result<Document, DocumentError> {
    let value = read_json(path);
    let root = value["root"].as_str().unwrap();
    let kind = match value["nodes"][root]["type"].as_str().unwrap() {
        "profile" => DocumentKind::Profile,
        _ => DocumentKind::Article,
    };
    Document::from_value_with(value, kind, ValidationLevel::Publication)
        .map(|validated| validated.document)
}

fn id_strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap().to_owned())
        .collect()
}

fn canvas_heights(document: &Document) -> Value {
    let mut heights = Map::new();
    for (key, height) in document.canvas_heights() {
        heights
            .entry(key.container.to_string())
            .or_insert_with(|| Value::Object(Map::new()))[key.breakpoint.as_str()] = height.into();
    }
    Value::Object(heights)
}

#[test]
fn finds_reader_fixtures_with_contracts() {
    let fixtures = list_reader_fixtures();

    assert!(!fixtures.is_empty(), "no reader fixtures found");
    for fixture in fixtures {
        assert!(
            contract_path(&fixture).is_file(),
            "{} has no contract file",
            fixture.display()
        );
    }
}

#[test]
fn reader_fixtures_are_valid_canonical_documents() {
    for fixture in list_reader_fixtures() {
        let document = parse_fixture(&fixture)
            .unwrap_or_else(|error| panic!("{}: {error}", fixture.display()));

        assert_eq!(
            serde_json::to_value(&document).unwrap(),
            read_json(&fixture),
            "{} is not in canonical form",
            fixture.display()
        );
    }
}

#[test]
fn reader_fixtures_match_their_contracts() {
    for fixture in list_reader_fixtures() {
        let document = parse_fixture(&fixture).unwrap();
        let contract = read_json(&contract_path(&fixture));
        let reading_order: Vec<String> = document
            .reading_order()
            .map(|(id, _)| id.to_string())
            .collect();
        let cited_sources: Vec<String> = document
            .cited_sources()
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            document.title_text(),
            contract["title"],
            "{}",
            fixture.display()
        );
        assert_eq!(
            reading_order,
            id_strings(&contract["readingOrder"]),
            "{}",
            fixture.display()
        );
        assert_eq!(
            cited_sources,
            id_strings(&contract["citedSources"]),
            "{}",
            fixture.display()
        );
        assert_eq!(
            canvas_heights(&document),
            contract["canvasHeights"],
            "{}",
            fixture.display()
        );
    }
}

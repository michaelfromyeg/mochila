//! What `mochila build --target agent-plugins` writes, checked against the format's own
//! published schemas: clients reject a plugin.json, and skip an MCP server, that don't match.

use std::collections::HashMap;

use mochila::core::compile::{compile_checked, load_or_fail};
use serde_json::Value;

/// The file at `rel_path` in the Agent Plugins build of `fixture`.
fn built(fixture: &str, rel_path: &str) -> Value {
    let dir = format!("{}/../../{fixture}", env!("CARGO_MANIFEST_DIR"));
    let registry = mochila::adapters::registry();
    let targets = ["agent-plugins".to_string()];
    let result = compile_checked(
        load_or_fail(&dir).unwrap(),
        &registry,
        Some(&targets),
        None,
        &HashMap::new(),
    )
    .unwrap();
    let file = result.targets[0]
        .artifacts
        .iter()
        .find(|a| a.artifact.rel_path == rel_path)
        .unwrap();
    serde_json::from_slice(&file.artifact.contents).unwrap()
}

fn schema_errors(schema: &str, document: &Value) -> Vec<String> {
    let schema: Value = serde_json::from_str(schema).unwrap();
    jsonschema::validator_for(&schema)
        .unwrap()
        .iter_errors(document)
        .map(|e| e.to_string())
        .collect()
}

#[test]
fn the_manifest_matches_the_published_schema() {
    let manifest = built("fixtures/eval-probe", "plugin.json");

    let errors = schema_errors(
        include_str!("data/agent-plugins/plugin.schema.json"),
        &manifest,
    );

    assert_eq!(errors, Vec::<String>::new());
}

#[test]
fn a_server_in_the_plugin_matches_the_published_schema() {
    let servers = built("fixtures/eval-probe", "mcp.json");

    let errors = schema_errors(include_str!("data/agent-plugins/mcp.schema.json"), &servers);

    assert_eq!(errors, Vec::<String>::new());
}

#[test]
fn a_packaged_server_matches_the_published_schema() {
    let servers = built("fixtures/sample-plugin", "mcp.json");

    let errors = schema_errors(include_str!("data/agent-plugins/mcp.schema.json"), &servers);

    assert_eq!(errors, Vec::<String>::new());
}

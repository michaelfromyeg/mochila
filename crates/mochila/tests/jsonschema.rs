//! The published JSON Schemas (first recorded from zod's `toJSONSchema` for mochila 1.6.0;
//! re-recorded when a schema changes).

#[test]
fn matches_the_published_schemas() {
    for (name, schema) in mochila::schema::jsonschema::all() {
        let file = format!(
            "{}/tests/data/schemas/{}.schema.json",
            env!("CARGO_MANIFEST_DIR"),
            name.replace('.', "-")
        );
        let expected = std::fs::read_to_string(&file).unwrap();
        assert_eq!(mochila::json::to_pretty_file(&schema), expected, "{name}");
    }
}

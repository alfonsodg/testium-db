//! Tests of the schema evaluator.

use super::{Schema, SchemaError};
use serde_json::json;

fn schema(text: &str) -> Schema {
    Schema::parse(text).expect("the schema must parse")
}

#[test]
fn accepts_a_document_that_satisfies_the_schema() {
    let schema = schema(
        r#"{"type":"object","required":["id"],"properties":{"id":{"type":"string","pattern":"^[a-z]+$"}}}"#,
    );

    assert!(schema.accepts(&json!({"id": "abc"})));
}

#[test]
fn reports_a_missing_required_property() {
    let schema = schema(r#"{"type":"object","required":["id"]}"#);

    let violations = schema.validate(&json!({}));

    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("`id` is missing"));
}

#[test]
fn reports_a_value_outside_an_enum() {
    let schema = schema(r#"{"enum":["major","minor"]}"#);

    let violations = schema.validate(&json!("blocker"));

    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("expected one of"));
}

#[test]
fn reports_a_pattern_mismatch() {
    let schema = schema(r#"{"type":"string","pattern":"^[0-9]+[mhd]$"}"#);

    let violations = schema.validate(&json!("10 minutes"));

    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("does not match the pattern"));
}

#[test]
fn rejects_a_property_that_is_not_allowed() {
    let schema = schema(r#"{"type":"object","additionalProperties":false,"properties":{"id":{}}}"#);

    let violations = schema.validate(&json!({"id":"a","extra":1}));

    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("`extra` is not allowed"));
}

#[test]
fn counts_characters_and_not_bytes() {
    let schema = schema(r#"{"type":"string","minLength":3}"#);

    assert!(schema.accepts(&json!("añb")));
    assert!(!schema.accepts(&json!("añ")));
}

#[test]
fn resolves_a_local_reference() {
    let schema = schema(
        r##"{"type":"object","properties":{"provenance":{"$ref":"#/$defs/provenance"}},"$defs":{"provenance":{"type":"object","required":["licence"]}}}"##,
    );

    assert!(schema.accepts(&json!({"provenance": {"licence": "MIT"}})));
    assert!(!schema.accepts(&json!({"provenance": {}})));
}

#[test]
fn enforces_minimum_items_and_uniqueness() {
    let schema = schema(r#"{"type":"array","minItems":2,"uniqueItems":true}"#);

    assert_eq!(schema.validate(&json!(["a"])).len(), 1);
    assert_eq!(schema.validate(&json!(["a", "a"])).len(), 1);
    assert!(schema.accepts(&json!(["a", "b"])));
}

#[test]
fn refuses_a_keyword_it_does_not_implement() {
    let error = Schema::parse(r#"{"type":"string","format":"email"}"#)
        .expect_err("an unsupported keyword must be refused");

    assert!(matches!(error, SchemaError::UnsupportedKeyword { .. }));
}

#[test]
fn refuses_a_broken_regular_expression() {
    let error = Schema::parse(r#"{"type":"string","pattern":"("}"#)
        .expect_err("a broken pattern must be refused");

    assert!(matches!(error, SchemaError::Invalid { .. }));
}

#[test]
fn refuses_a_non_local_reference() {
    let error = Schema::parse(r##"{"$ref":"https://example.org/schema.json"}"##)
        .expect_err("a remote reference must be refused");

    assert!(matches!(error, SchemaError::Invalid { .. }));
}

//! A small, strict JSON Schema evaluator.
//!
//! The rule format is published as JSON Schema documents under `schema/`, and
//! the validator enforces those documents instead of duplicating their rules in
//! code. This module implements the subset of JSON Schema 2020-12 the catalogue
//! uses, and **refuses** a schema that uses any keyword it does not implement,
//! so a keyword can never be silently ignored.
//!
//! Supported keywords:
//!
//! - annotations, ignored: `$schema`, `$id`, `title`, `description`,
//!   `$comment`, `examples`, `default`, `deprecated`
//! - structure: `$defs`, `$ref` (local pointers only), `type`, `required`,
//!   `properties`, `additionalProperties` (boolean), `items`, `minProperties`,
//!   `maxProperties`
//! - values: `enum`, `const`, `pattern`, `minLength`, `maxLength`, `minimum`,
//!   `maximum`, `minItems`, `maxItems`, `uniqueItems`
//! - combinators: `allOf`, `anyOf`, `oneOf`, `not`
//!
//! Regular expressions are evaluated with the Rust `regex` crate, so a pattern
//! written in a schema has to be valid in both ECMA-262 and Rust syntax. The
//! patterns of this catalogue are simple on purpose.
//!
//! This file parses a schema and checks that it only uses implemented keywords;
//! applying a schema to a value lives in [`validate`].

use regex::Regex;
use serde_json::Value;
use thiserror::Error;

mod validate;

#[cfg(test)]
mod tests;

/// Keywords that carry no validation and are ignored.
const ANNOTATIONS: &[&str] = &[
    "$schema",
    "$id",
    "title",
    "description",
    "$comment",
    "examples",
    "default",
    "deprecated",
];

/// Type names a schema may ask for.
const TYPE_NAMES: &[&str] = &[
    "object", "array", "string", "number", "integer", "boolean", "null",
];

/// A schema that cannot be used.
#[derive(Debug, Error)]
pub enum SchemaError {
    /// The document is not JSON.
    #[error("the schema is not valid JSON: {0}")]
    Json(String),
    /// The schema uses a keyword this evaluator does not implement.
    #[error("the schema at {path} uses the unsupported keyword `{keyword}`")]
    UnsupportedKeyword {
        /// Pointer of the offending schema object.
        path: String,
        /// The keyword that is not implemented.
        keyword: String,
    },
    /// The schema uses a supported keyword with an unusable value.
    #[error("the schema at {path} is not usable: {message}")]
    Invalid {
        /// Pointer of the offending schema object.
        path: String,
        /// What is wrong with it.
        message: String,
    },
}

/// One way in which an instance does not satisfy a schema.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SchemaViolation {
    /// Pointer of the offending value inside the instance.
    pub instance_path: String,
    /// Pointer of the keyword that rejected it.
    pub schema_path: String,
    /// What is wrong and what would be right.
    pub message: String,
}

impl std::fmt::Display for SchemaViolation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let at = if self.instance_path.is_empty() {
            "the document"
        } else {
            &self.instance_path
        };
        write!(formatter, "{at}: {}", self.message)
    }
}

/// A parsed schema, ready to validate instances.
#[derive(Debug, Clone)]
pub struct Schema {
    root: Value,
}

impl Schema {
    /// Parse a schema and check that every keyword it uses is implemented.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        let root: Value =
            serde_json::from_str(text).map_err(|error| SchemaError::Json(error.to_string()))?;
        let schema = Self { root };
        schema.check("#", &schema.root)?;
        Ok(schema)
    }

    /// Walk a schema and reject anything this evaluator cannot honour.
    fn check(&self, path: &str, schema: &Value) -> Result<(), SchemaError> {
        let map = match schema {
            Value::Bool(_) => return Ok(()),
            Value::Object(map) => map,
            _ => return Err(invalid(path, "a schema must be an object or a boolean")),
        };
        for (key, value) in map {
            if ANNOTATIONS.contains(&key.as_str()) {
                continue;
            }
            let here = format!("{path}/{key}");
            match key.as_str() {
                "$ref" => match value.as_str() {
                    Some(reference) if reference.starts_with('#') => Ok(()),
                    _ => Err(invalid(
                        &here,
                        "a `$ref` must be a local pointer starting with `#`",
                    )),
                },
                "$defs" | "properties" => {
                    let entries = value
                        .as_object()
                        .ok_or_else(|| invalid(&here, &format!("`{key}` must be an object")))?;
                    for (name, sub) in entries {
                        self.check(&format!("{here}/{name}"), sub)?;
                    }
                    Ok(())
                }
                "items" | "not" => self.check(&here, value),
                "allOf" | "anyOf" | "oneOf" => {
                    let list = value
                        .as_array()
                        .ok_or_else(|| invalid(&here, &format!("`{key}` must be an array")))?;
                    for (index, sub) in list.iter().enumerate() {
                        self.check(&format!("{here}/{index}"), sub)?;
                    }
                    Ok(())
                }
                "additionalProperties" => match value {
                    Value::Bool(_) => Ok(()),
                    _ => Err(invalid(
                        &here,
                        "only a boolean `additionalProperties` is supported",
                    )),
                },
                "type" => {
                    let names: Vec<&str> = match value {
                        Value::String(name) => vec![name.as_str()],
                        Value::Array(list) => {
                            let mut names = Vec::with_capacity(list.len());
                            for item in list {
                                names.push(item.as_str().ok_or_else(|| {
                                    invalid(&here, "`type` must be a string or an array of strings")
                                })?);
                            }
                            names
                        }
                        _ => {
                            return Err(invalid(
                                &here,
                                "`type` must be a string or an array of strings",
                            ));
                        }
                    };
                    for name in names {
                        if !TYPE_NAMES.contains(&name) {
                            return Err(invalid(&here, &format!("`{name}` is not a JSON type")));
                        }
                    }
                    Ok(())
                }
                "required" => {
                    let list = value
                        .as_array()
                        .ok_or_else(|| invalid(&here, "`required` must be an array"))?;
                    for item in list {
                        if item.as_str().is_none() {
                            return Err(invalid(&here, "`required` must list strings"));
                        }
                    }
                    Ok(())
                }
                "enum" => match value {
                    Value::Array(list) if !list.is_empty() => Ok(()),
                    _ => Err(invalid(&here, "`enum` must be a non-empty array")),
                },
                "const" => Ok(()),
                "pattern" => {
                    let pattern = value
                        .as_str()
                        .ok_or_else(|| invalid(&here, "`pattern` must be a string"))?;
                    Regex::new(pattern).map_err(|error| {
                        invalid(
                            &here,
                            &format!("`pattern` is not a valid regular expression: {error}"),
                        )
                    })?;
                    Ok(())
                }
                "minLength" | "maxLength" | "minItems" | "maxItems" | "minProperties"
                | "maxProperties" => {
                    value.as_u64().ok_or_else(|| {
                        invalid(&here, &format!("`{key}` must be a whole number"))
                    })?;
                    Ok(())
                }
                "minimum" | "maximum" => {
                    if value.as_f64().is_none() {
                        return Err(invalid(&here, &format!("`{key}` must be a number")));
                    }
                    Ok(())
                }
                "uniqueItems" => {
                    if !value.is_boolean() {
                        return Err(invalid(&here, "`uniqueItems` must be a boolean"));
                    }
                    Ok(())
                }
                other => Err(SchemaError::UnsupportedKeyword {
                    path: here,
                    keyword: other.to_string(),
                }),
            }?;
        }
        Ok(())
    }

    /// Resolve a local reference such as `#/$defs/provenance`.
    fn resolve(&self, reference: &str) -> Option<Value> {
        if reference == "#" {
            return Some(self.root.clone());
        }
        let pointer = reference.strip_prefix("#/")?;
        let mut current = &self.root;
        for raw in pointer.split('/') {
            let token = raw.replace("~1", "/").replace("~0", "~");
            current = match current {
                Value::Object(map) => map.get(token.as_str())?,
                Value::Array(list) => list.get(token.parse::<usize>().ok()?)?,
                _ => return None,
            };
        }
        Some(current.clone())
    }
}

/// Build an invalid-schema error.
fn invalid(path: &str, message: &str) -> SchemaError {
    SchemaError::Invalid {
        path: path.to_string(),
        message: message.to_string(),
    }
}

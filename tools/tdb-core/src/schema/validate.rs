//! Applying a parsed schema to a value.
//!
//! Every violation is collected instead of stopping at the first one, so a
//! contributor sees the whole list of what is wrong with a rule.

use regex::Regex;
use serde_json::{Map, Value};

use super::{Schema, SchemaViolation};

impl Schema {
    /// Validate an instance and return every violation, sorted.
    pub fn validate(&self, instance: &Value) -> Vec<SchemaViolation> {
        let mut out = Vec::new();
        self.validate_node(&self.root, instance, "", "#", &mut out);
        out.sort();
        out
    }

    /// Whether an instance satisfies the schema.
    pub fn accepts(&self, instance: &Value) -> bool {
        self.validate(instance).is_empty()
    }

    /// Validate one value against one schema object.
    fn validate_node(
        &self,
        schema: &Value,
        instance: &Value,
        ipath: &str,
        spath: &str,
        out: &mut Vec<SchemaViolation>,
    ) {
        let map = match schema {
            Value::Bool(true) => return,
            Value::Bool(false) => {
                out.push(violation(ipath, spath, "no value is allowed here"));
                return;
            }
            Value::Object(map) => map,
            _ => {
                out.push(violation(ipath, spath, "the schema is not an object"));
                return;
            }
        };

        if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
            let here = format!("{spath}/$ref");
            match self.resolve(reference) {
                Some(target) => self.validate_node(&target, instance, ipath, &here, out),
                None => out.push(violation(
                    ipath,
                    &here,
                    &format!("`{reference}` cannot be resolved"),
                )),
            }
        }

        if let Some(expected) = map.get("type") {
            check_type(expected, instance, ipath, &format!("{spath}/type"), out);
        }
        if let Some(Value::Array(values)) = map.get("enum")
            && !values.contains(instance)
        {
            let allowed = values.iter().map(render).collect::<Vec<_>>().join(", ");
            out.push(violation(
                ipath,
                &format!("{spath}/enum"),
                &format!("expected one of {allowed}, found {}", render(instance)),
            ));
        }
        if let Some(expected) = map.get("const")
            && expected != instance
        {
            out.push(violation(
                ipath,
                &format!("{spath}/const"),
                &format!("expected {}, found {}", render(expected), render(instance)),
            ));
        }

        if let Value::String(text) = instance {
            check_string(map, text, ipath, spath, out);
        }
        if let Some(number) = instance.as_f64() {
            check_number(map, number, ipath, spath, out);
        }
        if let Value::Array(items) = instance {
            self.check_array(map, items, ipath, spath, out);
        }
        if let Value::Object(members) = instance {
            self.check_object(map, members, ipath, spath, out);
        }

        self.check_combinators(map, instance, ipath, spath, out);
    }

    /// Array keywords.
    fn check_array(
        &self,
        map: &Map<String, Value>,
        items: &[Value],
        ipath: &str,
        spath: &str,
        out: &mut Vec<SchemaViolation>,
    ) {
        if let Some(minimum) = map.get("minItems").and_then(Value::as_u64)
            && (items.len() as u64) < minimum
        {
            out.push(violation(
                ipath,
                &format!("{spath}/minItems"),
                &format!("expected at least {minimum} items, found {}", items.len()),
            ));
        }
        if let Some(maximum) = map.get("maxItems").and_then(Value::as_u64)
            && (items.len() as u64) > maximum
        {
            out.push(violation(
                ipath,
                &format!("{spath}/maxItems"),
                &format!("expected at most {maximum} items, found {}", items.len()),
            ));
        }
        if map.get("uniqueItems").and_then(Value::as_bool) == Some(true) {
            let mut seen: Vec<&Value> = Vec::new();
            for (index, item) in items.iter().enumerate() {
                if seen.contains(&item) {
                    out.push(violation(
                        &format!("{ipath}/{index}"),
                        &format!("{spath}/uniqueItems"),
                        "this item is a duplicate of an earlier one",
                    ));
                } else {
                    seen.push(item);
                }
            }
        }
        if let Some(sub) = map.get("items") {
            for (index, item) in items.iter().enumerate() {
                self.validate_node(
                    sub,
                    item,
                    &format!("{ipath}/{index}"),
                    &format!("{spath}/items"),
                    out,
                );
            }
        }
    }

    /// Object keywords.
    fn check_object(
        &self,
        map: &Map<String, Value>,
        members: &Map<String, Value>,
        ipath: &str,
        spath: &str,
        out: &mut Vec<SchemaViolation>,
    ) {
        if let Some(minimum) = map.get("minProperties").and_then(Value::as_u64)
            && (members.len() as u64) < minimum
        {
            out.push(violation(
                ipath,
                &format!("{spath}/minProperties"),
                &format!(
                    "expected at least {minimum} properties, found {}",
                    members.len()
                ),
            ));
        }
        if let Some(maximum) = map.get("maxProperties").and_then(Value::as_u64)
            && (members.len() as u64) > maximum
        {
            out.push(violation(
                ipath,
                &format!("{spath}/maxProperties"),
                &format!(
                    "expected at most {maximum} properties, found {}",
                    members.len()
                ),
            ));
        }
        if let Some(Value::Array(required)) = map.get("required") {
            for name in required.iter().filter_map(Value::as_str) {
                if !members.contains_key(name) {
                    out.push(violation(
                        ipath,
                        &format!("{spath}/required"),
                        &format!("the required property `{name}` is missing"),
                    ));
                }
            }
        }
        let declared = map.get("properties").and_then(Value::as_object);
        for (name, value) in members {
            match declared.and_then(|properties| properties.get(name)) {
                Some(sub) => self.validate_node(
                    sub,
                    value,
                    &format!("{ipath}/{name}"),
                    &format!("{spath}/properties/{name}"),
                    out,
                ),
                None => {
                    if map.get("additionalProperties").and_then(Value::as_bool) == Some(false) {
                        out.push(violation(
                            &format!("{ipath}/{name}"),
                            &format!("{spath}/additionalProperties"),
                            &format!("the property `{name}` is not allowed here"),
                        ));
                    }
                }
            }
        }
    }

    /// `allOf`, `anyOf`, `oneOf` and `not`.
    fn check_combinators(
        &self,
        map: &Map<String, Value>,
        instance: &Value,
        ipath: &str,
        spath: &str,
        out: &mut Vec<SchemaViolation>,
    ) {
        if let Some(Value::Array(list)) = map.get("allOf") {
            for (index, sub) in list.iter().enumerate() {
                self.validate_node(sub, instance, ipath, &format!("{spath}/allOf/{index}"), out);
            }
        }
        if let Some(Value::Array(list)) = map.get("anyOf") {
            let matched = list.iter().any(|sub| self.accepts_node(sub, instance));
            if !matched {
                out.push(violation(
                    ipath,
                    &format!("{spath}/anyOf"),
                    &format!("none of the {} alternatives accepts this value", list.len()),
                ));
            }
        }
        if let Some(Value::Array(list)) = map.get("oneOf") {
            let matched = list
                .iter()
                .filter(|sub| self.accepts_node(sub, instance))
                .count();
            if matched != 1 {
                out.push(violation(
                    ipath,
                    &format!("{spath}/oneOf"),
                    &format!("expected exactly one alternative to accept this value, {matched} do"),
                ));
            }
        }
        if let Some(sub) = map.get("not")
            && self.accepts_node(sub, instance)
        {
            out.push(violation(
                ipath,
                &format!("{spath}/not"),
                "this value is explicitly excluded",
            ));
        }
    }

    /// Whether one value satisfies one schema object, without reporting.
    fn accepts_node(&self, schema: &Value, instance: &Value) -> bool {
        let mut scratch = Vec::new();
        self.validate_node(schema, instance, "", "#", &mut scratch);
        scratch.is_empty()
    }
}

/// String keywords.
fn check_string(
    map: &Map<String, Value>,
    text: &str,
    ipath: &str,
    spath: &str,
    out: &mut Vec<SchemaViolation>,
) {
    let length = text.chars().count() as u64;
    if let Some(minimum) = map.get("minLength").and_then(Value::as_u64)
        && length < minimum
    {
        out.push(violation(
            ipath,
            &format!("{spath}/minLength"),
            &format!("expected at least {minimum} characters, found {length}"),
        ));
    }
    if let Some(maximum) = map.get("maxLength").and_then(Value::as_u64)
        && length > maximum
    {
        out.push(violation(
            ipath,
            &format!("{spath}/maxLength"),
            &format!("expected at most {maximum} characters, found {length}"),
        ));
    }
    if let Some(pattern) = map.get("pattern").and_then(Value::as_str)
        && let Ok(regex) = Regex::new(pattern)
        && !regex.is_match(text)
    {
        out.push(violation(
            ipath,
            &format!("{spath}/pattern"),
            &format!("`{text}` does not match the pattern `{pattern}`"),
        ));
    }
}

/// Number keywords.
fn check_number(
    map: &Map<String, Value>,
    number: f64,
    ipath: &str,
    spath: &str,
    out: &mut Vec<SchemaViolation>,
) {
    if let Some(minimum) = map.get("minimum").and_then(Value::as_f64)
        && number < minimum
    {
        out.push(violation(
            ipath,
            &format!("{spath}/minimum"),
            &format!("expected a value of at least {minimum}, found {number}"),
        ));
    }
    if let Some(maximum) = map.get("maximum").and_then(Value::as_f64)
        && number > maximum
    {
        out.push(violation(
            ipath,
            &format!("{spath}/maximum"),
            &format!("expected a value of at most {maximum}, found {number}"),
        ));
    }
}

/// Check the `type` keyword.
fn check_type(
    expected: &Value,
    instance: &Value,
    ipath: &str,
    spath: &str,
    out: &mut Vec<SchemaViolation>,
) {
    let names: Vec<&str> = match expected {
        Value::String(name) => vec![name.as_str()],
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => return,
    };
    if names.is_empty() {
        return;
    }
    if names.iter().any(|name| type_matches(name, instance)) {
        return;
    }
    out.push(violation(
        ipath,
        spath,
        &format!(
            "expected {}, found {}",
            names.join(" or "),
            type_name(instance)
        ),
    ));
}

/// Whether a value is of the named JSON type.
fn type_matches(name: &str, instance: &Value) -> bool {
    match name {
        "object" => instance.is_object(),
        "array" => instance.is_array(),
        "string" => instance.is_string(),
        "number" => instance.is_number(),
        "integer" => {
            instance.is_i64()
                || instance.is_u64()
                || instance
                    .as_f64()
                    .map(|number| number.fract() == 0.0)
                    .unwrap_or(false)
        }
        "boolean" => instance.is_boolean(),
        "null" => instance.is_null(),
        _ => false,
    }
}

/// Name of the JSON type of a value.
fn type_name(instance: &Value) -> &'static str {
    match instance {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Render a value for a message.
fn render(value: &Value) -> String {
    match value {
        Value::String(text) => format!("`{text}`"),
        other => other.to_string(),
    }
}

/// Build a violation.
fn violation(instance_path: &str, schema_path: &str, message: &str) -> SchemaViolation {
    SchemaViolation {
        instance_path: instance_path.to_string(),
        schema_path: schema_path.to_string(),
        message: message.to_string(),
    }
}

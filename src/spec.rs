use anyhow::{ensure, Result};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

const SPEC_FIELDS: [&str; 4] = [
    "summary",
    "requirements",
    "implementationSteps",
    "acceptanceCriteria",
];

/// Machine-readable input contract. Text must remain nonempty after Muad'Dib Unicode trimming.
pub fn schema() -> Value {
    let mut properties = Map::new();
    properties.insert(SPEC_FIELDS[0].into(), serde_json::json!({"type":"string", "minLength":1, "description":"Must remain nonempty after Muad'Dib Unicode trimming."}));
    for name in &SPEC_FIELDS[1..] {
        properties.insert((*name).into(), serde_json::json!({"type":"array", "minItems":1, "items":{"type":"string", "minLength":1, "description":"Must remain nonempty after Muad'Dib Unicode trimming."}}));
    }
    serde_json::json!({"$schema":"https://json-schema.org/draft/2020-12/schema", "type":"object", "additionalProperties":false, "required": SPEC_FIELDS, "properties":properties})
}

/// JS trim's Unicode whitespace set (including BOM, excluding NEL).
pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| matches!(c, '\u{0009}'..='\u{000d}' | '\u{0020}' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'))
}
fn text(value: &Value) -> Result<String> {
    let raw = value
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Expected a string in specification."))?;
    let normalized = trim(raw);
    ensure!(
        !normalized.is_empty(),
        "Specification text must not be empty."
    );
    Ok(normalized.to_owned())
}
pub fn validate(value: Value) -> Result<Value> {
    let fields = value
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("Expected a specification object."))?;
    let names = SPEC_FIELDS;
    let missing: Vec<_> = names
        .iter()
        .filter(|name| !fields.contains_key(**name))
        .copied()
        .collect();
    let unknown: Vec<_> = fields
        .keys()
        .filter(|name| !names.contains(&name.as_str()))
        .map(String::as_str)
        .collect();
    ensure!(
        missing.is_empty() && unknown.is_empty(),
        "Invalid specification fields. Required: {}. Missing: {}. Unknown: {}.",
        names.join(", "),
        if missing.is_empty() {
            "none".into()
        } else {
            missing.join(", ")
        },
        if unknown.is_empty() {
            "none".into()
        } else {
            unknown.join(", ")
        }
    );
    // Zod previously emitted fields in schema order; preserve the exact fingerprint.
    let mut normalized = Map::new();
    normalized.insert("summary".into(), Value::String(text(&fields["summary"])?));
    for name in &names[1..] {
        let array = fields[*name]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Expected array: {name}"))?;
        ensure!(
            !array.is_empty(),
            "Specification array must not be empty: {name}"
        );
        normalized.insert(
            (*name).into(),
            Value::Array(
                array
                    .iter()
                    .map(|v| text(v).map(Value::String))
                    .collect::<Result<_>>()?,
            ),
        );
    }
    Ok(Value::Object(normalized))
}
fn array_index(key: &str) -> Option<u32> {
    let number = key.parse::<u32>().ok()?;
    (number != u32::MAX && number.to_string() == key).then_some(number)
}
/// Preserve the previous JSON.stringify hash contract for saved legacy JSON specs.
fn stringify(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            out.push('{');
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_by_key(|(key, _)| array_index(key).unwrap_or(u32::MAX));
            for (index, (key, val)) in entries.into_iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).expect("string serialization"));
                out.push(':');
                stringify(val, out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (index, val) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                stringify(val, out);
            }
            out.push(']');
        }
        Value::Number(n) => {
            let value = n.as_f64().expect("JSON number");
            out.push_str(ryu_js::Buffer::new().format(value));
        }
        _ => out.push_str(&serde_json::to_string(value).expect("JSON scalar serialization")),
    }
}
pub fn fingerprint(value: &Value) -> String {
    let mut serialized = String::new();
    stringify(value, &mut serialized);
    format!("{:x}", Sha256::digest(serialized.as_bytes()))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn validates_and_normalizes_in_legacy_schema_order() {
        let raw = json!({"requirements":[" Requirement "],"acceptanceCriteria":[" Criterion "],"summary":" Summary ","implementationSteps":[" Step "]});
        let valid = validate(raw.clone()).unwrap();
        assert_eq!(
            valid,
            json!({"summary":"Summary","requirements":["Requirement"],"implementationSteps":["Step"],"acceptanceCriteria":["Criterion"]})
        );
        for field in ["requirements", "implementationSteps", "acceptanceCriteria"] {
            for invalid in [json!([]), json!([" "]), json!([1]), json!("text")] {
                let mut value = raw.clone();
                value[field] = invalid;
                assert!(validate(value).is_err());
            }
        }
        assert!(validate(json!({})).is_err());
        assert!(validate(Value::Null).is_err());
        let mut extra = raw.clone();
        extra["extra"] = json!(true);
        let error = validate(extra).unwrap_err().to_string();
        assert!(error.contains("Unknown: extra"));
        assert!(error.contains("Missing: none"));
        assert!(validate(json!({}))
            .unwrap_err()
            .to_string()
            .contains("Missing: summary, requirements, implementationSteps, acceptanceCriteria"));
        let mut blank = raw;
        blank["summary"] = json!("  ");
        assert!(validate(blank).is_err());
    }
    #[test]
    fn schema_matches_validator_field_contract() {
        let schema = schema();
        assert_eq!(schema["required"], json!(SPEC_FIELDS));
        assert_eq!(schema["additionalProperties"], false);
        for name in SPEC_FIELDS {
            assert!(schema["properties"].get(name).is_some());
        }
        assert_eq!(
            schema["properties"].as_object().unwrap().len(),
            SPEC_FIELDS.len()
        );
    }
    #[test]
    fn javascript_object_key_order_and_numbers() {
        let value: Value =
            serde_json::from_str(r#"{"a":1.0,"10":-0.0,"2":1e-7,"b":1e21}"#).unwrap();
        let mut result = String::new();
        stringify(&value, &mut result);
        assert_eq!(result, r#"{"2":1e-7,"10":0,"a":1,"b":1e+21}"#);
    }
}

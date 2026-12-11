use regex::Regex;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaError {
    pub path: String,
    pub message: String,
}

pub fn default_sample_schema() -> String {
    r#"{
  "$schema": "http://json-schema.org/draft-07/schema#",
  "title": "Catalog",
  "type": "object",
  "required": ["catalog"],
  "properties": {
    "catalog": {
      "type": "array",
      "minItems": 1,
      "items": {
        "type": "object",
        "required": ["name", "color", "inStock"],
        "properties": {
          "name": { "type": "string", "minLength": 1 },
          "color": { "type": "string", "pattern": "^#([A-Fa-f0-9]{6}|[A-Fa-f0-9]{3})$" },
          "inStock": { "type": "boolean" },
          "metrics": {
            "type": "object",
            "properties": {
              "calories": { "type": "integer", "minimum": 0 }
            }
          }
        }
      }
    }
  }
}"#
    .to_string()
}

pub fn validate_schema(instance: &Value, schema: &Value) -> Vec<SchemaError> {
    let mut errors = Vec::new();
    validate_at(instance, schema, schema, "$", &mut errors, 0);
    errors
}

fn resolve_ref<'a>(root_schema: &'a Value, ref_str: &str) -> Option<&'a Value> {
    let pointer = ref_str.strip_prefix('#')?;
    if pointer.is_empty() {
        return Some(root_schema);
    }
    let mut cur = root_schema;
    for part in pointer.trim_start_matches('/').split('/') {
        let decoded = part.replace("~1", "/").replace("~0", "~");
        match cur {
            Value::Object(m) => cur = m.get(&decoded)?,
            Value::Array(a) => {
                let idx: usize = decoded.parse().ok()?;
                cur = a.get(idx)?;
            }
            _ => return None,
        }
    }
    Some(cur)
}

fn matches_type(val: &Value, expected: &str) -> bool {
    match expected {
        "null" => val.is_null(),
        "boolean" => val.is_boolean(),
        "string" => val.is_string(),
        "array" => val.is_array(),
        "object" => val.is_object(),
        "number" => val.is_number(),
        "integer" => match val {
            Value::Number(n) => {
                if n.is_i64() || n.is_u64() {
                    true
                } else if let Some(f) = n.as_f64() {
                    f.fract() == 0.0
                } else {
                    false
                }
            }
            _ => false,
        },
        _ => true,
    }
}

fn value_type_name(val: &Value) -> &'static str {
    match val {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn validate_at(
    instance: &Value,
    schema: &Value,
    root_schema: &Value,
    path: &str,
    errors: &mut Vec<SchemaError>,
    depth: usize,
) {
    if depth > 64 {
        errors.push(SchemaError {
            path: path.to_string(),
            message: "Schema recursion limit exceeded".to_string(),
        });
        return;
    }

    match schema {
        Value::Bool(true) => return,
        Value::Bool(false) => {
            errors.push(SchemaError {
                path: path.to_string(),
                message: "Value disallowed by `false` schema".to_string(),
            });
            return;
        }
        Value::Object(_) => {}
        _ => return,
    }

    let obj = schema.as_object().unwrap();

    if let Some(Value::String(ref_str)) = obj.get("$ref") {
        if let Some(target) = resolve_ref(root_schema, ref_str) {
            validate_at(instance, target, root_schema, path, errors, depth + 1);
            return;
        } else {
            errors.push(SchemaError {
                path: path.to_string(),
                message: format!("Unresolved schema $ref `{ref_str}`"),
            });
            return;
        }
    }

    if let Some(type_val) = obj.get("type") {
        let valid_type = match type_val {
            Value::String(s) => matches_type(instance, s),
            Value::Array(arr) => arr
                .iter()
                .filter_map(|v| v.as_str())
                .any(|t| matches_type(instance, t)),
            _ => true,
        };
        if !valid_type {
            errors.push(SchemaError {
                path: path.to_string(),
                message: format!(
                    "Expected type {}, got {}",
                    type_val,
                    value_type_name(instance)
                ),
            });
        }
    }

    if let Some(const_val) = obj.get("const") {
        if instance != const_val {
            errors.push(SchemaError {
                path: path.to_string(),
                message: format!("Value must equal {const_val}"),
            });
        }
    }

    if let Some(Value::Array(enum_vals)) = obj.get("enum") {
        if !enum_vals.contains(instance) {
            errors.push(SchemaError {
                path: path.to_string(),
                message: "Value is not one of the allowed enum values".to_string(),
            });
        }
    }

    if let Some(s) = instance.as_str() {
        let char_len = s.chars().count();
        if let Some(min_len) = obj.get("minLength").and_then(|v| v.as_u64()) {
            if (char_len as u64) < min_len {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!("String length {char_len} is less than minLength {min_len}"),
                });
            }
        }
        if let Some(max_len) = obj.get("maxLength").and_then(|v| v.as_u64()) {
            if (char_len as u64) > max_len {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!("String length {char_len} exceeds maxLength {max_len}"),
                });
            }
        }
        if let Some(pat) = obj.get("pattern").and_then(|v| v.as_str()) {
            if let Ok(re) = Regex::new(pat) {
                if !re.is_match(s) {
                    errors.push(SchemaError {
                        path: path.to_string(),
                        message: format!("String `{s}` does not match pattern `{pat}`"),
                    });
                }
            }
        }
    }

    if let Some(n) = instance.as_f64() {
        if let Some(min) = obj.get("minimum").and_then(|v| v.as_f64()) {
            if n < min {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!("Value {n} is less than minimum {min}"),
                });
            }
        }
        if let Some(max) = obj.get("maximum").and_then(|v| v.as_f64()) {
            if n > max {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!("Value {n} exceeds maximum {max}"),
                });
            }
        }
        if let Some(emin) = obj.get("exclusiveMinimum").and_then(|v| v.as_f64()) {
            if n <= emin {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!("Value {n} must be > {emin}"),
                });
            }
        }
        if let Some(emax) = obj.get("exclusiveMaximum").and_then(|v| v.as_f64()) {
            if n >= emax {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!("Value {n} must be < {emax}"),
                });
            }
        }
        if let Some(mult) = obj.get("multipleOf").and_then(|v| v.as_f64()) {
            if mult > 0.0 {
                let ratio = n / mult;
                if (ratio - ratio.round()).abs() > 1e-9 {
                    errors.push(SchemaError {
                        path: path.to_string(),
                        message: format!("Value {n} is not a multiple of {mult}"),
                    });
                }
            }
        }
    }

    if let Some(arr) = instance.as_array() {
        if let Some(min_i) = obj.get("minItems").and_then(|v| v.as_u64()) {
            if (arr.len() as u64) < min_i {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!("Array has {} items, minimum is {min_i}", arr.len()),
                });
            }
        }
        if let Some(max_i) = obj.get("maxItems").and_then(|v| v.as_u64()) {
            if (arr.len() as u64) > max_i {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!("Array has {} items, maximum is {max_i}", arr.len()),
                });
            }
        }
        if obj.get("uniqueItems").and_then(|v| v.as_bool()) == Some(true) {
            for i in 0..arr.len() {
                if arr[i + 1..].contains(&arr[i]) {
                    errors.push(SchemaError {
                        path: path.to_string(),
                        message: "Array items must be unique".to_string(),
                    });
                    break;
                }
            }
        }
        if let Some(items_schema) = obj.get("items") {
            match items_schema {
                Value::Array(tuple_schemas) => {
                    for (idx, item) in arr.iter().enumerate() {
                        if let Some(sub_schema) = tuple_schemas.get(idx) {
                            let child_path = format!("{path}[{idx}]");
                            validate_at(
                                item,
                                sub_schema,
                                root_schema,
                                &child_path,
                                errors,
                                depth + 1,
                            );
                        }
                    }
                }
                _ => {
                    for (idx, item) in arr.iter().enumerate() {
                        let child_path = format!("{path}[{idx}]");
                        validate_at(
                            item,
                            items_schema,
                            root_schema,
                            &child_path,
                            errors,
                            depth + 1,
                        );
                    }
                }
            }
        }
    }

    if let Some(map) = instance.as_object() {
        if let Some(min_p) = obj.get("minProperties").and_then(|v| v.as_u64()) {
            if (map.len() as u64) < min_p {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!(
                        "Object has {} properties, minProperties is {min_p}",
                        map.len()
                    ),
                });
            }
        }
        if let Some(max_p) = obj.get("maxProperties").and_then(|v| v.as_u64()) {
            if (map.len() as u64) > max_p {
                errors.push(SchemaError {
                    path: path.to_string(),
                    message: format!(
                        "Object has {} properties, maxProperties is {max_p}",
                        map.len()
                    ),
                });
            }
        }
        if let Some(Value::Array(req)) = obj.get("required") {
            for r in req {
                if let Some(k) = r.as_str() {
                    if !map.contains_key(k) {
                        errors.push(SchemaError {
                            path: path.to_string(),
                            message: format!("Missing required property `{k}`"),
                        });
                    }
                }
            }
        }
        let props = obj.get("properties").and_then(|v| v.as_object());
        let add_props = obj.get("additionalProperties");
        for (k, v) in map {
            let child_path = format!("{path}[\"{k}\"]");
            if let Some(sub_schema) = props.and_then(|p| p.get(k)) {
                validate_at(v, sub_schema, root_schema, &child_path, errors, depth + 1);
            } else if let Some(ap_schema) = add_props {
                match ap_schema {
                    Value::Bool(false) => errors.push(SchemaError {
                        path: child_path,
                        message: format!("Additional property `{k}` is not allowed"),
                    }),
                    Value::Bool(true) => {}
                    _ => validate_at(v, ap_schema, root_schema, &child_path, errors, depth + 1),
                }
            }
        }
    }

    if let Some(Value::Array(all_of)) = obj.get("allOf") {
        for sub in all_of {
            validate_at(instance, sub, root_schema, path, errors, depth + 1);
        }
    }

    if let Some(Value::Array(any_of)) = obj.get("anyOf") {
        let ok = any_of.iter().any(|sub| {
            let mut sub_errs = Vec::new();
            validate_at(instance, sub, root_schema, path, &mut sub_errs, depth + 1);
            sub_errs.is_empty()
        });
        if !ok {
            errors.push(SchemaError {
                path: path.to_string(),
                message: "Value failed to match any schema in `anyOf`".to_string(),
            });
        }
    }

    if let Some(Value::Array(one_of)) = obj.get("oneOf") {
        let matches = one_of
            .iter()
            .filter(|sub| {
                let mut sub_errs = Vec::new();
                validate_at(instance, sub, root_schema, path, &mut sub_errs, depth + 1);
                sub_errs.is_empty()
            })
            .count();
        if matches != 1 {
            errors.push(SchemaError {
                path: path.to_string(),
                message: format!("Value matched {matches} schemas in `oneOf`, expected exactly 1"),
            });
        }
    }

    if let Some(not_schema) = obj.get("not") {
        let mut sub_errs = Vec::new();
        validate_at(
            instance,
            not_schema,
            root_schema,
            path,
            &mut sub_errs,
            depth + 1,
        );
        if sub_errs.is_empty() {
            errors.push(SchemaError {
                path: path.to_string(),
                message: "Value matched disallowed `not` schema".to_string(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::default_sample_json;

    #[test]
    fn validates_sample_against_default_schema() {
        let doc: Value = serde_json::from_str(&default_sample_json()).unwrap();
        let schema: Value = serde_json::from_str(&default_sample_schema()).unwrap();
        let errs = validate_schema(&doc, &schema);
        assert!(errs.is_empty(), "Unexpected schema errors: {:?}", errs);

        let bad = serde_json::json!({ "catalog": [{ "name": "", "color": "red" }] });
        let bad_errs = validate_schema(&bad, &schema);
        assert!(bad_errs.len() >= 3);
    }
}

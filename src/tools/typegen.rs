use serde_json::{Map, Value};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeLanguage {
    TypeScript,
    TypeScriptCombined,
    Go,
    JsonSchema,
    Kotlin,
    Rust,
}

impl TypeLanguage {
    pub const ALL: [TypeLanguage; 6] = [
        TypeLanguage::TypeScript,
        TypeLanguage::TypeScriptCombined,
        TypeLanguage::Go,
        TypeLanguage::JsonSchema,
        TypeLanguage::Kotlin,
        TypeLanguage::Rust,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TypeLanguage::TypeScript => "TypeScript",
            TypeLanguage::TypeScriptCombined => "TypeScript (combined)",
            TypeLanguage::Go => "Go",
            TypeLanguage::JsonSchema => "JSON Schema",
            TypeLanguage::Kotlin => "Kotlin",
            TypeLanguage::Rust => "Rust",
        }
    }

    pub fn file_extension(self) -> &'static str {
        match self {
            TypeLanguage::TypeScript | TypeLanguage::TypeScriptCombined => "ts",
            TypeLanguage::Go => "go",
            TypeLanguage::JsonSchema => "json",
            TypeLanguage::Kotlin => "kt",
            TypeLanguage::Rust => "rs",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectField {
    pub raw_name: String,
    pub field_type: InferredType,
    pub optional: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InferredType {
    Any,
    Null,
    Bool,
    Int,
    Float,
    String,
    Array(Box<InferredType>),
    Object(Vec<ObjectField>),
    Union(Vec<InferredType>),
}

const MAX_TYPE_DEPTH: usize = 128;

pub fn infer_type(value: &Value) -> InferredType {
    infer_type_depth(value, 0)
}

fn infer_type_depth(value: &Value, depth: usize) -> InferredType {
    if depth >= MAX_TYPE_DEPTH {
        return InferredType::Any;
    }
    match value {
        Value::Null => InferredType::Null,
        Value::Bool(_) => InferredType::Bool,
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                InferredType::Int
            } else {
                InferredType::Float
            }
        }
        Value::String(_) => InferredType::String,
        Value::Array(arr) => {
            if arr.is_empty() {
                return InferredType::Array(Box::new(InferredType::Any));
            }
            let mut merged = infer_type_depth(&arr[0], depth + 1);
            for item in &arr[1..] {
                merged = unify_types(merged, infer_type_depth(item, depth + 1));
            }
            InferredType::Array(Box::new(merged))
        }
        Value::Object(map) => {
            let fields = map
                .iter()
                .map(|(k, v)| ObjectField {
                    raw_name: k.clone(),
                    field_type: infer_type_depth(v, depth + 1),
                    optional: false,
                })
                .collect();
            InferredType::Object(fields)
        }
    }
}

fn unify_types(a: InferredType, b: InferredType) -> InferredType {
    if a == b {
        return a;
    }
    match (a, b) {
        (InferredType::Any, x) | (x, InferredType::Any) => x,
        (InferredType::Int, InferredType::Float) | (InferredType::Float, InferredType::Int) => {
            InferredType::Float
        }
        (InferredType::Array(ia), InferredType::Array(ib)) => {
            InferredType::Array(Box::new(unify_types(*ia, *ib)))
        }
        (InferredType::Object(fa), InferredType::Object(fb)) => {
            let mut merged: Vec<ObjectField> = Vec::new();
            let mut seen = BTreeSet::new();

            for field_a in &fa {
                seen.insert(field_a.raw_name.clone());
                if let Some(field_b) = fb.iter().find(|f| f.raw_name == field_a.raw_name) {
                    merged.push(ObjectField {
                        raw_name: field_a.raw_name.clone(),
                        field_type: unify_types(
                            field_a.field_type.clone(),
                            field_b.field_type.clone(),
                        ),
                        optional: field_a.optional || field_b.optional,
                    });
                } else {
                    merged.push(ObjectField {
                        raw_name: field_a.raw_name.clone(),
                        field_type: field_a.field_type.clone(),
                        optional: true,
                    });
                }
            }

            for field_b in &fb {
                if !seen.contains(&field_b.raw_name) {
                    merged.push(ObjectField {
                        raw_name: field_b.raw_name.clone(),
                        field_type: field_b.field_type.clone(),
                        optional: true,
                    });
                }
            }
            InferredType::Object(merged)
        }
        (InferredType::Union(mut ua), InferredType::Union(ub)) => {
            for t in ub {
                push_union_member(&mut ua, t);
            }
            InferredType::Union(ua)
        }
        (InferredType::Union(mut ua), other) | (other, InferredType::Union(mut ua)) => {
            push_union_member(&mut ua, other);
            InferredType::Union(ua)
        }
        (x, y) => {
            let mut members = Vec::new();
            push_union_member(&mut members, x);
            push_union_member(&mut members, y);
            InferredType::Union(members)
        }
    }
}

fn push_union_member(members: &mut Vec<InferredType>, item: InferredType) {
    if let Some(existing) = members.iter_mut().find(|m| {
        matches!(
            (m, &item),
            (InferredType::Object(_), InferredType::Object(_))
                | (InferredType::Array(_), InferredType::Array(_))
        )
    }) {
        let prev = std::mem::replace(existing, InferredType::Any);
        *existing = unify_types(prev, item);
        return;
    }
    if !members.contains(&item) {
        members.push(item);
    }
}

fn to_pascal_case(raw: &str) -> String {
    let mut out = String::new();
    let mut cap = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            if cap {
                out.push(ch.to_ascii_uppercase());
                cap = false;
            } else {
                out.push(ch);
            }
        } else {
            cap = true;
        }
    }
    if out.is_empty() || out.chars().next().unwrap().is_ascii_digit() {
        format!("N{out}")
    } else {
        out
    }
}

fn to_snake_case(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;
    for (idx, ch) in raw.chars().enumerate() {
        if ch.is_ascii_alphanumeric() {
            if ch.is_ascii_uppercase() && idx > 0 && !prev_underscore {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    let mut candidate = if trimmed.is_empty() {
        "field".to_string()
    } else if trimmed.chars().next().unwrap().is_ascii_digit() {
        format!("field_{trimmed}")
    } else {
        trimmed
    };
    if matches!(
        candidate.as_str(),
        "type"
            | "match"
            | "in"
            | "ref"
            | "struct"
            | "enum"
            | "fn"
            | "let"
            | "mut"
            | "loop"
            | "for"
            | "while"
            | "if"
            | "else"
            | "return"
            | "self"
            | "Self"
            | "mod"
            | "pub"
            | "use"
            | "as"
            | "const"
            | "static"
            | "trait"
            | "impl"
    ) {
        candidate = format!("r#{candidate}");
    }
    candidate
}

fn to_camel_case(raw: &str) -> String {
    let p = to_pascal_case(raw);
    let mut chars = p.chars();
    match chars.next() {
        None => "field".to_string(),
        Some(first) => {
            let mut res = first.to_ascii_lowercase().to_string();
            res.push_str(chars.as_str());
            if matches!(
                res.as_str(),
                "type" | "class" | "fun" | "val" | "var" | "object" | "in" | "is" | "when"
            ) {
                format!("`{res}`")
            } else {
                res
            }
        }
    }
}

fn unique_type_name(base: &str, used: &mut BTreeSet<String>) -> String {
    let mut candidate = to_pascal_case(base);
    if used.insert(candidate.clone()) {
        return candidate;
    }
    let mut suffix = 2;
    loop {
        let next = format!("{candidate}{suffix}");
        if used.insert(next.clone()) {
            return next;
        }
        suffix += 1;
        let _ = &mut candidate;
    }
}

fn ts_ident(raw: &str) -> String {
    let valid = !raw.is_empty()
        && raw
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
            .unwrap_or(false)
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if valid {
        raw.to_string()
    } else {
        serde_json::to_string(raw).unwrap_or_else(|_| "\"field\"".to_string())
    }
}

pub fn generate_types(value: &Value, lang: TypeLanguage) -> String {
    let inferred = infer_type(value);
    match lang {
        TypeLanguage::TypeScript => gen_typescript(&inferred),
        TypeLanguage::TypeScriptCombined => gen_typescript_combined(&inferred),
        TypeLanguage::Go => gen_go(&inferred),
        TypeLanguage::JsonSchema => gen_json_schema(&inferred),
        TypeLanguage::Kotlin => gen_kotlin(&inferred),
        TypeLanguage::Rust => gen_rust(&inferred),
    }
}

fn gen_typescript_combined(root: &InferredType) -> String {
    fn render(ty: &InferredType, indent: usize) -> String {
        match ty {
            InferredType::Any => "unknown".to_string(),
            InferredType::Null => "null".to_string(),
            InferredType::Bool => "boolean".to_string(),
            InferredType::Int | InferredType::Float => "number".to_string(),
            InferredType::String => "string".to_string(),
            InferredType::Array(inner) => {
                let inner_str = render(inner, indent);
                if matches!(**inner, InferredType::Union(_)) {
                    format!("({inner_str})[]")
                } else {
                    format!("{inner_str}[]")
                }
            }
            InferredType::Union(items) => items
                .iter()
                .map(|t| render(t, indent))
                .collect::<Vec<_>>()
                .join(" | "),
            InferredType::Object(fields) => {
                if fields.is_empty() {
                    return "Record<string, unknown>".to_string();
                }
                let pad = "  ".repeat(indent + 1);
                let close_pad = "  ".repeat(indent);
                let mut lines = Vec::with_capacity(fields.len());
                for f in fields {
                    let q = if f.optional { "?" } else { "" };
                    lines.push(format!(
                        "{pad}{}{q}: {};",
                        ts_ident(&f.raw_name),
                        render(&f.field_type, indent + 1)
                    ));
                }
                format!("{{\n{}\n{close_pad}}}", lines.join("\n"))
            }
        }
    }
    format!("export type Root = {};", render(root, 0))
}

fn gen_typescript(root: &InferredType) -> String {
    let mut defs = Vec::new();
    let mut used = BTreeSet::new();

    fn emit(
        ty: &InferredType,
        hint: &str,
        used: &mut BTreeSet<String>,
        defs: &mut Vec<String>,
    ) -> String {
        match ty {
            InferredType::Any => "unknown".to_string(),
            InferredType::Null => "null".to_string(),
            InferredType::Bool => "boolean".to_string(),
            InferredType::Int | InferredType::Float => "number".to_string(),
            InferredType::String => "string".to_string(),
            InferredType::Array(inner) => {
                let singular = hint.strip_suffix('s').unwrap_or(hint);
                let inner_str = emit(inner, singular, used, defs);
                if matches!(**inner, InferredType::Union(_)) {
                    format!("({inner_str})[]")
                } else {
                    format!("{inner_str}[]")
                }
            }
            InferredType::Union(items) => items
                .iter()
                .map(|t| emit(t, hint, used, defs))
                .collect::<Vec<_>>()
                .join(" | "),
            InferredType::Object(fields) => {
                if fields.is_empty() {
                    return "Record<string, unknown>".to_string();
                }
                let name = unique_type_name(hint, used);
                let mut lines = Vec::with_capacity(fields.len());
                for f in fields {
                    let q = if f.optional { "?" } else { "" };
                    let field_ty = emit(&f.field_type, &f.raw_name, used, defs);
                    lines.push(format!("  {}{q}: {};", ts_ident(&f.raw_name), field_ty));
                }
                defs.push(format!(
                    "export interface {name} {{\n{}\n}}",
                    lines.join("\n")
                ));
                name
            }
        }
    }

    match root {
        InferredType::Object(_) => {
            emit(root, "Root", &mut used, &mut defs);
        }
        _ => {
            let ty_str = emit(root, "RootItem", &mut used, &mut defs);
            defs.push(format!("export type Root = {ty_str};"));
        }
    }
    defs.reverse();
    defs.join("\n\n")
}

fn gen_go(root: &InferredType) -> String {
    let mut defs = Vec::new();
    let mut used = BTreeSet::new();

    fn unwrap_nullable(ty: &InferredType) -> (InferredType, bool) {
        if let InferredType::Union(items) = ty {
            let non_null: Vec<InferredType> = items
                .iter()
                .filter(|t| !matches!(t, InferredType::Null))
                .cloned()
                .collect();
            if non_null.len() == 1 && non_null.len() < items.len() {
                return (non_null[0].clone(), true);
            }
        }
        (ty.clone(), false)
    }

    fn emit(
        ty: &InferredType,
        hint: &str,
        used: &mut BTreeSet<String>,
        defs: &mut Vec<String>,
    ) -> String {
        let (core, is_nullable) = unwrap_nullable(ty);
        let base = match core {
            InferredType::Any => "any".to_string(),
            InferredType::Null => "any".to_string(),
            InferredType::Bool => "bool".to_string(),
            InferredType::Int => "int64".to_string(),
            InferredType::Float => "float64".to_string(),
            InferredType::String => "string".to_string(),
            InferredType::Array(inner) => {
                let singular = hint.strip_suffix('s').unwrap_or(hint);
                format!("[]{}", emit(&inner, singular, used, defs))
            }
            InferredType::Union(_) => "any".to_string(),
            InferredType::Object(fields) => {
                if fields.is_empty() {
                    "map[string]any".to_string()
                } else {
                    let name = unique_type_name(hint, used);
                    let mut rows = Vec::new();
                    let mut max_name_len = 0;
                    let mut max_type_len = 0;
                    for f in &fields {
                        let go_name = to_pascal_case(&f.raw_name);
                        let go_ty = emit(&f.field_type, &f.raw_name, used, defs);
                        let field_ty =
                            if f.optional && !go_ty.starts_with('*') && !go_ty.starts_with("[]") {
                                format!("*{go_ty}")
                            } else {
                                go_ty
                            };
                        max_name_len = max_name_len.max(go_name.len());
                        max_type_len = max_type_len.max(field_ty.len());
                        let omitempty = if f.optional { ",omitempty" } else { "" };
                        let tag = format!("`json:\"{}{}\"`", f.raw_name, omitempty);
                        rows.push((go_name, field_ty, tag));
                    }
                    let lines: Vec<String> = rows
                        .into_iter()
                        .map(|(n, t, tag)| {
                            format!(
                                "\t{:<nw$} {:<tw$} {}",
                                n,
                                t,
                                tag,
                                nw = max_name_len,
                                tw = max_type_len
                            )
                        })
                        .collect();
                    defs.push(format!("type {name} struct {{\n{}\n}}", lines.join("\n")));
                    name
                }
            }
        };
        if is_nullable && !base.starts_with('*') && !base.starts_with("[]") && base != "any" {
            format!("*{base}")
        } else {
            base
        }
    }

    match root {
        InferredType::Object(_) => {
            emit(root, "Root", &mut used, &mut defs);
        }
        _ => {
            let t = emit(root, "RootItem", &mut used, &mut defs);
            defs.push(format!("type Root {t}"));
        }
    }
    defs.reverse();
    defs.join("\n\n")
}

fn gen_kotlin(root: &InferredType) -> String {
    let mut defs = Vec::new();
    let mut used = BTreeSet::new();

    fn unwrap_nullable(ty: &InferredType) -> (InferredType, bool) {
        if let InferredType::Union(items) = ty {
            let non_null: Vec<InferredType> = items
                .iter()
                .filter(|t| !matches!(t, InferredType::Null))
                .cloned()
                .collect();
            if non_null.len() == 1 && non_null.len() < items.len() {
                return (non_null[0].clone(), true);
            }
        }
        (ty.clone(), false)
    }

    fn emit(
        ty: &InferredType,
        hint: &str,
        used: &mut BTreeSet<String>,
        defs: &mut Vec<String>,
    ) -> String {
        let (core, is_nullable) = unwrap_nullable(ty);
        let base = match core {
            InferredType::Any => "Any?".to_string(),
            InferredType::Null => "Any?".to_string(),
            InferredType::Bool => "Boolean".to_string(),
            InferredType::Int => "Long".to_string(),
            InferredType::Float => "Double".to_string(),
            InferredType::String => "String".to_string(),
            InferredType::Array(inner) => {
                let singular = hint.strip_suffix('s').unwrap_or(hint);
                format!("List<{}>", emit(&inner, singular, used, defs))
            }
            InferredType::Union(_) => "Any?".to_string(),
            InferredType::Object(fields) => {
                if fields.is_empty() {
                    "Map<String, Any?>".to_string()
                } else {
                    let name = unique_type_name(hint, used);
                    let mut lines = Vec::new();
                    for f in &fields {
                        let kt_name = to_camel_case(&f.raw_name);
                        let mut kt_ty = emit(&f.field_type, &f.raw_name, used, defs);
                        let mut default_part = String::new();
                        if f.optional && !kt_ty.ends_with('?') {
                            kt_ty.push('?');
                            default_part = " = null".to_string();
                        } else if kt_ty.ends_with('?') && f.optional {
                            default_part = " = null".to_string();
                        }
                        let mut line = String::new();
                        if kt_name != f.raw_name {
                            line.push_str(&format!("    @SerialName(\"{}\")\n", f.raw_name));
                        }
                        line.push_str(&format!("    val {kt_name}: {kt_ty}{default_part}"));
                        lines.push(line);
                    }
                    defs.push(format!(
                        "@Serializable\ndata class {name}(\n{}\n)",
                        lines.join(",\n")
                    ));
                    name
                }
            }
        };
        if is_nullable && !base.ends_with('?') {
            format!("{base}?")
        } else {
            base
        }
    }

    match root {
        InferredType::Object(_) => {
            emit(root, "Root", &mut used, &mut defs);
        }
        _ => {
            let t = emit(root, "RootItem", &mut used, &mut defs);
            defs.push(format!("typealias Root = {t}"));
        }
    }
    defs.reverse();
    defs.join("\n\n")
}

fn gen_rust(root: &InferredType) -> String {
    let mut defs = Vec::new();
    let mut used = BTreeSet::new();

    fn unwrap_nullable(ty: &InferredType) -> (InferredType, bool) {
        if let InferredType::Union(items) = ty {
            let non_null: Vec<InferredType> = items
                .iter()
                .filter(|t| !matches!(t, InferredType::Null))
                .cloned()
                .collect();
            if non_null.len() == 1 && non_null.len() < items.len() {
                return (non_null[0].clone(), true);
            }
        }
        (ty.clone(), false)
    }

    fn emit(
        ty: &InferredType,
        hint: &str,
        used: &mut BTreeSet<String>,
        defs: &mut Vec<String>,
    ) -> String {
        let (core, is_nullable) = unwrap_nullable(ty);
        let base = match core {
            InferredType::Any => "serde_json::Value".to_string(),
            InferredType::Null => "Option<serde_json::Value>".to_string(),
            InferredType::Bool => "bool".to_string(),
            InferredType::Int => "i64".to_string(),
            InferredType::Float => "f64".to_string(),
            InferredType::String => "String".to_string(),
            InferredType::Array(inner) => {
                let singular = hint.strip_suffix('s').unwrap_or(hint);
                format!("Vec<{}>", emit(&inner, singular, used, defs))
            }
            InferredType::Union(_) => "serde_json::Value".to_string(),
            InferredType::Object(fields) => {
                if fields.is_empty() {
                    "serde_json::Map<String, serde_json::Value>".to_string()
                } else {
                    let name = unique_type_name(hint, used);
                    let mut lines = Vec::new();
                    for f in &fields {
                        let rs_name = to_snake_case(&f.raw_name);
                        let mut rs_ty = emit(&f.field_type, &f.raw_name, used, defs);
                        if f.optional && !rs_ty.starts_with("Option<") {
                            rs_ty = format!("Option<{rs_ty}>");
                        }
                        if rs_name.trim_start_matches("r#") != f.raw_name {
                            lines.push(format!("    #[serde(rename = \"{}\")]", f.raw_name));
                        }
                        lines.push(format!("    pub {rs_name}: {rs_ty},"));
                    }
                    defs.push(format!(
                        "#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct {name} {{\n{}\n}}",
                        lines.join("\n")
                    ));
                    name
                }
            }
        };
        if is_nullable && !base.starts_with("Option<") {
            format!("Option<{base}>")
        } else {
            base
        }
    }

    match root {
        InferredType::Object(_) => {
            emit(root, "Root", &mut used, &mut defs);
        }
        _ => {
            let t = emit(root, "RootItem", &mut used, &mut defs);
            defs.push(format!("pub type Root = {t};"));
        }
    }
    defs.reverse();
    let header = "use serde::{Deserialize, Serialize};\n\n";
    format!("{header}{}", defs.join("\n\n"))
}

fn gen_json_schema(root: &InferredType) -> String {
    fn to_schema(ty: &InferredType) -> Value {
        let mut map = Map::new();
        match ty {
            InferredType::Any => {}
            InferredType::Null => {
                map.insert("type".to_string(), Value::String("null".to_string()));
            }
            InferredType::Bool => {
                map.insert("type".to_string(), Value::String("boolean".to_string()));
            }
            InferredType::Int => {
                map.insert("type".to_string(), Value::String("integer".to_string()));
            }
            InferredType::Float => {
                map.insert("type".to_string(), Value::String("number".to_string()));
            }
            InferredType::String => {
                map.insert("type".to_string(), Value::String("string".to_string()));
            }
            InferredType::Array(inner) => {
                map.insert("type".to_string(), Value::String("array".to_string()));
                if !matches!(**inner, InferredType::Any) {
                    map.insert("items".to_string(), to_schema(inner));
                }
            }
            InferredType::Object(fields) => {
                map.insert("type".to_string(), Value::String("object".to_string()));
                let mut props = Map::new();
                let mut req = Vec::new();
                for f in fields {
                    props.insert(f.raw_name.clone(), to_schema(&f.field_type));
                    if !f.optional {
                        req.push(Value::String(f.raw_name.clone()));
                    }
                }
                map.insert("properties".to_string(), Value::Object(props));
                if !req.is_empty() {
                    map.insert("required".to_string(), Value::Array(req));
                }
            }
            InferredType::Union(items) => {
                let any_of: Vec<Value> = items.iter().map(to_schema).collect();
                map.insert("anyOf".to_string(), Value::Array(any_of));
            }
        }
        Value::Object(map)
    }

    let mut root_schema = to_schema(root);
    if let Value::Object(ref mut m) = root_schema {
        let mut with_header = Map::new();
        with_header.insert(
            "$schema".to_string(),
            Value::String("http://json-schema.org/draft-07/schema#".to_string()),
        );
        for (k, v) in m.clone() {
            with_header.insert(k, v);
        }
        *m = with_header;
    }
    serde_json::to_string_pretty(&root_schema).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::default_sample_json;

    #[test]
    fn generates_all_six_type_languages() {
        let data: Value = serde_json::from_str(&default_sample_json()).unwrap();
        for lang in TypeLanguage::ALL {
            let code = generate_types(&data, lang);
            assert!(!code.trim().is_empty(), "Empty output for {:?}", lang);
        }

        let rs = generate_types(&data, TypeLanguage::Rust);
        assert!(rs.contains("pub struct Root"));
        assert!(rs.contains("Option<"));

        let ts = generate_types(&data, TypeLanguage::TypeScript);
        assert!(ts.contains("export interface Root"));

        let go = generate_types(&data, TypeLanguage::Go);
        assert!(go.contains("type Root struct"));
    }
}

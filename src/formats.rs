use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};
use serde_json::{Map, Number, Value};
use std::collections::BTreeSet;
use std::io::Cursor;

const MAX_NESTING_DEPTH: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileFormat {
    Json,
    Yaml,
    Xml,
    Csv,
}

impl FileFormat {
    pub const ALL: [FileFormat; 4] = [
        FileFormat::Json,
        FileFormat::Yaml,
        FileFormat::Xml,
        FileFormat::Csv,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FileFormat::Json => "JSON",
            FileFormat::Yaml => "YAML",
            FileFormat::Xml => "XML",
            FileFormat::Csv => "CSV",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            FileFormat::Json => "json",
            FileFormat::Yaml => "yaml",
            FileFormat::Xml => "xml",
            FileFormat::Csv => "csv",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim().to_ascii_lowercase().as_str() {
            "json" | "jsonc" => Some(FileFormat::Json),
            "yaml" | "yml" => Some(FileFormat::Yaml),
            "xml" | "svg" => Some(FileFormat::Xml),
            "csv" => Some(FileFormat::Csv),
            _ => None,
        }
    }
}

pub fn default_sample_json() -> String {
    r##"{
  "catalog": [
    {
      "name": "Crimson Honeycrisp",
      "color": "#EF4444",
      "inStock": true,
      "details": {
        "category": "Pome",
        "harvest": "Autumn",
        "origin": "https://orchard.example.com/honeycrisp"
      },
      "metrics": {
        "calories": 52,
        "fiber": "2.4g",
        "rating": 4.9
      }
    },
    {
      "name": "Golden Cavendish",
      "color": "#F59E0B",
      "inStock": true,
      "details": {
        "category": "Berry",
        "harvest": "Year-round",
        "notes": null
      },
      "metrics": {
        "calories": 89,
        "fiber": "2.6g",
        "potassium": "358mg"
      }
    },
    {
      "name": "Emerald Lime",
      "color": "#10B981",
      "inStock": false,
      "details": {
        "category": "Citrus",
        "harvest": "Summer",
        "origin": "https://orchard.example.com/lime"
      },
      "metrics": {
        "calories": 30,
        "fiber": "2.8g",
        "vitaminC": "29.1mg"
      }
    }
  ]
}"##
    .to_string()
}

/// Strip `//` line comments, `/* ... */` block comments, and trailing commas outside string literals
/// while preserving exact newline positions so error line numbers remain accurate.
pub fn strip_jsonc(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut pass1 = Vec::with_capacity(len);
    let mut i = 0;
    let mut in_string = false;

    while i < len {
        let b = bytes[i];
        if in_string {
            pass1.push(b);
            if b == b'\\' && i + 1 < len {
                pass1.push(bytes[i + 1]);
                i += 2;
                continue;
            }
            if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if b == b'"' {
            in_string = true;
            pass1.push(b);
            i += 1;
            continue;
        }

        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    pass1.push(b'\n');
                }
                i += 1;
            }
            if i + 1 < len {
                i += 2;
            } else {
                i = len;
            }
            continue;
        }

        pass1.push(b);
        i += 1;
    }

    // Second pass: remove trailing commas immediately before `}` or `]` outside strings.
    let mut out = Vec::with_capacity(pass1.len());
    let mut j = 0;
    in_string = false;
    while j < pass1.len() {
        let b = pass1[j];
        if in_string {
            out.push(b);
            if b == b'\\' && j + 1 < pass1.len() {
                out.push(pass1[j + 1]);
                j += 2;
                continue;
            }
            if b == b'"' {
                in_string = false;
            }
            j += 1;
            continue;
        }

        if b == b'"' {
            in_string = true;
            out.push(b);
            j += 1;
            continue;
        }

        if b == b',' {
            let mut k = j + 1;
            while k < pass1.len() && pass1[k].is_ascii_whitespace() {
                k += 1;
            }
            if k < pass1.len() && (pass1[k] == b'}' || pass1[k] == b']') {
                j += 1;
                continue;
            }
        }

        out.push(b);
        j += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

pub fn content_to_value(text: &str, format: FileFormat) -> Result<Value, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Document is empty".to_string());
    }

    match format {
        FileFormat::Json => {
            let stripped = strip_jsonc(text);
            serde_json::from_str::<Value>(&stripped).map_err(|e| format!("JSON syntax error: {e}"))
        }
        FileFormat::Yaml => {
            serde_yaml_ng::from_str::<Value>(text).map_err(|e| format!("YAML syntax error: {e}"))
        }
        FileFormat::Xml => parse_xml_to_value(text),
        FileFormat::Csv => parse_csv_to_value(text),
    }
}

pub fn value_to_content(value: &Value, format: FileFormat, pretty: bool) -> Result<String, String> {
    match format {
        FileFormat::Json => {
            if pretty {
                serde_json::to_string_pretty(value).map_err(|e| e.to_string())
            } else {
                serde_json::to_string(value).map_err(|e| e.to_string())
            }
        }
        FileFormat::Yaml => serde_yaml_ng::to_string(value).map_err(|e| e.to_string()),
        FileFormat::Xml => value_to_xml(value, pretty),
        FileFormat::Csv => value_to_csv(value),
    }
}

fn parse_scalar_token(raw: &str) -> Value {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if s.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    if s.eq_ignore_ascii_case("null") {
        return Value::Null;
    }
    if !s.is_empty()
        && !(s.starts_with('0') && s.len() > 1 && !s.starts_with("0."))
        && !s.starts_with('+')
    {
        if let Ok(i) = s.parse::<i64>() {
            return Value::Number(Number::from(i));
        }
        if let Ok(f) = s.parse::<f64>() {
            if let Some(num) = Number::from_f64(f) {
                return Value::Number(num);
            }
        }
    }
    Value::String(s.to_string())
}

struct XmlElementNode {
    name: String,
    attrs: Map<String, Value>,
    children: Vec<XmlElementNode>,
    text: String,
}

impl XmlElementNode {
    fn into_value(self, depth: usize) -> Result<Value, String> {
        if depth > MAX_NESTING_DEPTH {
            return Err(format!("XML nesting depth exceeds limit ({MAX_NESTING_DEPTH})"));
        }
        if self.children.is_empty() && self.attrs.is_empty() {
            let t = self.text.trim();
            if t.is_empty() {
                return Ok(Value::String(String::new()));
            }
            return Ok(parse_scalar_token(t));
        }

        let mut map = self.attrs;
        let t = self.text.trim();
        if !t.is_empty() {
            map.insert("#text".to_string(), parse_scalar_token(t));
        }

        for child in self.children {
            let child_name = child.name.clone();
            let child_val = child.into_value(depth + 1)?;
            match map.get_mut(&child_name) {
                Some(Value::Array(arr)) => {
                    arr.push(child_val);
                }
                Some(existing) => {
                    let prev = existing.take();
                    *existing = Value::Array(vec![prev, child_val]);
                }
                None => {
                    map.insert(child_name, child_val);
                }
            }
        }

        Ok(Value::Object(map))
    }
}

fn parse_xml_to_value(text: &str) -> Result<Value, String> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<XmlElementNode> = Vec::new();
    let mut roots: Vec<XmlElementNode> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                if stack.len() >= MAX_NESTING_DEPTH {
                    return Err(format!("XML nesting depth exceeds limit ({MAX_NESTING_DEPTH})"));
                }
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let mut attrs = Map::new();
                for attr in e.attributes() {
                    let attr = attr.map_err(|err| format!("XML attribute error: {err}"))?;
                    let key = format!(
                        "${}",
                        String::from_utf8_lossy(attr.key.as_ref())
                    );
                    let val_raw = attr
                        .unescape_value()
                        .map_err(|err| format!("XML attribute decode error: {err}"))?;
                    attrs.insert(key, parse_scalar_token(&val_raw));
                }
                stack.push(XmlElementNode {
                    name,
                    attrs,
                    children: Vec::new(),
                    text: String::new(),
                });
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let mut attrs = Map::new();
                for attr in e.attributes() {
                    let attr = attr.map_err(|err| format!("XML attribute error: {err}"))?;
                    let key = format!(
                        "${}",
                        String::from_utf8_lossy(attr.key.as_ref())
                    );
                    let val_raw = attr
                        .unescape_value()
                        .map_err(|err| format!("XML attribute decode error: {err}"))?;
                    attrs.insert(key, parse_scalar_token(&val_raw));
                }
                let node = XmlElementNode {
                    name,
                    attrs,
                    children: Vec::new(),
                    text: String::new(),
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    roots.push(node);
                }
            }
            Ok(Event::End(e)) => {
                let end_name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let Some(node) = stack.pop() else {
                    return Err(format!("Unexpected closing XML tag </{end_name}>"));
                };
                if node.name != end_name {
                    return Err(format!(
                        "Mismatched XML closing tag </{end_name}> (expected </{}>)",
                        node.name
                    ));
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    roots.push(node);
                }
            }
            Ok(Event::Text(e)) => {
                let txt = e
                    .unescape()
                    .map_err(|err| format!("XML text decode error: {err}"))?;
                if let Some(top) = stack.last_mut() {
                    if !top.text.is_empty() && !txt.is_empty() {
                        top.text.push(' ');
                    }
                    top.text.push_str(&txt);
                }
            }
            Ok(Event::CData(e)) => {
                let txt = String::from_utf8_lossy(e.as_ref());
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&txt);
                }
            }
            Ok(Event::Decl(_))
            | Ok(Event::Comment(_))
            | Ok(Event::PI(_))
            | Ok(Event::DocType(_)) => {}
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(format!(
                    "XML syntax error at byte {}: {e}",
                    reader.error_position()
                ));
            }
        }
    }

    if let Some(unclosed) = stack.last() {
        return Err(format!("Unclosed XML element <{}>", unclosed.name));
    }

    if roots.is_empty() {
        return Err("No XML root element found".to_string());
    }

    let mut root_map = Map::new();
    for root in roots {
        let name = root.name.clone();
        let val = root.into_value(0)?;
        match root_map.get_mut(&name) {
            Some(Value::Array(arr)) => arr.push(val),
            Some(existing) => {
                let prev = existing.take();
                *existing = Value::Array(vec![prev, val]);
            }
            None => {
                root_map.insert(name, val);
            }
        }
    }
    Ok(Value::Object(root_map))
}

fn value_to_xml(value: &Value, pretty: bool) -> Result<String, String> {
    let mut writer = if pretty {
        Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2)
    } else {
        Writer::new(Cursor::new(Vec::new()))
    };

    match value {
        Value::Object(map)
            if map.len() == 1 && map.values().next().is_some_and(|v| v.is_object()) =>
        {
            let (root_name, root_val) = map.iter().next().unwrap();
            write_xml_entry(&mut writer, root_name, root_val, 0)?;
        }
        _ => {
            write_xml_entry(&mut writer, "root", value, 0)?;
        }
    }

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

fn sanitize_xml_tag(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ':' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty()
        || cleaned
            .chars()
            .next()
            .map(|c| c.is_ascii_digit() || c == '-')
            .unwrap_or(false)
    {
        format!("item_{cleaned}")
    } else {
        cleaned
    }
}

fn scalar_to_xml_text(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    }
}

fn write_xml_entry<W: std::io::Write>(
    writer: &mut Writer<W>,
    raw_name: &str,
    val: &Value,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_NESTING_DEPTH {
        return Err(format!("XML nesting depth exceeds limit ({MAX_NESTING_DEPTH})"));
    }
    let tag = sanitize_xml_tag(raw_name);
    match val {
        Value::Array(arr) => {
            for item in arr {
                write_xml_entry(writer, &tag, item, depth + 1)?;
            }
        }
        Value::Object(map) => {
            let mut elem = BytesStart::new(tag.as_str());
            let mut body_entries: Vec<(&String, &Value)> = Vec::new();
            let mut text_node: Option<&Value> = None;

            for (k, v) in map {
                if let Some(attr_name) = k.strip_prefix('$') {
                    if !attr_name.is_empty() && !v.is_object() && !v.is_array() {
                        let attr_val = scalar_to_xml_text(v);
                        elem.push_attribute((attr_name, attr_val.as_str()));
                    }
                } else if k == "#text" {
                    text_node = Some(v);
                } else {
                    body_entries.push((k, v));
                }
            }

            if body_entries.is_empty() && text_node.is_none() {
                writer
                    .write_event(Event::Empty(elem))
                    .map_err(|e| e.to_string())?;
            } else {
                writer
                    .write_event(Event::Start(elem))
                    .map_err(|e| e.to_string())?;
                if let Some(txt) = text_node {
                    let s = scalar_to_xml_text(txt);
                    writer
                        .write_event(Event::Text(BytesText::new(&s)))
                        .map_err(|e| e.to_string())?;
                }
                for (k, v) in body_entries {
                    write_xml_entry(writer, k, v, depth + 1)?;
                }
                writer
                    .write_event(Event::End(BytesEnd::new(tag.as_str())))
                    .map_err(|e| e.to_string())?;
            }
        }
        _ => {
            let elem = BytesStart::new(tag.as_str());
            let text = scalar_to_xml_text(val);
            if text.is_empty() {
                writer
                    .write_event(Event::Empty(elem))
                    .map_err(|e| e.to_string())?;
            } else {
                writer
                    .write_event(Event::Start(elem))
                    .map_err(|e| e.to_string())?;
                writer
                    .write_event(Event::Text(BytesText::new(&text)))
                    .map_err(|e| e.to_string())?;
                writer
                    .write_event(Event::End(BytesEnd::new(tag.as_str())))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn insert_dotted_path(map: &mut Map<String, Value>, parts: &[&str], value: Value, depth: usize) {
    if parts.is_empty() {
        return;
    }
    if parts.len() == 1 || depth >= MAX_NESTING_DEPTH {
        map.insert(parts.join("."), value);
        return;
    }
    let entry = map
        .entry(parts[0].to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    if let Value::Object(sub) = entry {
        insert_dotted_path(sub, &parts[1..], value, depth + 1);
    }
}

fn parse_csv_to_value(text: &str) -> Result<Value, String> {
    let clean = text.trim_start_matches('\u{feff}');
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_reader(clean.as_bytes());

    let headers = reader
        .headers()
        .map_err(|e| format!("CSV header error: {e}"))?
        .clone();

    if headers.is_empty() {
        return Err("CSV contains no headers".to_string());
    }

    let mut rows = Vec::new();
    for result in reader.records() {
        let record = result.map_err(|e| format!("CSV row error: {e}"))?;
        let mut obj = Map::new();
        for (idx, header) in headers.iter().enumerate() {
            let cell = record.get(idx).unwrap_or("");
            let val = if cell.is_empty() {
                Value::String(String::new())
            } else {
                parse_scalar_token(cell)
            };
            if header.contains('.') {
                let parts: Vec<&str> = header.split('.').filter(|p| !p.is_empty()).collect();
                if !parts.is_empty() {
                    insert_dotted_path(&mut obj, &parts, val, 0);
                }
            } else {
                obj.insert(header.to_string(), val);
            }
        }
        rows.push(Value::Object(obj));
    }

    Ok(Value::Array(rows))
}

fn flatten_value(prefix: &str, val: &Value, out: &mut Map<String, Value>, depth: usize) {
    if depth >= MAX_NESTING_DEPTH {
        out.insert(prefix.to_string(), val.clone());
        return;
    }
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let next_key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_value(&next_key, v, out, depth + 1);
            }
        }
        Value::Array(arr) => {
            if arr.iter().all(|v| !v.is_object() && !v.is_array()) {
                let joined: Vec<String> = arr.iter().map(scalar_to_xml_text).collect();
                out.insert(prefix.to_string(), Value::String(joined.join("; ")));
            } else {
                for (idx, v) in arr.iter().enumerate() {
                    let next_key = if prefix.is_empty() {
                        idx.to_string()
                    } else {
                        format!("{prefix}.{idx}")
                    };
                    flatten_value(&next_key, v, out, depth + 1);
                }
            }
        }
        _ => {
            out.insert(prefix.to_string(), val.clone());
        }
    }
}

fn value_to_csv(value: &Value) -> Result<String, String> {
    let rows_source: Vec<&Value> = match value {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(map) if map.len() == 1 => {
            if let Some(Value::Array(inner)) = map.values().next() {
                inner.iter().collect()
            } else {
                vec![value]
            }
        }
        _ => vec![value],
    };

    if rows_source.is_empty() {
        return Ok(String::new());
    }

    let mut flattened_rows = Vec::with_capacity(rows_source.len());
    let mut column_order: Vec<String> = Vec::new();
    let mut seen_cols: BTreeSet<String> = BTreeSet::new();

    for item in rows_source {
        let mut flat = Map::new();
        if item.is_object() {
            flatten_value("", item, &mut flat, 0);
        } else {
            flat.insert("value".to_string(), item.clone());
        }
        for key in flat.keys() {
            if seen_cols.insert(key.clone()) {
                column_order.push(key.clone());
            }
        }
        flattened_rows.push(flat);
    }

    let mut wtr = csv::Writer::from_writer(Vec::new());
    wtr.write_record(&column_order).map_err(|e| e.to_string())?;
    for row in flattened_rows {
        let fields: Vec<String> = column_order
            .iter()
            .map(|col| match row.get(col) {
                Some(Value::Null) | None => String::new(),
                Some(Value::Bool(b)) => b.to_string(),
                Some(Value::Number(n)) => n.to_string(),
                Some(Value::String(s)) => s.clone(),
                Some(other) => other.to_string(),
            })
            .collect();
        wtr.write_record(&fields).map_err(|e| e.to_string())?;
    }

    let bytes = wtr.into_inner().map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonc_strips_comments_and_trailing_commas() {
        let src = r#"{
            // line comment
            "a": 1, /* block comment */
            "b": "http://example.com//not-comment",
            "arr": [1, 2,],
        }"#;
        let val = content_to_value(src, FileFormat::Json).unwrap();
        assert_eq!(val["a"], 1);
        assert_eq!(val["b"], "http://example.com//not-comment");
        assert_eq!(val["arr"], serde_json::json!([1, 2]));
    }

    #[test]
    fn roundtrip_yaml_xml_csv() {
        let sample = content_to_value(&default_sample_json(), FileFormat::Json).unwrap();

        let yaml = value_to_content(&sample, FileFormat::Yaml, true).unwrap();
        let from_yaml = content_to_value(&yaml, FileFormat::Yaml).unwrap();
        assert_eq!(sample, from_yaml);

        let xml = value_to_content(&sample, FileFormat::Xml, true).unwrap();
        let from_xml = content_to_value(&xml, FileFormat::Xml).unwrap();
        assert!(from_xml["root"]["catalog"].is_array());

        let csv_txt = value_to_content(&sample, FileFormat::Csv, true).unwrap();
        let from_csv = content_to_value(&csv_txt, FileFormat::Csv).unwrap();
        assert_eq!(from_csv.as_array().unwrap().len(), 3);
        assert_eq!(from_csv[0]["metrics"]["calories"], 52);
    }

    #[test]
    fn preserves_int64_and_scientific_numbers_and_guards_xml_depth() {
        let big_nums = r#"{"max_i64": 9223372036854775807, "beyond_f64_int": 9007199254740993, "sci": 2.5e50}"#;
        let val = content_to_value(big_nums, FileFormat::Json).unwrap();
        assert_eq!(val["max_i64"].as_i64(), Some(i64::MAX));
        assert_eq!(val["beyond_f64_int"].as_i64(), Some(9007199254740993));
        assert!(val["sci"].as_f64().unwrap() > 1e49);

        // Deeply nested XML past MAX_NESTING_DEPTH returns clean error without crashing
        let deep_xml = format!(
            "{}leaf{}",
            "<a>".repeat(300),
            "</a>".repeat(300)
        );
        let err = content_to_value(&deep_xml, FileFormat::Xml).unwrap_err();
        assert!(err.contains("depth"));
    }
}

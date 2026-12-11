use super::{EdgeData, GraphData, NodeData, NodeRow, PathSegment, RowKind};
use eframe::egui::Color32;
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

pub const HEADER_HEIGHT: f32 = 24.0;
pub const ROW_HEIGHT: f32 = 25.0;
pub const SINGLE_HEIGHT: f32 = 30.0;
pub const NODE_PAD_X: f32 = 12.0;
pub const COLLAPSE_GUTTER_WIDTH: f32 = 18.0;
pub const COLOR_PREVIEW_WIDTH: f32 = 18.0;
pub const CHAR_WIDTH_MONO: f32 = 7.9;
pub const KEY_VALUE_GAP: f32 = 16.0;
const CHAR_WIDTH_PROP: f32 = 7.0;
const NODE_MIN_WIDTH: f32 = 72.0;
const NODE_MAX_WIDTH: f32 = 680.0;
const MAX_ALIGNED_KEY_COL: f32 = 180.0;

pub fn parse_color_swatch(s: &str) -> Option<Color32> {
    let trimmed = s.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(Color32::from_rgb(r, g, b));
        }
        if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some(Color32::from_rgb(r, g, b));
        }
        return None;
    }

    if !trimmed.starts_with("rgb") {
        return None;
    }

    static RGB_RE: OnceLock<Regex> = OnceLock::new();
    let rgb_re = RGB_RE.get_or_init(|| {
        Regex::new(r"^rgb\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\s*\)$").unwrap()
    });
    if let Some(caps) = rgb_re.captures(trimmed) {
        let r: u8 = caps[1].parse().ok()?;
        let g: u8 = caps[2].parse().ok()?;
        let b: u8 = caps[3].parse().ok()?;
        return Some(Color32::from_rgb(r, g, b));
    }

    static RGBA_RE: OnceLock<Regex> = OnceLock::new();
    let rgba_re = RGBA_RE.get_or_init(|| {
        Regex::new(r"^rgba\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(0|1|0?\.\d+)\s*\)$")
            .unwrap()
    });
    if let Some(caps) = rgba_re.captures(trimmed) {
        let r: u8 = caps[1].parse().ok()?;
        let g: u8 = caps[2].parse().ok()?;
        let b: u8 = caps[3].parse().ok()?;
        let a: f32 = caps[4].parse().ok()?;
        let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        return Some(Color32::from_rgba_unmultiplied(r, g, b, alpha));
    }

    None
}

pub fn is_url(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 4 || t.contains(' ') || t.contains('\n') || !t.contains('.') {
        return false;
    }
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    let re = URL_RE.get_or_init(|| {
        Regex::new(
            r"(?i)^(https?://)?[a-z0-9]+([-.]{1}[a-z0-9]+)*\.[a-z]{2,6}(:[0-9]{1,5})?(/.*)?$",
        )
        .unwrap()
    });
    re.is_match(t)
}

fn scalar_display(val: &Value) -> (String, RowKind, Option<Color32>, bool) {
    match val {
        Value::Null => ("null".to_string(), RowKind::Null, None, false),
        Value::Bool(b) => (b.to_string(), RowKind::Bool(*b), None, false),
        Value::Number(n) => (n.to_string(), RowKind::Number, None, false),
        Value::String(s) => {
            let swatch = parse_color_swatch(s);
            let url = swatch.is_none() && is_url(s);
            (s.clone(), RowKind::String, swatch, url)
        }
        Value::Object(m) => (
            format!("{{{} keys}}", m.len()),
            RowKind::Object { count: m.len() },
            None,
            false,
        ),
        Value::Array(a) => (
            format!("[{} items]", a.len()),
            RowKind::Array { count: a.len() },
            None,
            false,
        ),
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

pub fn derive_node_title(path: &[PathSegment]) -> String {
    if path.is_empty() {
        return "root".to_string();
    }
    match path.last() {
        Some(PathSegment::Key(k)) => truncate_chars(k, 28),
        Some(PathSegment::Index(i)) => {
            if path.len() >= 2 {
                if let Some(PathSegment::Key(pk)) = path.get(path.len() - 2) {
                    return truncate_chars(&format!("{pk}[{i}]"), 28);
                }
            }
            format!("item[{i}]")
        }
        None => "root".to_string(),
    }
}

fn compute_node_metrics(
    title: &str,
    rows: &[NodeRow],
    is_single_value: bool,
) -> (f32, f32, bool, f32) {
    if rows.is_empty() {
        return (72.0, SINGLE_HEIGHT, false, 0.0);
    }

    let has_collapse_gutter = !is_single_value && rows.iter().any(|r| r.collapse_path.is_some());
    let gutter_px = if has_collapse_gutter {
        COLLAPSE_GUTTER_WIDTH
    } else {
        0.0
    };

    let mut key_col_width = 0.0_f32;
    if !is_single_value {
        for row in rows {
            if let Some(k) = &row.key {
                let k_w = (k.chars().count() as f32) * CHAR_WIDTH_MONO + KEY_VALUE_GAP;
                if k_w > key_col_width {
                    key_col_width = k_w;
                }
            }
        }
        key_col_width = key_col_width.min(MAX_ALIGNED_KEY_COL);
    }

    let mut max_line_px: f32 = 0.0;
    for row in rows {
        let clipped_val = truncate_chars(&row.display_value, 80);
        let key_w = match &row.key {
            Some(k) => {
                key_col_width.max((k.chars().count() as f32) * CHAR_WIDTH_MONO + KEY_VALUE_GAP)
            }
            None => 0.0,
        };
        let swatch_w = if row.color_swatch.is_some() {
            COLOR_PREVIEW_WIDTH
        } else {
            0.0
        };
        let single_collapse_w = if is_single_value && row.collapse_path.is_some() {
            COLLAPSE_GUTTER_WIDTH
        } else {
            0.0
        };
        let val_w = (clipped_val.chars().count() as f32) * CHAR_WIDTH_MONO;
        let line_w = NODE_PAD_X * 2.0 + gutter_px + single_collapse_w + key_w + swatch_w + val_w;
        if line_w > max_line_px {
            max_line_px = line_w;
        }
    }

    if !is_single_value {
        let count_hint = if rows.len() == 1 {
            "1 key".len()
        } else {
            format!("{} keys", rows.len()).len()
        };
        let header_w =
            NODE_PAD_X * 2.0 + ((title.chars().count() + count_hint + 3) as f32) * CHAR_WIDTH_PROP;
        if header_w > max_line_px {
            max_line_px = header_w;
        }
    }

    let width = max_line_px.clamp(NODE_MIN_WIDTH, NODE_MAX_WIDTH);
    let height = if is_single_value {
        SINGLE_HEIGHT
    } else {
        HEADER_HEIGHT + (rows.len() as f32) * ROW_HEIGHT
    };
    (width, height, has_collapse_gutter, key_col_width)
}

struct PendingNode<'a> {
    value: &'a Value,
    path: Vec<PathSegment>,
    parent_id: Option<usize>,
    parent_is_array: bool,
    from_row_idx: Option<usize>,
    edge_label: Option<String>,
    depth: usize,
}

/// Iterative heap-backed graph parser (O(N) time, zero recursion stack usage regardless of JSON depth).
pub fn parse_graph(value: &Value) -> GraphData {
    let mut nodes: Vec<NodeData> = Vec::new();
    let mut edges: Vec<EdgeData> = Vec::new();
    let mut next_node_id: usize = 1;

    let mut stack: Vec<PendingNode<'_>> = vec![PendingNode {
        value,
        path: Vec::new(),
        parent_id: None,
        parent_is_array: false,
        from_row_idx: None,
        edge_label: None,
        depth: 0,
    }];

    while let Some(item) = stack.pop() {
        let id = next_node_id;
        next_node_id += 1;
        let title = derive_node_title(&item.path);

        if let Some(pid) = item.parent_id {
            edges.push(EdgeData {
                from: pid,
                from_row_idx: item.from_row_idx,
                to: id,
                label: item.edge_label,
            });
        }

        match item.value {
            Value::Array(arr) if item.parent_id.is_none() || item.parent_is_array => {
                let row = NodeRow {
                    key: None,
                    display_value: format!("[{} items]", arr.len()),
                    raw_value: Value::Null,
                    kind: RowKind::Array { count: arr.len() },
                    color_swatch: None,
                    is_url: false,
                    collapse_path: None,
                };
                let rows = vec![row];
                let (width, height, has_collapse_gutter, key_col_width) =
                    compute_node_metrics(&title, &rows, true);
                nodes.push(NodeData {
                    id,
                    parent_id: item.parent_id,
                    depth: item.depth,
                    title,
                    has_collapse_gutter,
                    key_col_width,
                    rows,
                    is_single_value: true,
                    width,
                    height,
                    path: item.path.clone(),
                });

                for (idx, child) in arr.iter().enumerate().rev() {
                    let mut child_path = item.path.clone();
                    child_path.push(PathSegment::Index(idx));
                    stack.push(PendingNode {
                        value: child,
                        path: child_path,
                        parent_id: Some(id),
                        parent_is_array: true,
                        from_row_idx: None,
                        edge_label: None,
                        depth: item.depth + 1,
                    });
                }
            }
            Value::Object(map) => {
                let mut rows = Vec::with_capacity(map.len().max(1));
                let mut pending_children: Vec<PendingNode<'_>> = Vec::new();

                for (k, v) in map {
                    let mut child_path = item.path.clone();
                    child_path.push(PathSegment::Key(k.clone()));
                    let row_idx = rows.len();

                    match v {
                        Value::Array(arr) => {
                            for (idx, elem) in arr.iter().enumerate() {
                                let mut elem_path = child_path.clone();
                                elem_path.push(PathSegment::Index(idx));
                                pending_children.push(PendingNode {
                                    value: elem,
                                    path: elem_path,
                                    parent_id: Some(id),
                                    parent_is_array: false,
                                    from_row_idx: Some(row_idx),
                                    edge_label: Some(k.clone()),
                                    depth: item.depth + 1,
                                });
                            }

                            rows.push(NodeRow {
                                key: Some(k.clone()),
                                display_value: format!("[{} items]", arr.len()),
                                raw_value: Value::Null,
                                kind: RowKind::Array { count: arr.len() },
                                color_swatch: None,
                                is_url: false,
                                collapse_path: if arr.is_empty() {
                                    None
                                } else {
                                    Some(child_path)
                                },
                            });
                        }
                        Value::Object(sub_map) => {
                            pending_children.push(PendingNode {
                                value: v,
                                path: child_path.clone(),
                                parent_id: Some(id),
                                parent_is_array: false,
                                from_row_idx: Some(row_idx),
                                edge_label: Some(k.clone()),
                                depth: item.depth + 1,
                            });

                            rows.push(NodeRow {
                                key: Some(k.clone()),
                                display_value: format!("{{{} keys}}", sub_map.len()),
                                raw_value: Value::Null,
                                kind: RowKind::Object {
                                    count: sub_map.len(),
                                },
                                color_swatch: None,
                                is_url: false,
                                collapse_path: if sub_map.is_empty() {
                                    None
                                } else {
                                    Some(child_path)
                                },
                            });
                        }
                        _ => {
                            let (display_value, kind, color_swatch, is_url) = scalar_display(v);
                            rows.push(NodeRow {
                                key: Some(k.clone()),
                                display_value,
                                raw_value: v.clone(),
                                kind,
                                color_swatch,
                                is_url,
                                collapse_path: None,
                            });
                        }
                    }
                }

                let is_empty_obj = rows.is_empty();
                if is_empty_obj {
                    rows.push(NodeRow {
                        key: None,
                        display_value: "{0 keys}".to_string(),
                        raw_value: Value::Object(Default::default()),
                        kind: RowKind::Object { count: 0 },
                        color_swatch: None,
                        is_url: false,
                        collapse_path: None,
                    });
                }

                let is_single = is_empty_obj;
                let (width, height, has_collapse_gutter, key_col_width) =
                    compute_node_metrics(&title, &rows, is_single);
                nodes.push(NodeData {
                    id,
                    parent_id: item.parent_id,
                    depth: item.depth,
                    title,
                    has_collapse_gutter,
                    key_col_width,
                    rows,
                    is_single_value: is_single,
                    width,
                    height,
                    path: item.path,
                });

                for child_frame in pending_children.into_iter().rev() {
                    stack.push(child_frame);
                }
            }
            _ => {
                let (display_value, kind, color_swatch, is_url) = scalar_display(item.value);
                let rows = vec![NodeRow {
                    key: None,
                    display_value,
                    raw_value: item.value.clone(),
                    kind,
                    color_swatch,
                    is_url,
                    collapse_path: None,
                }];
                let (width, height, has_collapse_gutter, key_col_width) =
                    compute_node_metrics(&title, &rows, true);
                nodes.push(NodeData {
                    id,
                    parent_id: item.parent_id,
                    depth: item.depth,
                    title,
                    has_collapse_gutter,
                    key_col_width,
                    rows,
                    is_single_value: true,
                    width,
                    height,
                    path: item.path,
                });
            }
        }
    }

    GraphData { nodes, edges }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::default_sample_json;

    #[test]
    fn parses_sample_into_expected_nodes_and_edges() {
        let val: Value = serde_json::from_str(&default_sample_json()).unwrap();
        let graph = parse_graph(&val);
        assert_eq!(graph.nodes.len(), 10);
        assert_eq!(graph.edges.len(), 9);
        assert_eq!(graph.node(1).unwrap().title, "root");
        assert_eq!(graph.node(2).unwrap().title, "catalog[0]");
        assert_eq!(graph.node(10).unwrap().id, 10);
    }

    #[test]
    fn parses_color_formats() {
        assert_eq!(
            parse_color_swatch("#FF0000"),
            Some(Color32::from_rgb(255, 0, 0))
        );
        assert_eq!(
            parse_color_swatch("#0f8"),
            Some(Color32::from_rgb(0, 255, 136))
        );
        assert_eq!(
            parse_color_swatch("rgb(16, 185, 129)"),
            Some(Color32::from_rgb(16, 185, 129))
        );
        assert!(parse_color_swatch("not-a-color").is_none());
    }

    #[test]
    fn handles_deeply_nested_json_without_stack_overflow() {
        let mut current = serde_json::json!({"leaf": 42});
        for i in 0..500 {
            current = serde_json::json!({ format!("level_{i}"): current });
        }
        let graph = parse_graph(&current);
        assert_eq!(graph.nodes.len(), 501);
        assert_eq!(graph.edges.len(), 500);
        assert_eq!(graph.node(501).unwrap().depth, 500);
    }
}

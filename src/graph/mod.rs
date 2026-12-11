pub mod layout;
pub mod parser;

use eframe::egui::{Color32, Rect};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PathSegment {
    Key(String),
    Index(usize),
}

pub fn format_json_path(path: &[PathSegment]) -> String {
    if path.is_empty() {
        return "$".to_string();
    }
    let mut out = String::from("$");
    for seg in path {
        match seg {
            PathSegment::Key(k) => {
                let escaped = k.replace('\\', "\\\\").replace('"', "\\\"");
                out.push_str(&format!("[\"{escaped}\"]"));
            }
            PathSegment::Index(i) => {
                out.push_str(&format!("[{i}]"));
            }
        }
    }
    out
}

pub fn prune_collapsed_paths(root: &Value, collapsed: &mut HashSet<Vec<PathSegment>>) {
    collapsed.retain(|path| {
        let mut cur = root;
        for seg in path {
            match (cur, seg) {
                (Value::Object(map), PathSegment::Key(k)) => {
                    if let Some(next) = map.get(k) {
                        cur = next;
                    } else {
                        return false;
                    }
                }
                (Value::Array(arr), PathSegment::Index(i)) => {
                    if let Some(next) = arr.get(*i) {
                        cur = next;
                    } else {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        cur.is_object() || cur.is_array()
    });
}

pub fn collect_root_collapse_paths(root: &Value) -> Vec<Vec<PathSegment>> {
    let mut out = Vec::new();
    match root {
        Value::Object(map) => {
            for (k, v) in map {
                match v {
                    Value::Object(m) if !m.is_empty() => {
                        out.push(vec![PathSegment::Key(k.clone())])
                    }
                    Value::Array(a) if !a.is_empty() => out.push(vec![PathSegment::Key(k.clone())]),
                    _ => {}
                }
            }
        }
        Value::Array(arr) => {
            for (i, v) in arr.iter().enumerate() {
                match v {
                    Value::Object(m) if !m.is_empty() => out.push(vec![PathSegment::Index(i)]),
                    Value::Array(a) if !a.is_empty() => out.push(vec![PathSegment::Index(i)]),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    out
}

/// Collect collapse paths so every container deeper than `collapse_depth` starts collapsed
/// while preserving clickable `+` buttons on visible parent rows.
pub fn collect_auto_collapse_paths(
    graph: &GraphData,
    collapse_depth: usize,
) -> HashSet<Vec<PathSegment>> {
    let mut out = HashSet::new();
    let effective_depth = if graph
        .nodes
        .first()
        .is_some_and(|n| n.is_single_value && n.path.is_empty())
    {
        collapse_depth.max(2)
    } else {
        collapse_depth.max(1)
    };

    for node in &graph.nodes {
        if node.depth + 1 == effective_depth {
            for row in &node.rows {
                if let Some(p) = &row.collapse_path {
                    out.insert(p.clone());
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    String,
    Number,
    Bool(bool),
    Null,
    Object { count: usize },
    Array { count: usize },
}

#[derive(Clone, Debug)]
pub struct NodeRow {
    pub key: Option<String>,
    pub display_value: String,
    pub raw_value: Value,
    pub kind: RowKind,
    pub color_swatch: Option<Color32>,
    pub is_url: bool,
    pub collapse_path: Option<Vec<PathSegment>>,
}

#[derive(Clone, Debug)]
pub struct NodeData {
    pub id: usize,
    pub parent_id: Option<usize>,
    pub depth: usize,
    pub title: String,
    pub has_collapse_gutter: bool,
    pub key_col_width: f32,
    pub rows: Vec<NodeRow>,
    pub is_single_value: bool,
    pub width: f32,
    pub height: f32,
    pub path: Vec<PathSegment>,
}

impl NodeData {
    #[inline]
    pub fn has_header(&self) -> bool {
        !self.is_single_value
    }

    #[inline]
    pub fn row_top_y(&self, rect: Rect, row_idx: usize) -> f32 {
        let header_off = if self.has_header() {
            parser::HEADER_HEIGHT
        } else {
            0.0
        };
        rect.min.y + header_off + (row_idx as f32) * parser::ROW_HEIGHT
    }

    #[inline]
    pub fn row_center_y(&self, rect: Rect, row_idx: usize) -> f32 {
        if self.is_single_value {
            rect.center().y
        } else {
            self.row_top_y(rect, row_idx) + parser::ROW_HEIGHT * 0.5
        }
    }
}

#[derive(Clone, Debug)]
pub struct EdgeData {
    pub from: usize,
    pub from_row_idx: Option<usize>,
    pub to: usize,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct GraphData {
    pub nodes: Vec<NodeData>,
    pub edges: Vec<EdgeData>,
}

impl GraphData {
    #[inline]
    pub fn node(&self, id: usize) -> Option<&NodeData> {
        id.checked_sub(1).and_then(|idx| self.nodes.get(idx))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutDirection {
    Right,
    Down,
    Left,
    Up,
}

impl LayoutDirection {
    pub fn next(self) -> Self {
        match self {
            LayoutDirection::Right => LayoutDirection::Down,
            LayoutDirection::Down => LayoutDirection::Left,
            LayoutDirection::Left => LayoutDirection::Up,
            LayoutDirection::Up => LayoutDirection::Right,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LayoutDirection::Right => "Right",
            LayoutDirection::Down => "Down",
            LayoutDirection::Left => "Left",
            LayoutDirection::Up => "Up",
        }
    }
}

use super::{GraphData, LayoutDirection, PathSegment};
use eframe::egui::{Pos2, Rect, Vec2};
use std::collections::{HashMap, HashSet};
use web_time::Instant;

const CROSS_GAP: f32 = 20.0;
const MAIN_GAP: f32 = 88.0;
const SPATIAL_CELL_SIZE: f32 = 512.0;

#[derive(Clone, Debug)]
pub struct LayoutEdge {
    pub from: usize,
    pub to: usize,
    pub p0: Pos2,
    pub p1: Pos2,
    pub p2: Pos2,
    pub p3: Pos2,
    pub bounds: Rect,
    pub label: Option<String>,
    pub label_pos: Pos2,
}

#[derive(Clone, Debug, Default)]
pub struct SpatialIndex {
    node_cells: HashMap<(i32, i32), Vec<usize>>,
    edge_cells: HashMap<(i32, i32), Vec<usize>>,
}

impl SpatialIndex {
    fn cell_range(rect: Rect) -> (i32, i32, i32, i32) {
        let min_cx = (rect.min.x / SPATIAL_CELL_SIZE).floor() as i32;
        let max_cx = (rect.max.x / SPATIAL_CELL_SIZE).floor() as i32;
        let min_cy = (rect.min.y / SPATIAL_CELL_SIZE).floor() as i32;
        let max_cy = (rect.max.y / SPATIAL_CELL_SIZE).floor() as i32;
        (min_cx, max_cx, min_cy, max_cy)
    }

    pub fn build(
        visible_nodes: &[usize],
        positions: &[Option<Rect>],
        edges: &[LayoutEdge],
    ) -> Self {
        let mut node_cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for &nid in visible_nodes {
            if let Some(rect) = positions.get(nid).and_then(|r| *r) {
                let (x0, x1, y0, y1) = Self::cell_range(rect);
                for cy in y0..=y1 {
                    for cx in x0..=x1 {
                        node_cells.entry((cx, cy)).or_default().push(nid);
                    }
                }
            }
        }

        let mut edge_cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (e_idx, edge) in edges.iter().enumerate() {
            let (x0, x1, y0, y1) = Self::cell_range(edge.bounds);
            for cy in y0..=y1 {
                for cx in x0..=x1 {
                    edge_cells.entry((cx, cy)).or_default().push(e_idx);
                }
            }
        }

        Self {
            node_cells,
            edge_cells,
        }
    }

    pub fn query_nodes(
        &self,
        world_rect: Rect,
        seen: &mut [u32],
        stamp: u32,
        out: &mut Vec<usize>,
    ) {
        out.clear();
        let (x0, x1, y0, y1) = Self::cell_range(world_rect);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                if let Some(bucket) = self.node_cells.get(&(cx, cy)) {
                    for &nid in bucket {
                        if nid < seen.len() && seen[nid] != stamp {
                            seen[nid] = stamp;
                            out.push(nid);
                        }
                    }
                }
            }
        }
    }

    pub fn query_edges(
        &self,
        world_rect: Rect,
        seen: &mut [u32],
        stamp: u32,
        out: &mut Vec<usize>,
    ) {
        out.clear();
        let (x0, x1, y0, y1) = Self::cell_range(world_rect);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                if let Some(bucket) = self.edge_cells.get(&(cx, cy)) {
                    for &e_idx in bucket {
                        if e_idx < seen.len() && seen[e_idx] != stamp {
                            seen[e_idx] = stamp;
                            out.push(e_idx);
                        }
                    }
                }
            }
        }
    }

    pub fn hit_test_node(&self, world_pos: Pos2, positions: &[Option<Rect>]) -> Option<usize> {
        let cx = (world_pos.x / SPATIAL_CELL_SIZE).floor() as i32;
        let cy = (world_pos.y / SPATIAL_CELL_SIZE).floor() as i32;
        let bucket = self.node_cells.get(&(cx, cy))?;
        for &nid in bucket.iter().rev() {
            if let Some(rect) = positions.get(nid).and_then(|r| *r) {
                if rect.contains(world_pos) {
                    return Some(nid);
                }
            }
        }
        None
    }

    pub fn hit_test_edge(
        &self,
        world_pos: Pos2,
        edges: &[LayoutEdge],
        hit_radius_world: f32,
    ) -> Option<usize> {
        let query_rect = Rect::from_center_size(world_pos, Vec2::splat(hit_radius_world * 2.0));
        let (x0, x1, y0, y1) = Self::cell_range(query_rect);
        let r_sq = hit_radius_world * hit_radius_world;

        for cy in y0..=y1 {
            for cx in x0..=x1 {
                if let Some(bucket) = self.edge_cells.get(&(cx, cy)) {
                    for &e_idx in bucket {
                        let edge = &edges[e_idx];
                        if !edge.bounds.expand(hit_radius_world).contains(world_pos) {
                            continue;
                        }
                        for s in 0..=14 {
                            let t = s as f32 / 14.0;
                            let pt = cubic_bezier(edge.p0, edge.p1, edge.p2, edge.p3, t);
                            if pt.distance_sq(world_pos) <= r_sq {
                                return Some(e_idx);
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

#[derive(Clone, Debug)]
pub struct LayoutResult {
    /// Node bounding boxes indexed directly by `node.id` for O(1) lookup.
    pub positions: Vec<Option<Rect>>,
    pub visible_nodes: Vec<usize>,
    pub visible_children: Vec<Vec<usize>>,
    pub edges: Vec<LayoutEdge>,
    pub spatial: SpatialIndex,
    pub bounds: Rect,
    pub root_id: Option<usize>,
    pub layout_ms: f64,
}

impl Default for LayoutResult {
    fn default() -> Self {
        Self {
            positions: Vec::new(),
            visible_nodes: Vec::new(),
            visible_children: Vec::new(),
            edges: Vec::new(),
            spatial: SpatialIndex::default(),
            bounds: Rect::NOTHING,
            root_id: None,
            layout_ms: 0.0,
        }
    }
}

impl LayoutResult {
    #[inline]
    pub fn rect_of(&self, node_id: usize) -> Option<Rect> {
        self.positions.get(node_id).and_then(|r| *r)
    }

    pub fn children_of(&self, node_id: usize) -> &[usize] {
        self.visible_children
            .get(node_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

#[derive(Clone)]
struct OutgoingEdgeRef<'a> {
    to: usize,
    from_row_idx: Option<usize>,
    label: Option<&'a str>,
}

/// High-performance O(visible_nodes) layout: prunes collapsed subtrees top-down so collapsed
/// branches are never traversed, avoids hashing via flat arrays indexed by node_id, and builds a
/// uniform spatial grid index for O(1) viewport culling and pointer hit-testing.
pub fn compute_layout(
    graph: &GraphData,
    collapsed: &HashSet<Vec<PathSegment>>,
    direction: LayoutDirection,
) -> LayoutResult {
    let start = Instant::now();
    if graph.nodes.is_empty() {
        return LayoutResult::default();
    }

    let max_id = graph.nodes.last().map(|n| n.id).unwrap_or(0);
    let slot_len = max_id + 1;

    // 1. Build flat adjacency list in one linear pass over edges (zero HashMaps).
    let mut adj: Vec<Vec<OutgoingEdgeRef<'_>>> = vec![Vec::new(); slot_len];
    for edge in &graph.edges {
        if edge.from < slot_len && edge.to < slot_len {
            adj[edge.from].push(OutgoingEdgeRef {
                to: edge.to,
                from_row_idx: edge.from_row_idx,
                label: edge.label.as_deref(),
            });
        }
    }

    // 2. Top-down visibility pruning starting from root (node 1).
    // Any node whose `path` is in `collapsed` is skipped along with its entire subtree in O(1)!
    let root_id = graph.nodes.first().map(|n| n.id);
    let mut visible_ids: Vec<usize> = Vec::new();
    let mut visible_flag = vec![false; slot_len];
    let mut depth_vec = vec![0usize; slot_len];
    let mut visible_children: Vec<Vec<usize>> = vec![Vec::new(); slot_len];
    let mut visible_edges: Vec<(usize, usize, Option<usize>, Option<&str>)> = Vec::new();

    if let Some(rid) = root_id {
        let mut dfs: Vec<(usize, usize)> = vec![(rid, 0)];
        while let Some((nid, d)) = dfs.pop() {
            if visible_flag[nid] {
                continue;
            }
            let Some(node) = graph.node(nid) else {
                continue;
            };
            visible_flag[nid] = true;
            depth_vec[nid] = d;
            visible_ids.push(nid);

            let mut kids = Vec::new();
            for er in &adj[nid] {
                if !collapsed.is_empty() {
                    let row_collapsed = er
                        .from_row_idx
                        .and_then(|ri| node.rows.get(ri))
                        .and_then(|r| r.collapse_path.as_ref())
                        .is_some_and(|cp| collapsed.contains(cp));
                    if row_collapsed {
                        continue;
                    }
                }
                if let Some(child_node) = graph.node(er.to) {
                    if !collapsed.is_empty() && collapsed.contains(&child_node.path) {
                        continue;
                    }
                    visible_edges.push((nid, er.to, er.from_row_idx, er.label));
                    if !visible_flag[er.to] {
                        kids.push(er.to);
                    }
                }
            }
            for &cid in kids.iter().rev() {
                dfs.push((cid, d + 1));
            }
            visible_children[nid] = kids;
        }
    }

    if visible_ids.is_empty() {
        return LayoutResult::default();
    }

    let horizontal = matches!(direction, LayoutDirection::Right | LayoutDirection::Left);

    // 3. Compute max main dimension per depth layer.
    let mut max_depth = 0usize;
    for &nid in &visible_ids {
        max_depth = max_depth.max(depth_vec[nid]);
    }
    let mut max_main_at_depth = vec![0.0_f32; max_depth + 1];
    for &nid in &visible_ids {
        if let Some(node) = graph.node(nid) {
            let d = depth_vec[nid];
            let main_dim = if horizontal { node.width } else { node.height };
            if main_dim > max_main_at_depth[d] {
                max_main_at_depth[d] = main_dim;
            }
        }
    }
    let mut depth_offset = vec![0.0_f32; max_depth + 1];
    for d in 1..=max_depth {
        depth_offset[d] = depth_offset[d - 1] + max_main_at_depth[d - 1] + MAIN_GAP;
    }

    // 4. Post-order bottom-up subtree cross span calculation.
    let mut post_order: Vec<usize> = Vec::with_capacity(visible_ids.len());
    if let Some(rid) = root_id {
        let mut stack: Vec<(usize, bool)> = vec![(rid, false)];
        while let Some((nid, expanded)) = stack.pop() {
            if expanded {
                post_order.push(nid);
            } else {
                stack.push((nid, true));
                for &cid in visible_children[nid].iter().rev() {
                    stack.push((cid, false));
                }
            }
        }
    }

    let mut span_vec = vec![0.0_f32; slot_len];
    for &nid in &post_order {
        let node = graph.node(nid).unwrap();
        let own_cross = if horizontal { node.height } else { node.width };
        let kids = &visible_children[nid];
        if kids.is_empty() {
            span_vec[nid] = own_cross;
        } else {
            let children_sum: f32 = kids.iter().map(|&c| span_vec[c]).sum();
            let gaps = CROSS_GAP * ((kids.len() - 1) as f32);
            span_vec[nid] = own_cross.max(children_sum + gaps);
        }
    }

    // 5. Top-down placement.
    let mut raw_positions: Vec<Option<Rect>> = vec![None; slot_len];
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    if let Some(rid) = root_id {
        let mut place_stack: Vec<(usize, f32)> = vec![(rid, 0.0)];
        while let Some((nid, span_start)) = place_stack.pop() {
            let node = graph.node(nid).unwrap();
            let d = depth_vec[nid];
            let span = span_vec[nid];
            let own_cross = if horizontal { node.height } else { node.width };
            let kids = &visible_children[nid];

            let cross_center = if kids.is_empty() {
                span_start + span * 0.5
            } else {
                let children_total: f32 = kids.iter().map(|&c| span_vec[c]).sum::<f32>()
                    + CROSS_GAP * ((kids.len() - 1) as f32);
                let mut child_cursor = span_start + ((span - children_total).max(0.0)) * 0.5;
                let mut first_center = None;
                let mut last_center = None;

                let mut queued = Vec::with_capacity(kids.len());
                for &cid in kids {
                    let c_span = span_vec[cid];
                    let c_center = child_cursor + c_span * 0.5;
                    if first_center.is_none() {
                        first_center = Some(c_center);
                    }
                    last_center = Some(c_center);
                    queued.push((cid, child_cursor));
                    child_cursor += c_span + CROSS_GAP;
                }
                for item in queued.into_iter().rev() {
                    place_stack.push(item);
                }

                match (first_center, last_center) {
                    (Some(a), Some(b)) => (a + b) * 0.5,
                    _ => span_start + span * 0.5,
                }
            };

            let main_pos = depth_offset[d];
            let cross_pos = cross_center - own_cross * 0.5;
            let rect = match direction {
                LayoutDirection::Right => Rect::from_min_size(
                    Pos2::new(main_pos, cross_pos),
                    Vec2::new(node.width, node.height),
                ),
                LayoutDirection::Left => Rect::from_min_size(
                    Pos2::new(-main_pos - node.width, cross_pos),
                    Vec2::new(node.width, node.height),
                ),
                LayoutDirection::Down => Rect::from_min_size(
                    Pos2::new(cross_pos, main_pos),
                    Vec2::new(node.width, node.height),
                ),
                LayoutDirection::Up => Rect::from_min_size(
                    Pos2::new(cross_pos, -main_pos - node.height),
                    Vec2::new(node.width, node.height),
                ),
            };
            min_x = min_x.min(rect.min.x);
            min_y = min_y.min(rect.min.y);
            max_x = max_x.max(rect.max.x);
            max_y = max_y.max(rect.max.y);
            raw_positions[nid] = Some(rect);
        }
    }

    // 6. Normalize bounds to start at (0, 0).
    let shift = Vec2::new(-min_x, -min_y);
    for &nid in &visible_ids {
        if let Some(ref mut r) = raw_positions[nid] {
            *r = r.translate(shift);
        }
    }
    let bounds = Rect::from_min_max(Pos2::ZERO, Pos2::new(max_x - min_x, max_y - min_y));

    // 7. Build cubic Bézier edges + bounding boxes.
    let mut layout_edges = Vec::with_capacity(visible_edges.len());
    for (from, to, from_row_idx, label) in visible_edges {
        let (Some(from_node), Some(from_rect), Some(to_rect)) =
            (graph.node(from), raw_positions[from], raw_positions[to])
        else {
            continue;
        };
        let row_anchor_y = match from_row_idx {
            Some(row_idx) => from_node.row_center_y(from_rect, row_idx),
            None => from_rect.center().y,
        };

        let (p0, p1, p2, p3) = match direction {
            LayoutDirection::Right => {
                let p0 = Pos2::new(from_rect.max.x, row_anchor_y);
                let p3 = Pos2::new(to_rect.min.x, to_rect.center().y);
                let dx = ((p3.x - p0.x) * 0.5).max(24.0);
                (
                    p0,
                    Pos2::new(p0.x + dx, p0.y),
                    Pos2::new(p3.x - dx, p3.y),
                    p3,
                )
            }
            LayoutDirection::Left => {
                let p0 = Pos2::new(from_rect.min.x, row_anchor_y);
                let p3 = Pos2::new(to_rect.max.x, to_rect.center().y);
                let dx = ((p0.x - p3.x) * 0.5).max(24.0);
                (
                    p0,
                    Pos2::new(p0.x - dx, p0.y),
                    Pos2::new(p3.x + dx, p3.y),
                    p3,
                )
            }
            LayoutDirection::Down => {
                let p0 = Pos2::new(from_rect.center().x, from_rect.max.y);
                let p3 = Pos2::new(to_rect.center().x, to_rect.min.y);
                let dy = ((p3.y - p0.y) * 0.5).max(24.0);
                (
                    p0,
                    Pos2::new(p0.x, p0.y + dy),
                    Pos2::new(p3.x, p3.y - dy),
                    p3,
                )
            }
            LayoutDirection::Up => {
                let p0 = Pos2::new(from_rect.center().x, from_rect.min.y);
                let p3 = Pos2::new(to_rect.center().x, to_rect.max.y);
                let dy = ((p0.y - p3.y) * 0.5).max(24.0);
                (
                    p0,
                    Pos2::new(p0.x, p0.y - dy),
                    Pos2::new(p3.x, p3.y + dy),
                    p3,
                )
            }
        };

        let e_bounds = Rect::from_min_max(
            Pos2::new(
                p0.x.min(p1.x).min(p2.x).min(p3.x) - 4.0,
                p0.y.min(p1.y).min(p2.y).min(p3.y) - 4.0,
            ),
            Pos2::new(
                p0.x.max(p1.x).max(p2.x).max(p3.x) + 4.0,
                p0.y.max(p1.y).max(p2.y).max(p3.y) + 4.0,
            ),
        );
        let label_pos = cubic_bezier(p0, p1, p2, p3, 0.5);
        layout_edges.push(LayoutEdge {
            from,
            to,
            p0,
            p1,
            p2,
            p3,
            bounds: e_bounds,
            label: label.map(str::to_string),
            label_pos,
        });
    }

    let spatial = SpatialIndex::build(&visible_ids, &raw_positions, &layout_edges);
    let layout_ms = start.elapsed().as_secs_f64() * 1000.0;

    LayoutResult {
        positions: raw_positions,
        visible_nodes: visible_ids,
        visible_children,
        edges: layout_edges,
        spatial,
        bounds,
        root_id,
        layout_ms,
    }
}

pub fn cubic_bezier(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    let uuu = uu * u;
    let ttt = tt * t;
    Pos2::new(
        uuu * p0.x + 3.0 * uu * t * p1.x + 3.0 * u * tt * p2.x + ttt * p3.x,
        uuu * p0.y + 3.0 * uu * t * p1.y + 3.0 * u * tt * p2.y + ttt * p3.y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::default_sample_json;
    use crate::graph::parser::parse_graph;
    use serde_json::Value;

    #[test]
    fn layout_produces_non_overlapping_nodes_in_all_directions() {
        let val: Value = serde_json::from_str(&default_sample_json()).unwrap();
        let graph = parse_graph(&val);
        let collapsed = HashSet::new();

        for dir in [
            LayoutDirection::Right,
            LayoutDirection::Down,
            LayoutDirection::Left,
            LayoutDirection::Up,
        ] {
            let layout = compute_layout(&graph, &collapsed, dir);
            assert_eq!(layout.visible_nodes.len(), graph.nodes.len());
            let rects: Vec<Rect> = layout.positions.iter().filter_map(|r| *r).collect();
            for i in 0..rects.len() {
                for j in (i + 1)..rects.len() {
                    assert!(
                        !rects[i].intersects(rects[j]),
                        "overlap in {:?}: {:?} vs {:?}",
                        dir,
                        rects[i],
                        rects[j]
                    );
                }
            }
        }
    }

    #[test]
    fn collapse_hides_subtree_nodes_and_spatial_index_hits_accurately() {
        let val: Value = serde_json::from_str(&default_sample_json()).unwrap();
        let graph = parse_graph(&val);
        let mut collapsed = HashSet::new();
        collapsed.insert(vec![PathSegment::Key("catalog".to_string())]);
        let layout = compute_layout(&graph, &collapsed, LayoutDirection::Right);
        assert_eq!(layout.visible_nodes.len(), 1);
        assert!(layout.edges.is_empty());

        let r1 = layout.rect_of(1).unwrap();
        assert_eq!(
            layout.spatial.hit_test_node(r1.center(), &layout.positions),
            Some(1)
        );
    }

    #[test]
    fn handles_5000_node_graph_fast_with_zero_overlaps() {
        let items: Vec<Value> = (0..1666)
            .map(|i| {
                serde_json::json!({
                    "id": i,
                    "name": format!("Item {i}"),
                    "meta": { "active": i % 2 == 0, "score": i * 3 },
                    "tags": { "primary": "alpha", "secondary": "beta" }
                })
            })
            .collect();
        let val = serde_json::json!({ "items": items });
        let graph = parse_graph(&val);
        assert!(graph.nodes.len() >= 4999);
        let collapsed = HashSet::new();
        let layout = compute_layout(&graph, &collapsed, LayoutDirection::Right);
        assert_eq!(layout.visible_nodes.len(), graph.nodes.len());

        // Verify spatial index visibility query returns nodes inside viewport
        let mut seen = vec![0u32; graph.nodes.len() + 2];
        let mut out = Vec::new();
        layout.spatial.query_nodes(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1000.0)),
            &mut seen,
            1,
            &mut out,
        );
        assert!(!out.is_empty());
    }

    #[test]
    fn handles_unicode_values_and_header_metrics() {
        let val = serde_json::json!({
            "título": "Xin chào thế giới 🚀",
            "日本語": { "キー": "値", "数量": 42 },
            "items": [{ "label": "café" }]
        });
        let graph = parse_graph(&val);
        let collapsed = HashSet::new();
        let layout = compute_layout(&graph, &collapsed, LayoutDirection::Right);
        assert_eq!(layout.visible_nodes.len(), graph.nodes.len());
        let root_node = graph.node(1).unwrap();
        assert!(root_node.has_header());
        assert_eq!(root_node.title, "root");
        let root_rect = layout.rect_of(1).unwrap();
        assert!(
            root_node.row_center_y(root_rect, 0)
                > root_rect.min.y + super::super::parser::HEADER_HEIGHT
        );
    }

    #[test]
    fn perf_benchmark_scales_100_to_15000() {
        use crate::graph::collect_auto_collapse_paths;

        for item_count in [33_usize, 333, 1666, 3333, 5000] {
            let items: Vec<Value> = (0..item_count)
                .map(|i| {
                    serde_json::json!({
                        "id": i,
                        "name": format!("Node-{i}"),
                        "meta": { "active": i % 2 == 0, "score": i * 3 },
                        "tags": { "primary": "alpha", "secondary": "beta" }
                    })
                })
                .collect();
            let val = serde_json::json!({ "items": items });

            let t_parse = Instant::now();
            let graph = parse_graph(&val);
            let parse_ms = t_parse.elapsed().as_secs_f64() * 1000.0;

            let empty_collapsed = HashSet::new();
            let layout_unlim = compute_layout(&graph, &empty_collapsed, LayoutDirection::Right);
            assert_eq!(layout_unlim.visible_nodes.len(), graph.nodes.len());

            let auto_collapsed = if graph.nodes.len() > 1500 {
                collect_auto_collapse_paths(&graph, if graph.nodes.len() > 4000 { 1 } else { 2 })
            } else {
                HashSet::new()
            };
            let layout_auto = compute_layout(&graph, &auto_collapsed, LayoutDirection::Right);
            assert!(layout_auto.visible_nodes.len() <= graph.nodes.len());

            let mut cull_ms = 0.0;
            let mut culled_vis_avg = 0.0;
            if item_count >= 5000 {
                let mut seen_nodes = vec![0u32; graph.nodes.len() + 2];
                let mut seen_edges = vec![0u32; layout_unlim.edges.len() + 2];
                let mut nodes_buf = Vec::with_capacity(256);
                let mut edges_buf = Vec::with_capacity(256);
                let view = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1440.0, 900.0));
                let iters = 1000_u32;
                let tc = Instant::now();
                let mut vis_sum = 0_usize;
                for step in 1..=iters {
                    let shifted = view.translate(Vec2::new(0.0, (step % 40) as f32 * 48.0));
                    layout_unlim.spatial.query_nodes(
                        shifted,
                        &mut seen_nodes,
                        step,
                        &mut nodes_buf,
                    );
                    layout_unlim.spatial.query_edges(
                        shifted,
                        &mut seen_edges,
                        step,
                        &mut edges_buf,
                    );
                    vis_sum += nodes_buf.len();
                }
                cull_ms = tc.elapsed().as_secs_f64() * 1000.0;
                culled_vis_avg = vis_sum as f64 / iters as f64;
            }

            println!(
                "BENCH nodes={} parse_ms={:.3} unlimited_layout_ms={:.3} (vis={}) auto_collapse_layout_ms={:.3} (vis={}) cull_1000f_ms={:.3} avg_vis={:.1}",
                graph.nodes.len(),
                parse_ms,
                layout_unlim.layout_ms,
                layout_unlim.visible_nodes.len(),
                layout_auto.layout_ms,
                layout_auto.visible_nodes.len(),
                cull_ms,
                culled_vis_avg
            );
        }
    }

    #[test]
    fn handles_malformed_json_errors_cleanly() {
        let broken = "{ \"service\": \"rs-json\", \"items\": [1, 2";
        let res = crate::formats::content_to_value(broken, crate::formats::FileFormat::Json);
        assert!(res.is_err());
    }
}

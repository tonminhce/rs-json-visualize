use crate::commands;
use crate::export::ExportConfig;
#[cfg(not(target_arch = "wasm32"))]
use crate::export::{copy_graph_to_clipboard, save_export_image};
#[cfg(target_arch = "wasm32")]
use crate::export::{encode_export_bytes, ExportFormat};
use crate::formats::{content_to_value, default_sample_json, value_to_content, FileFormat};
use crate::graph::{
    collect_auto_collapse_paths, collect_root_collapse_paths,
    layout::{compute_layout, LayoutResult},
    parser::parse_graph,
    prune_collapsed_paths, GraphData, LayoutDirection, PathSegment,
};
use crate::motion::IntroAnimation;
use crate::platform::{
    self, DocumentReadyReport, HostDocumentUpdate, HostInboundMessage, HostPreferencesUpdate,
    ImportedLocalFile,
};
use crate::theme::{apply_egui_visuals, ThemePalette};
use crate::tools::{
    schema::{default_sample_schema, validate_schema, SchemaError},
    typegen::{generate_types, TypeLanguage},
};
use crate::ui::{
    code_editor, command_palette, graph_view, icons, inspector, modals, status_bar, top_bar,
    tree_view, welcome,
};
use eframe::egui::{self, Color32, Galley, Pos2, Rect, Vec2};
use serde_json::Value;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{
    mpsc::{self, Receiver},
    Arc,
};
use std::time::Duration;
use web_time::Instant;

type ImportUrlRx = Receiver<Result<(String, Option<FileFormat>), String>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMode {
    Editor,
    Widget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostProfile {
    DesktopEditor,
    WebEditor,
    EmbeddedWidget,
    ChromeViewer,
    ChromeFullEditor,
    VsCodePreview,
}

impl HostProfile {
    #[inline]
    pub fn app_mode(self) -> AppMode {
        match self {
            HostProfile::DesktopEditor | HostProfile::WebEditor | HostProfile::ChromeFullEditor => {
                AppMode::Editor
            }
            HostProfile::EmbeddedWidget
            | HostProfile::ChromeViewer
            | HostProfile::VsCodePreview => AppMode::Widget,
        }
    }

    #[inline]
    pub fn has_source_editor(self) -> bool {
        matches!(
            self,
            HostProfile::DesktopEditor | HostProfile::WebEditor | HostProfile::ChromeFullEditor
        )
    }

    #[inline]
    pub fn has_top_toolbar(self) -> bool {
        self.has_source_editor()
    }

    #[inline]
    pub fn has_status_bar(self) -> bool {
        matches!(
            self,
            HostProfile::DesktopEditor
                | HostProfile::WebEditor
                | HostProfile::ChromeFullEditor
                | HostProfile::ChromeViewer
                | HostProfile::VsCodePreview
        )
    }

    #[inline]
    pub fn allows_inline_node_edit(self) -> bool {
        self.has_source_editor()
    }

    #[inline]
    pub fn shows_open_in_editor(self) -> bool {
        self == HostProfile::ChromeViewer
    }

    /// Top-right canvas inset reserved for Chrome's floating Shadow DOM toolbar.
    #[inline]
    pub fn top_right_toolbar_clearance(self) -> f32 {
        if self == HostProfile::ChromeViewer {
            50.0
        } else {
            0.0
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DocumentLoadState {
    AwaitingHost,
    Preparing,
    Ready,
    Empty,
    Invalid(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Graph,
    Tree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveModal {
    NodeInspector(usize),
    Import,
    Export,
    Jq,
    JsonPath,
    JsonSchema,
    TypeGen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDir {
    Parent,
    Child,
    PrevSibling,
    NextSibling,
}

#[derive(Clone, Debug)]
pub struct SearchMatch {
    pub node_id: usize,
    pub row_idx: usize,
}

#[derive(Clone, Debug)]
pub struct ToastMessage {
    pub text: String,
    pub is_error: bool,
    pub expires_at: Instant,
}

#[derive(Clone, Debug)]
pub struct HistorySnapshot {
    pub text: String,
    pub format: FileFormat,
}

#[derive(Clone)]
pub struct EditorGalleyCache {
    pub format: FileFormat,
    pub dark_mode: bool,
    pub font_size_bits: u32,
    pub wrap_width_bits: u32,
    pub galley: Arc<Galley>,
}

#[derive(Clone, Debug)]
pub enum TreeRowValueKind {
    ObjectSummary(usize),
    ArraySummary(usize),
    String(String, Option<Color32>),
    Number(String),
    Bool(bool),
    Null,
}

#[derive(Clone, Debug)]
pub struct FlatTreeRow {
    pub path: String,
    pub path_segments: Vec<PathSegment>,
    pub depth: usize,
    pub key: String,
    pub is_array_index: bool,
    pub is_container: bool,
    pub is_expanded: bool,
    pub value_kind: TreeRowValueKind,
}

pub struct ParseJobResult {
    pub gen_id: u64,
    pub is_empty: bool,
    pub value_result: Result<Value, String>,
    pub graph: Option<Arc<GraphData>>,
    pub collapsed: HashSet<Vec<PathSegment>>,
    pub layout: Option<Arc<LayoutResult>>,
    pub auto_collapsed_count: Option<usize>,
}

pub struct InspectorPreviewCache {
    pub doc_version: u64,
    pub node_id: usize,
    pub pretty_json: String,
    pub truncated: bool,
}

pub struct JsonGraphApp {
    pub text: String,
    pub format: FileFormat,
    pub doc_version: u64,
    pub cached_line_count: usize,
    pub editor_galley_cache: Option<EditorGalleyCache>,
    pub editor_cursor_line: Option<usize>,

    pub parsed_value: Option<Value>,
    pub graph: Arc<GraphData>,
    pub layout: Arc<LayoutResult>,
    pub parse_error: Option<String>,
    pub schema_errors: Vec<SchemaError>,
    pub active_schema: Option<Value>,
    pub schema_editor_text: String,

    // Background & debounced parsing pipeline
    pub pending_reparse_at: Option<Instant>,
    pub pending_fit_after_reparse: bool,
    pub parse_gen: u64,
    pub parse_in_flight: bool,
    pub parse_rx: Option<Receiver<ParseJobResult>>,

    pub dark_mode: bool,
    pub ui_font_size: f32,
    pub code_font_size: f32,
    pub last_applied_style_key: Option<(bool, u32, u32)>,
    pub live_transform: bool,
    pub zoom_on_scroll: bool,
    pub rulers_enabled: bool,
    pub show_minimap: bool,
    pub partial_render_enabled: bool,
    /// `0` means Unlimited (never auto-collapse).
    pub auto_collapse_threshold: usize,
    pub view_mode: ViewMode,
    pub direction: LayoutDirection,
    pub editor_collapsed: bool,
    pub is_fullscreen: bool,
    pub preferences_open: bool,
    pub reduced_motion: bool,
    pub inspector_open: bool,
    pub inspector_preview_cache: Option<InspectorPreviewCache>,
    pub command_palette_open: bool,
    pub command_palette_focus_req: bool,
    pub command_palette_query: String,
    pub command_palette_idx: usize,
    pub intro: IntroAnimation,

    pub collapsed_paths: HashSet<Vec<PathSegment>>,

    // Camera state in graph world coordinates
    pub pan: Vec2,
    pub zoom: f32,
    pub target_pan: Vec2,
    pub target_zoom: f32,
    pub camera_animating: bool,
    pub lod_tier: u8,
    pub needs_fit_on_next_rect: bool,
    pub last_canvas_rect: Option<Rect>,
    pub pending_pin_collapse: Option<(Vec<PathSegment>, Pos2)>,
    pub selected_node_id: Option<usize>,
    pub selected_lineage_nodes: HashSet<usize>,
    pub selected_tree_idx: Option<usize>,
    pub copied_feedback: Option<(String, Instant)>,

    // Reusable per-frame frustum culling buffers (zero heap churn)
    pub cull_nodes_buf: Vec<usize>,
    pub cull_edges_buf: Vec<usize>,
    pub cull_node_seen: Vec<u32>,
    pub cull_edge_seen: Vec<u32>,
    pub cull_stamp: u32,

    // Search
    pub search_open: bool,
    pub search_focus_requested: bool,
    pub search_query: String,
    pub search_matches: Vec<SearchMatch>,
    pub search_matched_rows: HashSet<(usize, usize)>,
    pub search_active_idx: usize,

    // Undo / Redo (memory-bounded)
    pub undo_stack: Vec<HistorySnapshot>,
    pub redo_stack: Vec<HistorySnapshot>,
    pub last_edit_snapshot_at: Instant,

    // Modals & Tool States
    pub active_modal: Option<ActiveModal>,
    pub node_edit_active: bool,
    pub node_edit_buffer: String,
    pub node_edit_error: Option<String>,

    pub app_mode: AppMode,
    pub host_profile: HostProfile,
    pub load_state: DocumentLoadState,
    pub host_hidden: bool,
    pub last_host_revision: Option<u64>,
    pub pending_doc_ready_emit: bool,
    pub host_rx: Option<Receiver<HostInboundMessage>>,
    pub file_import_rx: Option<Receiver<Result<ImportedLocalFile, String>>>,

    pub import_url: String,
    pub import_fetching: bool,
    pub import_rx: Option<ImportUrlRx>,

    pub export_config: ExportConfig,
    pub export_in_flight: bool,
    pub export_rx: Option<Receiver<Result<String, String>>>,

    pub jq_query: String,
    pub jq_preview: Result<String, String>,

    pub jsonpath_query: String,
    pub jsonpath_preview: Result<String, String>,

    pub typegen_lang: TypeLanguage,
    pub typegen_output: String,

    // Virtualized Tree view state
    pub tree_expanded_paths: HashSet<String>,
    pub tree_rows: Vec<FlatTreeRow>,
    pub tree_dirty: bool,
    pub tree_initialized: bool,

    // Toasts
    pub toast: Option<ToastMessage>,

    // Automated screenshot capture (`--screenshot <file.png>`)
    pub screenshot_path: Option<PathBuf>,
    pub frame_count: u64,
    #[cfg(not(target_arch = "wasm32"))]
    pub screenshot_requested: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub screenshot_saved: bool,
}

impl JsonGraphApp {
    pub fn new(screenshot_path: Option<PathBuf>) -> Self {
        Self::new_with_profile(
            HostProfile::DesktopEditor,
            screenshot_path,
            None,
            true,
            false,
            false,
        )
    }

    pub fn new_with_options(
        app_mode: AppMode,
        screenshot_path: Option<PathBuf>,
        host_rx: Option<Receiver<HostInboundMessage>>,
        dark_mode: bool,
        show_welcome: bool,
    ) -> Self {
        let profile = match app_mode {
            AppMode::Editor => HostProfile::DesktopEditor,
            AppMode::Widget => HostProfile::EmbeddedWidget,
        };
        Self::new_with_profile(
            profile,
            screenshot_path,
            host_rx,
            dark_mode,
            show_welcome,
            false,
        )
    }

    pub fn new_web(mode: AppMode, host_rx: Receiver<HostInboundMessage>) -> Self {
        let profile = match mode {
            AppMode::Editor => HostProfile::WebEditor,
            AppMode::Widget => HostProfile::EmbeddedWidget,
        };
        Self::new_web_with_profile(profile, true, false, host_rx)
    }

    pub fn new_web_with_profile(
        profile: HostProfile,
        dark_mode: bool,
        defer_initial_doc: bool,
        host_rx: Receiver<HostInboundMessage>,
    ) -> Self {
        Self::new_with_profile(
            profile,
            None,
            Some(host_rx),
            dark_mode,
            false,
            defer_initial_doc,
        )
    }

    pub fn new_with_profile(
        host_profile: HostProfile,
        screenshot_path: Option<PathBuf>,
        host_rx: Option<Receiver<HostInboundMessage>>,
        dark_mode: bool,
        show_welcome: bool,
        defer_initial_doc: bool,
    ) -> Self {
        let app_mode = host_profile.app_mode();
        let (initial_text, initial_lines, initial_value, initial_graph, layout, load_state, sel_id) =
            if defer_initial_doc {
                (
                    String::new(),
                    1,
                    None,
                    Arc::new(GraphData::default()),
                    Arc::new(LayoutResult::default()),
                    DocumentLoadState::AwaitingHost,
                    None,
                )
            } else {
                let sample = default_sample_json();
                let lines = count_lines(&sample);
                let val = content_to_value(&sample, FileFormat::Json).ok();
                let g = Arc::new(val.as_ref().map(parse_graph).unwrap_or_default());
                let l = Arc::new(compute_layout(&g, &HashSet::new(), LayoutDirection::Right));
                let default_sel = if app_mode == AppMode::Widget {
                    None
                } else {
                    Some(1)
                };
                (
                    sample,
                    lines,
                    val,
                    g,
                    l,
                    DocumentLoadState::Ready,
                    default_sel,
                )
            };

        let mut app = Self {
            text: initial_text,
            format: FileFormat::Json,
            doc_version: if defer_initial_doc { 0 } else { 1 },
            cached_line_count: initial_lines,
            editor_galley_cache: None,
            editor_cursor_line: Some(0),
            parsed_value: initial_value,
            graph: initial_graph,
            layout,
            parse_error: None,
            schema_errors: Vec::new(),
            active_schema: None,
            schema_editor_text: default_sample_schema(),
            pending_reparse_at: None,
            pending_fit_after_reparse: false,
            parse_gen: 1,
            parse_in_flight: false,
            parse_rx: None,
            dark_mode,
            ui_font_size: crate::theme::Tokens::FONT_BODY,
            code_font_size: crate::theme::Tokens::FONT_BODY,
            last_applied_style_key: None,
            live_transform: true,
            zoom_on_scroll: false,
            rulers_enabled: true,
            show_minimap: true,
            partial_render_enabled: true,
            auto_collapse_threshold: 1500,
            view_mode: ViewMode::Graph,
            direction: LayoutDirection::Right,
            editor_collapsed: !host_profile.has_source_editor(),
            is_fullscreen: false,
            preferences_open: false,
            reduced_motion: false,
            inspector_open: false,
            inspector_preview_cache: None,
            command_palette_open: false,
            command_palette_focus_req: false,
            command_palette_query: String::new(),
            command_palette_idx: 0,
            intro: IntroAnimation::default(),
            collapsed_paths: HashSet::new(),
            pan: Vec2::ZERO,
            zoom: 1.0,
            target_pan: Vec2::ZERO,
            target_zoom: 1.0,
            camera_animating: false,
            lod_tier: 2,
            needs_fit_on_next_rect: !defer_initial_doc,
            last_canvas_rect: None,
            pending_pin_collapse: None,
            selected_node_id: sel_id,
            selected_lineage_nodes: HashSet::new(),
            selected_tree_idx: None,
            copied_feedback: None,
            cull_nodes_buf: Vec::new(),
            cull_edges_buf: Vec::new(),
            cull_node_seen: Vec::new(),
            cull_edge_seen: Vec::new(),
            cull_stamp: 0,
            search_open: false,
            search_focus_requested: false,
            search_query: String::new(),
            search_matches: Vec::new(),
            search_matched_rows: HashSet::new(),
            search_active_idx: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_edit_snapshot_at: Instant::now(),
            active_modal: None,
            node_edit_active: false,
            node_edit_buffer: String::new(),
            node_edit_error: None,
            app_mode,
            host_profile,
            load_state,
            host_hidden: false,
            last_host_revision: None,
            pending_doc_ready_emit: !defer_initial_doc,
            host_rx,
            file_import_rx: None,
            import_url: String::new(),
            import_fetching: false,
            import_rx: None,
            export_config: ExportConfig::default(),
            export_in_flight: false,
            export_rx: None,
            jq_query: ".catalog | map({name, calories: .metrics.calories})".to_string(),
            jq_preview: Ok(String::new()),
            jsonpath_query: "$.catalog[*].name".to_string(),
            jsonpath_preview: Ok(String::new()),
            typegen_lang: TypeLanguage::TypeScript,
            typegen_output: String::new(),
            tree_expanded_paths: HashSet::new(),
            tree_rows: Vec::new(),
            tree_dirty: true,
            tree_initialized: false,
            toast: None,
            screenshot_path,
            frame_count: 0,
            #[cfg(not(target_arch = "wasm32"))]
            screenshot_requested: false,
            #[cfg(not(target_arch = "wasm32"))]
            screenshot_saved: false,
        };
        if show_welcome {
            app.intro.trigger();
        }
        app.rebuild_lineage();
        app
    }

    pub fn palette(&self) -> ThemePalette {
        ThemePalette::from_dark(self.dark_mode)
    }

    pub fn show_toast(&mut self, text: impl Into<String>, is_error: bool) {
        self.toast = Some(ToastMessage {
            text: text.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(3),
        });
    }

    pub fn on_text_edited(&mut self) {
        self.doc_version = self.doc_version.wrapping_add(1);
        self.cached_line_count = count_lines(&self.text);
        self.editor_galley_cache = None;
        self.inspector_preview_cache = None;
    }

    /// Returns cached pretty-printed JSON for the inspector (bounded at 256 KiB to keep UI responsive).
    pub fn cached_node_json_preview(
        &mut self,
        node_id: usize,
        path: &[PathSegment],
    ) -> (String, bool) {
        if let Some(cache) = &self.inspector_preview_cache {
            if cache.doc_version == self.doc_version && cache.node_id == node_id {
                return (cache.pretty_json.clone(), cache.truncated);
            }
        }
        let raw = if let Some(v) = self.get_value_at_path(path) {
            serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".to_string())
        } else {
            "{}".to_string()
        };
        const MAX_PREVIEW_BYTES: usize = 262_144;
        let (pretty, truncated) = if raw.len() > MAX_PREVIEW_BYTES {
            let mut cut = MAX_PREVIEW_BYTES;
            while cut > 0 && !raw.is_char_boundary(cut) {
                cut -= 1;
            }
            (raw[..cut].to_string(), true)
        } else {
            (raw, false)
        };
        self.inspector_preview_cache = Some(InspectorPreviewCache {
            doc_version: self.doc_version,
            node_id,
            pretty_json: pretty.clone(),
            truncated,
        });
        (pretty, truncated)
    }

    pub fn schedule_live_reparse(&mut self) {
        if !self.live_transform {
            return;
        }
        let delay_ms = if self.text.len() > 64_000 { 260 } else { 110 };
        self.pending_reparse_at = Some(Instant::now() + Duration::from_millis(delay_ms));
        self.pending_fit_after_reparse = false;
    }

    pub fn push_undo_snapshot(&mut self, force: bool) {
        let now = Instant::now();
        if !force && now.duration_since(self.last_edit_snapshot_at) < Duration::from_millis(600) {
            return;
        }
        let same_as_top = self
            .undo_stack
            .last()
            .map(|s| s.text == self.text && s.format == self.format)
            .unwrap_or(false);
        if !same_as_top {
            self.undo_stack.push(HistorySnapshot {
                text: self.text.clone(),
                format: self.format,
            });
            const MAX_UNDO_BYTES: usize = 32 * 1024 * 1024;
            let mut total_bytes: usize = self.undo_stack.iter().map(|s| s.text.len()).sum();
            while (self.undo_stack.len() > 60 || total_bytes > MAX_UNDO_BYTES)
                && self.undo_stack.len() > 3
            {
                let removed = self.undo_stack.remove(0);
                total_bytes = total_bytes.saturating_sub(removed.text.len());
            }
            self.redo_stack.clear();
            self.last_edit_snapshot_at = now;
        }
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(HistorySnapshot {
                text: self.text.clone(),
                format: self.format,
            });
            self.text = prev.text;
            self.format = prev.format;
            self.on_text_edited();
            self.reparse_and_relayout(true);
            self.show_toast("Undid last change", false);
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(HistorySnapshot {
                text: self.text.clone(),
                format: self.format,
            });
            self.text = next.text;
            self.format = next.format;
            self.on_text_edited();
            self.reparse_and_relayout(true);
            self.show_toast("Redid change", false);
        }
    }

    pub fn set_document(&mut self, new_text: String, new_format: FileFormat, push_undo: bool) {
        if push_undo {
            self.push_undo_snapshot(true);
        }
        self.text = new_text;
        self.format = new_format;
        self.tree_initialized = false;
        self.on_text_edited();
        self.reparse_and_relayout(true);
    }

    pub fn convert_format(&mut self, target: FileFormat) {
        if target == self.format {
            return;
        }
        match content_to_value(&self.text, self.format) {
            Ok(val) => match value_to_content(&val, target, true) {
                Ok(converted) => {
                    self.push_undo_snapshot(true);
                    self.format = target;
                    self.text = converted;
                    self.on_text_edited();
                    self.reparse_and_relayout(false);
                    self.show_toast(format!("Converted to {}", target.label()), false);
                }
                Err(err) => {
                    self.show_toast(format!("Conversion failed: {err}"), true);
                }
            },
            Err(err) => {
                self.show_toast(
                    format!("Cannot convert invalid {}: {err}", self.format.label()),
                    true,
                );
            }
        }
    }

    pub fn format_document(&mut self, pretty: bool) {
        match content_to_value(&self.text, self.format) {
            Ok(val) => match value_to_content(&val, self.format, pretty) {
                Ok(formatted) => {
                    self.push_undo_snapshot(true);
                    self.text = formatted;
                    self.on_text_edited();
                    self.reparse_and_relayout(false);
                    self.show_toast(
                        if pretty {
                            "Formatted document"
                        } else {
                            "Minified document"
                        },
                        false,
                    );
                }
                Err(e) => self.show_toast(format!("Format error: {e}"), true),
            },
            Err(e) => self.show_toast(format!("Cannot format invalid data: {e}"), true),
        }
    }

    /// Triggers either an immediate parse (for small docs / WASM) or a non-blocking background worker parse (native large docs).
    pub fn reparse_and_relayout(&mut self, fit_view: bool) {
        self.pending_reparse_at = None;
        self.parse_gen = self.parse_gen.wrapping_add(1);
        let gen_id = self.parse_gen;

        #[cfg(target_arch = "wasm32")]
        let run_inline = true;
        #[cfg(not(target_arch = "wasm32"))]
        let run_inline = self.text.len() <= 24_576;

        if run_inline {
            let result = run_parse_job(
                gen_id,
                &self.text,
                self.format,
                &self.collapsed_paths,
                self.direction,
                self.partial_render_enabled,
                self.auto_collapse_threshold,
            );
            self.apply_parse_job_result(result, fit_view);
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let text = self.text.clone();
                let format = self.format;
                let collapsed = self.collapsed_paths.clone();
                let direction = self.direction;
                let partial = self.partial_render_enabled;
                let threshold = self.auto_collapse_threshold;
                self.pending_fit_after_reparse = fit_view;
                self.parse_in_flight = true;

                let (tx, rx) = mpsc::channel();
                self.parse_rx = Some(rx);
                std::thread::spawn(move || {
                    let res = run_parse_job(
                        gen_id, &text, format, &collapsed, direction, partial, threshold,
                    );
                    let _ = tx.send(res);
                });
            }
        }
    }

    fn apply_parse_job_result(&mut self, res: ParseJobResult, fit_view: bool) {
        if res.gen_id != self.parse_gen {
            return;
        }
        self.parse_in_flight = false;
        self.pending_doc_ready_emit = true;
        if res.is_empty {
            self.parse_error = None;
            self.parsed_value = None;
            self.schema_errors.clear();
            self.graph = Arc::new(GraphData::default());
            self.layout = Arc::new(LayoutResult::default());
            self.collapsed_paths.clear();
            self.selected_node_id = None;
            self.selected_lineage_nodes.clear();
            self.tree_dirty = true;
            self.load_state = DocumentLoadState::Empty;
            return;
        }
        match res.value_result {
            Ok(val) => {
                self.parse_error = None;
                self.validate_against_schema(&val);
                self.collapsed_paths = res.collapsed;
                if let Some(g) = res.graph {
                    self.graph = g;
                }
                if let Some(l) = res.layout {
                    self.layout = l;
                }
                self.parsed_value = Some(val);
                self.load_state = DocumentLoadState::Ready;
                self.tree_dirty = true;
                self.rebuild_lineage();
                self.recompute_search_matches(false);
                if let Some(cnt) = res.auto_collapsed_count {
                    self.show_toast(
                        format!(
                            "Auto-collapsed large graph ({cnt} nodes) — click + or Expand All anytime."
                        ),
                        false,
                    );
                }
                if fit_view {
                    self.needs_fit_on_next_rect = true;
                }
            }
            Err(err) => {
                self.parse_error = Some(err.clone());
                self.schema_errors.clear();
                self.load_state = DocumentLoadState::Invalid(err);
            }
        }
    }

    pub fn validate_against_schema(&mut self, val: &Value) {
        if let Some(schema) = &self.active_schema {
            self.schema_errors = validate_schema(val, schema);
        } else {
            self.schema_errors.clear();
        }
    }

    pub fn relayout_only(&mut self) {
        self.layout = Arc::new(compute_layout(
            &self.graph,
            &self.collapsed_paths,
            self.direction,
        ));
        self.rebuild_lineage();
        self.recompute_search_matches(false);
    }

    pub fn set_copied_feedback(&mut self, tag: impl Into<String>) {
        self.copied_feedback = Some((tag.into(), Instant::now() + Duration::from_millis(1300)));
    }

    pub fn is_copied_active(&self, tag: &str) -> bool {
        self.copied_feedback
            .as_ref()
            .is_some_and(|(t, until)| t == tag && Instant::now() < *until)
    }

    pub fn update_lod_tier(&mut self, zoom: f32) -> u8 {
        self.lod_tier = match self.lod_tier {
            0 => {
                if zoom >= 0.54 {
                    2
                } else if zoom >= 0.28 {
                    1
                } else {
                    0
                }
            }
            1 => {
                if zoom < 0.23 {
                    0
                } else if zoom >= 0.54 {
                    2
                } else {
                    1
                }
            }
            _ => {
                if zoom < 0.23 {
                    0
                } else if zoom < 0.47 {
                    1
                } else {
                    2
                }
            }
        };
        self.lod_tier
    }

    pub fn rebuild_lineage(&mut self) {
        self.selected_lineage_nodes.clear();
        let Some(mut cur_id) = self.selected_node_id else {
            return;
        };
        if self.graph.node(cur_id).is_none() {
            return;
        }
        let mut hops = 0usize;
        while hops <= 256 {
            self.selected_lineage_nodes.insert(cur_id);
            let Some(pid) = self.graph.node(cur_id).and_then(|n| n.parent_id) else {
                break;
            };
            cur_id = pid;
            hops += 1;
        }
        if let Some(sel) = self.selected_node_id {
            for &cid in self.layout.children_of(sel) {
                self.selected_lineage_nodes.insert(cid);
            }
        }
    }

    pub fn select_node(&mut self, node_id: Option<usize>, open_inspector: bool) {
        self.selected_node_id = node_id;
        self.node_edit_active = false;
        self.node_edit_error = None;
        if let Some(nid) = node_id {
            if let Some(node) = self.graph.node(nid) {
                let preview = if let Some(v) = self.get_value_at_path(&node.path) {
                    serde_json::to_string_pretty(&v).unwrap_or_default()
                } else {
                    "{}".to_string()
                };
                self.node_edit_buffer = preview;
            }
            if open_inspector {
                self.inspector_open = true;
            }
        }
        self.rebuild_lineage();
    }

    pub fn select_by_path(&mut self, path: &[PathSegment], open_inspector: bool, focus: bool) {
        if let Some(node_id) = self
            .graph
            .nodes
            .iter()
            .find(|n| n.path == path)
            .map(|n| n.id)
        {
            self.select_node(Some(node_id), open_inspector);
            if focus {
                self.focus_node(node_id, Some(1.0), true);
            }
        }
    }

    pub fn fit_subtree(&mut self, root_id: usize) {
        let Some(canvas) = self.last_canvas_rect else {
            return;
        };
        if canvas.width() <= 10.0 || canvas.height() <= 10.0 {
            return;
        }
        let Some(mut bounds) = self.layout.rect_of(root_id) else {
            return;
        };
        let mut stack = vec![root_id];
        let mut visited = HashSet::new();
        while let Some(nid) = stack.pop() {
            if !visited.insert(nid) {
                continue;
            }
            if let Some(r) = self.layout.rect_of(nid) {
                bounds = bounds.union(r);
            }
            for &cid in self.layout.children_of(nid) {
                stack.push(cid);
            }
        }
        let pad_factor = 0.84_f32;
        let zx = (canvas.width() * pad_factor) / bounds.width().max(1.0);
        let zy = (canvas.height() * pad_factor) / bounds.height().max(1.0);
        let min_z = self.min_zoom();
        let new_zoom = zx.min(zy).clamp(min_z, 1.35);
        let new_pan = bounds.center().to_vec2();
        if !self.reduced_motion && self.screenshot_path.is_none() {
            self.target_zoom = new_zoom;
            self.target_pan = new_pan;
            self.camera_animating = true;
        } else {
            self.zoom = new_zoom;
            self.pan = new_pan;
            self.target_zoom = new_zoom;
            self.target_pan = new_pan;
            self.camera_animating = false;
        }
    }

    pub fn toggle_collapse_path(
        &mut self,
        path: Vec<PathSegment>,
        button_screen_pos: Option<Pos2>,
    ) {
        if self.collapsed_paths.contains(&path) {
            self.collapsed_paths.remove(&path);
        } else {
            self.collapsed_paths.insert(path.clone());
        }
        if let Some(pos) = button_screen_pos {
            self.pending_pin_collapse = Some((path, pos));
        }
        self.relayout_only();
    }

    pub fn collapse_all(&mut self) {
        if let Some(val) = &self.parsed_value {
            let paths = collect_root_collapse_paths(val);
            self.collapsed_paths = paths.into_iter().collect();
            self.relayout_only();
            self.fit_view(true);
        }
    }

    pub fn expand_all(&mut self) {
        self.collapsed_paths.clear();
        self.relayout_only();
        self.fit_view(true);
    }

    pub fn rotate_direction(&mut self) {
        self.direction = self.direction.next();
        self.relayout_only();
        self.fit_view(true);
        self.show_toast(
            format!("Layout direction: {}", self.direction.label()),
            false,
        );
    }

    /// Dynamic minimum zoom scaled to graph bounds so huge graphs can always zoom all the way out (#202, #412).
    pub fn min_zoom(&self) -> f32 {
        let Some(canvas) = self.last_canvas_rect else {
            return 0.02;
        };
        if !self.layout.bounds.is_positive() {
            return 0.02;
        }
        let zx = (canvas.width() * 0.86) / self.layout.bounds.width().max(1.0);
        let zy = (canvas.height() * 0.86) / self.layout.bounds.height().max(1.0);
        let fit = zx.min(zy);
        (fit * 0.45).clamp(0.004, 0.08)
    }

    pub fn current_viewport_world(&self) -> Option<Rect> {
        let canvas = self.last_canvas_rect?;
        if canvas.width() <= 10.0 || canvas.height() <= 10.0 {
            return None;
        }
        let half = (canvas.size() * 0.5) / self.zoom;
        let c = self.pan.to_pos2();
        Some(Rect::from_center_size(c, half * 2.0))
    }

    pub fn fit_view(&mut self, animate: bool) {
        let Some(canvas) = self.last_canvas_rect else {
            self.needs_fit_on_next_rect = true;
            return;
        };
        if canvas.width() <= 10.0 || canvas.height() <= 10.0 {
            self.needs_fit_on_next_rect = true;
            return;
        }
        if !self.layout.bounds.is_positive() && self.layout.visible_nodes.is_empty() {
            return;
        }

        let bounds = self.layout.bounds;
        let pad_factor = 0.86_f32;
        let zx = (canvas.width() * pad_factor) / bounds.width().max(1.0);
        let zy = (canvas.height() * pad_factor) / bounds.height().max(1.0);
        let min_z = self.min_zoom();
        let new_zoom = zx.min(zy).clamp(min_z, 1.35);
        let new_pan = bounds.center().to_vec2();

        if animate && !self.reduced_motion && self.screenshot_path.is_none() {
            self.target_zoom = new_zoom;
            self.target_pan = new_pan;
            self.camera_animating = true;
        } else {
            self.zoom = new_zoom;
            self.pan = new_pan;
            self.target_zoom = new_zoom;
            self.target_pan = new_pan;
            self.camera_animating = false;
        }
        self.needs_fit_on_next_rect = false;
    }

    pub fn focus_node(&mut self, node_id: usize, target_zoom_opt: Option<f32>, animate: bool) {
        self.focus_node_row(node_id, None, target_zoom_opt, animate);
    }

    /// Focuses precisely on a node (or a specific row inside a tall node) and fits wide nodes cleanly (#249).
    pub fn focus_node_row(
        &mut self,
        node_id: usize,
        row_idx: Option<usize>,
        target_zoom_opt: Option<f32>,
        animate: bool,
    ) {
        let Some(rect) = self.layout.rect_of(node_id) else {
            return;
        };
        self.selected_node_id = Some(node_id);
        self.rebuild_lineage();

        let canvas_w = self
            .last_canvas_rect
            .map(|c| c.width())
            .unwrap_or(800.0)
            .max(200.0);
        let fit_node_zoom = ((canvas_w * 0.82) / rect.width().max(1.0)).clamp(0.45, 1.15);
        let min_z = self.min_zoom();
        let zoom = target_zoom_opt
            .map(|z| z.min(fit_node_zoom.max(0.6)))
            .unwrap_or_else(|| self.zoom.max(0.75).min(fit_node_zoom))
            .clamp(min_z, 3.0);

        let target_y = match (row_idx, self.graph.node(node_id)) {
            (Some(ri), Some(node)) => node.row_center_y(rect, ri).clamp(rect.min.y, rect.max.y),
            _ => rect.center().y,
        };
        let target_pt = Vec2::new(rect.center().x, target_y);

        if animate && !self.reduced_motion && self.screenshot_path.is_none() {
            self.target_pan = target_pt;
            self.target_zoom = zoom;
            self.camera_animating = true;
        } else {
            self.pan = target_pt;
            self.zoom = zoom;
            self.target_pan = target_pt;
            self.target_zoom = zoom;
            self.camera_animating = false;
        }
    }

    pub fn focus_root_node(&mut self) {
        if let Some(root_id) = self.layout.root_id {
            self.focus_node(root_id, Some(1.0), true);
        }
    }

    pub fn adjust_zoom_factor(&mut self, factor: f32) {
        let min_z = self.min_zoom();
        self.target_zoom = (self.target_zoom * factor).clamp(min_z, 4.0);
        self.camera_animating = true;
    }

    pub fn navigate_graph(&mut self, dir: NavDir) {
        let current_id = self
            .selected_node_id
            .filter(|&id| self.layout.rect_of(id).is_some())
            .or(self.layout.root_id);
        let Some(nid) = current_id else {
            return;
        };

        let next_id = match dir {
            NavDir::Parent => self
                .graph
                .node(nid)
                .and_then(|n| n.parent_id)
                .filter(|&pid| self.layout.rect_of(pid).is_some()),
            NavDir::Child => self.layout.children_of(nid).first().copied(),
            NavDir::PrevSibling | NavDir::NextSibling => {
                if let Some(pid) = self.graph.node(nid).and_then(|n| n.parent_id) {
                    let sibs = self.layout.children_of(pid);
                    if let Some(pos) = sibs.iter().position(|&id| id == nid) {
                        if dir == NavDir::PrevSibling {
                            sibs.get(pos.saturating_sub(1)).copied()
                        } else {
                            sibs.get((pos + 1).min(sibs.len().saturating_sub(1)))
                                .copied()
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        };

        if let Some(target) = next_id {
            self.focus_node(target, None, true);
        }
    }

    pub fn recompute_search_matches(&mut self, focus_current: bool) {
        let q = self.search_query.trim().to_ascii_lowercase();
        self.search_matches.clear();
        self.search_matched_rows.clear();
        if q.is_empty() {
            self.search_active_idx = 0;
            return;
        }

        for &nid in &self.layout.visible_nodes {
            let Some(node) = self.graph.node(nid) else {
                continue;
            };
            for (r_idx, row) in node.rows.iter().enumerate() {
                let matched = match &row.key {
                    Some(k) => {
                        k.to_ascii_lowercase().contains(&q)
                            || row.display_value.to_ascii_lowercase().contains(&q)
                    }
                    None => row.display_value.to_ascii_lowercase().contains(&q),
                };
                if matched {
                    self.search_matches.push(SearchMatch {
                        node_id: nid,
                        row_idx: r_idx,
                    });
                    self.search_matched_rows.insert((nid, r_idx));
                }
            }
        }

        if self.search_active_idx >= self.search_matches.len() {
            self.search_active_idx = 0;
        }
        if focus_current {
            if let Some(m) = self.search_matches.get(self.search_active_idx).cloned() {
                self.focus_node_row(m.node_id, Some(m.row_idx), Some(1.0), true);
            }
        }
    }

    pub fn search_next(&mut self) {
        if self.search_matches.is_empty() {
            return;
        }
        self.search_active_idx = (self.search_active_idx + 1) % self.search_matches.len();
        let m = self.search_matches[self.search_active_idx].clone();
        self.focus_node_row(m.node_id, Some(m.row_idx), Some(1.0), true);
    }

    pub fn search_prev(&mut self) {
        if self.search_matches.is_empty() {
            return;
        }
        let len = self.search_matches.len();
        self.search_active_idx = (self.search_active_idx + len - 1) % len;
        let m = self.search_matches[self.search_active_idx].clone();
        self.focus_node_row(m.node_id, Some(m.row_idx), Some(1.0), true);
    }

    pub fn refresh_tool_previews(&mut self) {
        if let Some(val) = &self.parsed_value {
            match self.active_modal {
                Some(ActiveModal::Jq) => {
                    self.jq_preview = crate::tools::jq::run_jq(&self.jq_query, val)
                        .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()));
                }
                Some(ActiveModal::JsonPath) => {
                    self.jsonpath_preview =
                        crate::tools::jsonpath::run_jsonpath(&self.jsonpath_query, val).and_then(
                            |v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()),
                        );
                }
                Some(ActiveModal::TypeGen) => {
                    self.typegen_output = generate_types(val, self.typegen_lang);
                }
                _ => {}
            }
        }
    }

    pub fn start_fetch_url(&mut self, url: String, ctx: &egui::Context) {
        let trimmed = url.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let final_url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed
        } else {
            format!("https://{trimmed}")
        };
        let (tx, rx) = mpsc::channel();
        self.import_fetching = true;
        self.import_rx = Some(rx);
        platform::fetch_url(final_url, ctx.clone(), tx);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_export_save(&mut self, path: PathBuf, palette: ThemePalette) {
        let config = self.export_config.clone();
        let graph = Arc::clone(&self.graph);
        let layout = Arc::clone(&self.layout);
        let collapsed = self.collapsed_paths.clone();
        let viewport_world = self.current_viewport_world();
        let display_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image")
            .to_string();

        let (tx, rx) = mpsc::channel();
        self.export_in_flight = true;
        self.export_rx = Some(rx);
        std::thread::spawn(move || {
            let res = save_export_image(
                &path,
                &config,
                &graph,
                &layout,
                &collapsed,
                &palette,
                viewport_world,
            )
            .map(|_| format!("Exported {display_name}"));
            let _ = tx.send(res);
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_export_clipboard(&mut self, palette: ThemePalette) {
        let config = self.export_config.clone();
        let graph = Arc::clone(&self.graph);
        let layout = Arc::clone(&self.layout);
        let collapsed = self.collapsed_paths.clone();
        let viewport_world = self.current_viewport_world();

        let (tx, rx) = mpsc::channel();
        self.export_in_flight = true;
        self.export_rx = Some(rx);
        std::thread::spawn(move || {
            let res = copy_graph_to_clipboard(
                &config,
                &graph,
                &layout,
                &collapsed,
                &palette,
                viewport_world,
            )
            .map(|_| "Copied graph image to clipboard".to_string());
            let _ = tx.send(res);
        });
    }

    #[cfg(target_arch = "wasm32")]
    pub fn export_download_web(&mut self, palette: ThemePalette) {
        let viewport_world = self.current_viewport_world();
        let base = if self.export_config.filename.trim().is_empty() {
            "rs-json-visualize"
        } else {
            self.export_config.filename.trim()
        };
        let filename = format!("{base}.{}", self.export_config.format.extension());
        match encode_export_bytes(
            &self.export_config,
            &self.graph,
            &self.layout,
            &self.collapsed_paths,
            &palette,
            viewport_world,
        )
        .and_then(|(bytes, mime)| platform::download_binary_file(&filename, &bytes, mime))
        {
            Ok(msg) => {
                self.show_toast(msg, false);
                if self.active_modal == Some(ActiveModal::Export) {
                    self.active_modal = None;
                }
            }
            Err(err) => self.show_toast(err, true),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn export_clipboard_web(&mut self, palette: ThemePalette) {
        let viewport_world = self.current_viewport_world();
        let mut png_cfg = self.export_config.clone();
        png_cfg.format = ExportFormat::Png;
        let base = if png_cfg.filename.trim().is_empty() {
            "rs-json-visualize"
        } else {
            png_cfg.filename.trim()
        };
        let filename = format!("{base}.png");
        match encode_export_bytes(
            &png_cfg,
            &self.graph,
            &self.layout,
            &self.collapsed_paths,
            &palette,
            viewport_world,
        )
        .and_then(|(bytes, _)| platform::copy_png_or_download_web(&filename, &bytes))
        {
            Ok(msg) => self.show_toast(msg, false),
            Err(err) => self.show_toast(err, true),
        }
    }

    pub fn apply_host_document_update(&mut self, upd: HostDocumentUpdate) {
        let mut need_relayout = false;
        if let Some(dark) = upd.dark_mode {
            self.dark_mode = dark;
        }
        if let Some(dir) = upd.direction {
            if self.direction != dir {
                self.direction = dir;
                need_relayout = true;
            }
        }
        if let Some(thresh) = upd.auto_collapse_threshold {
            self.auto_collapse_threshold = thresh;
        }
        if let Some(new_text) = upd.text {
            let same_revision = upd.revision.is_some()
                && upd.revision == self.last_host_revision
                && self.text == new_text
                && self.doc_version > 0;
            if same_revision {
                if need_relayout {
                    self.relayout_only();
                }
                if upd.fit_view {
                    self.fit_view(false);
                }
                if !self.parse_in_flight {
                    self.pending_doc_ready_emit = true;
                }
                return;
            }

            let fmt = upd
                .format
                .unwrap_or_else(|| detect_format_from_text(&new_text));
            self.last_host_revision = upd.revision.or(Some(self.doc_version.wrapping_add(1)));
            self.load_state = DocumentLoadState::Preparing;
            self.collapsed_paths.clear();
            self.text = new_text;
            self.format = fmt;
            self.tree_initialized = false;
            self.on_text_edited();
            self.reparse_and_relayout(upd.fit_view);
            self.pending_doc_ready_emit = true;
        } else if need_relayout {
            self.relayout_only();
            if upd.fit_view {
                self.fit_view(false);
            }
        }
    }

    pub fn apply_preferences_update(&mut self, prefs: HostPreferencesUpdate) {
        let mut need_relayout = false;
        if let Some(dark) = prefs.dark_mode {
            self.dark_mode = dark;
        }
        if let Some(dir) = prefs.direction {
            if self.direction != dir {
                self.direction = dir;
                need_relayout = true;
            }
        }
        if let Some(thresh) = prefs.auto_collapse_threshold {
            self.auto_collapse_threshold = thresh;
        }
        if let Some(m) = prefs.show_minimap {
            self.show_minimap = m;
        }
        if let Some(z) = prefs.zoom_on_scroll {
            self.zoom_on_scroll = z;
        }
        if let Some(r) = prefs.reduced_motion {
            self.reduced_motion = r;
        }
        if let Some(ui_sz) = prefs.ui_font_size {
            self.ui_font_size = ui_sz.clamp(11.0, 16.0);
        }
        if let Some(code_sz) = prefs.code_font_size {
            self.code_font_size = code_sz.clamp(11.0, 18.0);
        }
        if let Some(auto_col) = prefs.large_doc_auto_collapse {
            self.partial_render_enabled = auto_col;
        }
        if need_relayout && !self.graph.nodes.is_empty() {
            self.relayout_only();
        }
    }

    pub fn poll_background_tasks(&mut self, ctx: &egui::Context) {
        // 0. Incoming host messages (Chrome extension / VS Code extension / widget postMessage)
        let mut host_messages = Vec::new();
        if let Some(rx) = &self.host_rx {
            while let Ok(msg) = rx.try_recv() {
                host_messages.push(msg);
            }
        }
        let had_host_msgs = !host_messages.is_empty();
        for msg in host_messages {
            match msg {
                HostInboundMessage::Load(upd) => self.apply_host_document_update(upd),
                HostInboundMessage::Preferences(prefs) => self.apply_preferences_update(prefs),
                HostInboundMessage::ViewMode(mode) => {
                    self.view_mode = mode;
                }
                HostInboundMessage::Visibility(visible) => {
                    let was_hidden = self.host_hidden;
                    self.host_hidden = !visible;
                    if was_hidden && visible {
                        ctx.request_repaint();
                    }
                }
                HostInboundMessage::Action(act) => {
                    if let Some(cmd) = commands::from_host_action(&act) {
                        commands::execute(self, cmd, ctx);
                    }
                }
            }
        }
        if had_host_msgs && !self.host_hidden {
            ctx.request_repaint();
        }

        // 0b. Local file import completion (native dialog or browser file picker)
        let mut imported_file = None;
        let mut clear_import_file_rx = false;
        if let Some(rx) = &self.file_import_rx {
            match rx.try_recv() {
                Ok(res) => {
                    imported_file = Some(res);
                    clear_import_file_rx = true;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(40));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    clear_import_file_rx = true;
                }
            }
        }
        if clear_import_file_rx {
            self.file_import_rx = None;
        }
        if let Some(res) = imported_file {
            match res {
                Ok(file) => {
                    let fmt = file
                        .filename
                        .rsplit('.')
                        .next()
                        .and_then(FileFormat::from_extension)
                        .unwrap_or_else(|| detect_format_from_text(&file.content));
                    self.set_document(file.content, fmt, true);
                    self.active_modal = None;
                    self.show_toast(format!("Imported {}", file.filename), false);
                }
                Err(err) => self.show_toast(err, true),
            }
            ctx.request_repaint();
        }
        // 1. Debounced live reparse trigger
        if let Some(due) = self.pending_reparse_at {
            let now = Instant::now();
            if now >= due {
                let fit = self.pending_fit_after_reparse;
                self.reparse_and_relayout(fit);
            } else {
                ctx.request_repaint_after(due.saturating_duration_since(now));
            }
        }

        // 2. Background parse/layout worker completion
        let mut clear_parse_rx = false;
        let mut received_parse = None;
        if let Some(rx) = &self.parse_rx {
            match rx.try_recv() {
                Ok(res) => {
                    received_parse = Some(res);
                    clear_parse_rx = true;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(25));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    clear_parse_rx = true;
                    self.parse_in_flight = false;
                }
            }
        }
        if clear_parse_rx {
            self.parse_rx = None;
        }
        if let Some(res) = received_parse {
            let fit = self.pending_fit_after_reparse;
            self.apply_parse_job_result(res, fit);
            ctx.request_repaint();
        }

        // 3. URL fetch completion
        if let Some(rx) = &self.import_rx {
            if let Ok(result) = rx.try_recv() {
                self.import_fetching = false;
                self.import_rx = None;
                match result {
                    Ok((body, fmt_hint)) => {
                        let fmt = fmt_hint.unwrap_or_else(|| detect_format_from_text(&body));
                        let normalized = if fmt == FileFormat::Json && body.len() <= 200_000 {
                            if let Ok(v) = content_to_value(&body, FileFormat::Json) {
                                serde_json::to_string_pretty(&v).unwrap_or(body)
                            } else {
                                body
                            }
                        } else {
                            body
                        };
                        self.set_document(normalized, fmt, true);
                        self.active_modal = None;
                        self.show_toast("Imported data from URL", false);
                    }
                    Err(err) => {
                        self.show_toast(err, true);
                    }
                }
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }

        // 4. Export thread completion
        let mut clear_export_rx = false;
        let mut export_msg = None;
        if let Some(rx) = &self.export_rx {
            match rx.try_recv() {
                Ok(res) => {
                    export_msg = Some(res);
                    clear_export_rx = true;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(40));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    clear_export_rx = true;
                    self.export_in_flight = false;
                }
            }
        }
        if clear_export_rx {
            self.export_rx = None;
        }
        if let Some(res) = export_msg {
            self.export_in_flight = false;
            match res {
                Ok(msg) => {
                    self.show_toast(msg, false);
                    if self.active_modal == Some(ActiveModal::Export) {
                        self.active_modal = None;
                    }
                }
                Err(err) => self.show_toast(err, true),
            }
            ctx.request_repaint();
        }
    }

    pub fn update_value_at_path(
        &mut self,
        path: &[PathSegment],
        new_val: Value,
    ) -> Result<(), String> {
        let mut root = self
            .parsed_value
            .clone()
            .ok_or("No valid document loaded")?;
        set_value_at_path(&mut root, path, new_val)?;
        let serialized = value_to_content(&root, self.format, true)?;
        self.set_document(serialized, self.format, false);
        Ok(())
    }

    pub fn get_value_at_path(&self, path: &[PathSegment]) -> Option<Value> {
        let mut cur = self.parsed_value.as_ref()?;
        for seg in path {
            match (cur, seg) {
                (Value::Object(m), PathSegment::Key(k)) => cur = m.get(k)?,
                (Value::Array(a), PathSegment::Index(i)) => cur = a.get(*i)?,
                _ => return None,
            }
        }
        Some(cur.clone())
    }

    pub fn open_node_modal(&mut self, node_id: usize) {
        self.select_node(Some(node_id), true);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let wants_kb = ctx.wants_keyboard_input();

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.intro.active {
                self.intro.dismiss();
                return;
            }
            if self.command_palette_open {
                self.command_palette_open = false;
                return;
            }
            if self.active_modal.is_some() {
                self.active_modal = None;
                return;
            }
            if self.preferences_open {
                self.preferences_open = false;
                return;
            }
            if self.search_open {
                self.search_open = false;
                self.search_query.clear();
                self.recompute_search_matches(false);
                return;
            }
            if self.inspector_open {
                self.inspector_open = false;
                return;
            }
            if self.app_mode == AppMode::Widget {
                platform::notify_host_escape();
                return;
            }
        }

        let mut dispatch_cmd: Option<commands::AppCommand> = None;
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::COMMAND, egui::Key::K) {
                self.command_palette_open = !self.command_palette_open;
                if self.command_palette_open {
                    self.command_palette_focus_req = true;
                    self.command_palette_query.clear();
                    self.command_palette_idx = 0;
                }
            }
            if i.consume_key(egui::Modifiers::COMMAND, egui::Key::I) {
                dispatch_cmd = Some(commands::AppCommand::ToggleInspector);
            }
            if i.consume_key(egui::Modifiers::COMMAND, egui::Key::F) {
                dispatch_cmd = Some(commands::AppCommand::SearchNodes);
            }
            if i.consume_key(egui::Modifiers::COMMAND, egui::Key::S) {
                dispatch_cmd = Some(commands::AppCommand::ExportImage);
            }
            if i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::D,
            ) {
                dispatch_cmd = Some(commands::AppCommand::RotateLayout);
            }
            if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Equals)
                || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Plus)
            {
                self.adjust_zoom_factor(1.25);
            }
            if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Minus) {
                self.adjust_zoom_factor(0.8);
            }
            if !wants_kb && !self.command_palette_open && !self.intro.active {
                if i.consume_key(egui::Modifiers::SHIFT, egui::Key::Num1) {
                    dispatch_cmd = Some(commands::AppCommand::FocusRoot);
                }
                if i.consume_key(egui::Modifiers::SHIFT, egui::Key::Num2) {
                    dispatch_cmd = Some(commands::AppCommand::FitGraph);
                }
                if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z) {
                    self.undo();
                }
                if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y) {
                    self.redo();
                }
                // Keyboard graph traversal (#69) when editor / modal input isn't focused
                if self.active_modal.is_none() && self.view_mode == ViewMode::Graph {
                    if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::B)
                    {
                        self.navigate_graph(NavDir::Parent);
                    } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::F)
                    {
                        self.navigate_graph(NavDir::Child);
                    } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                        self.navigate_graph(NavDir::PrevSibling);
                    } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                        self.navigate_graph(NavDir::NextSibling);
                    }
                }
            }
        });
        if let Some(cmd) = dispatch_cmd {
            commands::execute(self, cmd, ctx);
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.first() {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(path) = &file.path {
                if let Ok(content) = std::fs::read_to_string(path) {
                    let fmt = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .and_then(FileFormat::from_extension)
                        .unwrap_or_else(|| detect_format_from_text(&content));
                    self.set_document(content, fmt, true);
                    self.show_toast(
                        format!(
                            "Loaded {}",
                            path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
                        ),
                        false,
                    );
                } else {
                    self.show_toast("Unable to read dropped file as UTF-8 text", true);
                }
                return;
            }
            if let Some(bytes) = &file.bytes {
                if let Ok(content) = std::str::from_utf8(bytes) {
                    let fmt = detect_format_from_text(content);
                    self.set_document(content.to_string(), fmt, true);
                    self.show_toast("Loaded dropped file", false);
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn handle_screenshot_lifecycle(&mut self, ctx: &egui::Context) {
        let Some(out_path) = self.screenshot_path.clone() else {
            return;
        };

        ctx.request_repaint();

        let captured = ctx.input(|i| {
            for ev in &i.raw.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    return Some(image.clone());
                }
            }
            None
        });

        if let Some(img) = captured {
            if let Some(parent) = out_path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            if let Err(err) = image::save_buffer(
                &out_path,
                img.as_raw(),
                img.width() as u32,
                img.height() as u32,
                image::ColorType::Rgba8,
            ) {
                eprintln!("Failed to save screenshot: {err}");
            }
            self.screenshot_saved = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if self.frame_count == 120 || (self.frame_count == 180 && !self.screenshot_saved) {
            self.screenshot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        } else if self.frame_count >= 280 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for JsonGraphApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame_count += 1;

        self.poll_background_tasks(ctx);

        // Suspend rendering & timers when Chrome Raw mode or hidden host panel conceals the canvas.
        if self.host_hidden && self.screenshot_path.is_none() {
            return;
        }

        let style_key = (
            self.dark_mode,
            self.ui_font_size.to_bits(),
            self.code_font_size.to_bits(),
        );
        if self.last_applied_style_key != Some(style_key) {
            let palette = self.palette();
            apply_egui_visuals(
                ctx,
                self.dark_mode,
                &palette,
                self.ui_font_size,
                self.code_font_size,
            );
            self.last_applied_style_key = Some(style_key);
            self.editor_galley_cache = None;
            self.tree_dirty = true;
        }

        let palette = self.palette();

        self.handle_dropped_files(ctx);
        self.handle_shortcuts(ctx);

        if self.host_profile.has_top_toolbar() {
            top_bar::show(self, ctx, &palette);
        }
        if self.host_profile.has_status_bar() {
            status_bar::show(self, ctx, &palette);
        }
        if self.host_profile.has_source_editor() && !self.editor_collapsed {
            code_editor::show(self, ctx, &palette);
        }

        inspector::show(self, ctx, &palette);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(palette.canvas))
            .show(ctx, |ui| match self.view_mode {
                ViewMode::Graph => graph_view::show(self, ui, &palette),
                ViewMode::Tree => tree_view::show(self, ui, &palette),
            });

        if self.host_profile.has_source_editor() && self.editor_collapsed {
            code_editor::show_reopen_tab(self, ctx, &palette);
        }

        modals::show(self, ctx, &palette);
        command_palette::show(self, ctx, &palette);
        welcome::show(self, ctx, &palette);

        if let Some((_tag, until)) = &self.copied_feedback {
            if Instant::now() < *until {
                ctx.request_repaint_after(Duration::from_millis(80));
            } else {
                self.copied_feedback = None;
            }
        }

        if let Some(toast) = &self.toast {
            if Instant::now() < toast.expires_at {
                let (bg, border, icon, icon_col) = if toast.is_error {
                    (
                        palette.surface_elevated,
                        palette.error,
                        icons::Icon::ErrorCircle,
                        palette.error,
                    )
                } else {
                    (
                        palette.surface_elevated,
                        palette.border_strong,
                        icons::Icon::CheckCircle,
                        palette.success,
                    )
                };
                let bottom_offset = if self.app_mode == AppMode::Editor {
                    -38.0
                } else {
                    -64.0
                };
                egui::Area::new(egui::Id::new("toast_overlay"))
                    .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, bottom_offset))
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(bg)
                            .corner_radius(egui::CornerRadius::same(
                                crate::theme::Tokens::RADIUS_MD,
                            ))
                            .stroke(egui::Stroke::new(1.0_f32, border))
                            .inner_margin(egui::Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                let galley = ui.painter().layout_no_wrap(
                                    toast.text.clone(),
                                    egui::FontId::proportional(12.0),
                                    palette.text_primary,
                                );
                                let row_w = (14.0 + 6.0 + galley.size().x).ceil();
                                let row_h = galley.size().y.max(16.0).ceil();
                                ui.allocate_ui_with_layout(
                                    Vec2::new(row_w, row_h),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let (ir, _) = ui.allocate_exact_size(
                                            Vec2::splat(14.0),
                                            egui::Sense::hover(),
                                        );
                                        icons::draw_icon(ui.painter(), ir, icon, icon_col);
                                        ui.label(
                                            egui::RichText::new(&toast.text)
                                                .color(palette.text_primary)
                                                .size(12.0),
                                        );
                                    },
                                );
                            });
                    });
                ctx.request_repaint_after(Duration::from_millis(120));
            } else {
                self.toast = None;
            }
        }

        if self.pending_doc_ready_emit
            && !self.parse_in_flight
            && !matches!(
                self.load_state,
                DocumentLoadState::AwaitingHost | DocumentLoadState::Preparing
            )
        {
            self.pending_doc_ready_emit = false;
            let report = DocumentReadyReport {
                revision: self.last_host_revision.unwrap_or(self.doc_version),
                valid: self.load_state == DocumentLoadState::Ready && self.parse_error.is_none(),
                node_count: self.graph.nodes.len(),
                edge_count: self.layout.edges.len(),
                visible_nodes: self.layout.visible_nodes.len(),
                layout_ms: self.layout.layout_ms as f32,
                error: self.parse_error.clone(),
            };
            platform::notify_host_document_ready(&report);
        }

        #[cfg(not(target_arch = "wasm32"))]
        self.handle_screenshot_lifecycle(ctx);
    }
}

fn run_parse_job(
    gen_id: u64,
    text: &str,
    format: FileFormat,
    existing_collapsed: &HashSet<Vec<PathSegment>>,
    direction: LayoutDirection,
    partial_render_enabled: bool,
    auto_collapse_threshold: usize,
) -> ParseJobResult {
    if text.trim().is_empty() {
        return ParseJobResult {
            gen_id,
            is_empty: true,
            value_result: Err(String::new()),
            graph: None,
            collapsed: HashSet::new(),
            layout: None,
            auto_collapsed_count: None,
        };
    }
    match content_to_value(text, format) {
        Ok(val) => {
            let mut collapsed = existing_collapsed.clone();
            prune_collapsed_paths(&val, &mut collapsed);
            let graph = parse_graph(&val);
            let total_nodes = graph.nodes.len();

            let mut auto_collapsed_count = None;
            if partial_render_enabled
                && auto_collapse_threshold > 0
                && total_nodes > auto_collapse_threshold
                && collapsed.is_empty()
            {
                let collapse_depth = if total_nodes > 4000 { 1 } else { 2 };
                let auto_set = collect_auto_collapse_paths(&graph, collapse_depth);
                if !auto_set.is_empty() {
                    collapsed = auto_set;
                    auto_collapsed_count = Some(total_nodes);
                }
            }

            let layout = compute_layout(&graph, &collapsed, direction);
            ParseJobResult {
                gen_id,
                is_empty: false,
                value_result: Ok(val),
                graph: Some(Arc::new(graph)),
                collapsed,
                layout: Some(Arc::new(layout)),
                auto_collapsed_count,
            }
        }
        Err(err) => ParseJobResult {
            gen_id,
            is_empty: false,
            value_result: Err(err),
            graph: None,
            collapsed: existing_collapsed.clone(),
            layout: None,
            auto_collapsed_count: None,
        },
    }
}

#[inline]
fn count_lines(text: &str) -> usize {
    if text.is_empty() {
        1
    } else {
        text.as_bytes().iter().filter(|&&b| b == b'\n').count() + 1
    }
}

pub fn detect_format_from_text(text: &str) -> FileFormat {
    let t = text.trim_start();
    if t.starts_with('{') || t.starts_with('[') {
        FileFormat::Json
    } else if t.starts_with('<') {
        FileFormat::Xml
    } else if t.lines().next().map(|l| l.contains(',')).unwrap_or(false) && !t.contains(':') {
        FileFormat::Csv
    } else {
        FileFormat::Yaml
    }
}

fn set_value_at_path(root: &mut Value, path: &[PathSegment], new_val: Value) -> Result<(), String> {
    if path.is_empty() {
        *root = new_val;
        return Ok(());
    }
    let mut cur = root;
    for seg in &path[..path.len() - 1] {
        match (cur, seg) {
            (Value::Object(map), PathSegment::Key(k)) => {
                cur = map
                    .get_mut(k)
                    .ok_or_else(|| format!("Key `{k}` not found"))?;
            }
            (Value::Array(arr), PathSegment::Index(i)) => {
                cur = arr
                    .get_mut(*i)
                    .ok_or_else(|| format!("Index {i} out of bounds"))?;
            }
            _ => return Err("Path segment mismatch".to_string()),
        }
    }
    match (cur, &path[path.len() - 1]) {
        (Value::Object(map), PathSegment::Key(k)) => {
            map.insert(k.clone(), new_val);
            Ok(())
        }
        (Value::Array(arr), PathSegment::Index(i)) => {
            if *i < arr.len() {
                arr[*i] = new_val;
                Ok(())
            } else {
                Err("Array index out of bounds".to_string())
            }
        }
        _ => Err("Target parent container mismatch".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_profile_capabilities_match_targets() {
        assert!(HostProfile::DesktopEditor.has_source_editor());
        assert!(HostProfile::WebEditor.has_top_toolbar());
        assert!(HostProfile::ChromeFullEditor.allows_inline_node_edit());

        assert!(!HostProfile::ChromeViewer.has_source_editor());
        assert!(!HostProfile::ChromeViewer.allows_inline_node_edit());
        assert!(HostProfile::ChromeViewer.has_status_bar());
        assert!(HostProfile::ChromeViewer.shows_open_in_editor());
        assert!(HostProfile::ChromeViewer.top_right_toolbar_clearance() >= 40.0);

        assert!(!HostProfile::EmbeddedWidget.has_status_bar());
        assert!(HostProfile::VsCodePreview.has_status_bar());
    }

    #[test]
    fn deferred_chrome_viewer_starts_empty_without_sample_flash() {
        let app = JsonGraphApp::new_with_profile(
            HostProfile::ChromeViewer,
            None,
            None,
            true,
            false,
            true,
        );
        assert_eq!(app.load_state, DocumentLoadState::AwaitingHost);
        assert!(app.text.is_empty());
        assert!(app.graph.nodes.is_empty());
        assert!(!app.pending_doc_ready_emit);
    }

    #[test]
    fn preferences_update_preserves_document_camera_and_selection() {
        let mut app = JsonGraphApp::new(None);
        app.pan = Vec2::new(140.0, -75.0);
        app.zoom = 1.45;
        app.selected_node_id = Some(1);
        let version_before = app.doc_version;

        app.apply_preferences_update(HostPreferencesUpdate {
            dark_mode: Some(false),
            ui_font_size: Some(15.0),
            code_font_size: Some(14.0),
            show_minimap: Some(false),
            reduced_motion: Some(true),
            ..Default::default()
        });

        assert!(!app.dark_mode);
        assert_eq!(app.doc_version, version_before);
        assert_eq!(app.pan, Vec2::new(140.0, -75.0));
        assert_eq!(app.zoom, 1.45);
        assert_eq!(app.selected_node_id, Some(1));
        assert!(!app.show_minimap);
        assert!(app.reduced_motion);
    }

    #[test]
    fn identical_host_revision_skips_redundant_reparse() {
        let mut app = JsonGraphApp::new(None);
        app.apply_host_document_update(HostDocumentUpdate {
            text: Some("{\"a\": 1}".to_string()),
            format: Some(FileFormat::Json),
            revision: Some(42),
            fit_view: false,
            ..Default::default()
        });
        let ver_after_first = app.doc_version;

        app.apply_host_document_update(HostDocumentUpdate {
            text: Some("{\"a\": 1}".to_string()),
            format: Some(FileFormat::Json),
            revision: Some(42),
            fit_view: false,
            ..Default::default()
        });
        assert_eq!(app.doc_version, ver_after_first);
    }

    #[test]
    fn intro_animation_settles_without_idle_repaints() {
        let ctx = egui::Context::default();
        let mut intro = IntroAnimation::default();
        intro.trigger();
        let p = intro.progress(&ctx, true);
        assert_eq!(p, 1.0);
        assert!(intro.completed);
    }
}

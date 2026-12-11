use crate::app::{ActiveModal, HostProfile, JsonGraphApp, ViewMode};
use crate::formats::{default_sample_json, FileFormat};
use crate::platform;
use crate::ui::icons::Icon;
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppCommand {
    Import,
    ExportImage,
    GraphView,
    TreeView,
    ToggleEditor,
    ToggleInspector,
    SearchNodes,
    FitGraph,
    FocusRoot,
    RotateLayout,
    CollapseAll,
    ExpandAll,
    FormatDoc,
    MinifyDoc,
    ConvertJson,
    ConvertYaml,
    ConvertXml,
    ConvertCsv,
    OpenJq,
    OpenJsonPath,
    OpenSchema,
    OpenTypeGen,
    ToggleTheme,
    ToggleReducedMotion,
    OpenWelcome,
    LoadSample,
    OpenInFullEditor,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    pub cmd: AppCommand,
    pub category: &'static str,
    pub title: &'static str,
    pub shortcut: &'static str,
    pub icon: Icon,
    pub editor_only: bool,
    pub chrome_viewer_only: bool,
}

#[inline]
pub fn platform_mod_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    }
}

pub fn format_shortcut(suffix: &str) -> String {
    if suffix.is_empty() {
        String::new()
    } else {
        format!("{}+{}", platform_mod_label(), suffix)
    }
}

const ALL_COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        cmd: AppCommand::OpenInFullEditor,
        category: "Chrome",
        title: "Open Current Document in Full Editor",
        shortcut: "",
        icon: Icon::ExternalLink,
        editor_only: false,
        chrome_viewer_only: true,
    },
    CommandSpec {
        cmd: AppCommand::Import,
        category: "File",
        title: "Import File or URL...",
        shortcut: "",
        icon: Icon::Upload,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ExportImage,
        category: "File",
        title: "Export Graph Image (PNG / JPEG / SVG)...",
        shortcut: "S",
        icon: Icon::DownloadImage,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::SearchNodes,
        category: "Navigate",
        title: "Search Nodes & Values",
        shortcut: "F",
        icon: Icon::Search,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::FitGraph,
        category: "Navigate",
        title: "Fit Entire Graph to Viewport",
        shortcut: "Shift+2",
        icon: Icon::FitView,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::FocusRoot,
        category: "Navigate",
        title: "Focus Root Node",
        shortcut: "Shift+1",
        icon: Icon::FocusRoot,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::RotateLayout,
        category: "Graph",
        title: "Rotate Layout Direction",
        shortcut: "Shift+D",
        icon: Icon::RotateLayout,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::CollapseAll,
        category: "Graph",
        title: "Collapse Top-Level Subtrees",
        shortcut: "",
        icon: Icon::CollapseAll,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ExpandAll,
        category: "Graph",
        title: "Expand All Nodes",
        shortcut: "",
        icon: Icon::ExpandAll,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::GraphView,
        category: "View",
        title: "Switch to Graph Canvas",
        shortcut: "",
        icon: Icon::GraphView,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::TreeView,
        category: "View",
        title: "Switch to Tree Inspector",
        shortcut: "",
        icon: Icon::TreeView,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ToggleEditor,
        category: "View",
        title: "Toggle Source Editor Panel",
        shortcut: "",
        icon: Icon::FileCode,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ToggleInspector,
        category: "View",
        title: "Toggle Node Inspector Drawer",
        shortcut: "I",
        icon: Icon::PanelRight,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::OpenJq,
        category: "Tools",
        title: "JSON Query (jq)...",
        shortcut: "",
        icon: Icon::Command,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::OpenJsonPath,
        category: "Tools",
        title: "JSONPath Extractor...",
        shortcut: "",
        icon: Icon::Search,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::OpenSchema,
        category: "Tools",
        title: "JSON Schema Validation...",
        shortcut: "",
        icon: Icon::CheckCircle,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::OpenTypeGen,
        category: "Tools",
        title: "Generate Types (TS / Go / Rust / Kotlin)...",
        shortcut: "",
        icon: Icon::FileCode,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::FormatDoc,
        category: "Document",
        title: "Format Document",
        shortcut: "",
        icon: Icon::Format,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::MinifyDoc,
        category: "Document",
        title: "Minify Document",
        shortcut: "",
        icon: Icon::Format,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ConvertJson,
        category: "Convert",
        title: "Convert Format to JSON",
        shortcut: "",
        icon: Icon::Sync,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ConvertYaml,
        category: "Convert",
        title: "Convert Format to YAML",
        shortcut: "",
        icon: Icon::Sync,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ConvertXml,
        category: "Convert",
        title: "Convert Format to XML",
        shortcut: "",
        icon: Icon::Sync,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ConvertCsv,
        category: "Convert",
        title: "Convert Format to CSV",
        shortcut: "",
        icon: Icon::Sync,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ToggleTheme,
        category: "Preferences",
        title: "Toggle Dark / Light Theme",
        shortcut: "",
        icon: Icon::Moon,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::ToggleReducedMotion,
        category: "Preferences",
        title: "Toggle Reduced Motion",
        shortcut: "",
        icon: Icon::Sliders,
        editor_only: false,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::OpenWelcome,
        category: "Help",
        title: "Replay Welcome Intro",
        shortcut: "",
        icon: Icon::BrandNodes,
        editor_only: true,
        chrome_viewer_only: false,
    },
    CommandSpec {
        cmd: AppCommand::LoadSample,
        category: "File",
        title: "Load Sample Catalog Data",
        shortcut: "",
        icon: Icon::CheckCircle,
        editor_only: true,
        chrome_viewer_only: false,
    },
];

pub fn available_commands(profile: HostProfile) -> Vec<CommandSpec> {
    ALL_COMMANDS
        .iter()
        .copied()
        .filter(|spec| {
            (!spec.editor_only || profile.has_source_editor())
                && (!spec.chrome_viewer_only || profile.shows_open_in_editor())
        })
        .collect()
}

pub fn display_shortcut(spec: &CommandSpec) -> String {
    if spec.shortcut.is_empty() {
        String::new()
    } else if spec.shortcut == "Shift+1" || spec.shortcut == "Shift+2" {
        spec.shortcut.to_string()
    } else {
        format_shortcut(spec.shortcut)
    }
}

pub fn from_host_action(name: &str) -> Option<AppCommand> {
    match name.trim() {
        "openImport" => Some(AppCommand::Import),
        "exportImage" | "openExport" => Some(AppCommand::ExportImage),
        "graphView" => Some(AppCommand::GraphView),
        "treeView" => Some(AppCommand::TreeView),
        "toggleEditor" => Some(AppCommand::ToggleEditor),
        "toggleInspector" => Some(AppCommand::ToggleInspector),
        "openSearch" | "searchNodes" => Some(AppCommand::SearchNodes),
        "fitView" | "fitGraph" => Some(AppCommand::FitGraph),
        "focusRoot" => Some(AppCommand::FocusRoot),
        "rotateDirection" | "rotateLayout" => Some(AppCommand::RotateLayout),
        "collapseAll" => Some(AppCommand::CollapseAll),
        "expandAll" => Some(AppCommand::ExpandAll),
        "formatDoc" => Some(AppCommand::FormatDoc),
        "minifyDoc" => Some(AppCommand::MinifyDoc),
        "openJq" => Some(AppCommand::OpenJq),
        "openJsonPath" => Some(AppCommand::OpenJsonPath),
        "openSchema" => Some(AppCommand::OpenSchema),
        "openTypeGen" => Some(AppCommand::OpenTypeGen),
        "toggleTheme" => Some(AppCommand::ToggleTheme),
        "toggleReducedMotion" => Some(AppCommand::ToggleReducedMotion),
        "openWelcome" => Some(AppCommand::OpenWelcome),
        "openInFullEditor" => Some(AppCommand::OpenInFullEditor),
        _ => None,
    }
}

pub fn execute(app: &mut JsonGraphApp, cmd: AppCommand, ctx: &egui::Context) {
    let _ = ctx;
    match cmd {
        AppCommand::Import => app.active_modal = Some(ActiveModal::Import),
        AppCommand::ExportImage => app.active_modal = Some(ActiveModal::Export),
        AppCommand::GraphView => {
            app.view_mode = ViewMode::Graph;
            if app.host_profile == HostProfile::ChromeViewer {
                platform::notify_host_view_mode("graph");
            }
        }
        AppCommand::TreeView => {
            app.view_mode = ViewMode::Tree;
            if app.host_profile == HostProfile::ChromeViewer {
                platform::notify_host_view_mode("tree");
            }
        }
        AppCommand::ToggleEditor => {
            if app.host_profile.has_source_editor() {
                app.editor_collapsed = !app.editor_collapsed;
                app.needs_fit_on_next_rect = true;
            }
        }
        AppCommand::ToggleInspector => app.inspector_open = !app.inspector_open,
        AppCommand::SearchNodes => {
            app.view_mode = ViewMode::Graph;
            app.search_open = true;
            app.search_focus_requested = true;
        }
        AppCommand::FitGraph => app.fit_view(true),
        AppCommand::FocusRoot => app.focus_root_node(),
        AppCommand::RotateLayout => app.rotate_direction(),
        AppCommand::CollapseAll => app.collapse_all(),
        AppCommand::ExpandAll => app.expand_all(),
        AppCommand::FormatDoc => app.format_document(true),
        AppCommand::MinifyDoc => app.format_document(false),
        AppCommand::ConvertJson => app.convert_format(FileFormat::Json),
        AppCommand::ConvertYaml => app.convert_format(FileFormat::Yaml),
        AppCommand::ConvertXml => app.convert_format(FileFormat::Xml),
        AppCommand::ConvertCsv => app.convert_format(FileFormat::Csv),
        AppCommand::OpenJq => {
            app.refresh_tool_previews();
            app.active_modal = Some(ActiveModal::Jq);
        }
        AppCommand::OpenJsonPath => {
            app.refresh_tool_previews();
            app.active_modal = Some(ActiveModal::JsonPath);
        }
        AppCommand::OpenSchema => app.active_modal = Some(ActiveModal::JsonSchema),
        AppCommand::OpenTypeGen => {
            app.refresh_tool_previews();
            app.active_modal = Some(ActiveModal::TypeGen);
        }
        AppCommand::ToggleTheme => app.dark_mode = !app.dark_mode,
        AppCommand::ToggleReducedMotion => {
            app.reduced_motion = !app.reduced_motion;
            app.show_toast(
                if app.reduced_motion {
                    "Reduced motion enabled"
                } else {
                    "Reduced motion disabled"
                },
                false,
            );
        }
        AppCommand::OpenWelcome => app.intro.trigger(),
        AppCommand::LoadSample => {
            app.set_document(default_sample_json(), FileFormat::Json, true);
            app.show_toast("Loaded sample catalog data", false);
        }
        AppCommand::OpenInFullEditor => platform::notify_host_open_editor(),
    }
}

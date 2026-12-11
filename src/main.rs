#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
struct CliOptions {
    screenshot_path: Option<std::path::PathBuf>,
    dark_mode: bool,
    show_welcome: bool,
    width: f32,
    height: f32,
    view_tree: bool,
    open_inspector: bool,
    open_palette: bool,
    open_search: bool,
    open_prefs: bool,
    modal_name: Option<String>,
    profile_name: String,
    load_empty: bool,
    load_invalid: bool,
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_size_pair(raw: &str) -> Option<(f32, f32)> {
    let (w, h) = raw.split_once('x').or_else(|| raw.split_once('X'))?;
    let wf: f32 = w.trim().parse().ok()?;
    let hf: f32 = h.trim().parse().ok()?;
    Some((wf.clamp(360.0, 3840.0), hf.clamp(320.0, 2160.0)))
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_cli_options() -> CliOptions {
    let mut opts = CliOptions {
        screenshot_path: None,
        dark_mode: true,
        show_welcome: false,
        width: 1280.0,
        height: 800.0,
        view_tree: false,
        open_inspector: false,
        open_palette: false,
        open_search: false,
        open_prefs: false,
        modal_name: None,
        profile_name: "desktop".to_string(),
        load_empty: false,
        load_invalid: false,
    };
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let s = arg.to_string_lossy();
        if s == "--screenshot" {
            opts.screenshot_path = args.next().map(std::path::PathBuf::from);
        } else if let Some(rest) = s.strip_prefix("--screenshot=") {
            if !rest.is_empty() {
                opts.screenshot_path = Some(std::path::PathBuf::from(rest));
            }
        } else if s == "--theme" {
            if let Some(val) = args.next() {
                if val.to_string_lossy().eq_ignore_ascii_case("light") {
                    opts.dark_mode = false;
                }
            }
        } else if let Some(rest) = s.strip_prefix("--theme=") {
            if rest.eq_ignore_ascii_case("light") {
                opts.dark_mode = false;
            }
        } else if s == "--size" {
            if let Some(val) = args.next() {
                if let Some((w, h)) = parse_size_pair(&val.to_string_lossy()) {
                    opts.width = w;
                    opts.height = h;
                }
            }
        } else if let Some(rest) = s.strip_prefix("--size=") {
            if let Some((w, h)) = parse_size_pair(rest) {
                opts.width = w;
                opts.height = h;
            }
        } else if s == "--view" {
            if let Some(val) = args.next() {
                opts.view_tree = val.to_string_lossy().eq_ignore_ascii_case("tree");
            }
        } else if let Some(rest) = s.strip_prefix("--view=") {
            opts.view_tree = rest.eq_ignore_ascii_case("tree");
        } else if s == "--modal" {
            opts.modal_name = args.next().map(|v| v.to_string_lossy().to_string());
        } else if let Some(rest) = s.strip_prefix("--modal=") {
            opts.modal_name = Some(rest.to_string());
        } else if s == "--profile" {
            if let Some(val) = args.next() {
                opts.profile_name = val.to_string_lossy().to_string();
            }
        } else if let Some(rest) = s.strip_prefix("--profile=") {
            opts.profile_name = rest.to_string();
        } else if s == "--welcome" {
            opts.show_welcome = true;
        } else if s == "--inspector" {
            opts.open_inspector = true;
        } else if s == "--palette" {
            opts.open_palette = true;
        } else if s == "--search" {
            opts.open_search = true;
        } else if s == "--prefs" {
            opts.open_prefs = true;
        } else if s == "--empty" {
            opts.load_empty = true;
        } else if s == "--invalid" {
            opts.load_invalid = true;
        }
    }
    opts
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    use eframe::egui;
    use rs_json_visualize_core::{
        app::{ActiveModal, HostProfile, JsonGraphApp, ViewMode},
        formats::FileFormat,
        theme,
    };

    let cli = parse_cli_options();
    let is_screenshot = cli.screenshot_path.is_some();

    let profile = match cli.profile_name.to_ascii_lowercase().as_str() {
        "chrome_viewer" | "chrome-viewer" => HostProfile::ChromeViewer,
        "vscode" | "vscode_preview" => HostProfile::VsCodePreview,
        "widget" => HostProfile::EmbeddedWidget,
        _ => HostProfile::DesktopEditor,
    };

    let min_w = if profile.has_source_editor() {
        640.0
    } else {
        320.0
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RS JSON Visualize")
        .with_inner_size([cli.width, cli.height])
        .with_min_inner_size([min_w, 420.0]);

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[cfg(target_os = "macos")]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = if is_screenshot {
        Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }))
    } else {
        None
    };

    #[cfg(not(target_os = "macos"))]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = None;

    let options = eframe::NativeOptions {
        viewport,
        event_loop_builder,
        ..Default::default()
    };

    eframe::run_native(
        "rs-json-visualize",
        options,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            let defer = cli.load_empty || cli.load_invalid;
            let mut app = JsonGraphApp::new_with_profile(
                profile,
                cli.screenshot_path,
                None,
                cli.dark_mode,
                cli.show_welcome,
                defer,
            );
            if cli.view_tree {
                app.view_mode = ViewMode::Tree;
            }
            if cli.open_inspector {
                app.select_node(Some(1), true);
            }
            if cli.open_palette {
                app.command_palette_open = true;
            }
            if cli.open_search {
                app.search_open = true;
                app.search_query = "calories".to_string();
                app.recompute_search_matches(false);
            }
            if cli.open_prefs {
                app.preferences_open = true;
            }
            if cli.load_empty {
                app.set_document(String::new(), FileFormat::Json, false);
            } else if cli.load_invalid {
                app.set_document("{ \"broken\": [1, 2".to_string(), FileFormat::Json, false);
            }
            if let Some(m) = cli.modal_name.as_deref() {
                match m.to_ascii_lowercase().as_str() {
                    "import" => app.active_modal = Some(ActiveModal::Import),
                    "export" => app.active_modal = Some(ActiveModal::Export),
                    "jq" => {
                        app.active_modal = Some(ActiveModal::Jq);
                        app.refresh_tool_previews();
                    }
                    "jsonpath" => {
                        app.active_modal = Some(ActiveModal::JsonPath);
                        app.refresh_tool_previews();
                    }
                    "schema" => app.active_modal = Some(ActiveModal::JsonSchema),
                    "typegen" => {
                        app.active_modal = Some(ActiveModal::TypeGen);
                        app.refresh_tool_previews();
                    }
                    _ => {}
                }
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}

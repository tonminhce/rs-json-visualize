#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
struct CliOptions {
    screenshot_path: Option<std::path::PathBuf>,
    dark_mode: bool,
    show_welcome: bool,
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_cli_options() -> CliOptions {
    let mut screenshot_path = None;
    let mut dark_mode = true;
    let mut show_welcome = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let s = arg.to_string_lossy();
        if s == "--screenshot" {
            screenshot_path = args.next().map(std::path::PathBuf::from);
        } else if let Some(rest) = s.strip_prefix("--screenshot=") {
            if !rest.is_empty() {
                screenshot_path = Some(std::path::PathBuf::from(rest));
            }
        } else if s == "--theme" {
            if let Some(val) = args.next() {
                if val.to_string_lossy().eq_ignore_ascii_case("light") {
                    dark_mode = false;
                }
            }
        } else if let Some(rest) = s.strip_prefix("--theme=") {
            if rest.eq_ignore_ascii_case("light") {
                dark_mode = false;
            }
        } else if s == "--welcome" {
            show_welcome = true;
        }
    }
    CliOptions {
        screenshot_path,
        dark_mode,
        show_welcome,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    use eframe::egui;
    use rs_json_visualize_core::{
        app::{AppMode, JsonGraphApp},
        theme,
    };

    let cli = parse_cli_options();
    let is_screenshot = cli.screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RS JSON Visualize")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([720.0, 480.0]);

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
            Ok(Box::new(JsonGraphApp::new_with_options(
                AppMode::Editor,
                cli.screenshot_path,
                None,
                cli.dark_mode,
                cli.show_welcome,
            )))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}

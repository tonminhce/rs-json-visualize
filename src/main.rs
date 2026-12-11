#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn parse_screenshot_arg() -> Option<std::path::PathBuf> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let s = arg.to_string_lossy();
        if s == "--screenshot" {
            return args.next().map(std::path::PathBuf::from);
        }
        if let Some(rest) = s.strip_prefix("--screenshot=") {
            if !rest.is_empty() {
                return Some(std::path::PathBuf::from(rest));
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    use eframe::egui;
    use rs_json_visualize_core::app::JsonGraphApp;

    let screenshot_path = parse_screenshot_arg();
    let is_screenshot = screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("rs-json-visualize")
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
        Box::new(move |_cc| Ok(Box::new(JsonGraphApp::new(screenshot_path)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}

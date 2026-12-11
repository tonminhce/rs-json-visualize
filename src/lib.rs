pub mod app;
pub mod commands;
pub mod export;
pub mod formats;
pub mod graph;
pub mod motion;
pub mod platform;
pub mod theme;
pub mod tools;
pub mod ui;

#[cfg(target_arch = "wasm32")]
mod web_entry {
    use crate::app::{HostProfile, JsonGraphApp, ViewMode};
    use crate::formats::FileFormat;
    use crate::graph::LayoutDirection;
    use crate::platform::{HostDocumentUpdate, HostInboundMessage, HostPreferencesUpdate};
    use js_sys::{Function, Object, Reflect};
    use std::sync::mpsc;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;
    use web_sys::{HtmlCanvasElement, MessageEvent};

    fn parse_direction(s: &str) -> Option<LayoutDirection> {
        match s.trim().to_ascii_uppercase().as_str() {
            "RIGHT" | "LR" => Some(LayoutDirection::Right),
            "DOWN" | "TB" => Some(LayoutDirection::Down),
            "LEFT" | "RL" => Some(LayoutDirection::Left),
            "UP" | "BT" => Some(LayoutDirection::Up),
            _ => None,
        }
    }

    fn parse_theme(s: &str) -> Option<bool> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        }
    }

    fn parse_view_mode(s: &str) -> Option<ViewMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tree" => Some(ViewMode::Tree),
            "graph" => Some(ViewMode::Graph),
            _ => None,
        }
    }

    struct QueryBootConfig {
        doc_update: Option<HostDocumentUpdate>,
        defer_sample: bool,
        initial_dark: bool,
    }

    fn parse_query_config(search: &str, profile: HostProfile) -> QueryBootConfig {
        let mut cfg = QueryBootConfig {
            doc_update: None,
            defer_sample: matches!(
                profile,
                HostProfile::ChromeViewer | HostProfile::VsCodePreview
            ),
            initial_dark: true,
        };
        let Some(query) = search.strip_prefix('?') else {
            return cfg;
        };
        if query.is_empty() {
            return cfg;
        }

        let mut text = None;
        let mut format = None;
        let mut dark_mode = None;
        let mut direction = None;
        let allow_url_payload = matches!(
            profile,
            HostProfile::WebEditor | HostProfile::EmbeddedWidget
        );

        for pair in query.split('&') {
            let Some((k, v)) = pair.split_once('=') else {
                continue;
            };
            let decoded = js_sys::decode_uri_component(&v.replace('+', " "))
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_else(|| v.to_string());
            match k {
                "json" | "data" if allow_url_payload => text = Some(decoded),
                "format" => format = FileFormat::from_extension(&decoded),
                "theme" => {
                    dark_mode = parse_theme(&decoded);
                    if let Some(d) = dark_mode {
                        cfg.initial_dark = d;
                    }
                }
                "direction" => direction = parse_direction(&decoded),
                "handoff" if !decoded.is_empty() => {
                    cfg.defer_sample = true;
                }
                "defer" if decoded == "1" || decoded == "true" => {
                    cfg.defer_sample = true;
                }
                _ => {}
            }
        }

        if text.is_some() || format.is_some() || dark_mode.is_some() || direction.is_some() {
            cfg.doc_update = Some(HostDocumentUpdate {
                text,
                format,
                dark_mode,
                direction,
                auto_collapse_threshold: None,
                fit_view: true,
                revision: None,
            });
        }
        cfg
    }

    fn get_str(obj: &JsValue, key: &str) -> Option<String> {
        Reflect::get(obj, &JsValue::from_str(key))
            .ok()
            .and_then(|v| v.as_string())
    }

    fn get_bool(obj: &JsValue, key: &str) -> Option<bool> {
        Reflect::get(obj, &JsValue::from_str(key))
            .ok()
            .and_then(|v| v.as_bool())
    }

    fn get_f64(obj: &JsValue, key: &str) -> Option<f64> {
        Reflect::get(obj, &JsValue::from_str(key))
            .ok()
            .and_then(|v| v.as_f64())
    }

    fn parse_preferences_payload(data: &JsValue) -> HostPreferencesUpdate {
        let src = match Reflect::get(data, &JsValue::from_str("preferences")) {
            Ok(p) if p.is_object() && !p.is_null() => p,
            _ => data.clone(),
        };
        let dark_mode = get_str(&src, "theme").and_then(|s| parse_theme(&s));
        let direction = get_str(&src, "direction")
            .or_else(|| get_str(&src, "layoutDirection"))
            .and_then(|s| parse_direction(&s));
        let auto_collapse_threshold =
            get_f64(&src, "autoCollapseThreshold").map(|n| n.max(0.0) as usize);
        let show_minimap = get_bool(&src, "showMinimap");
        let zoom_on_scroll = get_bool(&src, "zoomOnScroll");
        let reduced_motion = get_bool(&src, "reducedMotion");
        let ui_font_size = get_f64(&src, "uiFontSize").map(|n| n as f32);
        let code_font_size = get_f64(&src, "codeFontSize").map(|n| n as f32);
        let large_doc_auto_collapse = get_bool(&src, "largeDocAutoCollapse");

        HostPreferencesUpdate {
            dark_mode,
            direction,
            auto_collapse_threshold,
            show_minimap,
            zoom_on_scroll,
            reduced_motion,
            ui_font_size,
            code_font_size,
            large_doc_auto_collapse,
        }
    }

    fn parse_message_inbound(data: &JsValue) -> Option<HostInboundMessage> {
        if !data.is_object() || data.is_null() {
            return None;
        }
        let msg_type = get_str(data, "type");

        if let Some(t) = &msg_type {
            if !t.starts_with("rs-json-visualize:") {
                return None;
            }
            match t.as_str() {
                "rs-json-visualize:load" => {}
                "rs-json-visualize:preferences" => {
                    return Some(HostInboundMessage::Preferences(parse_preferences_payload(
                        data,
                    )));
                }
                "rs-json-visualize:viewMode" => {
                    let mode = get_str(data, "mode").and_then(|s| parse_view_mode(&s))?;
                    return Some(HostInboundMessage::ViewMode(mode));
                }
                "rs-json-visualize:visibility" => {
                    let visible = get_bool(data, "visible")?;
                    return Some(HostInboundMessage::Visibility(visible));
                }
                "rs-json-visualize:action" => {
                    let action = get_str(data, "action")?;
                    return Some(HostInboundMessage::Action(action));
                }
                _ => return None,
            }
        }

        let text = get_str(data, "json").or_else(|| get_str(data, "text"));
        let format = get_str(data, "format").and_then(|f| FileFormat::from_extension(&f));
        let mut dark_mode = get_str(data, "theme").and_then(|s| parse_theme(&s));
        let mut direction = get_str(data, "direction").and_then(|s| parse_direction(&s));

        // Support nested `options: { theme, direction }` compatible with embed widgets
        if let Ok(opts) = Reflect::get(data, &JsValue::from_str("options")) {
            if opts.is_object() && !opts.is_null() {
                if dark_mode.is_none() {
                    dark_mode = get_str(&opts, "theme").and_then(|s| parse_theme(&s));
                }
                if direction.is_none() {
                    direction = get_str(&opts, "direction").and_then(|s| parse_direction(&s));
                }
            }
        }

        let auto_collapse_threshold =
            get_f64(data, "autoCollapseThreshold").map(|n| n.max(0.0) as usize);
        let fit_view = get_bool(data, "fitView").unwrap_or(true);
        let revision = get_f64(data, "revision").map(|n| n.max(0.0) as u64);

        if text.is_some()
            || dark_mode.is_some()
            || direction.is_some()
            || auto_collapse_threshold.is_some()
        {
            Some(HostInboundMessage::Load(HostDocumentUpdate {
                text,
                format,
                dark_mode,
                direction,
                auto_collapse_threshold,
                fit_view,
                revision,
            }))
        } else {
            None
        }
    }

    fn validate_message_with_host_hook(window: &web_sys::Window, ev: &MessageEvent) -> bool {
        if let Ok(hook) = Reflect::get(
            window.as_ref(),
            &JsValue::from_str("__RS_JSON_VALIDATE_MESSAGE__"),
        ) {
            if let Some(func) = hook.dyn_ref::<Function>() {
                return func
                    .call1(window, ev.as_ref())
                    .ok()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
            }
        }
        true
    }

    #[wasm_bindgen]
    pub async fn start_web_app(canvas_id: String, mode: String) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("No window"))?;
        let document = window
            .document()
            .ok_or_else(|| JsValue::from_str("No document"))?;
        let canvas_el = document
            .get_element_by_id(&canvas_id)
            .ok_or_else(|| JsValue::from_str("Canvas element not found"))?;
        let canvas: HtmlCanvasElement = canvas_el
            .dyn_into()
            .map_err(|_| JsValue::from_str("Target element is not a <canvas>"))?;

        let host_profile = match mode.trim().to_ascii_lowercase().as_str() {
            "chrome_viewer" | "chrome-viewer" => HostProfile::ChromeViewer,
            "chrome_editor" | "chrome-editor" => HostProfile::ChromeFullEditor,
            "vscode_preview" | "vscode-preview" => HostProfile::VsCodePreview,
            "widget" | "embed" => HostProfile::EmbeddedWidget,
            _ => HostProfile::WebEditor,
        };

        let query_cfg = window
            .location()
            .search()
            .ok()
            .map(|s| parse_query_config(&s, host_profile))
            .unwrap_or(QueryBootConfig {
                doc_update: None,
                defer_sample: matches!(
                    host_profile,
                    HostProfile::ChromeViewer | HostProfile::VsCodePreview
                ),
                initial_dark: true,
            });

        let (tx, rx) = mpsc::channel::<HostInboundMessage>();
        if let Some(upd) = query_cfg.doc_update {
            let _ = tx.send(HostInboundMessage::Load(upd));
        }

        let initial_dark = query_cfg.initial_dark;
        let defer_initial = query_cfg.defer_sample;

        let web_options = eframe::WebOptions::default();
        let runner = eframe::WebRunner::new();

        runner
            .start(
                canvas,
                web_options,
                Box::new(move |cc| {
                    crate::theme::install_fonts(&cc.egui_ctx);
                    let ctx_for_msg = cc.egui_ctx.clone();
                    let tx_for_msg = tx.clone();

                    if let Some(win) = web_sys::window() {
                        let win_clone = win.clone();
                        let on_message =
                            Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
                                if !validate_message_with_host_hook(&win_clone, &ev) {
                                    return;
                                }
                                if let Some(msg) = parse_message_inbound(&ev.data()) {
                                    let _ = tx_for_msg.send(msg);
                                    ctx_for_msg.request_repaint();
                                }
                            });
                        let _ = win.add_event_listener_with_callback(
                            "message",
                            on_message.as_ref().unchecked_ref(),
                        );
                        on_message.forget();

                        if let Ok(hook) =
                            Reflect::get(&win, &JsValue::from_str("__RS_JSON_ON_READY__"))
                        {
                            if let Some(func) = hook.dyn_ref::<Function>() {
                                let _ = func.call0(&win);
                            }
                        }
                        let ready_msg = Object::new();
                        let _ = Reflect::set(
                            &ready_msg,
                            &JsValue::from_str("protocolVersion"),
                            &JsValue::from_f64(2.0),
                        );
                        let _ = Reflect::set(
                            &ready_msg,
                            &JsValue::from_str("type"),
                            &JsValue::from_str("rs-json-visualize:ready"),
                        );
                        if let Ok(hook) =
                            Reflect::get(&win, &JsValue::from_str("__RS_JSON_POST_PARENT__"))
                        {
                            if let Some(func) = hook.dyn_ref::<Function>() {
                                let _ = func.call1(&win, &ready_msg);
                            }
                        } else if let Ok(Some(parent)) = win.parent() {
                            if JsValue::from(&parent) != JsValue::from(&win) {
                                let _ = parent.post_message(&ready_msg, "*");
                            }
                        }
                    }

                    Ok(Box::new(JsonGraphApp::new_web_with_profile(
                        host_profile,
                        initial_dark,
                        defer_initial,
                        rx,
                    )))
                }),
            )
            .await
    }
}

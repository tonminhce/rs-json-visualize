pub mod app;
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
    use crate::app::{AppMode, JsonGraphApp};
    use crate::formats::FileFormat;
    use crate::graph::LayoutDirection;
    use crate::platform::HostDocumentUpdate;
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

    fn parse_query_update(search: &str) -> Option<HostDocumentUpdate> {
        let query = search.strip_prefix('?')?;
        if query.is_empty() {
            return None;
        }
        let mut text = None;
        let mut format = None;
        let mut dark_mode = None;
        let mut direction = None;

        for pair in query.split('&') {
            let Some((k, v)) = pair.split_once('=') else {
                continue;
            };
            let decoded = js_sys::decode_uri_component(&v.replace('+', " "))
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_else(|| v.to_string());
            match k {
                "json" | "data" => text = Some(decoded),
                "format" => format = FileFormat::from_extension(&decoded),
                "theme" => dark_mode = parse_theme(&decoded),
                "direction" => direction = parse_direction(&decoded),
                _ => {}
            }
        }

        if text.is_some() || format.is_some() || dark_mode.is_some() || direction.is_some() {
            Some(HostDocumentUpdate {
                text,
                format,
                dark_mode,
                direction,
                auto_collapse_threshold: None,
                fit_view: true,
            })
        } else {
            None
        }
    }

    fn parse_message_update(data: &JsValue) -> Option<HostDocumentUpdate> {
        if !data.is_object() || data.is_null() {
            return None;
        }
        let msg_type = Reflect::get(data, &JsValue::from_str("type"))
            .ok()
            .and_then(|v| v.as_string());

        if let Some(t) = &msg_type {
            if !t.starts_with("rs-json-visualize:") {
                return None;
            }
            if t != "rs-json-visualize:load" {
                return None;
            }
        }

        let text = Reflect::get(data, &JsValue::from_str("json"))
            .ok()
            .and_then(|v| v.as_string())
            .or_else(|| {
                Reflect::get(data, &JsValue::from_str("text"))
                    .ok()
                    .and_then(|v| v.as_string())
            });

        let format = Reflect::get(data, &JsValue::from_str("format"))
            .ok()
            .and_then(|v| v.as_string())
            .and_then(|f| FileFormat::from_extension(&f));

        let mut dark_mode = Reflect::get(data, &JsValue::from_str("theme"))
            .ok()
            .and_then(|v| v.as_string())
            .and_then(|s| parse_theme(&s));

        let mut direction = Reflect::get(data, &JsValue::from_str("direction"))
            .ok()
            .and_then(|v| v.as_string())
            .and_then(|s| parse_direction(&s));

        // Support nested `options: { theme, direction }` compatible with embed widgets
        if let Ok(opts) = Reflect::get(data, &JsValue::from_str("options")) {
            if opts.is_object() && !opts.is_null() {
                if dark_mode.is_none() {
                    dark_mode = Reflect::get(&opts, &JsValue::from_str("theme"))
                        .ok()
                        .and_then(|v| v.as_string())
                        .and_then(|s| parse_theme(&s));
                }
                if direction.is_none() {
                    direction = Reflect::get(&opts, &JsValue::from_str("direction"))
                        .ok()
                        .and_then(|v| v.as_string())
                        .and_then(|s| parse_direction(&s));
                }
            }
        }

        let auto_collapse_threshold =
            Reflect::get(data, &JsValue::from_str("autoCollapseThreshold"))
                .ok()
                .and_then(|v| v.as_f64())
                .map(|n| n.max(0.0) as usize);

        let fit_view = Reflect::get(data, &JsValue::from_str("fitView"))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        if text.is_some()
            || dark_mode.is_some()
            || direction.is_some()
            || auto_collapse_threshold.is_some()
        {
            Some(HostDocumentUpdate {
                text,
                format,
                dark_mode,
                direction,
                auto_collapse_threshold,
                fit_view,
            })
        } else {
            None
        }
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

        let app_mode = match mode.trim().to_ascii_lowercase().as_str() {
            "widget" | "embed" => AppMode::Widget,
            _ => AppMode::Editor,
        };

        let (tx, rx) = mpsc::channel::<HostDocumentUpdate>();

        if let Ok(search) = window.location().search() {
            if let Some(upd) = parse_query_update(&search) {
                let _ = tx.send(upd);
            }
        }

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
                        let on_message =
                            Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
                                if let Some(upd) = parse_message_update(&ev.data()) {
                                    let _ = tx_for_msg.send(upd);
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
                        if let Ok(Some(parent)) = win.parent() {
                            if JsValue::from(&parent) != JsValue::from(&win) {
                                let ready_msg = Object::new();
                                let _ = Reflect::set(
                                    &ready_msg,
                                    &JsValue::from_str("type"),
                                    &JsValue::from_str("rs-json-visualize:ready"),
                                );
                                let _ = parent.post_message(&ready_msg, "*");
                            }
                        }
                    }

                    Ok(Box::new(JsonGraphApp::new_web(app_mode, rx)))
                }),
            )
            .await
    }
}

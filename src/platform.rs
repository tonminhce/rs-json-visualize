use crate::app::ViewMode;
use crate::formats::FileFormat;
use crate::graph::LayoutDirection;
use eframe::egui;
use std::sync::mpsc;

#[derive(Clone, Debug, Default)]
pub struct HostDocumentUpdate {
    pub text: Option<String>,
    pub format: Option<FileFormat>,
    pub dark_mode: Option<bool>,
    pub direction: Option<LayoutDirection>,
    pub auto_collapse_threshold: Option<usize>,
    pub fit_view: bool,
    pub revision: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct HostPreferencesUpdate {
    pub dark_mode: Option<bool>,
    pub direction: Option<LayoutDirection>,
    pub auto_collapse_threshold: Option<usize>,
    pub show_minimap: Option<bool>,
    pub zoom_on_scroll: Option<bool>,
    pub reduced_motion: Option<bool>,
    pub ui_font_size: Option<f32>,
    pub code_font_size: Option<f32>,
    pub large_doc_auto_collapse: Option<bool>,
}

#[derive(Clone, Debug)]
pub enum HostInboundMessage {
    Load(HostDocumentUpdate),
    Preferences(HostPreferencesUpdate),
    ViewMode(ViewMode),
    Visibility(bool),
    Action(String),
}

#[derive(Clone, Debug)]
pub struct DocumentReadyReport {
    pub revision: u64,
    pub valid: bool,
    pub node_count: usize,
    pub edge_count: usize,
    pub visible_nodes: usize,
    pub layout_ms: f32,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ImportedLocalFile {
    pub filename: String,
    pub content: String,
}

pub fn toggle_fullscreen(ctx: &egui::Context, fullscreen: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen));
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = ctx;
        let _ = wasm_impl::set_browser_fullscreen(fullscreen);
    }
}

pub fn notify_host_escape() {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_impl::post_simple_event("rs-json-visualize:escape");
    }
}

pub fn notify_host_open_editor() {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_impl::post_simple_event("rs-json-visualize:openEditor");
    }
}

pub fn notify_host_view_mode(mode: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_impl::post_view_mode(mode);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = mode;
    }
}

pub fn notify_host_document_ready(report: &DocumentReadyReport) {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_impl::post_document_ready(report);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = report;
    }
}

pub fn notify_host_error(code: &str, message: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_impl::post_host_error(code, message);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (code, message);
    }
}

pub fn save_text_file(
    suggested_name: &str,
    filter_label: &str,
    ext: &str,
    content: &str,
) -> Result<Option<String>, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(suggested_name)
            .add_filter(filter_label, &[ext])
            .save_file()
        {
            std::fs::write(&path, content).map_err(|e| format!("Save failed: {e}"))?;
            let display = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(suggested_name);
            return Ok(Some(format!("Saved {display}")));
        }
        Ok(None)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (filter_label, ext);
        let msg = wasm_impl::save_bytes_via_host_or_download(
            suggested_name,
            content.as_bytes(),
            "text/plain;charset=utf-8",
        )?;
        Ok(Some(msg))
    }
}

#[cfg(target_arch = "wasm32")]
pub fn download_binary_file(
    suggested_name: &str,
    bytes: &[u8],
    mime: &str,
) -> Result<String, String> {
    wasm_impl::save_bytes_via_host_or_download(suggested_name, bytes, mime)
}

#[cfg(target_arch = "wasm32")]
pub fn copy_png_or_download_web(suggested_name: &str, bytes: &[u8]) -> Result<String, String> {
    wasm_impl::copy_png_via_host_or_download(suggested_name, bytes)
}

pub fn pick_local_file(ctx: egui::Context, tx: mpsc::Sender<Result<ImportedLocalFile, String>>) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Data Files",
                &["json", "jsonc", "yaml", "yml", "xml", "csv"],
            )
            .pick_file()
        {
            let filename = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("imported.json")
                .to_string();
            let res = std::fs::read_to_string(&path)
                .map(|content| ImportedLocalFile { filename, content })
                .map_err(|err| format!("Failed to read file: {err}"));
            let _ = tx.send(res);
            ctx.request_repaint();
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm_impl::open_web_file_picker(ctx, tx);
    }
}

pub fn fetch_url(
    url: String,
    ctx: egui::Context,
    tx: mpsc::Sender<Result<(String, Option<FileFormat>), String>>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::spawn(move || {
            let agent = ureq::Agent::config_builder()
                .tls_config(
                    ureq::tls::TlsConfig::builder()
                        .provider(ureq::tls::TlsProvider::NativeTls)
                        .build(),
                )
                .build()
                .new_agent();
            let res = agent
                .get(&url)
                .call()
                .map_err(|e| format!("Network request failed: {e}"))
                .and_then(|mut resp| {
                    resp.body_mut()
                        .read_to_string()
                        .map_err(|e| format!("Failed reading response body: {e}"))
                })
                .map(|body| {
                    let ext_fmt = infer_format_from_url(&url);
                    (body, ext_fmt)
                });
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm_impl::fetch_url_wasm(url, ctx, tx);
    }
}

fn infer_format_from_url(url: &str) -> Option<FileFormat> {
    url.split('?')
        .next()
        .and_then(|u| u.rsplit('.').next())
        .and_then(FileFormat::from_extension)
}

#[cfg(target_arch = "wasm32")]
mod wasm_impl {
    use super::{infer_format_from_url, DocumentReadyReport, ImportedLocalFile};
    use crate::formats::FileFormat;
    use eframe::egui;
    use js_sys::{Array, Function, Object, Reflect, Uint8Array};
    use std::sync::mpsc;
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        Blob, BlobPropertyBag, FileReader, HtmlAnchorElement, HtmlInputElement, RequestInit,
        RequestMode, Response, Url,
    };

    fn js_err(err: JsValue) -> String {
        err.as_string()
            .or_else(|| {
                Reflect::get(&err, &JsValue::from_str("message"))
                    .ok()
                    .and_then(|v| v.as_string())
            })
            .unwrap_or_else(|| format!("{err:?}"))
    }

    fn post_to_host_parent(msg: &Object) {
        let Some(window) = web_sys::window() else {
            return;
        };
        if let Ok(hook) = Reflect::get(&window, &JsValue::from_str("__RS_JSON_POST_PARENT__")) {
            if let Some(func) = hook.dyn_ref::<Function>() {
                let _ = func.call1(&window, msg);
                return;
            }
        }
        let Ok(Some(parent)) = window.parent() else {
            return;
        };
        if JsValue::from(&parent) == JsValue::from(&window) {
            return;
        }
        let target_origin = resolve_parent_origin(&window).unwrap_or_else(|| "*".to_string());
        let _ = parent.post_message(msg, &target_origin);
    }

    fn resolve_parent_origin(window: &web_sys::Window) -> Option<String> {
        let doc = window.document()?;
        let ref_val = Reflect::get(doc.as_ref(), &JsValue::from_str("referrer")).ok()?;
        let referrer = ref_val.as_string()?;
        if referrer.is_empty() {
            return None;
        }
        let parsed = Url::new(&referrer).ok()?;
        let origin = parsed.origin();
        if origin.is_empty() || origin == "null" {
            None
        } else {
            Some(origin)
        }
    }

    pub fn post_simple_event(event_type: &str) {
        let msg = Object::new();
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("protocolVersion"),
            &JsValue::from_f64(2.0),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("type"),
            &JsValue::from_str(event_type),
        );
        post_to_host_parent(&msg);
    }

    pub fn post_view_mode(mode: &str) {
        let msg = Object::new();
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("protocolVersion"),
            &JsValue::from_f64(2.0),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("type"),
            &JsValue::from_str("rs-json-visualize:viewModeChanged"),
        );
        let _ = Reflect::set(&msg, &JsValue::from_str("mode"), &JsValue::from_str(mode));
        post_to_host_parent(&msg);
    }

    pub fn post_document_ready(report: &DocumentReadyReport) {
        let msg = Object::new();
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("protocolVersion"),
            &JsValue::from_f64(2.0),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("type"),
            &JsValue::from_str("rs-json-visualize:documentReady"),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("revision"),
            &JsValue::from_f64(report.revision as f64),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("valid"),
            &JsValue::from_bool(report.valid),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("nodeCount"),
            &JsValue::from_f64(report.node_count as f64),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("edgeCount"),
            &JsValue::from_f64(report.edge_count as f64),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("visibleNodes"),
            &JsValue::from_f64(report.visible_nodes as f64),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("layoutMs"),
            &JsValue::from_f64(report.layout_ms as f64),
        );
        if let Some(err) = &report.error {
            let _ = Reflect::set(&msg, &JsValue::from_str("error"), &JsValue::from_str(err));
        }

        if let Some(window) = web_sys::window() {
            if let Ok(hook) =
                Reflect::get(&window, &JsValue::from_str("__RS_JSON_ON_DOCUMENT_READY__"))
            {
                if let Some(func) = hook.dyn_ref::<Function>() {
                    let _ = func.call1(&window, &msg);
                }
            }
        }
        post_to_host_parent(&msg);
    }

    pub fn post_host_error(code: &str, message: &str) {
        let msg = Object::new();
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("protocolVersion"),
            &JsValue::from_f64(2.0),
        );
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("type"),
            &JsValue::from_str("rs-json-visualize:viewerError"),
        );
        let _ = Reflect::set(&msg, &JsValue::from_str("code"), &JsValue::from_str(code));
        let _ = Reflect::set(
            &msg,
            &JsValue::from_str("message"),
            &JsValue::from_str(message),
        );
        post_to_host_parent(&msg);
    }

    pub fn set_browser_fullscreen(fullscreen: bool) -> Result<(), String> {
        let window = web_sys::window().ok_or("No browser window")?;
        let document = window.document().ok_or("No document")?;
        if fullscreen {
            if let Some(el) = document.document_element() {
                let _ = el.request_fullscreen();
            }
        } else {
            document.exit_fullscreen();
        }
        Ok(())
    }

    pub fn save_bytes_via_host_or_download(
        filename: &str,
        bytes: &[u8],
        mime: &str,
    ) -> Result<String, String> {
        let window = web_sys::window().ok_or("No browser window")?;
        if let Ok(hook) = Reflect::get(&window, &JsValue::from_str("__RS_JSON_SAVE_FILE__")) {
            if let Some(func) = hook.dyn_ref::<Function>() {
                let u8arr = Uint8Array::from(bytes);
                func.call3(
                    &window,
                    &JsValue::from_str(filename),
                    u8arr.as_ref(),
                    &JsValue::from_str(mime),
                )
                .map_err(js_err)?;
                return Ok(format!("Saved {filename}"));
            }
        }

        trigger_blob_download(filename, bytes, mime)?;
        Ok(format!("Downloaded {filename}"))
    }

    pub fn copy_png_via_host_or_download(filename: &str, bytes: &[u8]) -> Result<String, String> {
        let window = web_sys::window().ok_or("No browser window")?;
        if let Ok(hook) = Reflect::get(&window, &JsValue::from_str("__RS_JSON_COPY_PNG__")) {
            if let Some(func) = hook.dyn_ref::<Function>() {
                let u8arr = Uint8Array::from(bytes);
                let _ = func.call2(&window, &JsValue::from_str(filename), u8arr.as_ref());
                return Ok("Copied graph image to clipboard (or downloaded fallback)".to_string());
            }
        }

        trigger_blob_download(filename, bytes, "image/png")?;
        Ok(format!("Downloaded {filename}"))
    }

    fn trigger_blob_download(filename: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
        let window = web_sys::window().ok_or("No browser window")?;
        let document = window.document().ok_or("No document")?;
        let u8arr = Uint8Array::from(bytes);
        let parts = Array::new();
        parts.push(u8arr.as_ref());

        let bag = BlobPropertyBag::new();
        bag.set_type(mime);
        let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &bag).map_err(js_err)?;
        let url = Url::create_object_url_with_blob(&blob).map_err(js_err)?;

        let el = document.create_element("a").map_err(js_err)?;
        let anchor: HtmlAnchorElement = el.dyn_into().map_err(|_| "Not an anchor element")?;
        anchor.set_href(&url);
        anchor.set_download(filename);
        if let Some(body) = document.body() {
            let _ = body.append_child(&anchor);
            anchor.click();
            let _ = body.remove_child(&anchor);
        } else {
            anchor.click();
        }
        let _ = Url::revoke_object_url(&url);
        Ok(())
    }

    pub fn open_web_file_picker(
        ctx: egui::Context,
        tx: mpsc::Sender<Result<ImportedLocalFile, String>>,
    ) {
        let Some(window) = web_sys::window() else {
            let _ = tx.send(Err("No browser window".to_string()));
            return;
        };
        let Some(document) = window.document() else {
            let _ = tx.send(Err("No browser document".to_string()));
            return;
        };
        let Ok(el) = document.create_element("input") else {
            return;
        };
        let Ok(input) = el.dyn_into::<HtmlInputElement>() else {
            return;
        };
        input.set_type("file");
        input.set_accept(".json,.jsonc,.yaml,.yml,.xml,.csv,.txt");

        let input_clone = input.clone();
        let onchange = Closure::<dyn FnMut(web_sys::Event)>::new(move |_ev: web_sys::Event| {
            let Some(files) = input_clone.files() else {
                return;
            };
            let Some(file) = files.get(0) else {
                return;
            };
            let filename = file.name();
            let Ok(reader) = FileReader::new() else {
                return;
            };
            let reader_clone = reader.clone();
            let tx_inner = tx.clone();
            let ctx_inner = ctx.clone();
            let fname_inner = filename.clone();

            let onload = Closure::<dyn FnMut(web_sys::Event)>::new(move |_ev: web_sys::Event| {
                let res = reader_clone
                    .result()
                    .ok()
                    .and_then(|v| v.as_string())
                    .map(|content| ImportedLocalFile {
                        filename: fname_inner.clone(),
                        content,
                    })
                    .ok_or_else(|| "Unable to read selected file as UTF-8 text".to_string());
                let _ = tx_inner.send(res);
                ctx_inner.request_repaint();
            });
            reader.set_onload(Some(onload.as_ref().unchecked_ref()));
            onload.forget();
            let _ = reader.read_as_text(&file);
        });

        input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
        onchange.forget();
        input.click();
    }

    pub fn fetch_url_wasm(
        url: String,
        ctx: egui::Context,
        tx: mpsc::Sender<Result<(String, Option<FileFormat>), String>>,
    ) {
        wasm_bindgen_futures::spawn_local(async move {
            let res = fetch_url_async(&url).await;
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    async fn fetch_url_async(url: &str) -> Result<(String, Option<FileFormat>), String> {
        let window = web_sys::window().ok_or("No browser window")?;
        let opts = RequestInit::new();
        opts.set_method("GET");
        opts.set_mode(RequestMode::Cors);

        let resp_val = JsFuture::from(window.fetch_with_str_and_init(url, &opts))
            .await
            .map_err(|e| format!("Network request failed: {}", js_err(e)))?;
        let resp: Response = resp_val
            .dyn_into()
            .map_err(|_| "Unexpected fetch response type".to_string())?;
        if !resp.ok() {
            return Err(format!("HTTP error {}", resp.status()));
        }
        let text_promise = resp.text().map_err(js_err)?;
        let text_val = JsFuture::from(text_promise).await.map_err(js_err)?;
        let body = text_val
            .as_string()
            .ok_or_else(|| "Response was not UTF-8 text".to_string())?;
        Ok((body, infer_format_from_url(url)))
    }
}

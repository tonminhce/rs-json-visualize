import init, { start_web_app } from "../wasm/rs_json_visualize.js";

function checkWebGl2Support() {
  try {
    const testCanvas = document.createElement("canvas");
    const gl =
      testCanvas.getContext("webgl2", { failIfMajorPerformanceCaveat: false }) ||
      testCanvas.getContext("webgl");
    if (!gl) return false;
    const ext = gl.getExtension("WEBGL_lose_context");
    if (ext) ext.loseContext();
    return true;
  } catch (_) {
    return false;
  }
}

export function applyDocumentTheme(theme) {
  document.documentElement.dataset.theme = theme === "light" ? "light" : "dark";
}

export async function mountExtensionWasmSurface({
  profile,
  canvasId = "rs_json_canvas",
  onAfterWasmStart,
  enableRawFallback = false,
}) {
  const loader = document.getElementById("rs_json_loader");
  const statusEl = document.getElementById("rs_json_status");
  const errorBox = document.getElementById("rs_json_error");
  const errorMsg = document.getElementById("rs_json_error_msg");
  const retryBtn = document.getElementById("rs_json_retry_btn");
  const rawBtn = document.getElementById("rs_json_raw_btn");

  let hostTimeoutId = null;

  const clearHostTimeout = () => {
    if (hostTimeoutId !== null) {
      clearTimeout(hostTimeoutId);
      hostTimeoutId = null;
    }
  };

  const setStatus = (msg) => {
    if (statusEl) statusEl.textContent = msg;
  };

  const hideLoader = () => {
    clearHostTimeout();
    if (loader) loader.classList.add("hidden");
  };

  const showError = (err) => {
    clearHostTimeout();
    if (loader) loader.classList.remove("hidden");
    setStatus("Renderer initialization issue");
    if (errorBox) errorBox.hidden = false;
    if (errorMsg) {
      errorMsg.textContent = String(err && err.message ? err.message : err);
    }
    if (rawBtn) {
      rawBtn.hidden = !enableRawFallback;
    }
  };

  if (retryBtn) {
    retryBtn.addEventListener("click", () => location.reload());
  }
  if (rawBtn) {
    rawBtn.addEventListener("click", () => {
      if (typeof window.__RS_JSON_POST_PARENT__ === "function") {
        window.__RS_JSON_POST_PARENT__({
          protocolVersion: 2,
          type: "rs-json-visualize:escape",
        });
      }
    });
  }

  window.__RS_JSON_COPY_PNG__ = async function copyPngOrFallback(filename, bytes) {
    const blob = new Blob([bytes], { type: "image/png" });
    if (navigator.clipboard && typeof ClipboardItem !== "undefined") {
      try {
        await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
        return;
      } catch (_) {
        // Fallback to download when clipboard permissions restrict image writes.
      }
    }
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  };

  const settings = await window.RsJsonSettings.loadSettings();
  applyDocumentTheme(window.RsJsonSettings.resolveTheme(settings));

  const pushPreferences = (nextSettings) => {
    applyDocumentTheme(window.RsJsonSettings.resolveTheme(nextSettings));
    window.postMessage(
      {
        protocolVersion: 2,
        type: "rs-json-visualize:preferences",
        preferences: window.RsJsonSettings.toWasmPreferences(nextSettings),
      },
      location.origin
    );
  };

  if (window.matchMedia) {
    window
      .matchMedia("(prefers-color-scheme: dark)")
      .addEventListener("change", async () => {
        const latest = await window.RsJsonSettings.loadSettings();
        if (latest.appearance === "system") {
          pushPreferences(latest);
        }
      });
  }

  window.RsJsonSettings.subscribeSettings((updated) => {
    pushPreferences(updated);
  });

  if (!checkWebGl2Support()) {
    showError("WebGL / WebGL2 context is unavailable in this browser profile or GPU sandbox.");
    return;
  }

  window.__RS_JSON_ON_READY__ = () => {
    setStatus("Waiting for first document frame...");
    pushPreferences(settings);
    if (enableRawFallback) {
      clearHostTimeout();
      hostTimeoutId = setTimeout(() => {
        showError("Host page did not deliver the JSON payload in time.");
      }, 10000);
    }
  };

  window.__RS_JSON_ON_DOCUMENT_READY__ = () => {
    hideLoader();
  };

  try {
    setStatus("Loading WebAssembly graph engine...");
    await init({
      module_or_path: new URL("../wasm/rs_json_visualize_bg.wasm", import.meta.url),
    });
    await start_web_app(canvasId, profile);
    if (typeof onAfterWasmStart === "function") {
      await onAfterWasmStart(settings);
    }
  } catch (err) {
    console.error("RS JSON Visualize startup error:", err);
    showError(err);
  }
}

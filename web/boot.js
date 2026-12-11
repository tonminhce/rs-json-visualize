import init, { start_web_app } from "./pkg/rs_json_visualize.js";

function applyInitialThemeFromQuery() {
  const params = new URLSearchParams(location.search);
  const t = params.get("theme");
  if (t === "light" || t === "dark") {
    document.documentElement.dataset.theme = t;
  } else if (
    window.matchMedia &&
    window.matchMedia("(prefers-color-scheme: light)").matches
  ) {
    document.documentElement.dataset.theme = "light";
  } else {
    document.documentElement.dataset.theme = "dark";
  }
}

function hideLoader() {
  const loader = document.getElementById("rs_json_loader");
  if (loader) {
    loader.classList.add("hidden");
  }
}

function showError(err) {
  const status = document.getElementById("rs_json_status");
  const errorBox = document.getElementById("rs_json_error");
  if (status) {
    status.textContent = "Unable to initialize WebAssembly / WebGL2 renderer";
  }
  if (errorBox) {
    errorBox.style.display = "block";
    errorBox.textContent = String(err && err.message ? err.message : err);
  }
}

function downloadFallback(filename, bytes) {
  const blob = new Blob([bytes], { type: "image/png" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

window.__RS_JSON_COPY_PNG__ = async function copyPngOrFallback(filename, bytes) {
  const blob = new Blob([bytes], { type: "image/png" });
  if (navigator.clipboard && typeof ClipboardItem !== "undefined") {
    try {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
      return;
    } catch (_) {
      // Clipboard access denied; fall back to file download.
    }
  }
  downloadFallback(filename, bytes);
};

window.__RS_JSON_ON_READY__ = () => {
  const status = document.getElementById("rs_json_status");
  if (status) {
    status.textContent = "Rendering initial graph...";
  }
};

window.__RS_JSON_ON_DOCUMENT_READY__ = () => {
  hideLoader();
};

async function main() {
  applyInitialThemeFromQuery();
  const scriptEl = document.getElementById("rs_json_boot");
  const mode = (scriptEl && scriptEl.dataset.mode) || "editor";
  try {
    await init({ module_or_path: new URL("./pkg/rs_json_visualize_bg.wasm", import.meta.url) });
    await start_web_app("rs_json_canvas", mode);
  } catch (err) {
    console.error("RS JSON Visualize web startup error:", err);
    showError(err);
  }
}

main();

const vscode =
  typeof acquireVsCodeApi === "function" ? acquireVsCodeApi() : null;

function hideLoader() {
  const loader = document.getElementById("rs_json_loader");
  if (loader) loader.classList.add("hidden");
}

function showError(err) {
  const status = document.getElementById("rs_json_status");
  const errorBox = document.getElementById("rs_json_error");
  if (status) status.textContent = "Unable to initialize WebAssembly / WebGL2 renderer";
  if (errorBox) {
    errorBox.style.display = "block";
    errorBox.textContent = String(err && err.message ? err.message : err);
  }
}

function uint8ToBase64(bytes) {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

if (vscode) {
  window.__RS_JSON_SAVE_FILE__ = (filename, bytes, mime) => {
    vscode.postMessage({
      type: "rs-json-visualize:saveFile",
      filename,
      mime,
      dataBase64: uint8ToBase64(bytes),
    });
  };
}

window.__RS_JSON_COPY_PNG__ = async function copyPngOrSave(filename, bytes) {
  const blob = new Blob([bytes], { type: "image/png" });
  if (navigator.clipboard && typeof ClipboardItem !== "undefined") {
    try {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
      return;
    } catch (_) {
      // Clipboard write unavailable in webview; delegate to VS Code save dialog.
    }
  }
  if (window.__RS_JSON_SAVE_FILE__) {
    window.__RS_JSON_SAVE_FILE__(filename, bytes, "image/png");
  }
};

window.__RS_JSON_ON_READY__ = () => {
  const status = document.getElementById("rs_json_status");
  if (status) status.textContent = "Rendering initial graph...";
  if (vscode) {
    vscode.postMessage({ type: "rs-json-visualize:ready" });
  }
};

window.__RS_JSON_ON_DOCUMENT_READY__ = () => {
  hideLoader();
};

async function main() {
  const scriptEl = document.getElementById("rs_json_boot");
  const wasmJsUri = scriptEl && scriptEl.dataset.wasmJs;
  const wasmBinUri = scriptEl && scriptEl.dataset.wasmBin;
  if (!wasmJsUri || !wasmBinUri) {
    showError("Missing WebAssembly bundle URI.");
    return;
  }

  try {
    const mod = await import(wasmJsUri);
    await mod.default({ module_or_path: wasmBinUri });
    await mod.start_web_app("rs_json_canvas", "vscode_preview");
  } catch (err) {
    console.error("RS JSON Visualize VS Code webview error:", err);
    showError(err);
  }
}

main();

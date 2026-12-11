const path = require("path");
const crypto = require("crypto");
const vscode = require("vscode");

function getNonce() {
  return crypto.randomBytes(16).toString("hex");
}

function createWebviewPanel(context, title = "RS JSON Visualize") {
  const extPath = context.extensionPath;
  const webviewDir = vscode.Uri.file(path.join(extPath, "webview"));
  const assetsDir = vscode.Uri.file(path.join(extPath, "assets"));

  const panel = vscode.window.createWebviewPanel(
    "rsJsonVisualizePreview",
    title,
    vscode.ViewColumn.Beside,
    {
      enableScripts: true,
      retainContextWhenHidden: true,
      localResourceRoots: [webviewDir, assetsDir],
    }
  );
  panel.iconPath = vscode.Uri.file(path.join(extPath, "assets", "icon.png"));

  const bootUri = panel.webview.asWebviewUri(
    vscode.Uri.file(path.join(extPath, "webview", "boot.js"))
  );
  const wasmJsUri = panel.webview.asWebviewUri(
    vscode.Uri.file(path.join(extPath, "webview", "wasm", "rs_json_visualize.js"))
  );
  const wasmBinUri = panel.webview.asWebviewUri(
    vscode.Uri.file(
      path.join(extPath, "webview", "wasm", "rs_json_visualize_bg.wasm")
    )
  );

  const nonce = getNonce();
  const cspSource = panel.webview.cspSource;
  const csp = [
    "default-src 'none'",
    `connect-src ${cspSource} blob: data:`,
    `img-src ${cspSource} blob: data:`,
    `style-src ${cspSource} 'unsafe-inline'`,
    `script-src 'nonce-${nonce}' 'wasm-unsafe-eval' ${cspSource}`,
  ].join("; ");

  panel.webview.html = `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta http-equiv="Content-Security-Policy" content="${csp}" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>RS JSON Visualize</title>
  <style>
    html, body {
      margin: 0;
      padding: 0;
      width: 100%;
      height: 100%;
      overflow: hidden;
      background: #141414;
      color: #dce5e7;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    }
    canvas#rs_json_canvas {
      display: block;
      width: 100%;
      height: 100%;
      outline: none;
    }
    #rs_json_loader {
      position: fixed;
      inset: 0;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 10px;
      background: #141414;
      z-index: 20;
      transition: opacity 150ms ease;
    }
    #rs_json_loader.hidden {
      opacity: 0;
      pointer-events: none;
    }
    .spinner {
      width: 28px;
      height: 28px;
      border: 3px solid rgba(59, 130, 246, 0.25);
      border-top-color: #3b82f6;
      border-radius: 50%;
      animation: spin 0.8s linear infinite;
    }
    @keyframes spin {
      to { transform: rotate(360deg); }
    }
    #rs_json_error {
      display: none;
      max-width: 440px;
      padding: 14px 18px;
      border-radius: 8px;
      background: #2b1818;
      border: 1px solid #ef4444;
      color: #fecaca;
      font-size: 13px;
    }
  </style>
</head>
<body>
  <div id="rs_json_loader">
    <div class="spinner"></div>
    <div id="rs_json_status">Loading RS JSON Visualize...</div>
    <div id="rs_json_error"></div>
  </div>
  <canvas id="rs_json_canvas"></canvas>
  <script
    type="module"
    nonce="${nonce}"
    id="rs_json_boot"
    src="${bootUri}"
    data-wasm-js="${wasmJsUri}"
    data-wasm-bin="${wasmBinUri}"
  ></script>
</body>
</html>`;

  return panel;
}

module.exports = { createWebviewPanel };

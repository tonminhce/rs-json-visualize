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
      background: #111214;
      color: #90949f;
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
      background: #111214;
      z-index: 20;
      transition: opacity 150ms cubic-bezier(0.16, 1, 0.3, 1);
    }
    #rs_json_loader.hidden {
      opacity: 0;
      pointer-events: none;
    }
    .mark-box {
      width: 48px;
      height: 40px;
      border-radius: 6px;
      background: #191a1d;
      border: 1px solid #34373d;
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .edge-line {
      stroke-dasharray: 24;
      stroke-dashoffset: 24;
      animation: draw-line 750ms cubic-bezier(0.16, 1, 0.3, 1) infinite alternate;
    }
    @keyframes draw-line {
      to { stroke-dashoffset: 0; }
    }
    #rs_json_status {
      font-size: 12px;
      letter-spacing: 0.01em;
    }
    #rs_json_error {
      display: none;
      max-width: 440px;
      padding: 12px 16px;
      border-radius: 6px;
      background: rgba(223, 133, 133, 0.12);
      border: 1px solid #df8585;
      color: #df8585;
      font-size: 12.5px;
    }
    @media (prefers-reduced-motion: reduce) {
      #rs_json_loader { transition: none; }
      .edge-line { animation: none; stroke-dashoffset: 0; }
    }
  </style>
</head>
<body>
  <div id="rs_json_loader">
    <div class="mark-box" aria-hidden="true">
      <svg width="26" height="22" viewBox="0 0 26 22" fill="none">
        <line class="edge-line" x1="6" y1="11" x2="20" y2="5" stroke="#41454e" stroke-width="1.6" stroke-linecap="round"/>
        <line class="edge-line" x1="6" y1="11" x2="20" y2="17" stroke="#41454e" stroke-width="1.6" stroke-linecap="round"/>
        <circle cx="6" cy="11" r="2.6" fill="#aabaf1"/>
        <circle cx="20" cy="5" r="2.3" fill="#86b99a"/>
        <circle cx="20" cy="17" r="2.3" fill="#d3b285"/>
      </svg>
    </div>
    <div id="rs_json_status">Initializing RS JSON Visualize...</div>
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

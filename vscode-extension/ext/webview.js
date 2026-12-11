const path = require("path");
const crypto = require("crypto");
const vscode = require("vscode");
const { DARK_TOKENS, LIGHT_TOKENS } = require("./tokens");

function getNonce() {
  return crypto.randomBytes(16).toString("hex");
}

function isLightThemeActive() {
  const kind = vscode.window.activeColorTheme.kind;
  return (
    kind === vscode.ColorThemeKind.Light ||
    kind === vscode.ColorThemeKind.HighContrastLight
  );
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

  const t = isLightThemeActive() ? LIGHT_TOKENS : DARK_TOKENS;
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
      background: ${t.canvas};
      color: ${t.text_muted};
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
      padding: 16px;
      background: ${t.canvas};
      z-index: 20;
      transition: opacity 150ms ${t.ease};
    }
    #rs_json_loader.hidden {
      opacity: 0;
      pointer-events: none;
    }
    .mark-box {
      width: 48px;
      height: 40px;
      border-radius: 6px;
      background: ${t.surface};
      border: 1px solid ${t.border_default};
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .edge-line {
      stroke-dasharray: 24;
      stroke-dashoffset: 24;
      animation: draw-line 680ms ${t.ease} forwards;
    }
    .node-child {
      opacity: 0;
      animation: node-reveal 260ms ${t.ease} 240ms forwards;
    }
    @keyframes draw-line {
      to { stroke-dashoffset: 0; }
    }
    @keyframes node-reveal {
      to { opacity: 1; }
    }
    #rs_json_status {
      font-size: 12px;
      color: ${t.text_secondary};
      letter-spacing: -0.01em;
    }
    #rs_json_error {
      display: none;
      max-width: 440px;
      padding: 12px 16px;
      border-radius: 6px;
      background: ${t.error_subtle};
      border: 1px solid ${t.error};
      color: ${t.error};
      font-size: 12.5px;
    }
    @media (prefers-reduced-motion: reduce) {
      #rs_json_loader { transition: none; }
      .edge-line { animation: none; stroke-dashoffset: 0; }
      .node-child { animation: none; opacity: 1; }
    }
  </style>
</head>
<body>
  <div id="rs_json_loader" role="status" aria-live="polite">
    <div class="mark-box" aria-hidden="true">
      <svg width="26" height="22" viewBox="0 0 26 22" fill="none">
        <line class="edge-line" x1="6" y1="11" x2="20" y2="5" stroke="${t.border_strong}" stroke-width="1.6" stroke-linecap="round"/>
        <line class="edge-line" x1="6" y1="11" x2="20" y2="17" stroke="${t.border_strong}" stroke-width="1.6" stroke-linecap="round"/>
        <circle cx="6" cy="11" r="2.6" fill="${t.accent}"/>
        <circle class="node-child" cx="20" cy="5" r="2.3" fill="${t.success}"/>
        <circle class="node-child" cx="20" cy="17" r="2.3" fill="${t.warning}"/>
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

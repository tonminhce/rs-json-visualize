#!/usr/bin/env node
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const appRoot = path.resolve(__dirname, "..");
const chromeDir = path.join(appRoot, "chrome-extension");
const webDir = path.join(appRoot, "web");
const vscodeDir = path.join(appRoot, "vscode-extension");

// 1. Manifest & file existence checks
const manifestPath = path.join(chromeDir, "manifest.json");
const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
assert.equal(manifest.manifest_version, 3, "manifest_version must be 3");
assert.deepEqual(
  manifest.permissions,
  ["storage", "activeTab"],
  "Chrome permissions must remain minimal (storage, activeTab)"
);
assert.equal(manifest.action.default_popup, "popup.html");
assert.equal(manifest.options_ui.page, "options.html");
assert.ok(
  !fs.existsSync(path.join(chromeDir, "content-script.css")),
  "Stale content-script.css must be removed (Shadow DOM owns styling)"
);
assert.ok(
  !manifest.content_scripts[0].css,
  "content_scripts should not inject global CSS into host pages"
);

const requiredExtensionFiles = [
  "manifest.json",
  "background.js",
  "content-script.js",
  "viewer.html",
  "viewer.js",
  "editor.html",
  "editor.js",
  "popup.html",
  "popup.css",
  "popup.js",
  "options.html",
  "options.css",
  "options.js",
  "shared/tokens.css",
  "shared/tokens-shadow.js",
  "shared/settings.js",
  "shared/theme-init.js",
  "shared/wasm-host.js",
  "icons/icon-16.png",
  "icons/icon-32.png",
  "icons/icon-48.png",
  "icons/icon-128.png",
  "wasm/rs_json_visualize.js",
  "wasm/rs_json_visualize_bg.wasm",
];
for (const rel of requiredExtensionFiles) {
  const full = path.join(chromeDir, rel);
  assert.ok(fs.existsSync(full), `Missing chrome-extension asset: ${rel}`);
}

// 2. Assert no eager JSON.parse, unsafe inline handlers, or external CDNs in HTML/JS
for (const rel of ["popup.html", "options.html", "viewer.html", "editor.html"]) {
  const html = fs.readFileSync(path.join(chromeDir, rel), "utf8");
  assert.ok(!html.includes("https://"), `${rel} must not load remote runtime assets`);
  assert.ok(!html.includes("http://"), `${rel} must not load remote runtime assets`);
}

const csSource = fs.readFileSync(path.join(chromeDir, "content-script.js"), "utf8");
assert.ok(
  !csSource.includes("JSON.parse("),
  "content-script.js must NOT eagerly call JSON.parse on response body"
);
assert.ok(
  csSource.includes("attachShadow("),
  "content-script.js must isolate floating UI inside Shadow DOM"
);
assert.ok(
  csSource.includes("EXTENSION_ORIGIN"),
  "content-script.js must restrict postMessage targetOrigin to EXTENSION_ORIGIN"
);

const bgSource = fs.readFileSync(path.join(chromeDir, "background.js"), "utf8");
assert.ok(bgSource.includes("HANDOFF_TTL_MS"), "background.js must enforce ephemeral TTL");

// 3. Test chrome-extension/shared/settings.js schema migration & resolution
const settingsSrc = fs.readFileSync(path.join(chromeDir, "shared", "settings.js"), "utf8");
const sandbox = {
  globalThis: null,
  self: {},
  matchMedia: () => ({ matches: false }),
};
sandbox.globalThis = sandbox;
vm.runInNewContext(settingsSrc, sandbox, { filename: "settings.js" });
const Settings = sandbox.RsJsonSettings;
assert.equal(Settings.SETTINGS_SCHEMA_VERSION, 1);

const migrated = Settings.migrateSettings({
  appearance: "invalid",
  autoCollapseThreshold: 999999,
  uiFontSize: 40,
  codeFontSize: 2,
  largeDocThresholdKb: 999999,
});
assert.equal(migrated.appearance, "system");
assert.equal(migrated.autoCollapseThreshold, 1500);
assert.equal(migrated.uiFontSize, 16);
assert.equal(migrated.codeFontSize, 11);
assert.equal(migrated.largeDocThresholdKb, 10240);
assert.equal(Settings.resolveTheme({ appearance: "dark" }), "dark");
assert.equal(Settings.resolveTheme({ appearance: "light" }), "light");
assert.equal(Settings.formatBytes(1536), "1.5 KB");

const wasmPrefs = Settings.toWasmPreferences({
  ...Settings.DEFAULT_SETTINGS,
  appearance: "light",
  layoutDirection: "DOWN",
  autoCollapseThreshold: 5000,
  showMinimap: false,
});
assert.equal(wasmPrefs.theme, "light");
assert.equal(wasmPrefs.direction, "DOWN");
assert.equal(wasmPrefs.autoCollapseThreshold, 5000);
assert.equal(wasmPrefs.showMinimap, false);

// 4. Test VS Code webview generation using generated tokens
const tokensJson = JSON.parse(
  fs.readFileSync(path.join(appRoot, "tokens", "design-tokens.json"), "utf8")
);
const req = createRequire(import.meta.url);
const vscodeMock = {
  ViewColumn: { Beside: 2 },
  ColorThemeKind: { Light: 1, Dark: 2, HighContrast: 3, HighContrastLight: 4 },
  Uri: { file: (p) => ({ fsPath: p, toString: () => `vscode-webview://test/${p}` }) },
  window: {
    activeColorTheme: { kind: 2 },
    createWebviewPanel: (_id, _title, _col, _opts) => {
      const panel = {
        iconPath: null,
        webview: {
          cspSource: "https://vscode.example",
          html: "",
          asWebviewUri: (u) => u.toString(),
        },
      };
      return panel;
    },
  },
};
const Module = req("node:module");
const origLoad = Module._load;
Module._load = function (request, parent, isMain) {
  if (request === "vscode") return vscodeMock;
  return origLoad.apply(this, arguments);
};
try {
  const { createWebviewPanel } = req(path.join(vscodeDir, "ext", "webview.js"));
  const ctx = { extensionPath: vscodeDir };
  vscodeMock.window.activeColorTheme.kind = 2; // Dark
  const darkPanel = createWebviewPanel(ctx, "test.json");
  assert.ok(darkPanel.webview.html.includes(tokensJson.dark.canvas.toLowerCase()));
  assert.ok(darkPanel.webview.html.includes("'wasm-unsafe-eval'"));
  assert.ok(darkPanel.webview.html.includes("rs_json_canvas"));

  vscodeMock.window.activeColorTheme.kind = 1; // Light
  const lightPanel = createWebviewPanel(ctx, "test.json");
  assert.ok(lightPanel.webview.html.includes(tokensJson.light.canvas.toLowerCase()));
} finally {
  Module._load = origLoad;
}

// 5. Verify Web assets
for (const rel of ["index.html", "widget.html", "boot.js", "tokens.css", "pkg/rs_json_visualize_bg.wasm"]) {
  assert.ok(fs.existsSync(path.join(webDir, rel)), `Missing web asset: ${rel}`);
}

console.log("PASS: Chrome Extension, Settings, Manifest, Web, and VS Code checks passed.");

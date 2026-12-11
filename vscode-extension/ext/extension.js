const path = require("path");
const vscode = require("vscode");
const { createWebviewPanel } = require("./webview");

function getPanelTitle(document) {
  if (!document) return "RS JSON Visualize";
  const fileName = path.basename(document.fileName || "");
  return fileName || "RS JSON Visualize";
}

function detectFormat(document) {
  if (!document) return "json";
  const lang = (document.languageId || "").toLowerCase();
  if (lang === "json" || lang === "jsonc") return "json";
  if (lang === "yaml") return "yaml";
  if (lang === "xml") return "xml";
  if (lang === "csv") return "csv";

  const ext = path.extname(document.fileName || "").toLowerCase();
  if (ext === ".yaml" || ext === ".yml") return "yaml";
  if (ext === ".xml") return "xml";
  if (ext === ".csv") return "csv";
  return "json";
}

function getThemeString() {
  return vscode.window.activeColorTheme.kind === vscode.ColorThemeKind.Light ||
    vscode.window.activeColorTheme.kind === vscode.ColorThemeKind.HighContrastLight
    ? "light"
    : "dark";
}

function getAutoCollapseThreshold() {
  const cfg = vscode.workspace.getConfiguration("rs-json-visualize");
  const val = cfg.get("autoCollapseThreshold", 1500);
  return typeof val === "number" && val >= 0 ? Math.floor(val) : 1500;
}

async function handleSaveMessage(msg) {
  try {
    const defaultUri = msg.filename
      ? vscode.Uri.file(msg.filename)
      : undefined;
    const targetUri = await vscode.window.showSaveDialog({ defaultUri });
    if (!targetUri) return;
    const buf = Buffer.from(msg.dataBase64 || "", "base64");
    await vscode.workspace.fs.writeFile(targetUri, buf);
    vscode.window.showInformationMessage(
      `Saved ${path.basename(targetUri.fsPath)}`
    );
  } catch (err) {
    vscode.window.showErrorMessage(`Save failed: ${err.message || err}`);
  }
}

function wirePanelLifecycle(context, panel, getInitialPayload, documentToTrack, isSelection, selection) {
  let isReady = false;
  let debounceTimer = null;

  const postState = (payload) => {
    panel.webview.postMessage({
      type: "rs-json-visualize:load",
      theme: getThemeString(),
      autoCollapseThreshold: getAutoCollapseThreshold(),
      ...payload,
    });
  };

  const onReceiveMessage = panel.webview.onDidReceiveMessage(async (msg) => {
    if (msg === "ready" || (msg && msg.type === "rs-json-visualize:ready")) {
      isReady = true;
      postState(getInitialPayload());
    } else if (msg && msg.type === "rs-json-visualize:saveFile") {
      await handleSaveMessage(msg);
    }
  });

  const onTextChange = vscode.workspace.onDidChangeTextDocument((changeEvent) => {
    if (!documentToTrack || changeEvent.document !== documentToTrack) return;
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      if (!isReady) return;
      const text = isSelection
        ? changeEvent.document.getText(selection)
        : changeEvent.document.getText();
      postState({
        json: text,
        format: detectFormat(changeEvent.document),
        fitView: false,
      });
    }, 160);
  });

  const onThemeChange = vscode.window.onDidChangeActiveColorTheme(() => {
    if (!isReady) return;
    panel.webview.postMessage({
      type: "rs-json-visualize:preferences",
      preferences: { theme: getThemeString() },
    });
  });

  const onConfigChange = vscode.workspace.onDidChangeConfiguration((ev) => {
    if (!isReady) return;
    if (ev.affectsConfiguration("rs-json-visualize.autoCollapseThreshold")) {
      panel.webview.postMessage({
        type: "rs-json-visualize:preferences",
        preferences: { autoCollapseThreshold: getAutoCollapseThreshold() },
      });
    }
  });

  panel.onDidDispose(
    () => {
      if (debounceTimer) clearTimeout(debounceTimer);
      onReceiveMessage.dispose();
      onTextChange.dispose();
      onThemeChange.dispose();
      onConfigChange.dispose();
    },
    null,
    context.subscriptions
  );
}

function createWebviewForActiveEditor(context) {
  const editor = vscode.window.activeTextEditor;
  if (!editor) {
    vscode.window.showInformationMessage("Open a JSON, YAML, XML, or CSV file first.");
    return;
  }
  const panel = createWebviewPanel(context, getPanelTitle(editor.document));
  wirePanelLifecycle(
    context,
    panel,
    () => ({
      json: editor.document.getText(),
      format: detectFormat(editor.document),
      fitView: true,
    }),
    editor.document,
    false,
    null
  );
}

function createWebviewForSelectedText(context) {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.selection.isEmpty) {
    vscode.window.showInformationMessage("Please select some text first!");
    return;
  }
  const selection = editor.selection;
  const selectedText = editor.document.getText(selection);
  const panel = createWebviewPanel(context, getPanelTitle(editor.document));
  wirePanelLifecycle(
    context,
    panel,
    () => ({
      json: selectedText,
      format: detectFormat(editor.document),
      fitView: true,
    }),
    editor.document,
    true,
    selection
  );
}

function createWebviewForContent(context, content, format) {
  if (!context || typeof content !== "string") return;
  const activeDoc = vscode.window.activeTextEditor?.document;
  const panel = createWebviewPanel(context, getPanelTitle(activeDoc));
  wirePanelLifecycle(
    context,
    panel,
    () => ({
      json: content,
      format: typeof format === "string" ? format : detectFormat(activeDoc),
      fitView: true,
    }),
    null,
    false,
    null
  );
}

function activate(context) {
  context.subscriptions.push(
    vscode.commands.registerCommand("rs-json-visualize.start", () =>
      createWebviewForActiveEditor(context)
    ),
    vscode.commands.registerCommand(
      "rs-json-visualize.start.specific",
      (content, format) => createWebviewForContent(context, content, format)
    ),
    vscode.commands.registerCommand("rs-json-visualize.start.selected", () =>
      createWebviewForSelectedText(context)
    )
  );
}

function deactivate() {}

module.exports = { activate, deactivate };

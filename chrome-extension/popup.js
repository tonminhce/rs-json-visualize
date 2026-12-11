(() => {
  "use strict";

  const Settings = globalThis.RsJsonSettings;

  const statusBadge = document.getElementById("statusBadge");
  const statusLabel = document.getElementById("statusLabel");
  const tabMeta = document.getElementById("tabMeta");
  const tabTitle = document.getElementById("tabTitle");
  const tabDetail = document.getElementById("tabDetail");
  const tabError = document.getElementById("tabError");

  const visualizeBtn = document.getElementById("visualizeBtn");
  const visualizeBtnLabel = document.getElementById("visualizeBtnLabel");
  const openEditorBtn = document.getElementById("openEditorBtn");
  const pasteToggleBtn = document.getElementById("pasteToggleBtn");
  const importFileBtn = document.getElementById("importFileBtn");
  const openSettingsBtn = document.getElementById("openSettingsBtn");
  const versionLabel = document.getElementById("versionLabel");

  const pasteDrawer = document.getElementById("pasteDrawer");
  const pasteInput = document.getElementById("pasteInput");
  const pasteError = document.getElementById("pasteError");
  const pasteCancelBtn = document.getElementById("pasteCancelBtn");
  const pasteOpenBtn = document.getElementById("pasteOpenBtn");

  const appearanceBtns = Array.from(document.querySelectorAll("[data-appearance]"));

  let activeTab = null;
  let probeState = null;

  function applyTheme(settings) {
    document.documentElement.dataset.theme = Settings.resolveTheme(settings);
    for (const btn of appearanceBtns) {
      const active = btn.dataset.appearance === settings.appearance;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-pressed", String(active));
    }
  }

  function isRestrictedUrl(url) {
    if (!url) return true;
    const lower = url.toLowerCase();
    return (
      lower.startsWith("chrome://") ||
      lower.startsWith("chrome-extension://") ||
      lower.startsWith("edge://") ||
      lower.startsWith("about:") ||
      lower.startsWith("view-source:") ||
      lower.startsWith("devtools://") ||
      lower.startsWith("https://chromewebstore.google.com") ||
      lower.startsWith("https://chrome.google.com/webstore")
    );
  }

  function setStatus(state, label, meta, title, detail, errorMsg) {
    statusBadge.dataset.state = state;
    statusLabel.textContent = label;
    tabMeta.textContent = meta || "";
    tabTitle.textContent = title || "Current Tab";
    tabDetail.textContent = detail || "";
    if (errorMsg) {
      tabError.hidden = false;
      tabError.textContent = errorMsg;
    } else {
      tabError.hidden = true;
      tabError.textContent = "";
    }
  }

  async function inspectActiveTab() {
    try {
      const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
      activeTab = tabs && tabs[0] ? tabs[0] : null;
    } catch (err) {
      setStatus(
        "error",
        "Tab lookup error",
        "",
        "Unable to query active tab",
        "Check extension permissions or reopen the popup.",
        String(err && err.message ? err.message : err)
      );
      return;
    }

    if (!activeTab) {
      setStatus("warn", "No active tab", "", "No browser tab", "Open a tab or launch the standalone Editor.");
      return;
    }

    const displayTitle = activeTab.title || activeTab.url || "Current Tab";
    if (isRestrictedUrl(activeTab.url)) {
      setStatus(
        "warn",
        "Restricted page",
        "Protected",
        displayTitle,
        "Chrome blocks extensions from reading internal browser or Web Store pages. Open the standalone Editor, paste JSON, or import a file instead."
      );
      visualizeBtn.disabled = true;
      visualizeBtnLabel.textContent = "Unavailable on Restricted Page";
      return;
    }

    try {
      const res = await chrome.tabs.sendMessage(activeTab.id, {
        type: "rs-json-visualize:probe",
      });
      probeState = res || null;
      if (!probeState) {
        throw new Error("Empty probe response.");
      }

      if (probeState.detected) {
        const meta = `JSON · ${Settings.formatBytes(probeState.byteLength)}`;
        if (probeState.isLarge) {
          setStatus(
            "ready",
            "Large JSON detected",
            meta,
            displayTitle,
            probeState.mode === "raw"
              ? "Ready to visualize with large-graph safeguards."
              : `Currently viewing in ${probeState.mode.toUpperCase()} mode.`
          );
        } else {
          setStatus(
            "ready",
            "JSON document ready",
            meta,
            displayTitle,
            probeState.mode === "raw"
              ? "Detected structured JSON payload on this tab."
              : `Active in ${probeState.mode.toUpperCase()} view inside this tab.`
          );
        }
        visualizeBtn.disabled = false;
        visualizeBtnLabel.textContent =
          probeState.mode === "raw" ? "Visualize Current Page" : "Return to Raw View";
      } else if (probeState.pageKind === "empty-json") {
        setStatus(
          "warn",
          "Empty JSON response",
          "0 B",
          displayTitle,
          "This endpoint returned an empty response body.",
          probeState.error
        );
        visualizeBtn.disabled = true;
        visualizeBtnLabel.textContent = "Empty Document";
      } else if (probeState.pageKind === "invalid-json") {
        setStatus(
          "error",
          "Malformed JSON",
          Settings.formatBytes(probeState.byteLength),
          displayTitle,
          "You can still inspect and repair the raw text in the Full Editor.",
          probeState.error
        );
        visualizeBtn.disabled = false;
        visualizeBtnLabel.textContent = "Inspect in Graph Viewer";
      } else {
        setStatus(
          "neutral",
          "Standard web page",
          "HTML",
          displayTitle,
          "Navigate to a JSON endpoint or paste/import any JSON, YAML, XML, or CSV payload below."
        );
        visualizeBtn.disabled = true;
        visualizeBtnLabel.textContent = "No JSON Detected on Page";
      }
    } catch (_) {
      setStatus(
        "warn",
        "Reload tab required",
        "",
        displayTitle,
        "Extension content script has not loaded on this tab yet. Reload the tab to visualize it inline, or use Open Editor / Paste JSON."
      );
      visualizeBtn.disabled = true;
      visualizeBtnLabel.textContent = "Reload Tab to Visualize";
    }
  }

  visualizeBtn.addEventListener("click", async () => {
    if (!activeTab || !probeState) return;
    const nextMode = probeState.mode === "raw" ? "graph" : "raw";
    try {
      visualizeBtn.disabled = true;
      visualizeBtnLabel.textContent = nextMode === "raw" ? "Switching to Raw..." : "Opening Graph...";
      const resp = await chrome.tabs.sendMessage(activeTab.id, {
        type: "rs-json-visualize:setMode",
        mode: nextMode,
      });
      if (resp && resp.ok) {
        window.close();
      } else {
        setStatus(
          "error",
          "Viewer failed",
          "",
          activeTab.title || "Current Tab",
          "Unable to toggle graph overlay on this page.",
          resp && resp.error ? resp.error : "Unknown viewer error"
        );
        visualizeBtn.disabled = false;
      }
    } catch (err) {
      setStatus(
        "error",
        "Tab communication error",
        "",
        activeTab.title || "Current Tab",
        "Try reloading the tab and invoking Visualize again.",
        String(err && err.message ? err.message : err)
      );
      visualizeBtn.disabled = false;
    }
  });

  openEditorBtn.addEventListener("click", async () => {
    if (activeTab && probeState && (probeState.detected || probeState.pageKind === "invalid-json")) {
      try {
        await chrome.tabs.sendMessage(activeTab.id, {
          type: "rs-json-visualize:openInEditor",
        });
        window.close();
        return;
      } catch (_) {}
    }
    await chrome.runtime.sendMessage({ type: "rs-json-visualize:openEditor" });
    window.close();
  });

  pasteToggleBtn.addEventListener("click", () => {
    const opening = pasteDrawer.hidden;
    pasteDrawer.hidden = !opening;
    pasteToggleBtn.setAttribute("aria-expanded", String(opening));
    pasteError.hidden = true;
    if (opening) {
      pasteInput.focus();
    }
  });

  pasteCancelBtn.addEventListener("click", () => {
    pasteDrawer.hidden = true;
    pasteToggleBtn.setAttribute("aria-expanded", "false");
    pasteToggleBtn.focus();
  });

  pasteOpenBtn.addEventListener("click", async () => {
    const raw = pasteInput.value;
    if (!raw || !raw.trim()) {
      pasteError.hidden = false;
      pasteError.textContent = "Paste JSON, YAML, XML, or CSV data before opening.";
      pasteInput.focus();
      return;
    }
    pasteError.hidden = true;
    await chrome.runtime.sendMessage({
      type: "rs-json-visualize:openEditor",
      text: raw,
      sourceTitle: "Pasted snippet",
    });
    window.close();
  });

  importFileBtn.addEventListener("click", async () => {
    await chrome.runtime.sendMessage({
      type: "rs-json-visualize:openEditor",
      action: "import",
    });
    window.close();
  });

  openSettingsBtn.addEventListener("click", async () => {
    await chrome.runtime.sendMessage({ type: "rs-json-visualize:openOptions" });
    window.close();
  });

  appearanceBtns.forEach((btn) => {
    btn.addEventListener("click", async () => {
      const updated = await Settings.saveSettings({ appearance: btn.dataset.appearance });
      applyTheme(updated);
    });
  });

  async function initPopup() {
    try {
      const manifest = chrome.runtime.getManifest();
      if (manifest && manifest.version) {
        versionLabel.textContent = `v${manifest.version}`;
      }
    } catch (_) {}

    const settings = await Settings.loadSettings();
    applyTheme(settings);
    Settings.subscribeSettings((next) => applyTheme(next));
    await inspectActiveTab();
  }

  initPopup();
})();

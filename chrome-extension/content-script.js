(() => {
  "use strict";

  if (window.top !== window) return;
  if (window.__RS_JSON_VISUALIZE_INITIALIZED__) return;
  window.__RS_JSON_VISUALIZE_INITIALIZED__ = true;

  const EXTENSION_ORIGIN = new URL(chrome.runtime.getURL("")).origin;
  const Settings = globalThis.RsJsonSettings;

  function detectContentTypeJson() {
    const ct = (document.contentType || "").toLowerCase();
    return ct.includes("json");
  }

  function getPageBodyChildren() {
    if (!document.body) return [];
    return Array.from(document.body.children).filter(
      (el) => el.id !== "rs-json-visualize-host"
    );
  }

  function extractRawCandidateText() {
    if (!document.body) return "";
    const children = getPageBodyChildren();
    if (children.length === 1 && children[0].tagName === "PRE") {
      return children[0].textContent || "";
    }
    if (detectContentTypeJson()) {
      const pre = document.body.querySelector("pre");
      if (pre) return pre.textContent || "";
      return document.body.textContent || "";
    }
    return "";
  }

  /**
   * Zero-copy-friendly O(1) response inspection: avoids running JSON.parse in JS.
   * Rust's streaming parser handles full syntax validation & multi-megabyte ASTs.
   */
  function inspectDocumentJson() {
    const contentType = (document.contentType || "").toLowerCase();
    const isJsonMime = contentType.includes("json");
    const isPlainTextMime = contentType === "text/plain" || contentType === "";

    const bodyChildren = getPageBodyChildren();
    const onlyPre = bodyChildren.length === 1 && bodyChildren[0].tagName === "PRE";
    const hasCustomPageAssets =
      document.querySelectorAll("script[src], link[rel='stylesheet']").length > 0;

    if (!isJsonMime && !(isPlainTextMime && onlyPre && !hasCustomPageAssets)) {
      return {
        detected: false,
        pageKind: "html",
        format: "json",
        byteLength: 0,
        text: "",
        error: null,
      };
    }

    const raw = extractRawCandidateText();
    const byteLength = raw.length <= 262144 ? new Blob([raw]).size : raw.length;
    const trimmed = raw.trim();

    if (!trimmed) {
      return {
        detected: false,
        pageKind: isJsonMime ? "empty-json" : "html",
        format: "json",
        byteLength,
        text: raw,
        error: isJsonMime ? "Response body is empty." : null,
      };
    }

    const startsObject = trimmed.startsWith("{") && trimmed.endsWith("}");
    const startsArray = trimmed.startsWith("[") && trimmed.endsWith("]");
    const startsHtml = trimmed.startsWith("<");

    if (startsHtml) {
      return {
        detected: false,
        pageKind: isJsonMime ? "invalid-json" : "html",
        format: "json",
        byteLength,
        text: raw,
        error: isJsonMime ? "HTML/XML markup returned under JSON Content-Type." : null,
      };
    }

    if (startsObject || startsArray) {
      return {
        detected: true,
        pageKind: "json",
        format: "json",
        byteLength,
        text: raw,
        error: null,
      };
    }

    if (isJsonMime) {
      const isScalar =
        trimmed === "true" ||
        trimmed === "false" ||
        trimmed === "null" ||
        (trimmed.startsWith('"') && trimmed.endsWith('"') && trimmed.length >= 2) ||
        /^-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?$/.test(trimmed);
      if (isScalar) {
        return {
          detected: true,
          pageKind: "json",
          format: "json",
          byteLength,
          text: raw,
          error: null,
        };
      }
      return {
        detected: false,
        pageKind: "invalid-json",
        format: "json",
        byteLength,
        text: raw,
        error: "Malformed or truncated JSON payload.",
      };
    }

    return {
      detected: false,
      pageKind: "html",
      format: "json",
      byteLength: 0,
      text: "",
      error: null,
    };
  }

  function createSessionToken() {
    if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
      return crypto.randomUUID();
    }
    const bytes = new Uint8Array(16);
    crypto.getRandomValues(bytes);
    return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  }

  let controller = null;

  function ensureController(inspection) {
    if (controller) return controller;
    if (!document.body) return null;

    const host = document.createElement("div");
    host.id = "rs-json-visualize-host";
    host.style.cssText =
      "all:initial;position:fixed;inset:0;pointer-events:none;z-index:2147483647;";

    const shadow = host.attachShadow({ mode: "open" });

    const tokenStyle = document.createElement("style");
    tokenStyle.textContent = globalThis.RS_JSON_SHADOW_TOKENS_CSS || "";
    shadow.appendChild(tokenStyle);

    const componentStyle = document.createElement("style");
    componentStyle.textContent = `
      :host {
        font-family: var(--rs-font-ui, system-ui, sans-serif);
        line-height: 1;
      }
      * {
        box-sizing: border-box;
      }
      [hidden] {
        display: none !important;
      }
      .rs-overlay {
        position: fixed;
        inset: 0;
        pointer-events: auto;
        background: var(--rs-canvas, #111214);
        z-index: 1;
        opacity: 1;
        transition: opacity var(--rs-dur-select, 150ms) var(--rs-ease, cubic-bezier(0.16, 1, 0.3, 1));
      }
      .rs-viewer-frame {
        width: 100%;
        height: 100%;
        border: 0;
        display: block;
        background: transparent;
      }
      .rs-toolbar-wrap {
        position: fixed;
        top: 10px;
        right: 14px;
        z-index: 2;
        pointer-events: auto;
        display: flex;
        flex-direction: column;
        align-items: flex-end;
        gap: 6px;
        max-width: calc(100vw - 24px);
      }
      .rs-toolbar {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 3px 4px;
        border-radius: var(--rs-radius-md, 6px);
        background: var(--rs-surface, #191a1d);
        border: 1px solid var(--rs-border-default, #34373d);
        box-shadow: 0 2px 10px rgba(0, 0, 0, 0.24);
        max-width: 100%;
      }
      .rs-brand {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 24px;
        height: 24px;
        margin-left: 2px;
        flex-shrink: 0;
      }
      .rs-segmented {
        display: inline-flex;
        align-items: center;
        gap: 2px;
        padding: 2px;
        border-radius: var(--rs-radius-sm, 4px);
        background: var(--rs-canvas, #111214);
        border: 1px solid var(--rs-border-subtle, #2b2d32);
      }
      .rs-seg-btn, .rs-act-btn {
        appearance: none;
        border: 0;
        background: transparent;
        font-family: var(--rs-font-ui, system-ui, sans-serif);
        font-size: 12px;
        font-weight: 500;
        line-height: 1;
        color: var(--rs-text-muted, #90949f);
        height: 24px;
        padding: 0 9px;
        border-radius: var(--rs-radius-sm, 4px);
        cursor: pointer;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        gap: 5px;
        white-space: nowrap;
        transition:
          background-color var(--rs-dur-hover, 100ms) var(--rs-ease, cubic-bezier(0.16, 1, 0.3, 1)),
          color var(--rs-dur-hover, 100ms) var(--rs-ease, cubic-bezier(0.16, 1, 0.3, 1));
      }
      .rs-seg-btn:hover, .rs-act-btn:hover {
        color: var(--rs-text-primary, #e7e9ed);
        background: var(--rs-surface-hover, #292c31);
      }
      .rs-seg-btn.is-active {
        background: var(--rs-surface-active, #282d3a);
        color: var(--rs-accent, #aabaf1);
      }
      .rs-act-btn.is-icon {
        width: 26px;
        padding: 0;
        justify-content: center;
      }
      .rs-seg-btn:focus-visible, .rs-act-btn:focus-visible, .rs-menu-item:focus-visible {
        outline: 2px solid var(--rs-accent, #aabaf1);
        outline-offset: 1px;
      }
      .rs-div {
        width: 1px;
        height: 16px;
        background: var(--rs-border-subtle, #2b2d32);
        flex-shrink: 0;
      }
      .rs-meta {
        font-family: var(--rs-font-mono, monospace);
        font-size: 11px;
        color: var(--rs-text-muted, #90949f);
        padding: 0 4px;
        white-space: nowrap;
      }
      .rs-menu {
        min-width: 184px;
        padding: 4px;
        border-radius: var(--rs-radius-md, 6px);
        background: var(--rs-surface, #191a1d);
        border: 1px solid var(--rs-border-strong, #41454e);
        box-shadow: 0 6px 20px rgba(0, 0, 0, 0.28);
        display: flex;
        flex-direction: column;
        gap: 2px;
      }
      .rs-menu-item {
        appearance: none;
        border: 0;
        background: transparent;
        text-align: left;
        font-family: var(--rs-font-ui, system-ui, sans-serif);
        font-size: 12px;
        line-height: 1.2;
        color: var(--rs-text-secondary, #b8bcc5);
        padding: 7px 10px;
        border-radius: var(--rs-radius-sm, 4px);
        display: flex;
        align-items: center;
        cursor: pointer;
        width: 100%;
      }
      .rs-menu-item:hover {
        background: var(--rs-surface-hover, #292c31);
        color: var(--rs-text-primary, #e7e9ed);
      }
      @media (max-width: 640px) {
        .rs-meta, .rs-hide-narrow {
          display: none;
        }
        .rs-toolbar-wrap {
          top: 8px;
          right: 8px;
        }
      }
      @media (prefers-reduced-motion: reduce) {
        .rs-overlay, .rs-seg-btn, .rs-act-btn {
          transition: none;
        }
      }
    `;
    shadow.appendChild(componentStyle);

    const overlay = document.createElement("div");
    overlay.className = "rs-overlay";
    overlay.hidden = true;

    const toolbarWrap = document.createElement("div");
    toolbarWrap.className = "rs-toolbar-wrap";

    const sizeLabel = Settings ? Settings.formatBytes(inspection.byteLength) : `${inspection.byteLength} B`;

    toolbarWrap.innerHTML = `
      <div class="rs-toolbar" role="region" aria-label="RS JSON Visualize Controls">
        <span class="rs-brand" title="RS JSON Visualize">
          <svg width="16" height="14" viewBox="0 0 26 22" fill="none" aria-hidden="true">
            <line x1="6" y1="11" x2="20" y2="5" stroke="currentColor" stroke-opacity="0.45" stroke-width="1.8" stroke-linecap="round"/>
            <line x1="6" y1="11" x2="20" y2="17" stroke="currentColor" stroke-opacity="0.45" stroke-width="1.8" stroke-linecap="round"/>
            <circle cx="6" cy="11" r="2.7" fill="var(--rs-accent, #aabaf1)"/>
            <circle cx="20" cy="5" r="2.3" fill="var(--rs-success, #86b99a)"/>
            <circle cx="20" cy="17" r="2.3" fill="var(--rs-warning, #d3b285)"/>
          </svg>
        </span>
        <div class="rs-segmented" role="group" aria-label="View mode">
          <button class="rs-seg-btn is-active" type="button" data-mode="raw" aria-pressed="true">Raw</button>
          <button class="rs-seg-btn" type="button" data-mode="graph" aria-pressed="false">Graph</button>
          <button class="rs-seg-btn" type="button" data-mode="tree" aria-pressed="false">Tree</button>
        </div>
        <span class="rs-meta">${sizeLabel}</span>
        <span class="rs-div rs-hide-narrow" aria-hidden="true"></span>
        <button class="rs-act-btn rs-hide-narrow" type="button" data-action="copy" title="Copy raw JSON">Copy</button>
        <button class="rs-act-btn" type="button" data-action="editor" title="Open in Full Editor">Editor</button>
        <button class="rs-act-btn is-icon" type="button" data-action="menu" aria-expanded="false" aria-haspopup="menu" title="More actions & settings">···</button>
      </div>
      <div class="rs-menu" role="menu" hidden>
        <button class="rs-menu-item" type="button" role="menuitem" data-menu="fit">Fit Graph to Viewport</button>
        <button class="rs-menu-item" type="button" role="menuitem" data-menu="copy">Copy Raw JSON</button>
        <button class="rs-menu-item" type="button" role="menuitem" data-menu="options">Extension Settings...</button>
        <button class="rs-menu-item" type="button" role="menuitem" data-menu="hide">Hide In-Page Toolbar</button>
      </div>
    `;

    shadow.appendChild(overlay);
    shadow.appendChild(toolbarWrap);
    document.body.appendChild(host);

    const modeButtons = Array.from(toolbarWrap.querySelectorAll(".rs-seg-btn"));
    const copyBtn = toolbarWrap.querySelector('[data-action="copy"]');
    const editorBtn = toolbarWrap.querySelector('[data-action="editor"]');
    const menuBtn = toolbarWrap.querySelector('[data-action="menu"]');
    const menuEl = toolbarWrap.querySelector(".rs-menu");

    const sessionToken = createSessionToken();
    let currentMode = "raw";
    let iframe = null;
    let viewerReady = false;
    let sentRevision = 0;
    const docRevision = 1;
    let currentSettings = Settings ? Settings.migrateSettings(null) : {};
    let toolbarHidden = false;

    const applyHostTheme = (settingsObj) => {
      currentSettings = settingsObj;
      const theme = Settings ? Settings.resolveTheme(settingsObj) : "dark";
      host.dataset.theme = theme;
      if (iframe && iframe.contentWindow && viewerReady) {
        iframe.contentWindow.postMessage(
          {
            protocolVersion: 2,
            token: sessionToken,
            type: "rs-json-visualize:preferences",
            preferences: Settings.toWasmPreferences(settingsObj),
          },
          EXTENSION_ORIGIN
        );
      }
    };

    const closeMenu = () => {
      if (menuEl && !menuEl.hidden) {
        menuEl.hidden = true;
        menuBtn.setAttribute("aria-expanded", "false");
      }
    };

    const sendDocumentToViewer = (fitView) => {
      if (!iframe || !iframe.contentWindow || !viewerReady) return;
      if (sentRevision === docRevision) {
        iframe.contentWindow.postMessage(
          {
            protocolVersion: 2,
            token: sessionToken,
            type: "rs-json-visualize:viewMode",
            mode: currentMode === "tree" ? "tree" : "graph",
          },
          EXTENSION_ORIGIN
        );
        return;
      }
      sentRevision = docRevision;
      const prefs = Settings ? Settings.toWasmPreferences(currentSettings) : {};
      iframe.contentWindow.postMessage(
        {
          protocolVersion: 2,
          token: sessionToken,
          type: "rs-json-visualize:load",
          revision: docRevision,
          json: inspection.text,
          format: inspection.format || "json",
          theme: prefs.theme || "dark",
          direction: prefs.direction || "RIGHT",
          autoCollapseThreshold: prefs.autoCollapseThreshold,
          fitView,
        },
        EXTENSION_ORIGIN
      );
      if (currentMode === "tree") {
        iframe.contentWindow.postMessage(
          {
            protocolVersion: 2,
            token: sessionToken,
            type: "rs-json-visualize:viewMode",
            mode: "tree",
          },
          EXTENSION_ORIGIN
        );
      }
    };

    const setVisibilityOnViewer = (visible) => {
      if (!iframe || !iframe.contentWindow || !viewerReady) return;
      iframe.contentWindow.postMessage(
        {
          protocolVersion: 2,
          token: sessionToken,
          type: "rs-json-visualize:visibility",
          visible,
        },
        EXTENSION_ORIGIN
      );
    };

    const mountIframeOnce = () => {
      if (iframe) return;
      const theme = Settings ? Settings.resolveTheme(currentSettings) : "dark";
      iframe = document.createElement("iframe");
      iframe.className = "rs-viewer-frame";
      iframe.title = "RS JSON Visualize Graph Viewer";
      iframe.src = chrome.runtime.getURL(
        `viewer.html?token=${encodeURIComponent(sessionToken)}&theme=${encodeURIComponent(theme)}`
      );
      iframe.allow = "clipboard-write";
      overlay.appendChild(iframe);
    };

    const updateModeButtons = (mode) => {
      for (const btn of modeButtons) {
        const active = btn.dataset.mode === mode;
        btn.classList.toggle("is-active", active);
        btn.setAttribute("aria-pressed", String(active));
      }
    };

    const setMode = (mode) => {
      const normalized = mode === "tree" ? "tree" : mode === "graph" ? "graph" : "raw";
      if (toolbarHidden && normalized !== "raw") {
        toolbarHidden = false;
        toolbarWrap.hidden = false;
      }
      currentMode = normalized;
      updateModeButtons(normalized);
      closeMenu();

      if (normalized === "raw") {
        overlay.hidden = true;
        setVisibilityOnViewer(false);
        return;
      }

      overlay.hidden = false;
      window.requestAnimationFrame(() => {
        if (overlay.hidden) return;
        if (!iframe) {
          mountIframeOnce();
        } else {
          setVisibilityOnViewer(true);
          sendDocumentToViewer(false);
          try {
            iframe.contentWindow.focus();
          } catch (_) {}
        }
      });
    };

    const copyRawPayload = async () => {
      try {
        await navigator.clipboard.writeText(inspection.text);
        if (copyBtn) {
          const orig = copyBtn.textContent;
          copyBtn.textContent = "Copied";
          setTimeout(() => {
            copyBtn.textContent = orig;
          }, 1300);
        }
      } catch (_) {}
    };

    const openInFullEditor = () => {
      chrome.runtime.sendMessage({
        type: "rs-json-visualize:openEditor",
        text: inspection.text,
        format: inspection.format || "json",
        sourceTitle: document.title || location.href,
      });
    };

    modeButtons.forEach((btn, idx) => {
      btn.addEventListener("click", () => setMode(btn.dataset.mode));
      btn.addEventListener("keydown", (ev) => {
        if (ev.key === "ArrowRight") {
          ev.preventDefault();
          const next = modeButtons[(idx + 1) % modeButtons.length];
          next.focus();
          setMode(next.dataset.mode);
        } else if (ev.key === "ArrowLeft") {
          ev.preventDefault();
          const prev = modeButtons[(idx - 1 + modeButtons.length) % modeButtons.length];
          prev.focus();
          setMode(prev.dataset.mode);
        }
      });
    });

    if (copyBtn) copyBtn.addEventListener("click", copyRawPayload);
    if (editorBtn) editorBtn.addEventListener("click", openInFullEditor);

    if (menuBtn && menuEl) {
      menuBtn.addEventListener("click", (ev) => {
        ev.stopPropagation();
        const nextOpen = menuEl.hidden;
        menuEl.hidden = !nextOpen;
        menuBtn.setAttribute("aria-expanded", String(nextOpen));
      });
      menuEl.addEventListener("click", (ev) => {
        const target = ev.target && ev.target.closest("[data-menu]");
        if (!target) return;
        const cmd = target.dataset.menu;
        closeMenu();
        if (cmd === "copy") {
          copyRawPayload();
        } else if (cmd === "options") {
          chrome.runtime.sendMessage({ type: "rs-json-visualize:openOptions" });
        } else if (cmd === "hide") {
          setMode("raw");
          toolbarHidden = true;
          toolbarWrap.hidden = true;
        } else if (cmd === "fit") {
          if (currentMode === "raw") setMode("graph");
          if (iframe && iframe.contentWindow && viewerReady) {
            iframe.contentWindow.postMessage(
              {
                protocolVersion: 2,
                token: sessionToken,
                type: "rs-json-visualize:action",
                action: "fitView",
              },
              EXTENSION_ORIGIN
            );
          }
        }
      });
    }

    document.addEventListener("click", (ev) => {
      if (!menuEl || menuEl.hidden) return;
      const path = typeof ev.composedPath === "function" ? ev.composedPath() : [];
      if (!path.includes(toolbarWrap)) {
        closeMenu();
      }
    });

    window.addEventListener("message", (event) => {
      if (!iframe || event.source !== iframe.contentWindow) return;
      if (event.origin !== EXTENSION_ORIGIN) return;
      const data = event.data;
      if (!data || typeof data !== "object" || data.token !== sessionToken) return;

      if (data.type === "rs-json-visualize:ready") {
        viewerReady = true;
        sendDocumentToViewer(true);
        if (!overlay.hidden) {
          setVisibilityOnViewer(true);
          try {
            iframe.contentWindow.focus();
          } catch (_) {}
        } else {
          setVisibilityOnViewer(false);
        }
      } else if (data.type === "rs-json-visualize:viewModeChanged") {
        if (data.mode === "graph" || data.mode === "tree") {
          currentMode = data.mode;
          updateModeButtons(data.mode);
        }
      } else if (data.type === "rs-json-visualize:openEditor") {
        openInFullEditor();
      } else if (data.type === "rs-json-visualize:escape") {
        setMode("raw");
        const rawBtn = modeButtons.find((b) => b.dataset.mode === "raw");
        if (rawBtn) rawBtn.focus();
      }
    });

    window.addEventListener(
      "keydown",
      (ev) => {
        if (ev.key !== "Escape") return;
        if (menuEl && !menuEl.hidden) {
          ev.stopPropagation();
          closeMenu();
          menuBtn.focus();
          return;
        }
        if (!overlay.hidden) {
          ev.stopPropagation();
          setMode("raw");
          const rawBtn = modeButtons.find((b) => b.dataset.mode === "raw");
          if (rawBtn) rawBtn.focus();
        }
      },
      true
    );

    if (window.matchMedia) {
      window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
        if (currentSettings.appearance === "system") {
          applyHostTheme(currentSettings);
        }
      });
    }

    if (Settings) {
      Settings.subscribeSettings((updated) => applyHostTheme(updated));
    }

    controller = {
      setMode,
      applyHostTheme,
      openInFullEditor,
      getMode: () => currentMode,
      isToolbarHidden: () => toolbarHidden,
      showToolbar: () => {
        toolbarHidden = false;
        toolbarWrap.hidden = false;
      },
    };
    return controller;
  }

  async function bootAutoDetect() {
    if (!Settings) return;
    const settings = await Settings.loadSettings();
    const inspection = inspectDocumentJson();
    if (!inspection.detected) return;
    if (!settings.autoDetectJson) return;

    const ctrl = ensureController(inspection);
    if (!ctrl) return;
    ctrl.applyHostTheme(settings);

    const thresholdBytes = (settings.largeDocThresholdKb || 512) * 1024;
    const isLarge = inspection.byteLength > thresholdBytes;
    const targetMode =
      isLarge && settings.largeDocMode === "raw-first"
        ? "raw"
        : settings.defaultView || "raw";
    ctrl.setMode(targetMode);
  }

  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (!msg || typeof msg !== "object") return false;

    if (msg.type === "rs-json-visualize:probe") {
      Settings.loadSettings().then((settings) => {
        const info = inspectDocumentJson();
        const thresholdBytes = (settings.largeDocThresholdKb || 512) * 1024;
        sendResponse({
          detected: info.detected,
          pageKind: info.pageKind,
          format: info.format,
          byteLength: info.byteLength,
          isLarge: info.byteLength > thresholdBytes,
          error: info.error,
          mode: controller ? controller.getMode() : "raw",
          toolbarMounted: Boolean(controller),
          toolbarHidden: controller ? controller.isToolbarHidden() : false,
        });
      });
      return true;
    }

    if (msg.type === "rs-json-visualize:setMode") {
      Settings.loadSettings().then((settings) => {
        const info = inspectDocumentJson();
        if (!info.detected && !info.text.trim()) {
          sendResponse({ ok: false, error: info.error || "No structured JSON found on this page." });
          return;
        }
        const ctrl = ensureController(info);
        if (!ctrl) {
          sendResponse({ ok: false, error: "Page body is unavailable." });
          return;
        }
        ctrl.showToolbar();
        ctrl.applyHostTheme(settings);
        ctrl.setMode(msg.mode || "graph");
        sendResponse({ ok: true, mode: ctrl.getMode() });
      });
      return true;
    }

    if (msg.type === "rs-json-visualize:openInEditor") {
      const info = inspectDocumentJson();
      chrome.runtime.sendMessage(
        {
          type: "rs-json-visualize:openEditor",
          text: info.text,
          format: info.format || "json",
          sourceTitle: document.title || location.href,
        },
        (res) => sendResponse(res || { ok: true })
      );
      return true;
    }

    return false;
  });

  bootAutoDetect();
})();

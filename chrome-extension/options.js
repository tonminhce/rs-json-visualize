(() => {
  "use strict";

  const Settings = globalThis.RsJsonSettings;

  const saveIndicator = document.getElementById("saveIndicator");
  const openEditorBtn = document.getElementById("openEditorBtn");
  const resetBtn = document.getElementById("resetBtn");
  const schemaVerLabel = document.getElementById("schemaVerLabel");

  const appearanceBtns = Array.from(document.querySelectorAll('[data-setting="appearance"]'));
  const reducedMotionSelect = document.getElementById("reducedMotionSelect");
  const uiFontRange = document.getElementById("uiFontRange");
  const uiFontValue = document.getElementById("uiFontValue");
  const codeFontRange = document.getElementById("codeFontRange");
  const codeFontValue = document.getElementById("codeFontValue");

  const autoDetectCheck = document.getElementById("autoDetectCheck");
  const defaultViewSelect = document.getElementById("defaultViewSelect");
  const largeDocModeSelect = document.getElementById("largeDocModeSelect");
  const largeDocKbInput = document.getElementById("largeDocKbInput");

  const directionSelect = document.getElementById("directionSelect");
  const collapseThreshSelect = document.getElementById("collapseThreshSelect");
  const showMinimapCheck = document.getElementById("showMinimapCheck");
  const zoomOnScrollCheck = document.getElementById("zoomOnScrollCheck");

  let savedTimer = null;

  function flashSaved(msg) {
    saveIndicator.textContent = msg || "Saved";
    if (savedTimer) clearTimeout(savedTimer);
    savedTimer = setTimeout(() => {
      saveIndicator.textContent = "Synced";
    }, 1500);
  }

  function renderSettings(s) {
    document.documentElement.dataset.theme = Settings.resolveTheme(s);

    for (const btn of appearanceBtns) {
      const active = btn.dataset.value === s.appearance;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-pressed", String(active));
    }

    reducedMotionSelect.value = s.reducedMotion;
    uiFontRange.value = String(s.uiFontSize);
    uiFontValue.textContent = `${s.uiFontSize} px`;
    codeFontRange.value = String(s.codeFontSize);
    codeFontValue.textContent = `${s.codeFontSize} px`;

    autoDetectCheck.checked = Boolean(s.autoDetectJson);
    defaultViewSelect.value = s.defaultView;
    largeDocModeSelect.value = s.largeDocMode;
    largeDocKbInput.value = String(s.largeDocThresholdKb);

    directionSelect.value = s.layoutDirection;
    collapseThreshSelect.value = String(s.autoCollapseThreshold);
    showMinimapCheck.checked = Boolean(s.showMinimap);
    zoomOnScrollCheck.checked = Boolean(s.zoomOnScroll);
    schemaVerLabel.textContent = `v${Settings.SETTINGS_SCHEMA_VERSION}`;
  }

  async function patchAndRender(patch, statusText) {
    const next = await Settings.saveSettings(patch);
    renderSettings(next);
    flashSaved(statusText || "Saved");
  }

  appearanceBtns.forEach((btn) => {
    btn.addEventListener("click", () => patchAndRender({ appearance: btn.dataset.value }));
  });
  reducedMotionSelect.addEventListener("change", () =>
    patchAndRender({ reducedMotion: reducedMotionSelect.value })
  );
  uiFontRange.addEventListener("input", () => {
    uiFontValue.textContent = `${uiFontRange.value} px`;
  });
  uiFontRange.addEventListener("change", () =>
    patchAndRender({ uiFontSize: Number(uiFontRange.value) })
  );
  codeFontRange.addEventListener("input", () => {
    codeFontValue.textContent = `${codeFontRange.value} px`;
  });
  codeFontRange.addEventListener("change", () =>
    patchAndRender({ codeFontSize: Number(codeFontRange.value) })
  );

  autoDetectCheck.addEventListener("change", () =>
    patchAndRender({ autoDetectJson: autoDetectCheck.checked })
  );
  defaultViewSelect.addEventListener("change", () =>
    patchAndRender({ defaultView: defaultViewSelect.value })
  );
  largeDocModeSelect.addEventListener("change", () =>
    patchAndRender({ largeDocMode: largeDocModeSelect.value })
  );
  largeDocKbInput.addEventListener("change", () =>
    patchAndRender({ largeDocThresholdKb: Number(largeDocKbInput.value) })
  );

  directionSelect.addEventListener("change", () =>
    patchAndRender({ layoutDirection: directionSelect.value })
  );
  collapseThreshSelect.addEventListener("change", () =>
    patchAndRender({ autoCollapseThreshold: Number(collapseThreshSelect.value) })
  );
  showMinimapCheck.addEventListener("change", () =>
    patchAndRender({ showMinimap: showMinimapCheck.checked })
  );
  zoomOnScrollCheck.addEventListener("change", () =>
    patchAndRender({ zoomOnScroll: zoomOnScrollCheck.checked })
  );

  resetBtn.addEventListener("click", async () => {
    const next = await Settings.resetSettings();
    renderSettings(next);
    flashSaved("Defaults restored");
  });

  openEditorBtn.addEventListener("click", () => {
    chrome.runtime.sendMessage({ type: "rs-json-visualize:openEditor" });
  });

  async function init() {
    const settings = await Settings.loadSettings();
    renderSettings(settings);
    Settings.subscribeSettings((next) => renderSettings(next));
  }

  init();
})();

(function (globalScope) {
  "use strict";

  const STORAGE_KEY = "rsJsonSettings";
  const THEME_HINT_KEY = "rs_json_theme_hint";
  const SETTINGS_SCHEMA_VERSION = 1;

  const DEFAULT_SETTINGS = Object.freeze({
    schemaVersion: SETTINGS_SCHEMA_VERSION,
    appearance: "system",
    defaultView: "raw",
    autoDetectJson: true,
    layoutDirection: "RIGHT",
    autoCollapseThreshold: 1500,
    showMinimap: true,
    zoomOnScroll: false,
    reducedMotion: "system",
    uiFontSize: 13,
    codeFontSize: 13,
    largeDocMode: "auto-collapse",
    largeDocThresholdKb: 512,
  });

  function clampNum(val, min, max, fallback) {
    const n = Number(val);
    if (!Number.isFinite(n)) return fallback;
    return Math.min(max, Math.max(min, Math.round(n)));
  }

  function migrateSettings(raw) {
    const src = raw && typeof raw === "object" ? raw : {};
    const appearance = ["system", "dark", "light"].includes(src.appearance)
      ? src.appearance
      : DEFAULT_SETTINGS.appearance;
    const defaultView = ["raw", "graph", "tree"].includes(src.defaultView)
      ? src.defaultView
      : DEFAULT_SETTINGS.defaultView;
    const layoutDirection = ["RIGHT", "DOWN", "LEFT", "UP"].includes(src.layoutDirection)
      ? src.layoutDirection
      : DEFAULT_SETTINGS.layoutDirection;
    const allowedThresh = [0, 500, 1500, 5000, 15000];
    const autoCollapseThreshold = allowedThresh.includes(Number(src.autoCollapseThreshold))
      ? Number(src.autoCollapseThreshold)
      : DEFAULT_SETTINGS.autoCollapseThreshold;
    const reducedMotion = ["system", "on", "off"].includes(src.reducedMotion)
      ? src.reducedMotion
      : DEFAULT_SETTINGS.reducedMotion;
    const largeDocMode = ["raw-first", "auto-collapse", "full"].includes(src.largeDocMode)
      ? src.largeDocMode
      : DEFAULT_SETTINGS.largeDocMode;

    return {
      schemaVersion: SETTINGS_SCHEMA_VERSION,
      appearance,
      defaultView,
      autoDetectJson:
        typeof src.autoDetectJson === "boolean"
          ? src.autoDetectJson
          : DEFAULT_SETTINGS.autoDetectJson,
      layoutDirection,
      autoCollapseThreshold,
      showMinimap:
        typeof src.showMinimap === "boolean" ? src.showMinimap : DEFAULT_SETTINGS.showMinimap,
      zoomOnScroll:
        typeof src.zoomOnScroll === "boolean" ? src.zoomOnScroll : DEFAULT_SETTINGS.zoomOnScroll,
      reducedMotion,
      uiFontSize: clampNum(src.uiFontSize, 11, 16, DEFAULT_SETTINGS.uiFontSize),
      codeFontSize: clampNum(src.codeFontSize, 11, 18, DEFAULT_SETTINGS.codeFontSize),
      largeDocMode,
      largeDocThresholdKb: clampNum(
        src.largeDocThresholdKb,
        64,
        10240,
        DEFAULT_SETTINGS.largeDocThresholdKb
      ),
    };
  }

  function getStorageArea() {
    if (typeof chrome !== "undefined" && chrome.storage) {
      return chrome.storage.sync || chrome.storage.local || null;
    }
    return null;
  }

  function persistThemeHint(settings) {
    try {
      if (
        typeof location !== "undefined" &&
        location.protocol === "chrome-extension:" &&
        typeof localStorage !== "undefined"
      ) {
        const resolved = resolveTheme(settings);
        localStorage.setItem(THEME_HINT_KEY, settings.appearance === "system" ? "system:" + resolved : resolved);
      }
    } catch (_) {}
  }

  function resolveTheme(settings) {
    const mode = settings && settings.appearance ? settings.appearance : "system";
    if (mode === "light") return "light";
    if (mode === "dark") return "dark";
    if (
      typeof globalScope.matchMedia === "function" &&
      globalScope.matchMedia("(prefers-color-scheme: light)").matches
    ) {
      return "light";
    }
    return "dark";
  }

  function resolveReducedMotion(settings) {
    const mode = settings && settings.reducedMotion ? settings.reducedMotion : "system";
    if (mode === "on") return true;
    if (mode === "off") return false;
    return Boolean(
      typeof globalScope.matchMedia === "function" &&
        globalScope.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
  }

  async function loadSettings() {
    const area = getStorageArea();
    if (!area) {
      try {
        if (typeof localStorage !== "undefined") {
          const raw = localStorage.getItem(STORAGE_KEY);
          return migrateSettings(raw ? JSON.parse(raw) : null);
        }
      } catch (_) {}
      return migrateSettings(null);
    }
    try {
      const data = await area.get(STORAGE_KEY);
      const settings = migrateSettings(data ? data[STORAGE_KEY] : null);
      persistThemeHint(settings);
      return settings;
    } catch (_) {
      return migrateSettings(null);
    }
  }

  async function saveSettings(patch) {
    const current = await loadSettings();
    const next = migrateSettings({ ...current, ...(patch || {}) });
    persistThemeHint(next);
    const area = getStorageArea();
    if (area) {
      await area.set({ [STORAGE_KEY]: next });
    } else if (typeof localStorage !== "undefined") {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
      } catch (_) {}
    }
    return next;
  }

  async function resetSettings() {
    const next = migrateSettings(DEFAULT_SETTINGS);
    persistThemeHint(next);
    const area = getStorageArea();
    if (area) {
      await area.set({ [STORAGE_KEY]: next });
    } else if (typeof localStorage !== "undefined") {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
      } catch (_) {}
    }
    return next;
  }

  function subscribeSettings(callback) {
    if (typeof chrome === "undefined" || !chrome.storage || !chrome.storage.onChanged) {
      return () => {};
    }
    const listener = (changes) => {
      if (changes && changes[STORAGE_KEY]) {
        const next = migrateSettings(changes[STORAGE_KEY].newValue);
        persistThemeHint(next);
        callback(next);
      }
    };
    chrome.storage.onChanged.addListener(listener);
    return () => chrome.storage.onChanged.removeListener(listener);
  }

  function toWasmPreferences(settings) {
    const largeCollapse =
      settings.largeDocMode === "full"
        ? { threshold: 0, enableAuto: false }
        : {
            threshold: settings.autoCollapseThreshold,
            enableAuto: settings.autoCollapseThreshold > 0,
          };

    return {
      theme: resolveTheme(settings),
      direction: settings.layoutDirection,
      autoCollapseThreshold: largeCollapse.threshold,
      largeDocAutoCollapse: largeCollapse.enableAuto,
      showMinimap: settings.showMinimap,
      zoomOnScroll: settings.zoomOnScroll,
      reducedMotion: resolveReducedMotion(settings),
      uiFontSize: settings.uiFontSize,
      codeFontSize: settings.codeFontSize,
    };
  }

  function formatBytes(bytes) {
    if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }

  globalScope.RsJsonSettings = {
    STORAGE_KEY,
    SETTINGS_SCHEMA_VERSION,
    DEFAULT_SETTINGS,
    migrateSettings,
    loadSettings,
    saveSettings,
    resetSettings,
    subscribeSettings,
    resolveTheme,
    resolveReducedMotion,
    toWasmPreferences,
    formatBytes,
  };
})(typeof globalThis !== "undefined" ? globalThis : self);

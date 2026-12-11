import { mountExtensionWasmSurface } from "./shared/wasm-host.js";

const params = new URLSearchParams(location.search);
const handoffId = params.get("handoff") || "";
const startupAction = params.get("action") || "";

window.__RS_JSON_VALIDATE_MESSAGE__ = (ev) => {
  return Boolean(ev && ev.source === window && ev.origin === location.origin);
};

async function deliverInitialEditorIntent(settings) {
  const prefs = window.RsJsonSettings.toWasmPreferences(settings);

  if (handoffId && typeof chrome !== "undefined" && chrome.runtime && chrome.runtime.sendMessage) {
    try {
      const resp = await chrome.runtime.sendMessage({
        type: "rs-json-visualize:consumeHandoff",
        id: handoffId,
      });
      if (resp && resp.ok && resp.payload && typeof resp.payload.text === "string") {
        window.postMessage(
          {
            protocolVersion: 2,
            type: "rs-json-visualize:load",
            revision: 1,
            json: resp.payload.text,
            format: resp.payload.format || "json",
            theme: prefs.theme,
            direction: prefs.direction,
            autoCollapseThreshold: prefs.autoCollapseThreshold,
            fitView: true,
          },
          location.origin
        );
      } else {
        window.postMessage(
          {
            protocolVersion: 2,
            type: "rs-json-visualize:load",
            revision: 1,
            json: "",
            format: "json",
            theme: prefs.theme,
            fitView: false,
          },
          location.origin
        );
      }
    } catch (_) {
      window.postMessage(
        {
          protocolVersion: 2,
          type: "rs-json-visualize:load",
          revision: 1,
          json: "",
          format: "json",
          theme: prefs.theme,
          fitView: false,
        },
        location.origin
      );
    }
  }

  if (startupAction === "import") {
    window.postMessage(
      {
        protocolVersion: 2,
        type: "rs-json-visualize:action",
        action: "openImport",
      },
      location.origin
    );
  }
}

mountExtensionWasmSurface({
  profile: "chrome_editor",
  onAfterWasmStart: deliverInitialEditorIntent,
});

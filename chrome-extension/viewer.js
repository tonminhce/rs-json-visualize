import { mountExtensionWasmSurface } from "./shared/wasm-host.js";

const params = new URLSearchParams(location.search);
const expectedToken = params.get("token") || "";

function resolveTrustedParentOrigin() {
  if (!document.referrer) return null;
  try {
    const origin = new URL(document.referrer).origin;
    return origin && origin !== "null" ? origin : null;
  } catch (_) {
    return null;
  }
}

let trustedParentOrigin = resolveTrustedParentOrigin();

// Enforce source, origin, and ephemeral token on host <-> extension iframe messages.
window.__RS_JSON_VALIDATE_MESSAGE__ = (ev) => {
  if (!ev) return false;
  if (ev.source === window) {
    return ev.origin === location.origin;
  }
  if (ev.source !== window.parent) return false;
  if (trustedParentOrigin && ev.origin !== trustedParentOrigin) return false;
  const data = ev.data;
  if (!data || typeof data !== "object") return false;
  if (expectedToken && data.token !== expectedToken) return false;
  if (!trustedParentOrigin && ev.origin && ev.origin !== "null") {
    trustedParentOrigin = ev.origin;
  }
  return true;
};

window.__RS_JSON_POST_PARENT__ = (msg) => {
  if (!window.parent || window.parent === window) return;
  const payload = expectedToken ? { ...msg, token: expectedToken } : msg;
  const targetOrigin = trustedParentOrigin || "*";
  window.parent.postMessage(payload, targetOrigin);
};

mountExtensionWasmSurface({
  profile: "chrome_viewer",
  enableRawFallback: true,
});

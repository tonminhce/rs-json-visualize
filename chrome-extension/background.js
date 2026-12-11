"use strict";

importScripts("shared/settings.js");

const HANDOFF_TTL_MS = 60 * 1000;
const SESSION_PREFIX = "handoff:";
const MEMORY_HANDOFFS = new Map();

function sweepExpiredMemory() {
  const now = Date.now();
  for (const [key, entry] of MEMORY_HANDOFFS.entries()) {
    if (!entry || now - entry.createdAt > HANDOFF_TTL_MS) {
      MEMORY_HANDOFFS.delete(key);
    }
  }
}

async function storeHandoff(payload) {
  sweepExpiredMemory();
  const id =
    typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
  const entry = {
    text: typeof payload.text === "string" ? payload.text : "",
    format: typeof payload.format === "string" ? payload.format : "json",
    sourceTitle: typeof payload.sourceTitle === "string" ? payload.sourceTitle : "",
    createdAt: Date.now(),
  };

  MEMORY_HANDOFFS.set(id, entry);

  // Ephemeral session backup in case MV3 worker hibernates before the editor tab mounts.
  if (chrome.storage && chrome.storage.session) {
    try {
      await chrome.storage.session.set({ [`${SESSION_PREFIX}${id}`]: entry });
    } catch (_) {
      // Ignore quota errors on multi-megabyte documents; in-memory map handles same-session transfer.
    }
  }
  return id;
}

async function consumeHandoff(id) {
  sweepExpiredMemory();
  if (!id || typeof id !== "string") return null;

  let entry = MEMORY_HANDOFFS.get(id) || null;
  MEMORY_HANDOFFS.delete(id);

  if (chrome.storage && chrome.storage.session) {
    const key = `${SESSION_PREFIX}${id}`;
    try {
      if (!entry) {
        const res = await chrome.storage.session.get(key);
        entry = res ? res[key] || null : null;
      }
      await chrome.storage.session.remove(key);
    } catch (_) {}
  }

  if (!entry || Date.now() - entry.createdAt > HANDOFF_TTL_MS) {
    return null;
  }
  return entry;
}

chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  if (!message || typeof message !== "object") return false;

  if (message.type === "rs-json-visualize:handoffDocument") {
    storeHandoff(message)
      .then((id) => sendResponse({ ok: true, id }))
      .catch((err) => sendResponse({ ok: false, error: String(err) }));
    return true;
  }

  if (message.type === "rs-json-visualize:consumeHandoff") {
    consumeHandoff(message.id)
      .then((entry) => {
        if (entry) {
          sendResponse({ ok: true, payload: entry });
        } else {
          sendResponse({ ok: false, error: "Document handoff expired or missing." });
        }
      })
      .catch((err) => sendResponse({ ok: false, error: String(err) }));
    return true;
  }

  if (message.type === "rs-json-visualize:openEditor") {
    (async () => {
      let url = chrome.runtime.getURL("editor.html");
      const query = [];
      if (typeof message.text === "string" && message.text.length > 0) {
        const id = await storeHandoff(message);
        query.push(`handoff=${encodeURIComponent(id)}`);
      }
      if (typeof message.action === "string" && message.action.length > 0) {
        query.push(`action=${encodeURIComponent(message.action)}`);
      }
      if (query.length > 0) {
        url += `?${query.join("&")}`;
      }
      await chrome.tabs.create({ url });
      sendResponse({ ok: true });
    })().catch((err) => sendResponse({ ok: false, error: String(err) }));
    return true;
  }

  if (message.type === "rs-json-visualize:openOptions") {
    chrome.runtime
      .openOptionsPage()
      .then(() => sendResponse({ ok: true }))
      .catch((err) => sendResponse({ ok: false, error: String(err) }));
    return true;
  }

  return false;
});

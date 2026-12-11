(() => {
  if (window.top !== window) return;
  if (!document.body) return;
  if (document.getElementById("rs-json-toggle")) return;

  const rawJson = extractJsonSource();
  if (!rawJson) return;

  mountToggleAndOverlay(rawJson);
})();

function extractJsonSource() {
  const contentType = (document.contentType || "").toLowerCase();
  if (!contentType.includes("json")) return null;

  const pre = document.body.querySelector("pre");
  const raw = (
    (pre ? pre.textContent : null) ||
    document.body.innerText ||
    document.body.textContent ||
    ""
  ).trim();
  if (!raw) return null;

  try {
    JSON.parse(raw);
    return raw;
  } catch {
    return null;
  }
}

function detectTheme() {
  return window.matchMedia &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

function mountToggleAndOverlay(rawJson) {
  const toggleRoot = document.createElement("div");
  toggleRoot.id = "rs-json-toggle";
  toggleRoot.innerHTML = [
    '<div class="rs-json-segmented" role="group" aria-label="RS JSON Visualize view mode">',
    '  <button class="rs-json-toggle-btn is-active" type="button" data-mode="raw" aria-pressed="true">Raw</button>',
    '  <button class="rs-json-toggle-btn" type="button" data-mode="graph" aria-pressed="false">Graph</button>',
    "</div>",
  ].join("");

  const overlay = document.createElement("div");
  overlay.id = "rs-json-overlay";
  overlay.hidden = true;

  document.body.appendChild(overlay);
  document.body.appendChild(toggleRoot);

  const rawBtn = toggleRoot.querySelector('[data-mode="raw"]');
  const graphBtn = toggleRoot.querySelector('[data-mode="graph"]');
  if (!rawBtn || !graphBtn) return;

  let iframe = null;
  let viewerReady = false;
  let payloadSent = false;

  const sendPayload = (fitView) => {
    if (!iframe || !iframe.contentWindow) return;
    iframe.contentWindow.postMessage(
      {
        type: "rs-json-visualize:load",
        json: rawJson,
        format: "json",
        theme: detectTheme(),
        fitView,
      },
      "*"
    );
  };

  const ensureIframeMounted = () => {
    if (iframe) {
      // WASM instance stays warm across Raw <-> Graph toggles.
      if (viewerReady) {
        if (!payloadSent) {
          payloadSent = true;
          sendPayload(true);
        } else {
          sendPayload(false);
        }
        try {
          iframe.contentWindow.focus();
        } catch (_) {
          // Cross-origin frame focus ignored safely.
        }
      }
      return;
    }
    iframe = document.createElement("iframe");
    iframe.id = "rs-json-viewer-frame";
    iframe.title = "RS JSON Visualize Graph Viewer";
    iframe.src = chrome.runtime.getURL("viewer.html");
    iframe.allow = "clipboard-write";
    overlay.appendChild(iframe);
  };

  const setMode = (mode) => {
    const isGraph = mode === "graph";
    overlay.hidden = !isGraph;
    rawBtn.classList.toggle("is-active", !isGraph);
    graphBtn.classList.toggle("is-active", isGraph);
    rawBtn.setAttribute("aria-pressed", String(!isGraph));
    graphBtn.setAttribute("aria-pressed", String(isGraph));

    if (isGraph) {
      window.requestAnimationFrame(() => {
        if (!overlay.hidden) ensureIframeMounted();
      });
    }
  };

  window.addEventListener("message", (event) => {
    if (!iframe || event.source !== iframe.contentWindow) return;
    const data = event.data;
    if (!data || typeof data !== "object") return;
    if (data.type === "rs-json-visualize:ready") {
      viewerReady = true;
      payloadSent = true;
      sendPayload(true);
      if (!overlay.hidden) {
        try {
          iframe.contentWindow.focus();
        } catch (_) {}
      }
    } else if (data.type === "rs-json-visualize:escape") {
      setMode("raw");
      rawBtn.focus();
    }
  });

  if (window.matchMedia) {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    media.addEventListener("change", (ev) => {
      if (iframe && iframe.contentWindow && viewerReady) {
        iframe.contentWindow.postMessage(
          {
            type: "rs-json-visualize:load",
            theme: ev.matches ? "dark" : "light",
            fitView: false,
          },
          "*"
        );
      }
    });
  }

  rawBtn.addEventListener("click", () => setMode("raw"));
  graphBtn.addEventListener("click", () => setMode("graph"));
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.key !== "Escape") return;
      if (overlay.hidden) return;
      setMode("raw");
    },
    true
  );
}

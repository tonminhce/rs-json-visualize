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
    '<div class="rs-json-segmented" role="group" aria-label="JSON view mode">',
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

  const sendPayload = () => {
    if (!iframe || !iframe.contentWindow) return;
    iframe.contentWindow.postMessage(
      {
        type: "rs-json-visualize:load",
        json: rawJson,
        format: "json",
        theme: detectTheme(),
        fitView: true,
      },
      "*"
    );
  };

  const ensureIframeMounted = () => {
    if (iframe) {
      if (viewerReady) sendPayload();
      return;
    }
    iframe = document.createElement("iframe");
    iframe.id = "rs-json-viewer-frame";
    iframe.src = chrome.runtime.getURL("viewer.html");
    iframe.allow = "clipboard-write";
    overlay.appendChild(iframe);
  };

  const unmountIframe = () => {
    if (iframe) {
      iframe.remove();
      iframe = null;
      viewerReady = false;
    }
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
    } else {
      unmountIframe();
    }
  };

  window.addEventListener("message", (event) => {
    if (!iframe || event.source !== iframe.contentWindow) return;
    const data = event.data;
    if (!data || typeof data !== "object") return;
    if (data.type === "rs-json-visualize:ready") {
      viewerReady = true;
      sendPayload();
    } else if (data.type === "rs-json-visualize:escape") {
      setMode("raw");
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

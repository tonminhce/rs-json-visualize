(function () {
  "use strict";
  try {
    const params = new URLSearchParams(location.search);
    const paramTheme = params.get("theme");
    const sysDark =
      typeof matchMedia === "function" && matchMedia("(prefers-color-scheme: dark)").matches;
    let theme = null;

    if (paramTheme === "light" || paramTheme === "dark") {
      theme = paramTheme;
    } else if (typeof localStorage !== "undefined") {
      const hint = localStorage.getItem("rs_json_theme_hint");
      if (hint === "light" || hint === "dark") {
        theme = hint;
      } else if (hint && hint.startsWith("system:")) {
        theme = sysDark ? "dark" : "light";
      }
    }

    if (!theme) {
      theme = sysDark ? "dark" : "light";
    }
    document.documentElement.dataset.theme = theme;
  } catch (_) {
    document.documentElement.dataset.theme = "dark";
  }
})();

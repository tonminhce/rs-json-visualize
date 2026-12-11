#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const appRoot = path.resolve(__dirname, "..");
const tokensPath = path.join(appRoot, "tokens", "design-tokens.json");
const tokens = JSON.parse(fs.readFileSync(tokensPath, "utf8"));
const checkOnly = process.argv.includes("--check");

const PALETTE_KEYS = [
  "canvas",
  "surface",
  "surface_elevated",
  "surface_hover",
  "surface_active",
  "border_subtle",
  "border_default",
  "border_strong",
  "text_primary",
  "text_secondary",
  "text_muted",
  "accent",
  "accent_subtle",
  "accent_border",
  "accent_fg",
  "success",
  "success_subtle",
  "warning",
  "error",
  "error_subtle",
  "syn_key",
  "syn_string",
  "syn_number",
  "syn_bool",
  "syn_null",
  "syn_punct",
  "syn_comment",
  "grid_minor",
  "grid_major",
  "node_bg",
  "node_header_bg",
  "node_border",
  "node_border_hover",
  "node_border_selected",
  "node_divider",
  "edge_default",
  "edge_emphasis",
  "edge_hover",
  "backdrop",
  "search_match_bg",
  "search_match_bar",
  "search_active_bg",
  "search_active_bar",
];

function hexToRgbTuple(hex) {
  const clean = hex.replace(/^#/, "");
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return [r, g, b];
}

function toRustColor(val) {
  if (Array.isArray(val)) {
    const [r, g, b, a] = val;
    return `Color32::from_rgba_unmultiplied(${r}, ${g}, ${b}, ${a})`;
  }
  const [r, g, b] = hexToRgbTuple(val);
  const rh = r.toString(16).padStart(2, "0").toUpperCase();
  const gh = g.toString(16).padStart(2, "0").toUpperCase();
  const bh = b.toString(16).padStart(2, "0").toUpperCase();
  return `Color32::from_rgb(0x${rh}, 0x${gh}, 0x${bh})`;
}

function toCssColor(val) {
  if (Array.isArray(val)) {
    const [r, g, b, a] = val;
    const alpha = (a / 255).toFixed(3).replace(/\.?0+$/, "");
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }
  return val.toLowerCase();
}

function toCssVarName(key) {
  return `--rs-${key.replaceAll("_", "-")}`;
}

function f32Lit(n) {
  return Number.isInteger(n) ? `${n}.0` : String(n);
}

function secLit(ms) {
  return (ms / 1000).toFixed(3).replace(/0+$/, "").replace(/\.$/, ".0");
}

function buildRustTokens() {
  const s = tokens.spacing;
  const r = tokens.radii;
  const h = tokens.heights;
  const i = tokens.icons;
  const t = tokens.typography;
  const m = tokens.motionMs;

  const darkFields = PALETTE_KEYS.map(
    (k) => `        ${k}: ${toRustColor(tokens.dark[k])},`
  ).join("\n");
  const lightFields = PALETTE_KEYS.map(
    (k) => `        ${k}: ${toRustColor(tokens.light[k])},`
  ).join("\n");

  return `// GENERATED FROM tokens/design-tokens.json — DO NOT EDIT MANUALLY.
// Run \`node scripts/sync-tokens.mjs\` after updating tokens/design-tokens.json.

use super::ThemePalette;
use eframe::egui::Color32;

pub struct Tokens;

impl Tokens {
    // Spacing scale (logical points)
    pub const SPACE_XS: f32 = ${f32Lit(s.xs)};
    pub const SPACE_SM: f32 = ${f32Lit(s.sm)};
    pub const SPACE_MD: f32 = ${f32Lit(s.md)};
    pub const SPACE_LG: f32 = ${f32Lit(s.lg)};
    pub const SPACE_XL: f32 = ${f32Lit(s.xl)};
    pub const SPACE_XXL: f32 = ${f32Lit(s.xxl)};
    pub const SPACE_XXXL: f32 = ${f32Lit(s.xxxl)};

    // Corner radii
    pub const RADIUS_SM: u8 = ${r.sm};
    pub const RADIUS_MD: u8 = ${r.md};
    pub const RADIUS_NODE: u8 = ${r.node};
    pub const RADIUS_DIALOG: u8 = ${r.dialog};

    // Component heights
    pub const H_TOOLBAR: f32 = ${f32Lit(h.toolbar)};
    pub const H_STATUSBAR: f32 = ${f32Lit(h.statusbar)};
    pub const H_PANEL_HEADER: f32 = ${f32Lit(h.panel_header)};
    pub const H_CONTROL_SM: f32 = ${f32Lit(h.control_sm)};
    pub const H_CONTROL: f32 = ${f32Lit(h.control)};

    // Icon sizing
    pub const ICON_XS: f32 = ${f32Lit(i.xs)};
    pub const ICON_SM: f32 = ${f32Lit(i.sm)};
    pub const ICON_MD: f32 = ${f32Lit(i.md)};
    pub const ICON_LG: f32 = ${f32Lit(i.lg)};

    // Typography hierarchy
    pub const FONT_META: f32 = ${f32Lit(t.meta)};
    pub const FONT_SM: f32 = ${f32Lit(t.sm)};
    pub const FONT_BODY: f32 = ${f32Lit(t.body)};
    pub const FONT_TITLE: f32 = ${f32Lit(t.title)};
    pub const FONT_DIALOG: f32 = ${f32Lit(t.dialog)};
    pub const FONT_WELCOME: f32 = ${f32Lit(t.welcome)};

    // Motion durations (seconds)
    pub const DUR_PRESS: f32 = ${secLit(m.press)};
    pub const DUR_HOVER: f32 = ${secLit(m.hover)};
    pub const DUR_SELECT: f32 = ${secLit(m.select)};
    pub const DUR_TOOLTIP: f32 = ${secLit(m.tooltip)};
    pub const DUR_MODAL: f32 = ${secLit(m.modal)};
    pub const DUR_INSPECTOR: f32 = ${secLit(m.inspector)};
    pub const DUR_PALETTE: f32 = ${secLit(m.palette)};
    pub const DUR_CAMERA: f32 = ${secLit(m.camera)};
    pub const DUR_COPY: f32 = ${secLit(m.copy)};
    pub const DUR_INTRO: f32 = ${secLit(m.intro)};
}

pub(crate) fn palette_dark() -> ThemePalette {
    ThemePalette {
        dark: true,
${darkFields}
    }
}

pub(crate) fn palette_light() -> ThemePalette {
    ThemePalette {
        dark: false,
${lightFields}
    }
}
`;
}

function buildPaletteDeclBlock(paletteObj, indent = "  ") {
  return PALETTE_KEYS.map(
    (k) => `${indent}${toCssVarName(k)}: ${toCssColor(paletteObj[k])};`
  ).join("\n");
}

function buildSharedScaleDeclBlock(indent = "  ") {
  const s = tokens.spacing;
  const r = tokens.radii;
  const t = tokens.typography;
  const m = tokens.motionMs;
  return [
    `${indent}--rs-space-xs: ${s.xs}px;`,
    `${indent}--rs-space-sm: ${s.sm}px;`,
    `${indent}--rs-space-md: ${s.md}px;`,
    `${indent}--rs-space-lg: ${s.lg}px;`,
    `${indent}--rs-space-xl: ${s.xl}px;`,
    `${indent}--rs-radius-sm: ${r.sm}px;`,
    `${indent}--rs-radius-md: ${r.md}px;`,
    `${indent}--rs-radius-dialog: ${r.dialog}px;`,
    `${indent}--rs-font-ui: ${t.uiFamily};`,
    `${indent}--rs-font-mono: ${t.monoFamily};`,
    `${indent}--rs-ease: ${tokens.easing.standard};`,
    `${indent}--rs-dur-press: ${m.press}ms;`,
    `${indent}--rs-dur-hover: ${m.hover}ms;`,
    `${indent}--rs-dur-select: ${m.select}ms;`,
    `${indent}--rs-dur-tooltip: ${m.tooltip}ms;`,
    `${indent}--rs-dur-modal: ${m.modal}ms;`,
    `${indent}--rs-dur-inspector: ${m.inspector}ms;`,
    `${indent}--rs-dur-intro: ${m.intro}ms;`,
  ].join("\n");
}

function buildCssTokensFile() {
  return `/* GENERATED FROM tokens/design-tokens.json — DO NOT EDIT MANUALLY. */
/* Run \`node scripts/sync-tokens.mjs\` after updating tokens/design-tokens.json. */

:root {
  color-scheme: dark;
${buildSharedScaleDeclBlock()}
${buildPaletteDeclBlock(tokens.dark)}
}

:root[data-theme="light"] {
  color-scheme: light;
${buildPaletteDeclBlock(tokens.light)}
}

@media (prefers-color-scheme: light) {
  :root:not([data-theme="dark"]) {
    color-scheme: light;
${buildPaletteDeclBlock(tokens.light, "    ")}
  }
}
`;
}

function buildShadowTokensJs() {
  const css = `/* GENERATED FROM tokens/design-tokens.json */
:host {
  color-scheme: dark;
${buildSharedScaleDeclBlock()}
${buildPaletteDeclBlock(tokens.dark)}
}

:host([data-theme="light"]) {
  color-scheme: light;
${buildPaletteDeclBlock(tokens.light)}
}

@media (prefers-color-scheme: light) {
  :host(:not([data-theme="dark"])) {
    color-scheme: light;
${buildPaletteDeclBlock(tokens.light, "    ")}
  }
}
`;
  return `// GENERATED FROM tokens/design-tokens.json — DO NOT EDIT MANUALLY.
// Run \`node scripts/sync-tokens.mjs\` after updating tokens/design-tokens.json.
(function (globalScope) {
  globalScope.RS_JSON_SHADOW_TOKENS_CSS = ${JSON.stringify(css)};
})(typeof globalThis !== "undefined" ? globalThis : self);
`;
}

function buildVscodeTokensJs() {
  const pick = (p) => {
    const out = {};
    for (const k of PALETTE_KEYS) {
      out[k] = toCssColor(p[k]);
    }
    out.ease = tokens.easing.standard;
    out.introMs = tokens.motionMs.intro;
    out.modalMs = tokens.motionMs.modal;
    return out;
  };
  return `// GENERATED FROM tokens/design-tokens.json — DO NOT EDIT MANUALLY.
// Run \`node scripts/sync-tokens.mjs\` after updating tokens/design-tokens.json.
"use strict";

const DARK_TOKENS = ${JSON.stringify(pick(tokens.dark), null, 2)};

const LIGHT_TOKENS = ${JSON.stringify(pick(tokens.light), null, 2)};

module.exports = { DARK_TOKENS, LIGHT_TOKENS };
`;
}

const outputs = [
  { rel: "src/theme_tokens.rs", content: buildRustTokens() },
  { rel: "chrome-extension/shared/tokens.css", content: buildCssTokensFile() },
  { rel: "chrome-extension/shared/tokens-shadow.js", content: buildShadowTokensJs() },
  { rel: "web/tokens.css", content: buildCssTokensFile() },
  { rel: "vscode-extension/ext/tokens.js", content: buildVscodeTokensJs() },
];

let dirty = [];
for (const { rel, content } of outputs) {
  const full = path.join(appRoot, rel);
  const existing = fs.existsSync(full) ? fs.readFileSync(full, "utf8") : null;
  const normalizedNew = content.replaceAll("\r\n", "\n");
  const normalizedOld = existing !== null ? existing.replaceAll("\r\n", "\n") : null;
  if (normalizedNew !== normalizedOld) {
    if (checkOnly) {
      dirty.push(rel);
    } else {
      fs.mkdirSync(path.dirname(full), { recursive: true });
      fs.writeFileSync(full, normalizedNew, "utf8");
      console.log(`Synced ${rel}`);
    }
  }
}

if (checkOnly) {
  if (dirty.length > 0) {
    console.error("Out-of-sync token targets:\n" + dirty.map((d) => ` - ${d}`).join("\n"));
    process.exit(1);
  }
  console.log("All design token targets are in sync with tokens/design-tokens.json.");
} else if (dirty.length === 0) {
  console.log("Design tokens updated.");
}

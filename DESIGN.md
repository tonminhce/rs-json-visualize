# RS JSON Visualize — Design System (`Precision Graphite` & `Precision Alabaster`)

## 1. Design Philosophy

**RS JSON Visualize** pairs **Linear** visual precision, **Raycast** keyboard-first speed, **Zed** native performance density, and **LoopForge** purposeful motion across every target (Native Desktop, Web App, Embeddable Widget, Chrome MV3 Extension, and VS Code Webview Preview).

- **Data-first workspace**: Low-contrast structural chrome recedes so syntax, graph topology, and values remain effortless to read during extended inspection.
- **Single primary accent**: `#AABAF1` (Dark) / `#435CC8` (Light) is reserved strictly for selection, active navigation, keyboard focus rings, and primary CTAs.
- **Single Source of Truth Tokens**: All color palettes, syntax hues, spacing, heights, radii, font sizes, motion durations, and easing tokens live in `tokens/design-tokens.json` and deterministically sync via `node scripts/sync-tokens.mjs` into:
  - `src/theme_tokens.rs` (consumed by `src/theme.rs`)
  - `chrome-extension/shared/tokens.css` (Popup, Options, Viewer, Editor pages)
  - `chrome-extension/shared/tokens-shadow.js` (Chrome In-Page Shadow DOM toolbar)
  - `web/tokens.css` (Standalone Web Editor & Widget)
  - `vscode-extension/ext/tokens.js` (VS Code Extension Webview CSP-compliant HTML)
- **Zero theme flash**: Browser pages run `chrome-extension/shared/theme-init.js` synchronously before body paint using the `rs_json_theme_hint` persisted in `localStorage`, backed by `chrome.storage.sync` settings.

---

## 2. Color Tokens

### Precision Graphite (Dark Theme)

| Token | Hex / RGBA | Role |
|---|---|---|
| `canvas` | `#111214` | Primary canvas backdrop, code gutter, segmented shell |
| `surface` | `#191A1D` | Toolbars, side panels, dialogs, status bar, graph nodes |
| `surface_elevated` | `#25282D` | Secondary controls, keycaps, inspector property fills |
| `surface_hover` | `#292C31` | Row hover, button hover, active editor line band |
| `surface_active` | `#282D3A` | Active tabs, selected tree/list rows, active toggles |
| `border_subtle` | `#2B2D32` | Panel dividers, indentation guides, node dividers |
| `border_default` | `#34373D` | Control borders, node frames, search field |
| `border_strong` | `#41454E` | Focused inputs, dialog borders, hovered nodes |
| `text_primary` | `#E7E9ED` | Primary headings, active labels (`>= 4.5:1` WCAG AA verified) |
| `text_secondary` | `#B8BCC5` | Toolbar items, secondary labels, node titles |
| `text_muted` | `#90949F` | Metadata, counts, line numbers, edge labels, hints |
| `accent` | `#AABAF1` | Selection ring, active indicator, primary focus (`accent_fg`: `#111214`) |
| `success` | `#86B99A` | Valid status, local privacy badge |
| `warning` | `#D3B285` | Schema warnings, downscale notices |
| `error` | `#DF8585` | Syntax & schema errors |

### Precision Alabaster (Light Theme — Independently Designed)

| Token | Hex / RGBA | Role |
|---|---|---|
| `canvas` | `#F5F6F8` | Primary graph canvas, code gutter |
| `surface` | `#FFFFFF` | Toolbars, panels, dialogs, status bar, graph nodes |
| `surface_elevated` | `#F8F9FB` | Secondary controls, keycaps |
| `surface_hover` | `#EEF0F4` | Hover states, active editor line band |
| `surface_active` | `#E5EAF7` | Selected tree rows, active segments |
| `border_subtle` | `#E6E8EC` | Subtle dividers and indent guides |
| `border_default` | `#D5D9E1` | Standard control & node borders |
| `border_strong` | `#B8BFC9` | Dialog borders, hovered frames |
| `text_primary` | `#14171F` | Primary ink (`>= 4.5:1` WCAG AA verified) |
| `text_secondary` | `#4B5262` | Secondary labels |
| `text_muted` | `#737B8C` | Metadata and muted hints |
| `accent` | `#435CC8` | Selection, focus ring, primary action (`accent_fg`: `#FFFFFF`) |
| `success` | `#2C7A52` | Valid badge |
| `warning` | `#9A6B26` | Caution notices |
| `error` | `#B93F44` | Errors |

### Restrained Syntax Tokens

| Semantic Role | Dark | Light |
|---|---|---|
| Keys (`syn_key`) | `#B4C2EE` | `#354C9E` |
| Strings (`syn_string`) | `#A8C6A4` | `#2B6E49` |
| Numbers (`syn_number`) | `#D3B285` | `#945B1A` |
| Booleans (`syn_bool`) | `#C2A5D7` | `#74479C` |
| Null (`syn_null`) | `#858B96` | `#7C8494` |
| Punctuation (`syn_punct`) | `#6E7380` | `#8890A0` |
| Comments (`syn_comment`) | `#73857A` | `#6B7A72` |

---

## 3. Typography & Local Font Licensing

Fonts are bundled locally under `assets/fonts/` with **SIL Open Font License 1.1** (`assets/fonts/OFL.txt`) — zero external runtime requests:

- **Application UI**: `Geist-Regular.ttf` (`FontFamily::Proportional`), `Geist-Medium.ttf` (`FontFamily::Name("medium")`).
- **Code, Graph Nodes, Paths & Numbers**: `GeistMono-Regular.ttf` (`FontFamily::Monospace`, also reused in SVG/PNG/JPEG exports).
- **Configurable Scaling**: `ui_font_size` (`11–16 px`, default `13 px`) and `code_font_size` (`11–18 px`, default `13 px`) apply dynamically to `apply_egui_visuals` and editor galley caches.

| Token | Value (lp) | Usage |
|---|---|---|
| `FONT_WELCOME` | `28` | Brand welcome wordmark |
| `FONT_DIALOG` | `15` | Modal titles |
| `FONT_TITLE` | `14` | Application title, palette input |
| `FONT_BODY` | `13` | General prose, code editor default |
| `FONT_SM` | `12` | Primary/secondary buttons, menu labels, inspector rows |
| `FONT_META` | `11` | Badges, status telemetry, keycaps, preset chips |

---

## 4. Control Geometry, Component Primitives & Alignment Standards

- **Spacing Scale**: `4`, `8`, `12`, `16`, `20`, `24`, `32` lp.
- **Radii**: `RADIUS_SM = 4` (chips, swatches, segment pills), `RADIUS_MD = 6` (buttons, inputs, dock, nodes), `RADIUS_DIALOG = 10` (modals & palette).
- **Heights**: `H_TOOLBAR = 42`, `H_PANEL_HEADER = 34`, `H_STATUSBAR = 26`, `H_CONTROL = 30`, `H_CONTROL_SM = 26`.
- **Reusable Primitives (`src/ui/components.rs`)**:
  - `primary_button` / `secondary_button` / `secondary_button_sized` / `secondary_button_full` (`H_CONTROL = 30`, measured width `(galley.x + 28).max(64)`, optically dead-centered label, keyboard `Enter`/`Space` + focus ring).
  - `icon_button` / `icon_button_sized` (symmetric square hitboxes; dock standard `28x28`, compact toolbar/header `26x26`).
  - `segmented_control` (`22px` inner pills with symmetric `9px` horizontal padding and centered icon+label inside a `26px` `canvas` rail).
  - `panel_header` (`Layout::left_to_right(Align::Center)` at `H_CONTROL_SM` so title, subtitle, and right actions share one vertical centerline).
  - `chip_button` (`24px` height, monospace `FONT_META`, symmetric `9px` horizontal padding).
  - `text_input_box` (custom `canvas` + focus-aware stroke wrapper at `H_CONTROL` or `H_CONTROL_SM`, vertically centering single-line `TextEdit`).
  - `breadcrumb_bar`, `keybinding_hint`, `status_indicator`, `divider_h`, `divider_v`.

---

## 5. Host Profiles (`src/app.rs` & `src/platform.rs`)

All six targets reuse the shared Rust core while tailoring chrome visibility via `HostProfile`:

- `DesktopEditor`: Top toolbar, Source Editor, Status Bar, inline node edits, native file/clipboard dialogs.
- `WebEditor`: Full editor chrome tailored for standalone web hosting.
- `EmbeddedWidget`: Minimal canvas + bottom control dock + floating widget stats pill.
- `ChromeViewer`: Dedicated API-response inspector profile (hides source editor and top bar, leaves top-right clearance for the floating Shadow DOM toolbar, exposes **Open in Full Editor** action).
- `ChromeFullEditor`: Full Chrome Extension editor tab (`editor.html`) with source panel, inline editing, tools, and exports.
- `VsCodePreview`: Live read-only webview preview panel responding to VS Code theme and incremental document updates.

---

## 6. Motion Design Language (`src/motion.rs`)

Inspired by LoopForge's structural choreography ("unstructured syntax snapping into organized clarity"):

| Interaction | Duration | Curve | Behavior |
|---|---|---|---|
| `DUR_PRESS` | `75ms` | Ease-out cubic | Subtle tint feedback |
| `DUR_HOVER` | `100ms` | Linear -> Out | Tonal surface transition |
| `DUR_COPY` | `160ms` | Ease-out cubic | Checkmark state swap |
| `DUR_SELECT` | `150ms` | Ease-out cubic | Segmented indicator transition |
| `DUR_MODAL` | `160ms` | `cubic-bezier(0.16, 1, 0.3, 1)` | 8px vertical settle |
| `DUR_PALETTE` | `180ms` | `cubic-bezier(0.16, 1, 0.3, 1)` | Command palette entrance |
| `DUR_INSPECTOR` | `200ms` | Ease-out quint | Right drawer width/slide |
| `DUR_CAMERA` | `dt`-decay (`~260ms`) | Exponential damping | Frame-rate independent, interruptible |
| `DUR_INTRO` | `850ms` | Staggered quint/expo | Root -> edges -> 3-node mark -> clipped wordmark -> static |

- **Zero idle repaints**: Timeline animations auto-stop once settled; Chrome `host_hidden` suspends `update()` work entirely during Raw mode.
- **Reduced Motion**: Honored natively (`reduced_motion` setting + CLI `--reduced-motion`) and on browser surfaces via `rsJsonSettings.resolveReducedMotion` + `@media (prefers-reduced-motion: reduce)`.

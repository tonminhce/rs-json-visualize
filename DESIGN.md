# RS JSON Visualize — Design System (`Precision Graphite`)

## 1. Design Philosophy

**RS JSON Visualize** pairs **Linear** visual precision, **Raycast** keyboard-first speed, **Zed** native performance density, and **LoopForge** purposeful motion.

- **Data-first workspace**: Low-contrast structural chrome recedes so syntax, graph topology, and values stay effortless to read over long debugging sessions.
- **Single primary accent**: `#AABAF1` (Dark) / `#435CC8` (Light) is reserved strictly for selection, active navigation, keyboard focus, and primary CTAs — never decoration.
- **Shared across all targets**: Native desktop, standalone web app, embeddable widget, Chrome Manifest V3 extension, and VS Code extension derive from the exact same semantic palette and layout metrics.

---

## 2. Color Tokens

### Precision Graphite (Dark Theme — Primary)

| Token | Hex | Role |
|---|---|---|
| `canvas` | `#111214` | Primary canvas backdrop, code gutter |
| `surface` | `#191A1D` | Toolbars, side panels, dialogs, status bar |
| `surface_elevated` | `#25282D` | Graph node background, buttons, popovers |
| `surface_hover` | `#292C31` | Row hover, button hover, current editor line |
| `surface_active` | `#282D3A` | Active tabs, selected tree/list rows, active toggles |
| `border_subtle` | `#2B2D32` | Panel dividers, indentation guides, node dividers |
| `border_default` | `#34373D` | Control borders, node frames, search field |
| `border_strong` | `#41454E` | Focused inputs, dialog borders, hovered nodes |
| `text_primary` | `#E7E9ED` | Primary headings, active labels, keys in light/dark prose |
| `text_secondary` | `#B8BCC5` | Toolbar items, secondary labels, node titles |
| `text_muted` | `#90949F` | Metadata, counts, line numbers, edge labels, hints |
| `accent` | `#AABAF1` | Selection ring, active indicator, primary focus |
| `success` | `#86B99A` | Valid JSON status, string/success states |
| `warning` | `#D3B285` | Performance thresholds, warnings |
| `error` | `#DF8585` | Syntax & schema errors |

### Precision Alabaster (Light Theme — Independently Tuned)

| Token | Hex | Role |
|---|---|---|
| `canvas` | `#F5F6F8` | Primary graph canvas, code gutter |
| `surface` | `#FFFFFF` | Toolbars, panels, dialogs, status bar |
| `surface_elevated` | `#F9FAFB` | Secondary controls, node headers |
| `surface_hover` | `#EEF0F4` | Hover states, current editor line |
| `surface_active` | `#E5EAF7` | Selected tree rows, active segments |
| `border_subtle` | `#E6E8EC` | Subtle dividers and indent guides |
| `border_default` | `#D5D9E1` | Standard control & node borders |
| `border_strong` | `#B8BFC9` | Dialog borders, hovered frames |
| `text_primary` | `#14171F` | High-contrast primary ink |
| `text_secondary` | `#4B5262` | Secondary labels |
| `text_muted` | `#737B8C` | Metadata and muted hints |
| `accent` | `#435CC8` | Selection, focus ring, primary action |
| `success` | `#2C7A52` | Valid badge |
| `warning` | `#9A6B26` | Caution notices |
| `error` | `#B93F44` | Errors |

### Restrained Syntax Tokens

| Semantic Role | Dark (`Precision Graphite`) | Light (`Precision Alabaster`) |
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

Fonts are bundled locally inside `assets/fonts/` under the **SIL Open Font License 1.1** (`assets/fonts/OFL.txt`) — zero external runtime network requests:

- **Application UI**: `Geist-Regular.ttf` (default `Proportional`), `Geist-Medium.ttf` (`FontFamily::Name("medium")`).
- **Code, Graph Nodes, Paths & Numbers**: `GeistMono-Regular.ttf` (default `Monospace`, also embedded in raster PNG/JPEG exports).
- **Fallbacks**: egui's bundled Unicode/symbol/emoji fallbacks stay appended after Geist for international and CJK payloads.

| Role | Family | Size (lp) |
|---|---|---|
| Welcome Headline | Geist Medium | 28 |
| Dialog Title | Geist Medium | 15 |
| Application Title | Geist Medium | 14 |
| General UI / Buttons | Geist Regular | 13 |
| Panel Title | Geist Medium | 12.5 |
| Toolbar Label / Toggle | Geist Regular / Medium | 12 |
| Code Editor & Graph Rows | Geist Mono | 13 / 12.5 |
| Status Bar, Keycaps, Badges | Geist Regular / Mono | 11 |

---

## 4. Layout Metrics, Spacing & Elevation

- **Spacing Scale**: `4`, `8`, `12`, `16`, `20`, `24`, `32` lp.
- **Corner Radii**: `4` (small keycaps, swatches, inner toggles), `6` (buttons, inputs, segmented controls, graph nodes), `10` (dialogs & floating command palette).
- **Heights**: Main Toolbar `42`, Panel Header `34`, Status Bar `26`, Standard Control `30–32`, Compact Control `26–28`, Node Header `24`, Graph Row `25`.
- **Icons**: Consistent geometric vector icons at `14`, `16`, `18`, `20` lp with uniform `1.35px` stroke weight.
- **Flat Surfaces**: No heavy drop shadows or frosted-glass blur on workspace chrome or every graph card; hierarchy relies on tonal stepping (`canvas -> surface -> surface_elevated`) plus crisp `1px` borders.

---

## 5. Graph Canvas Specification

- **Node Anatomy**:
  - Multi-property containers display a `24px` tonal header (`node_header_bg`) with clipped node title on the left and tabular property/item count on the right.
  - Rows render aligned key and value columns using a bounded per-node `key_col_width`, restrained syntax hues, subtle `border_subtle` dividers, optional color swatch chip, and clean `[-]` / `[+]` disclosure controls.
- **Edge & Lineage Emphasis**:
  - Default edges use `1.25px` `edge_default` curves without visual noise; edge labels hide at wide zooms unless hovered or part of the active lineage.
  - Selecting or hovering a node highlights its ancestor-to-root and direct-child paths in `edge_emphasis` (`#AABAF1` blended tone) with subtle port dots.
- **Semantic Zoom (LOD with Hysteresis)**:
  - Low (`< 0.24`): crisp node silhouettes + selection/search accent framing.
  - Medium (`0.24 – 0.50`): node header title + container summary count.
  - High (`>= 0.50`): full aligned rows, disclosure boxes, swatches, links, and edge labels.
  - Hysteresis bands (`0.24/0.28` and `0.48/0.54`) prevent LOD flicker during wheel zoom.
- **Spatial Stability**: Delta-time normalized camera smoothing; collapsing/expanding pins the clicked disclosure control in screen space.

---

## 6. Motion Design Language

Inspired by LoopForge's structural discipline ("unstructured syntax snapping into organized clarity"):

| Surface / Interaction | Duration | Curve | Behavior |
|---|---|---|---|
| Button / row hover | `100ms` | Linear -> Out | Tonal surface shift without layout shift |
| Press / copy feedback | `80ms` / `140ms` | Ease-out cubic | Subtle tint + checkmark confirmation |
| Selection / segmented pill | `140ms` | Ease-out cubic | Smooth indicator glide |
| Dialog / palette reveal | `160–180ms` | `cubic-bezier(0.16, 1, 0.3, 1)` | Restrained 6px settle + opacity |
| Inspector drawer | `200ms` | Ease-out quint | Smooth right-edge slide & width expansion |
| Camera focus / fit | `dt`-decay (`~280ms` settle) | Exponential damping | Frame-rate independent, interruptible by pointer |
| Brand Intro (Welcome) | `1350ms` total | Staggered quint/cubic | Syntax glyphs -> 3-node geometric mark -> clipped wordmark reveal -> tagline -> static state |

- **Zero idle repaints**: `egui` timeline animations stop scheduling repaints the instant progress reaches `1.0`.
- **Reduced Motion**: Respected via Settings toggle (`reduced_motion`) natively and `@media (prefers-reduced-motion: reduce)` on browser/Chrome/VS Code surfaces.
- **Lifecycle discipline**: Brand intro NEVER interrupts raw JSON browsing, `Raw <-> Graph` Chrome toggling, VS Code live updates, or theme switches; reserved strictly for welcome / `--welcome` / explicit replay.

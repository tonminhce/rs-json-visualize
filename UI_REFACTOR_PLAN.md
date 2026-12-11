# UI & UX Refactor Audit + Migration Plan

## 1. Codebase Audit Findings

Baseline inspection (`app/src/`, `app/chrome-extension/`, `app/web/`, `app/vscode-extension/`) and visual comparison of `shots/baseline-dark.png` identified the following concrete issues:

1. **Ununified & Neon Color Palette + Scattered Hardcoded Colors**:
   - `src/app.rs` (lines 1433–1454) hardcodes RGB toast fills (`(185, 28, 28)`, `(38, 42, 48)`, `(30, 41, 59)`) and `Color32::WHITE` instead of semantic tokens.
   - `src/ui/code_editor.rs` (lines 99, 304–316, 378–387, 482) hardcodes blue toggle pills (`(59, 130, 246, 35)`), orange strings (`#CE9178` / `#A31515`), green comments (`#6A9955`), and monochrome reopen-tab fills completely outside `ThemePalette`.
   - `src/ui/top_bar.rs` (line 155), `src/ui/graph_view.rs` (lines 1028, 1096), and `src/ui/modals.rs` (lines 152, 479, 499) hardcode neon blue alphas and `Color32::RED`.
   - `src/ui/icons.rs` (lines 54–56) inspects `color.r() > 128` to guess light/dark hover fills.
   - `src/theme.rs` lacked structured semantic elevation steps (`canvas`, `surface`, `surface_elevated`, `surface_hover`, `surface_active`) and used saturated bright syntax colors (`#59B8FF`, `#00DC7D`, `#FD0079`, `#761CEA`).

2. **Default Font Stack & Unstructured Hierarchy**:
   - `FontDefinitions` was never configured, leaving `Proportional` on default `Ubuntu-Light` and `Monospace` on `Hack-Regular` (`src/theme.rs`, `src/main.rs`, `src/lib.rs`).
   - Application title rendered in uppercase `"JSON GRAPH"`; panel headers lacked consistent height and typography separation.

3. **Workspace Shell & Interruption-Heavy Inspection**:
   - No bottom status bar existed; document validation, byte size, node/edge telemetry, layout time, and local privacy indicator were split across the editor sub-bar, an unanchored top-right glass pill, and a bottom-right floating shield (`graph_view.rs` lines 597–640, 1122–1156).
   - Clicking a graph node launched a blocking center modal (`ActiveModal::NodeInspector`) instead of a non-blocking contextual right Inspector drawer that keeps canvas context visible.
   - Primary workspace lacked a direct `Graph | Tree` segmented switch and a `Ctrl+K` Command Palette (`View` menu hid display mode and export).

4. **Graph Card Density, Alignment & Camera Feel**:
   - Graph cards rendered unaligned keys/values with no title header or count badge, noisy `2px` drop shadows on every visible card, and uniform low-priority edges with labels everywhere (`graph_view.rs` lines 220–482).
   - Selecting a node showed no ancestor/descendant lineage emphasis or breadcrumb bar.
   - Camera animation (`pan += pan_diff * 0.24` in `graph_view.rs` lines 48–49) depended on frame rate rather than `dt`.
   - LOD zoom thresholds (`0.28`, `0.42`) lacked hysteresis near boundary zoom levels.
   - `tree_view.rs` did not sync row selection back to `selected_node_id`, lacked vertical indentation guide lines, and lacked keyboard traversal.

5. **Chrome Extension Cold-Reinit & Generic Shell**:
   - `chrome-extension/content-script.js` called `unmountIframe()` every time the user clicked `Raw`, forcing full WASM teardown and re-initialization on the next switch to `Graph`.
   - `chrome-extension/content-script.css` used `backdrop-filter: blur(8px)`, heavy drop shadow, and bright `#3b82f6` accents rather than restrained Precision Graphite surfaces shielded from host page CSS.
   - Browser/webview HTML loading shells (`viewer.html`, `editor.html`, `web/*.html`, `vscode-extension/ext/webview.js`) used a generic rotating spinner with no cohesive brand mark or `prefers-reduced-motion` support.

---

## 2. Migration Plan

- **Phase A — Baseline & Assets**: Capture `shots/baseline-dark.png`; bundle static `Geist-Regular.ttf`, `Geist-Medium.ttf`, `GeistMono-Regular.ttf`, and `OFL.txt` locally under `assets/fonts/`; document tokens and plan (`DESIGN.md`, `UI_REFACTOR_PLAN.md`).
- **Phase B — Foundation**: Refactor `src/theme.rs` (`Tokens`, Precision Graphite dark + Precision Alabaster light palettes, `install_fonts`, `apply_egui_visuals`); create `src/motion.rs` (easing curves, time-based animation helpers, `dt`-independent camera damping, `IntroAnimation`); normalize `src/ui/icons.rs`; add `src/ui/components.rs` UI primitives.
- **Phase C — Core Workspace**: Update `src/graph/{mod,parser,layout}.rs` & `src/export.rs` for structured node headers, aligned columns, and consistent exports; redesign `src/ui/{top_bar,graph_view,code_editor,tree_view}.rs` and add `src/ui/status_bar.rs`.
- **Phase D — Interaction & Motion**: Add contextual right `src/ui/inspector.rs`, Raycast-style `src/ui/command_palette.rs`, unified dialog chrome in `src/ui/modals.rs`, and non-blocking LoopForge-inspired `src/ui/welcome.rs` signature brand intro + empty state; wire selection lineage & subtree fit in `src/app.rs` & `src/main.rs`.
- **Phase E — Chrome, Web & VS Code Polish**: Update `examples/gen_icons.rs` icons to Precision Graphite; keep Chrome extension iframe alive across `Raw <-> Graph` toggles; align `content-script.css` and all browser/webview loading shells cleanly under MV3 CSP.
- **Phase F — Verification**: Add 100 / 1,000 / 5,000 / 15,000-node benchmark tests (auto-collapse + unlimited), run `cargo fmt`, `cargo check`, `cargo clippy --all-targets`, `cargo test`, release + WASM builds, `build-all.ps1` / ZIP validation, capture before/after Dark/Light/Welcome screenshots, and run `rebuild_check`.

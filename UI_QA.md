# RS JSON Visualize — QA & Visual Verification Matrix

## 1. Automated Code, Token & Packaging Checks (All Passed Post-Final Edit)

| Check Command | Scope | Result |
|---|---|---|
| `node scripts/sync-tokens.mjs --check` | `tokens/design-tokens.json` -> Rust, CSS, Shadow DOM JS, Web, VS Code | **PASS** (0 out-of-sync targets) |
| `cargo fmt --all -- --check` | Full Rust workspace formatting | **PASS** |
| `cargo clippy --all-targets -- -D warnings` | Bin, lib, examples, unit tests (strict `-D warnings`) | **PASS** (0 code warnings) |
| `cargo clippy --lib --target wasm32-unknown-unknown -- -D warnings` | WASM core library target compilation & lints | **PASS** (0 code warnings) |
| `cargo test` | 23 core tests (parser, JSONC, YAML/XML/CSV, schema, jq, JSONPath, typegen, export SVG/PNG, host profiles, revision cache, WCAG contrast, 5k/15k perf) | **23 passed; 0 failed** |
| `node --check` | All 17 `.js` and `.mjs` files across `chrome-extension/`, `web/`, `vscode-extension/`, `scripts/` | **PASS (17/17)** |
| `node scripts/verify-extension.mjs` | MV3 manifest (`storage`, `activeTab` only), zero remote URLs, zero eager `JSON.parse`, Shadow DOM isolation, 60s handoff TTL, settings schema migration, VS Code Dark/Light CSP webview HTML, asset inventory | **PASS** |
| `./scripts/build-all.ps1` | Token sync, tests, icon generation, Native release, `release-wasm`, `wasm-bindgen`, Web/Chrome/VS Code copy, Chrome Web Store ZIP (24 entries, POSIX `/` paths) | **PASS** (`Native=10,237,952 B`, `WASM=6,076,363 B`, `ZIP=2,245,271 B`) |

---

## 2. Visual Screenshot & Button-in-Box Alignment Audit (`shots/`)

All screenshots were captured directly from the compiled release binary (`target/release/rs-json-visualize.exe --screenshot`) and visually inspected via pixel inspection:

| Screenshot | State / Viewport Verified | Alignment & Visual Verification Result |
|---|---|---|
| `shots/phase2-desktop-dark.png` | Desktop Dark `1280x800` | **PASS** — `Graph \| Tree` pills symmetrically padded (`9px` each side); `Source Ln 1` + `Live` + icons centered on one horizontal line; `Commands [Ctrl K]` keycap balanced; bottom dock (`- 73% +`, dividers, icons) on one exact centerline |
| `shots/phase2-desktop-light.png` | Desktop Light `1280x800` | **PASS** — Precision Alabaster surface stepping & high-contrast accent `#435CC8` |
| `shots/phase2-tree-dark.png` | Tree Inspector `1280x800` | **PASS** — `Tree Inspector 37 rows` + `Expand All` + `Collapse` aligned on one centerline; vertical indent guides & disclosure triangles sharp |
| `shots/phase2-inspector-dark.png` | Node Inspector Drawer `1280x800` | **PASS** — Header (`root 1 key` + 5 icon buttons) centered; `"JSON Path"` + `"Copy Path"` centered on one axis; `"metrics"` card hides `"3 keys"` cleanly in narrow center pane |
| `shots/phase2-palette-dark.png` | Command Palette `Ctrl+K` `1280x800` | **PASS** — Search icon & input vertically centered; `Shift+1`, `Shift+2`, `Ctrl+Shift+D` hints aligned right |
| `shots/phase2-welcome.png` | Welcome Brand Intro `1280x800` | **PASS** — `Open Workspace` + `Ctrl+K` CTA row dead-centered beneath `"RS JSON Visualize"` and `"See beyond the syntax."` |
| `shots/phase2-empty.png` | Empty Document State `1280x800` | **PASS** — `Load Sample` + `Import File/URL` buttons dead-centered inside card under wrapped description |
| `shots/phase2-invalid.png` | Malformed JSON Error State `1280x800` | **PASS** — Fixed earlier `horizontal_centered` expansion bug: inline error banner hugs error text below `Source` header without tinting editor body; empty canvas card centers `Load Sample` + `Import File/URL` |
| `shots/phase2-narrow-768.png` | Narrow Desktop `768x720` | **PASS** — Toolbar switches to centered square `⌘` Command button + `···` overflow menu; zero overlapping controls; `"metrics"` omits `"3 keys"` cleanly |
| `shots/phase2-vscode-narrow.png` | VS Code Side Panel `460x680` | **PASS** — Compact dock centers `- 38% +` and icons without crowding; node headers avoid clipping |
| `shots/phase2-chrome-viewer.png` | Chrome Viewer Profile `1280x800` | **PASS** — Source editor & top toolbar hidden; status bar + compact viewer dock (`Tree View`, `Export`, `Theme`, `Inspector`, `Open in Editor`, `Preferences`) aligned on one line |
| `shots/phase2-modal-import.png` | Import Modal `1280x800` | **PASS** — `Remote URL` box & `Fetch URL` aligned flush across modal width; Dropzone & `Browse Local File...` centered |
| `shots/phase2-modal-export.png` | Export Modal `1280x800` | **PASS** — `PNG \| JPEG \| SVG`, `Full Graph \| Current View`, `1x \| 2x`, `#FFFFFF` + square swatch, single horizontal row of all 17 background swatches, right-aligned footer |
| `shots/phase2-modal-jq.png` | jq Query Modal `1280x800` | **PASS** — `jq` label + input centered; uniform `24px` monospace preset chips; symmetric `16px` bottom margin |
| `shots/phase2-modal-jsonpath.png` | JSONPath Modal `1280x800` | **PASS** — Input box, preset chips, preview frame, and `Close` / `Apply to Graph` footer flush |
| `shots/phase2-modal-schema.png` | JSON Schema Modal `1280x800` | **PASS** — `Infer Schema from Data` (left), `Disable`, and `Apply Schema` (right) aligned on one centerline |
| `shots/phase2-modal-typegen.png` | Generate Types Modal `1280x800` | **PASS** — `Target:` + ComboBox + `Copy Code` + `Save File...` aligned across header row |
| `shots/phase2-search-bar.png` | Canvas Search Overlay `1280x800` | **PASS** — Search icon, input, `1/3` match counter, `▲ ▼ ×` aligned on one centerline |
| `shots/phase2-prefs-popup.png` | Canvas Preferences Popover `1280x800` | **PASS** — Checkboxes, `Threshold:` + `1500` ComboBox, full-width `Replay Welcome Intro` flush cleanly |
| `shots/now.png` | Default Release Capture | **PASS** |

---

## 3. Environment Limitations & Live Browser Verification Status

- **Blocked in Restricted Sandbox**: Launching headless Google Chrome (`chrome.exe --headless=new`) inside the Antigravity command sandbox failed with exit code `13` (`Crashpad Access is denied (0x5)` in Chromium's nested OS sandbox; `--no-sandbox` is strictly prohibited per environment security rules).
- **Verified Automatically Instead**:
  1. Static & VM integration suite (`node scripts/verify-extension.mjs`) validated MV3 permissions (`storage`, `activeTab`), Shadow DOM CSS isolation, removal of legacy `content-script.css`, absence of eager `JSON.parse()` in content script, explicit `EXTENSION_ORIGIN` `postMessage` checks, 60-second ephemeral `background.js` handoffs, and all edge cases of `RsJsonSettings` migration.
  2. Real WASM execution inside a full Chromium browser (`chrome://extensions` unpacked popup click, real API JSON page toggle `Raw -> Graph -> Tree -> Raw`, `Options` live sync across open tabs, WebGL canvas crispness on 125%/150% DPI zoom, and VS Code extension host activation) remains **pending manual verification in a normal user browser/editor session**.

### Quick Manual Chrome Verification Checklist
1. Open `chrome://extensions`, enable **Developer mode**, click **Load unpacked**, and select `app/chrome-extension/`.
2. Click the extension toolbar icon on: a JSON URL, a normal webpage, and `chrome://settings` to verify all popup states and zero console errors.
3. Switch a JSON response `Raw -> Graph -> Tree -> Raw` and verify instant zero-reload restoration plus `Open Editor` handoff.
4. Open **Extension options**, toggle Appearance (`System` / `Dark` / `Light`), Layout Direction, and Font Sizes, and verify live updates across open viewer tabs.

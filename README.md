# rs-json-visualize

High-performance full-suite data visualization application written in **Rust** (`eframe` / `egui 0.31` + WebAssembly), built around the **Precision Graphite** (`#111214`) dark and **Precision Alabaster** (`#F5F6F8`) light design systems and locally bundled **Geist / Geist Mono** typography.

All six targets share the exact same Rust engine (`src/`) and single-source design tokens (`tokens/design-tokens.json`):

- **Native Desktop App**: Cross-platform desktop application (`cargo run --release`)
- **Web App & Embeddable Widget** (`web/`): Standalone WebAssembly editor (`index.html`) & embeddable widget (`widget.html`)
- **Chrome Manifest V3 Extension** (`chrome-extension/`): Primary browser product with Toolbar Popup, Options Page (`chrome.storage.sync`), Shadow DOM `Raw | Graph | Tree` floating bar, dedicated **Chrome Viewer** inspection profile, and full standalone Editor tab
- **VS Code Extension** (`vscode-extension/`): Live interactive side-panel preview for `.json`, `.jsonc`, `.yaml`, `.yml`, `.xml`, and `.csv`

## Highlights

- **Single-Source Design Token Pipeline**: Edit `tokens/design-tokens.json` and run `node scripts/sync-tokens.mjs` to deterministically update Rust (`src/theme_tokens.rs`), Chrome Extension CSS/Shadow DOM (`chrome-extension/shared/`), Web CSS (`web/tokens.css`), and VS Code theme tokens (`vscode-extension/ext/tokens.js`).
- **Workspace & Interaction**: Compact top toolbar with direct `Graph | Tree` switch, `Ctrl/Cmd+K` Command Palette (`src/commands.rs`), dockable/overlay Node Inspector Drawer (`Ctrl/Cmd+I`), clickable `$` breadcrumb bar, unified query/export modals, and LoopForge-inspired structural brand intro (`--welcome`).
- **O(visible) Graph Layout & Spatial Culling**: `512px` uniform spatial grid (`SpatialIndex`), zero-allocation frame culling, dynamic `min_zoom`, LOD zoom hysteresis, ancestor/descendant lineage emphasis, and configurable auto-collapse thresholds (`500`, `1500`, `5000`, `15000`, or `Off`).
- **Local Privacy & Zero Eager JSON Parsing**: Extension content script detects JSON responses with O(1) prefix checks (no eager `JSON.parse()`), keeps the WASM viewer warm behind Shadow DOM toggles, transfers documents ephemerally via 60s in-memory handoffs (never persisted to storage or URLs), and runs all processing locally.
- **Query, Schema, Typegen & Exports**: Built-in `jq`, `JSONPath` (recursive descent + filter predicates), Draft-04/07/2020-12 `JSON Schema` validator with `$ref`, strong type generation (TypeScript, Go, Rust, Kotlin, JSON Schema), and self-contained SVG / 1x & 2x PNG / JPEG exports.

## Quick Build & Verification

### Prerequisites
- Rust toolchain (`rustc` + `cargo`) with `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`)
- `wasm-bindgen-cli` matching the version in `Cargo.lock`
- Node.js (for token synchronization and extension verification scripts)

### Token Sync & Tests

```bash
node scripts/sync-tokens.mjs --check
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
node scripts/verify-extension.mjs
```

### Build Everything (Desktop + Web/WASM + Chrome Store ZIP + VS Code Extension)

```powershell
./scripts/build-all.ps1
```

Outputs:
- Native release binary: `target/release/rs-json-visualize.exe`
- Size-optimized WebAssembly bundle (`release-wasm`): `web/pkg/`
- Unpacked Chrome Extension: `chrome-extension/`
- Chrome Web Store package: `dist/rs-json-visualize-chrome-extension.zip`
- VS Code Extension WebAssembly bundle: `vscode-extension/webview/wasm/`

## Installing Extensions

### Google Chrome (Unpacked Developer Build or Store ZIP)
1. Run `./scripts/build-all.ps1` (or verify `chrome-extension/wasm/rs_json_visualize_bg.wasm` exists).
2. Open `chrome://extensions` in Chrome and toggle **Developer mode** ON.
3. Click **Load unpacked** and select the `chrome-extension/` directory.
4. For Chrome Web Store submission, upload `dist/rs-json-visualize-chrome-extension.zip` in the Developer Dashboard.

### Visual Studio Code
- Symlink or copy `vscode-extension/` into `~/.vscode/extensions/rs-json-visualize` after running `./scripts/build-all.ps1`, or package with `@vscode/vsce`.

## Documentation & Reports
- [DESIGN.md](DESIGN.md) — Semantic tokens, typography, control geometry, host profiles, motion curves
- [UI_REFACTOR_PLAN.md](UI_REFACTOR_PLAN.md) — Phase I + Phase II + button-alignment completion log
- [PERFORMANCE_REPORT.md](PERFORMANCE_REPORT.md) — Measured benchmarks (100 to 15,001 nodes) & WASM/ZIP size results
- [UI_QA.md](UI_QA.md) — Automated checks, screenshot audit matrix, and sandbox browser test limits

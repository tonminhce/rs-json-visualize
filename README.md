# rs-json-visualize

High-performance full-suite data visualization application written in **Rust** (`eframe` / `egui` + WebAssembly), designed with the **Precision Graphite** visual system and local **Geist / Geist Mono** typography.

All targets share the exact same Rust engine (`src/`):

- **Native Desktop App**: Cross-platform native binary (`cargo run --release`)
- **Web App & Embeddable Widget** (`web/`): Compiled to WebAssembly (`index.html` full editor & `widget.html` embeddable widget)
- **Chrome Extension** (`chrome-extension/`): Manifest V3 extension (auto-detects JSON pages with a persistent `Raw | Graph` segmented toggle + toolbar Editor tab)
- **VS Code Extension** (`vscode-extension/`): Live interactive side-panel preview for `.json`, `.jsonc`, `.yaml`, `.yml`, `.xml`, and `.csv`

## Highlights

- **Precision Graphite Design System**: Semantic light/dark surface tokens (`src/theme.rs`), bundled OFL Geist Sans & Geist Mono fonts (`assets/fonts/`), clickable breadcrumb navigation, contextual right-hand Inspector Drawer (`Ctrl+I`), and `Ctrl+K` Command Palette.
- **O(visible) Graph Layout & Frustum Culling**: Uniform `512px` spatial hash grid (`SpatialIndex`), zero-allocation frame culling, dynamic `min_zoom`, LOD rendering with hysteresis, and ancestor/descendant lineage emphasis.
- **No Node-Limit Paywall**: Supports configurable auto-collapse thresholds (`500`, `1500`, `5000`, `15000`, or `Off`) for multi-thousand-node graphs.
- **Restrained Motion & Reduced Motion Support**: Time-based exponential camera damping, non-blocking LoopForge-inspired structural brand intro (`--welcome` / Replay Welcome Intro), zero idle animation repaints, and full Reduced Motion support.
- **Self-Contained Exports**: Export Full Graph or Current Viewport as pure vector SVG, antialiased 1x/2x PNG, or JPEG.
- **Query & Schema Tools**: Built-in `jq`, `JSONPath` (with filters and recursive descent), `JSON Schema` validator (`Draft-04`/`07`/`2020-12` + `$ref`), and TypeScript / Go / Rust / Kotlin / JSON Schema generators.

## Quick Build

### Native Desktop App

```bash
cargo test
cargo build --release
cargo run --release
```

### Build Everything (Desktop + Web/WASM + Chrome Store ZIP + VS Code Extension)

Prerequisite: `rustup target add wasm32-unknown-unknown` and `wasm-bindgen-cli` matching the version in `Cargo.lock`.

```powershell
./scripts/build-all.ps1
```

This outputs:
- Native release binary in `target/release/`
- WebAssembly bundle in `web/pkg/`
- Unpacked Chrome Extension in `chrome-extension/` and Chrome Web Store package at `dist/rs-json-visualize-chrome-extension.zip`
- VS Code Extension WebAssembly bundle in `vscode-extension/webview/wasm/`

## Installing Extensions

### Google Chrome
- **Local Testing**: Open `chrome://extensions`, enable **Developer mode**, click **Load unpacked**, and select `chrome-extension/`.
- **Chrome Web Store**: Upload `dist/rs-json-visualize-chrome-extension.zip` directly in the Chrome Web Store Developer Dashboard.

### Visual Studio Code
- Symlink or copy `vscode-extension/` into `~/.vscode/extensions/rs-json-visualize` (after building WASM assets via `./scripts/build-all.ps1`), or package it with `@vscode/vsce`.

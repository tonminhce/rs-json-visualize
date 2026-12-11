# RS JSON Visualize — Performance & Size Benchmark Report

## 1. Test Environment

All measurements below were collected directly on the target workstation (no synthetic or extrapolated numbers):

- **OS**: `Microsoft Windows NT 10.0.26300.0` (Windows 11 AMD64, 20 logical CPU cores)
- **Toolchain**: `rustc 1.98.1 (48a229cea 2026-09-01)` (Windows MSVC target + `wasm32-unknown-unknown`)
- **WASM Profile**: `[profile.release-wasm]` (`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = false`)
- **Benchmark Harness**: `cargo test --release perf_benchmark_scales -- --nocapture` (`src/graph/layout.rs`)

---

## 2. Graph Parse, Layout & Spatial Culling Benchmarks (100 to 15,001 Nodes)

Each benchmark constructs synthetic object arrays with nested metadata (`id`, `name`, `meta { active, score }`, `tags { primary, secondary }`) matching realistic API collection payloads.

### Phase II Latest Release Run (`rustc 1.98.1`, Post-Final UI Edit)

| Graph Size (nodes) | JSON Parse & Graph Build | Unlimited Layout | Auto-Collapse Layout (Vis Nodes) | 1,000-Frame Spatial Frustum Query (`1440x900`) | Avg Visible / Frame |
|---:|---:|---:|---:|---:|---:|
| `100` | `0.305 ms` | `0.105 ms` | `0.061 ms` (`100` vis) | — | — |
| `1,000` | `1.988 ms` | `0.808 ms` | `0.694 ms` (`1,000` vis) | — | — |
| `4,999` | `9.832 ms` | `8.771 ms` | `0.245 ms` (`1` vis root) | — | — |
| `10,000` | `21.066 ms` | `23.223 ms` | `0.449 ms` (`1` vis root) | — | — |
| `15,001` | `24.382 ms` | `43.095 ms` | `0.549 ms` (`1` vis root) | **`0.266 ms`** total (**`0.27 µs/frame`**) | `23.8` |

### Baseline Reference (Phase I Commit vs Phase II)

- Earlier Phase I release benchmark reported `15,001` nodes at ~`27.4 ms` parse / `65.8 ms` unlimited layout / `0.59 ms` auto-collapse / `0.437 ms` (`0.44 µs/frame`) for 1,000 spatial queries.
- Current Phase II release confirms zero regression in layout/culling performance (`0.266 ms` per 1,000 viewport queries = well under a `0.01 ms` slice of a `16.67 ms` 60 FPS frame budget).

---

## 3. Binary & Extension Package Size Optimization

Adding `[profile.release-wasm]` (`opt-level = "s"`, single-unit LTO) in `Cargo.toml` reduced WebAssembly payload and Chrome Web Store package sizes cleanly without stripping custom sections needed by `wasm-bindgen`:

| Artifact | Baseline (Standard `--release`) | Phase II (`release-wasm` / Final) | Delta |
|---|---:|---:|---:|
| WASM Binary (`rs_json_visualize_bg.wasm`) | `6,425,424 B` | **`6,076,363 B`** | **`-349,061 B (-5.4%)`** |
| Chrome Web Store Package (`rs-json-visualize-chrome-extension.zip`) | `2,457,978 B` | **`2,245,271 B`** | **`-212,707 B (-8.7%)`** |
| JS Glue (`rs_json_visualize.js`) | — | `83,386 B` | Zero `wasm-bindgen` section warnings |
| Native Desktop Binary (`rs-json-visualize.exe`) | — | `10,237,952 B` | Includes bundled Geist / Geist Mono fonts |

> **Toolchain Note (`strip = false`)**: Enabling `strip = "symbols"` under `release-wasm` caused `wasm-bindgen` to warn about stripped `target_features` custom sections; keeping `strip = false` eliminated the warning while retaining `5.4%` WASM and `8.7%` ZIP size reductions via `opt-level = "s"` + `lto = true`.

---

## 4. Chrome Extension & Runtime Optimizations Implemented

1. **Zero Eager `JSON.parse()` on Page Load**: `chrome-extension/content-script.js` classifies response pages using content-type + O(1) prefix inspection (`{` or `[`) without parsing the entire response string in JavaScript before the user clicks Graph/Tree.
2. **Zero Large-String `Blob` Copy in Detection**: Payloads `> 256 KiB` compute UTF-8 length directly (`rawText.length`) or fast path without constructing `new Blob([raw])` solely to count bytes.
3. **Warm Viewer + Revision Deduplication**: Switching `Raw <-> Graph <-> Tree` keeps the extension iframe mounted (`host_hidden` flag suspends Rust `update()` work) and skips redundant parses when `revision == last_host_revision` and text matches (`identical_host_revision_skips_redundant_reparse` unit test).
4. **Zero Sample-JSON Flash**: Deferred viewer startup holds `DocumentLoadState::AwaitingHost` instead of parsing default sample JSON on startup (`deferred_chrome_viewer_starts_empty_without_sample_flash` unit test).
5. **Bounded Inspector Previews & Virtualized Trees**: Inspector JSON preview generation uses `InspectorPreviewCache` capped at `256 KiB`; Tree View virtualizes visible rows via `ScrollArea::show_rows`; Source Editor caches `Arc<Galley>` across frames and skips per-token highlight spans above `64 KB`.
6. **Zero Idle Repaints**: Verified in `intro_animation_settles_without_idle_repaints` that animations settle completely static without requesting continuous frames.

---

## 5. Measurement Scope & Known Verification Limits

- **Measured Directly**: Rust unit/integration stress benchmarks (`perf_benchmark_scales_100_to_15000`), artifact byte sizes on disk, zero idle animation repaints, and cold vs cached host-revision unit assertions.
- **Not Measurable Directly in Sandbox**: Interactive Chrome DevTools heap/FPS telemetry and extension popup cold-open timing inside a live GUI Chrome process could not be recorded automatically because headless Chromium (`chrome.exe --headless=new`) exited with code `13` (`Crashpad Access is denied`) inside the restricted execution sandbox. Manual Chrome DevTools profiling checklist steps are provided in [UI_QA.md](UI_QA.md).

# rs-json-visualize

A high-performance native Rust desktop application built with `eframe` / `egui` for visualizing, editing, querying, and converting structured data (`JSON`, `JSONC`, `YAML`, `XML`, `CSV`).

## Features

- **Interactive Graph & Tree Views**: Smooth pan/zoom canvas with cubic Bezier edges, color swatches, clickable URLs, inline node collapse/expand, minimap, keyboard navigation (`Arrow` keys / `F` / `B`), and virtualized Tree Inspector.
- **High-Performance Engine**: Iterative heap-backed parser (safe for deep nesting), `O(visible)` top-down subtree pruning layout, uniform spatial grid index for `O(1)` frustum culling and hit-testing, LOD rendering, debounced background parsing, and automatic partial-collapse for large graphs.
- **Multi-Format Editor**: Synchronized virtualized line-number gutter, memoized syntax highlighting for JSON/JSONC, YAML, XML, and CSV, live/manual transform mode, format/minify, and memory-bounded undo/redo.
- **Built-In Developer Tools**:
  - `jq`-style query evaluator (preserving 64-bit integer precision)
  - `JSONPath` evaluator with filters, slices, and recursive descent
  - `JSON Schema` validator and schema generator
  - Type generation for TypeScript, TypeScript (combined), Go, JSON Schema, Kotlin, and Rust (`serde`)
- **Async Export**: Self-contained vector `SVG` export and multi-scale `PNG` / `JPEG` image export (full graph or current viewport) plus clipboard copy.

## Build & Run

```sh
cargo run --release
```

Run tests:

```sh
cargo test
```

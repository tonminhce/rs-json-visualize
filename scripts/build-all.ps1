$ErrorActionPreference = "Stop"

$AppRoot = Split-Path -Parent $PSScriptRoot
Push-Location $AppRoot

try {
    Write-Host "[0/7] Verifying design token sync..." -ForegroundColor Cyan
    node scripts/sync-tokens.mjs --check
    if ($LASTEXITCODE -ne 0) {
        throw "Design tokens are out of sync. Run 'node scripts/sync-tokens.mjs'."
    }

    Write-Host "[1/7] Running Rust unit & stress tests..." -ForegroundColor Cyan
    cargo test
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

    Write-Host "[2/7] Generating geometric extension icons..." -ForegroundColor Cyan
    cargo run --example gen_icons
    if ($LASTEXITCODE -ne 0) { throw "gen_icons failed" }

    Write-Host "[3/7] Building Native Desktop release binary..." -ForegroundColor Cyan
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }

    Write-Host "[4/7] Building size-optimized WebAssembly binary (release-wasm)..." -ForegroundColor Cyan
    cargo build --lib --target wasm32-unknown-unknown --profile release-wasm
    if ($LASTEXITCODE -ne 0) { throw "cargo build wasm failed" }

    $wb = Get-Command wasm-bindgen -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
    if (-not $wb) {
        $wb = Get-ChildItem -Path (Join-Path $AppRoot "target\tools") -Recurse -Filter "wasm-bindgen.exe" -ErrorAction SilentlyContinue |
            Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $wb) {
        throw "wasm-bindgen CLI not found. Install matching version from Cargo.lock (`cargo install --locked wasm-bindgen-cli`)."
    }

    Write-Host "[5/7] Generating WebAssembly JS glue & copying into Web / Chrome / VS Code targets..." -ForegroundColor Cyan
    $WebPkg = Join-Path $AppRoot "web\pkg"
    $ChromeWasm = Join-Path $AppRoot "chrome-extension\wasm"
    $VscodeWasm = Join-Path $AppRoot "vscode-extension\webview\wasm"

    New-Item -ItemType Directory -Force -Path $WebPkg, $ChromeWasm, $VscodeWasm | Out-Null
    $WasmIn = "target\wasm32-unknown-unknown\release-wasm\rs_json_visualize_core.wasm"
    & $wb --target web --no-typescript --out-name rs_json_visualize --out-dir $WebPkg $WasmIn
    if ($LASTEXITCODE -ne 0) { throw "wasm-bindgen failed" }

    Copy-Item -Force (Join-Path $WebPkg "rs_json_visualize.js") (Join-Path $ChromeWasm "rs_json_visualize.js")
    Copy-Item -Force (Join-Path $WebPkg "rs_json_visualize_bg.wasm") (Join-Path $ChromeWasm "rs_json_visualize_bg.wasm")

    Copy-Item -Force (Join-Path $WebPkg "rs_json_visualize.js") (Join-Path $VscodeWasm "rs_json_visualize.js")
    Copy-Item -Force (Join-Path $WebPkg "rs_json_visualize_bg.wasm") (Join-Path $VscodeWasm "rs_json_visualize_bg.wasm")

    Write-Host "[6/7] Packaging Chrome Web Store ZIP..." -ForegroundColor Cyan
    $DistDir = Join-Path $AppRoot "dist"
    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
    $ZipPath = Join-Path $DistDir "rs-json-visualize-chrome-extension.zip"
    if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }

    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $ChromeDir = (Resolve-Path (Join-Path $AppRoot "chrome-extension")).Path
    $archive = [System.IO.Compression.ZipFile]::Open($ZipPath, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        Get-ChildItem -Path $ChromeDir -Recurse -File | ForEach-Object {
            $rel = $_.FullName.Substring($ChromeDir.Length + 1).Replace('\', '/')
            [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $archive,
                $_.FullName,
                $rel,
                [System.IO.Compression.CompressionLevel]::Optimal
            )
        }
    } finally {
        $archive.Dispose()
    }

    $nativeSz = (Get-Item (Join-Path $AppRoot "target\release\rs-json-visualize.exe")).Length
    $wasmSz = (Get-Item (Join-Path $ChromeWasm "rs_json_visualize_bg.wasm")).Length
    $jsGlueSz = (Get-Item (Join-Path $ChromeWasm "rs_json_visualize.js")).Length
    $zipSz = (Get-Item $ZipPath).Length
    Write-Host ("Build complete! Native={0} B | WASM={1} B | GlueJS={2} B | ChromeZIP={3} B" -f $nativeSz, $wasmSz, $jsGlueSz, $zipSz) -ForegroundColor Green
} finally {
    Pop-Location
}

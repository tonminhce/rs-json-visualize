$ErrorActionPreference = "Stop"

$AppRoot = Split-Path -Parent $PSScriptRoot
Push-Location $AppRoot

try {
    Write-Host "[1/6] Running Rust unit & stress tests..." -ForegroundColor Cyan
    cargo test

    Write-Host "[2/6] Generating geometric extension icons..." -ForegroundColor Cyan
    cargo run --example gen_icons

    Write-Host "[3/6] Building Native Desktop release binary..." -ForegroundColor Cyan
    cargo build --release

    Write-Host "[4/6] Building WebAssembly release binary..." -ForegroundColor Cyan
    cargo build --lib --target wasm32-unknown-unknown --release

    $wb = Get-Command wasm-bindgen -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
    if (-not $wb) {
        $wb = Get-ChildItem -Path (Join-Path $AppRoot "target\tools") -Recurse -Filter "wasm-bindgen.exe" -ErrorAction SilentlyContinue |
            Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $wb) {
        throw "wasm-bindgen CLI not found. Install matching version from Cargo.lock (`cargo install --locked wasm-bindgen-cli`)."
    }

    Write-Host "[5/6] Generating WebAssembly JS glue & copying into Web / Chrome / VS Code targets..." -ForegroundColor Cyan
    $WebPkg = Join-Path $AppRoot "web\pkg"
    $ChromeWasm = Join-Path $AppRoot "chrome-extension\wasm"
    $VscodeWasm = Join-Path $AppRoot "vscode-extension\webview\wasm"

    New-Item -ItemType Directory -Force -Path $WebPkg, $ChromeWasm, $VscodeWasm | Out-Null
    & $wb --target web --no-typescript --out-name rs_json_visualize --out-dir $WebPkg "target\wasm32-unknown-unknown\release\rs_json_visualize_core.wasm"

    Copy-Item -Force (Join-Path $WebPkg "rs_json_visualize.js") (Join-Path $ChromeWasm "rs_json_visualize.js")
    Copy-Item -Force (Join-Path $WebPkg "rs_json_visualize_bg.wasm") (Join-Path $ChromeWasm "rs_json_visualize_bg.wasm")

    Copy-Item -Force (Join-Path $WebPkg "rs_json_visualize.js") (Join-Path $VscodeWasm "rs_json_visualize.js")
    Copy-Item -Force (Join-Path $WebPkg "rs_json_visualize_bg.wasm") (Join-Path $VscodeWasm "rs_json_visualize_bg.wasm")

    Write-Host "[6/6] Packaging Chrome Web Store ZIP..." -ForegroundColor Cyan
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

    Write-Host "Build complete! Chrome Web Store ZIP: $ZipPath" -ForegroundColor Green
} finally {
    Pop-Location
}

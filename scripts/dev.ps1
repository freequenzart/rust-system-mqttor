param(
    [ValidateSet('check', 'test', 'lint', 'fmt', 'build', 'release', 'run', 'sample', 'init', 'validate')]
    [string]$Action = 'check'
)

$ErrorActionPreference = 'Stop'
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
$env:PATH = "$cargoBin;$env:PATH"
$toolchains = Join-Path $env:LOCALAPPDATA 'RustSystemMQTTor\toolchains'
if (Test-Path $toolchains) {
    $llvm = Get-ChildItem $toolchains -Directory -Filter 'llvm-mingw-*-ucrt-x86_64' |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($llvm) { $env:PATH = "$($llvm.FullName)\bin;$env:PATH" }
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Rust not found. Install from https://rustup.rs (see README.md).'
}

Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    switch ($Action) {
        'check' { cargo check --locked --all-targets }
        'test' { cargo test --locked }
        'lint' { cargo clippy --locked --all-targets -- -D warnings }
        'fmt' { cargo fmt --all }
        'build' { cargo build --locked }
        'release' { cargo build --locked --release }
        'run' { cargo run --locked -- run }
        'sample' { cargo run --locked -- sample }
        'init' { cargo run --locked -- init }
        'validate' {
            cargo fmt --all -- --check
            if ($LASTEXITCODE -ne 0) { throw 'Formatting check failed' }
            cargo test --locked
            if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
            cargo clippy --locked --all-targets -- -D warnings
        }
    }
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed: $LASTEXITCODE" }
} finally {
    Pop-Location
}
param(
    [ValidateSet('check', 'test', 'lint', 'build', 'release', 'run', 'setup', 'settings', 'sample', 'terminal-test', 'validate')]
    [string]$Action = 'check',
    [switch]$Desktop,
    [string]$Distribution = 'Ubuntu-24.04',
    [string]$Config
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$linuxRoot = (& wsl --distribution $Distribution --exec /usr/bin/wslpath -a -u $root).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Cannot access the project in WSL.' }
$linuxHome = (& wsl --distribution $Distribution --exec /usr/bin/printenv HOME).Trim()
if ($LASTEXITCODE -ne 0 -or -not $linuxHome) { throw 'Cannot determine the Linux home directory.' }
$target = "$linuxHome/.cache/rustsystemmqttor/target"
$features = @('--no-default-features')
if ($Desktop) { $features = @('--features', 'desktop') }

function Invoke-LinuxCargo([string[]]$CargoArguments) {
    & wsl --distribution $Distribution --cd $linuxRoot --exec /usr/bin/env "CARGO_TARGET_DIR=$target" "$linuxHome/.cargo/bin/cargo" @CargoArguments
    if ($LASTEXITCODE -ne 0) { throw "Linux cargo failed: $LASTEXITCODE" }
}

function Test-TerminalSetup {
    Invoke-LinuxCargo (@('build', '--locked') + $features)
    & wsl --distribution $Distribution --cd $linuxRoot --exec /usr/bin/python3 tests/setup_terminal.py "$target/debug/RustSystemMQTTor"
    if ($LASTEXITCODE -ne 0) { throw 'Linux terminal setup test failed.' }
}

switch ($Action) {
    'check' { Invoke-LinuxCargo (@('check', '--locked', '--all-targets') + $features) }
    'test' { Invoke-LinuxCargo (@('test', '--locked') + $features) }
    'lint' { Invoke-LinuxCargo (@('clippy', '--locked', '--all-targets') + $features + @('--', '-D', 'warnings')) }
    'build' { Invoke-LinuxCargo (@('build', '--locked') + $features) }
    'release' { Invoke-LinuxCargo (@('build', '--locked', '--release') + $features) }
    'terminal-test' { Test-TerminalSetup }
    'validate' {
        Invoke-LinuxCargo @('fmt', '--all', '--', '--check')
        Invoke-LinuxCargo (@('test', '--locked') + $features)
        Invoke-LinuxCargo (@('clippy', '--locked', '--all-targets') + $features + @('--', '-D', 'warnings'))
        Test-TerminalSetup
    }
    default {
        $arguments = @('run', '--locked') + $features + @('--')
        if ($Config) { $arguments += @('--config', $Config) }
        Invoke-LinuxCargo ($arguments + @($Action))
    }
}
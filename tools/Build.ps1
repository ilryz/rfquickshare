#Requires -Version 7.2
param([switch]$Loopback)
$ErrorActionPreference='Stop'
function Invoke-RustBuild([string[]]$CargoArgs) {
    & cargo @CargoArgs
    if ($LASTEXITCODE) {throw "cargo failed $CargoArgs"}
}
Push-Location (Split-Path $PSScriptRoot)
$prev = $env:CARGO_TARGET_DIR
$oldHelper = $env:RFQS_TEST_HELPER
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    # Keep local Windows account and checkout names out of file!() and panic messages.
    $flags = @('-C','target-feature=+crt-static')
    foreach ($path in @($env:USERPROFILE,(Get-Location).Path, $env:CARGO_HOME,$env:RUSTUP_HOME)) {
        if ($path) {
            $flags += "--remap-path-prefix=$path=/build"
            $flags += "--remap-path-prefix=$($path.Replace('\','/'))=/build"
        }
    }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    $env:CARGO_TARGET_DIR = Join-Path (Get-Location) target
    Invoke-RustBuild @('+1.100.1','run','--release','--locked','--example','export_icons','--','--check')
    Invoke-RustBuild @('+1.100.1','build','--release','--locked')
    Invoke-RustBuild @('+1.100.1','test','--release','--locked')
    Set-Location helper
    $env:CARGO_TARGET_DIR = Join-Path (Get-Location) target
    Invoke-RustBuild @('+1.98.0','build','--release','--locked','--bin','rqs-headless')
    Invoke-RustBuild @('+1.98.0','test','--release','--locked','--lib','--bin','rqs-headless')
    if ($Loopback) {
        Invoke-RustBuild @('+1.98.0','test','--release','--locked','--bin','rqs-headless','local_transfer_with_consent','--','--ignored')
    }
    $env:RFQS_TEST_HELPER = Join-Path $env:CARGO_TARGET_DIR 'release\rqs-headless.exe'
    Set-Location (Split-Path $PSScriptRoot)
    $env:CARGO_TARGET_DIR = Join-Path (Get-Location) target
    Invoke-RustBuild @('+1.100.1','test','--release','--locked','packaged_program_starts_at_the_same_path_across_upgrades','--','--ignored')
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags
    $env:RFQS_TEST_HELPER=$oldHelper
    $env:CARGO_TARGET_DIR=$prev
    Pop-Location
}

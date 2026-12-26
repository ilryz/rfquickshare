#Requires -Version 7.2
param([Parameter(Mandatory)][string]$RustyFiles)
$ErrorActionPreference='Stop'
$manifest=Join-Path (Split-Path $PSScriptRoot) 'dist\addons.local.json'
if (!(Test-Path -LiteralPath $manifest)) {throw 'Package the add-on first'}
if (!(Test-Path "$RustyFiles\crates\rf-app\src\quick_share.rs")) {throw 'Apply the preview patches first'}
$names=@('RUSTYFILES_CONFIG_DIR','RUSTYFILES_MULTI_INSTANCE','RUSTYFILES_NO_DOCK','RUSTYFILES_ADDONS_MANIFEST')
$prev=@{}
foreach($name in $names){$prev[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
Push-Location $RustyFiles
try {
    $env:RUSTYFILES_CONFIG_DIR=Join-Path ([IO.Path]::GetTempPath()) ("rfqs-test-"+[guid]::NewGuid().ToString("N"))
    $env:RUSTYFILES_MULTI_INSTANCE='1'
    $env:RUSTYFILES_NO_DOCK='1'
    $env:RUSTYFILES_ADDONS_MANIFEST=$manifest
    & .\scripts\cargo-guard.cmd +1.100.1 test -p rf-app --release --locked --lib -- addon_look:: share_hotkey:: keymap_editor::tests:: actions::tests:: quick_share:: settings_reset:: dock::cc_model:: dock::control:: dock::control_centre:: dock_page::tests:: addons::tests:: addons_page::tests:: ctx_menu:: fluent_menu:: i18n::tests:: settings::tests:: --test-threads=1
    if ($LASTEXITCODE) {throw 'Unit tests failed'}
    & .\scripts\cargo-guard.cmd +1.100.1 test -p rf-app --release --locked --lib quick_share_store_cycle -- --ignored
    if ($LASTEXITCODE) {throw 'Store cycle failed'}
} finally {
    Pop-Location
    foreach($name in $names){[Environment]::SetEnvironmentVariable($name,$prev[$name],'Process')}
}

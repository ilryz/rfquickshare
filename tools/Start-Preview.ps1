#Requires -Version 7.2
[CmdletBinding()]
param([switch]$CheckOnly,[switch]$DockSettings)
$ErrorActionPreference='Stop'
$dist=$PSScriptRoot
$exe=Join-Path $dist 'RustyFiles-preview\rustyfiles.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) {throw 'Build the RustyFiles preview first'}
$manifest=Get-Content -LiteralPath "$dist\addons.local.json" -Raw | ConvertFrom-Json -AsHashtable
$entries=@($manifest.addons | Where-Object id -eq 'rfquickshare')
if ($entries.Count -ne 1 -or $entries[0].version -notmatch '^\d+\.\d+\.\d+(-preview\.\d+)?$') { throw 'Unexpected catalogue' }
$file=$entries[0].files.x64
$file.url=Join-Path $dist "rfquickshare-$($entries[0].version)-x64.zip"
if ((Get-FileHash -LiteralPath $file.url -Algorithm SHA256).Hash -ne $file.sha256) {throw 'ZIP checksum mismatch'}
if ($CheckOnly) {Write-Output 'Preview files verified';return}
$config=Join-Path $env:LOCALAPPDATA 'rfquickshare-preview\profile'
$null=New-Item -ItemType Directory -Force -Path $config
if (!(Test-Path -LiteralPath "$config\settings.toml")) {
    @'
language = "system"
theme = "dark"
background_offered = true
run_in_background = false
quick_search = false
directlook_enabled = false
dock_one_switch = true
dock_enabled = true
dock_own_control_centre = true
'@ | Set-Content -Encoding utf8NoBOM "$config\settings.toml"
}
$catalog=Join-Path $config 'addons.local.json'
$manifest | ConvertTo-Json -Depth 35 | Set-Content -Encoding utf8NoBOM $catalog
$start=[Diagnostics.ProcessStartInfo]::new($exe)
$start.UseShellExecute=$false
$start.WorkingDirectory=Split-Path $exe
$start.ArgumentList.Add($(if ($DockSettings) {'--settings=shell/dockright'} else {'--settings=addons'}))
$start.Environment['RUSTYFILES_CONFIG_DIR']=$config
$start.Environment['RUSTYFILES_MULTI_INSTANCE']='1'
$start.Environment['RUSTYFILES_NO_DOCK']='1'
$start.Environment['RUSTYFILES_QUICK_HOTKEY']='1'
$start.Environment['RUSTYFILES_ADDONS_MANIFEST']=$catalog
$null=[Diagnostics.Process]::Start($start)

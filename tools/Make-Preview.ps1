#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Release,[switch]$SideBySide)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$dist=Join-Path $root dist
if ($SideBySide) {
    $manifest=Get-Content -LiteralPath "$dist\addons.local.json" -Raw | ConvertFrom-Json -AsHashtable
    $addon=@($manifest.addons | Where-Object id -eq 'rfquickshare')
    if ($addon.Count -ne 1 -or $addon[0].version -notmatch '^\d+\.\d+\.\d+(-preview\.\d+)?$') {throw 'Unexpected catalogue'}
    $version=$addon[0].version
    $dest=Join-Path $dist "Preview-$version"
    $null=New-Item -ItemType Directory -Force -Path $dest
    Copy-Item -LiteralPath "$dist\rfquickshare-$version-x64.zip","$dist\addons.local.json" -Destination $dest -Force
    $dist=$dest
}
$to=Join-Path $dist RustyFiles-preview
$null=New-Item -ItemType Directory -Force -Path $to
foreach ($file in 'rustyfiles.exe','rustyfiles_dialog.dll','directlook.exe','rustyfiles-shellguard.exe') {
    Copy-Item -LiteralPath "$Release\$file" -Destination $to -Force
}
Copy-Item -LiteralPath "$root\RustyFiles-LICENSE.txt" -Destination "$to\LICENSE"
Copy-Item -LiteralPath "$PSScriptRoot\Start-Preview.ps1","$PSScriptRoot\Start-Preview.cmd" -Destination $dist -Force
foreach ($file in 'Switch-Dock.ps1','Restore-Dock.cmd','Preview-Dock.cmd','Dock-Settings.cmd') {
    Copy-Item -LiteralPath "$PSScriptRoot\$file" -Destination $dist -Force
}
& "$dist\Start-Preview.ps1" -CheckOnly

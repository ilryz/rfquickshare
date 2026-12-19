#Requires -Version 7.2
[CmdletBinding()]
param([ValidateSet('Preview','Restore','Status')][string]$Mode='Status')
$ErrorActionPreference='Stop'
$dist=$PSScriptRoot
$regular=Join-Path $env:LOCALAPPDATA 'rustyfiles\current\rustyfiles.exe'
$preview=Join-Path $dist 'RustyFiles-preview\rustyfiles.exe'
$config=Join-Path $env:LOCALAPPDATA 'rfquickshare-preview\profile'
$session=(Get-Process -Id $PID).SessionId
$prefix="rustyfiles-dock-$env:USERNAME"
# The normal and portable copies have different instance IDs. Never stop a different process.
if (!('RfDockOwner' -as [type])) {
    Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
public static class RfDockOwner {
    [DllImport("kernel32.dll",SetLastError=true)]
    public static extern bool GetNamedPipeServerProcessId(SafePipeHandle handle,out uint owner);
}
'@
}
function Find-DockProcess([string]$exe) {
    $items=@(Get-CimInstance Win32_Process -Filter "Name='rustyfiles.exe' AND SessionId=$session" |
        Where-Object { $_.ExecutablePath -eq $exe -and $_.CommandLine -match '(?:^|\s)--dock(?:\s|$)' })
    if ($items.Count -gt 1) {throw 'Multiple matching Dock processes'}
    if ($items.Count -eq 1) {Get-Process -Id $items[0].ProcessId}
}
function Request-DockStop($proc) {
    if (!$proc) { return }
    $target=$proc.Id
    $pattern='^'+[regex]::Escape($prefix)+'(?:-[0-9a-f]{8})?(?:-s[0-9]+)?$'
    $names=@(Get-ChildItem -LiteralPath '\\.\pipe\' | Where-Object Name -Match $pattern | Select-Object -ExpandProperty Name)
    foreach ($name in $names) {
        $conn=[IO.Pipes.NamedPipeClientStream]::new('.', $name, [IO.Pipes.PipeDirection]::Out)
        try {
            $conn.Connect(1500)
            [uint32]$owner=0
            if (![RfDockOwner]::GetNamedPipeServerProcessId($conn.SafePipeHandle,[ref]$owner) -or $owner -ne $target) {continue}
            $bytes=[Text.Encoding]::UTF8.GetBytes("stop"+[char]10)
            $conn.Write($bytes,0,$bytes.Length)
            $conn.Flush()
            $conn.Dispose()
            if (!$proc.WaitForExit(12000)) {throw 'Dock did not finish shutting down'}
            return
        } finally {$conn.Dispose()}
    }
    throw "No matching control pipe for Dock $target"
}
function Start-DockProcess([bool]$test) {
    $exe=if($test){$preview}else{$regular}
    $psi=[Diagnostics.ProcessStartInfo]::new($exe)
    $psi.WorkingDirectory=Split-Path $exe
    $psi.UseShellExecute=$false
    $psi.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
    $psi.ArgumentList.Add('--dock')
    foreach($k in 'RUSTYFILES_NO_DOCK','RUSTYFILES_MULTI_INSTANCE','RUSTYFILES_CONFIG_DIR','RUSTYFILES_ADDONS_MANIFEST') {
        $null=$psi.Environment.Remove($k)
    }
    if ($test) {
        $psi.Environment['RUSTYFILES_CONFIG_DIR']=$config
        $psi.Environment['RUSTYFILES_ADDONS_MANIFEST']=Join-Path $config 'addons.local.json'
        # Applications opened from the test Dock cannot restart or stop the user's regular Dock.
        $psi.Environment['RUSTYFILES_NO_DOCK']='1'
    }
    $started=[Diagnostics.Process]::Start($psi)
    if ($started.WaitForExit(4200) -and !(Find-DockProcess $exe)) {throw "Dock failed to start, exit $($started.ExitCode)"}
}
$original=Find-DockProcess $regular
$testDock=Find-DockProcess $preview
if ($Mode -eq 'Status') {
    [pscustomobject]@{Normal=$original.Id; Preview=$testDock.Id}
    return
}
if (!(Test-Path -LiteralPath $regular -PathType Leaf)) { throw 'Regular RustyFiles was not found' }
if ($Mode -eq 'Restore') {
    Request-DockStop $testDock
    if (!(Find-DockProcess $regular)) {Start-DockProcess $false}
    Write-Output 'Regular Dock active'
    return
}
if ($testDock) {Write-Output 'Preview Dock already running';return}
if (!$original) {throw 'The regular Dock is not active. Nothing changed.'}
if (!(Get-Process explorer -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session)) {throw 'Explorer session required'}
& "$dist\Start-Preview.ps1" -CheckOnly
$manifest=Get-Content -LiteralPath "$config\addons\rfquickshare\installed.json" -Raw | ConvertFrom-Json
if ($manifest.version -notmatch '^\d+\.\d+\.\d+$') {throw 'Invalid package'}
foreach ($file in 'rfquickshare.exe','rqs-headless.exe') {
    $path=Join-Path $config "addons\rfquickshare\$($manifest.version)\$file"
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) {throw "Missing $file"}
}
if (!(Select-String -Quiet -LiteralPath "$config\settings.toml" -Pattern '^dock_enabled\s*=\s*true')) {throw 'Enable Dock in preview settings first'}
Request-DockStop $original
try {
    Start-DockProcess $true
    if (Find-DockProcess $regular) {throw 'The regular Dock restarted independently'}
    Write-Output 'Preview Dock active. Use Restore-Dock.cmd to return.'
} catch {
    Request-DockStop (Find-DockProcess $preview)
    if (!(Find-DockProcess $regular)) {Start-DockProcess $false}
    throw
}


#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Helper)
$ErrorActionPreference = 'Stop'
$start = [Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $Helper).Path)
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.StandardInputEncoding = $start.StandardOutputEncoding = [Text.UTF8Encoding]::new($false)
$proc = [Diagnostics.Process]::Start($start)
$log = $proc.StandardError.ReadToEndAsync()
function Send-Request($message) {
    $proc.StandardInput.WriteLine(($message | ConvertTo-Json -Compress))
    $proc.StandardInput.Flush()
}
function Read-Event($name) {
    for ($i=0; $i -lt 100; $i++) {
        $line = $proc.StandardOutput.ReadLineAsync()
        if (!$line.Wait(15000) -or !$line.Result) { throw "No event $name" }
        $msg = $line.Result | ConvertFrom-Json
        if ($msg.event -eq $name) { return $msg }
        if ($msg.event -ne 'peer') { throw "Unexpected event $($msg.event)" }
    }
    throw "Event missing $name"
}
$dir = Join-Path ([IO.Path]::GetTempPath()) ("rfqs-тест-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path $dir
try {
    if ((Read-Event ready).version -ne 2) {throw 'Protocol mismatch'}
    Send-Request @{command='discover'}
    $qr = (Read-Event qr).rows
    if ($qr.Count -lt 21 -or ($qr | Where-Object { $_.Length -ne $qr.Count -or $_ -notmatch '^[01]+$' })) {throw 'Invalid QR grid'}
    Send-Request @{command='send'; id='test'; peer='rfqs-unavailable-peer'; paths=@(); text='тест'}
    if ((Read-Event end).outcome -ne 'failed') {throw 'Missing peer did not fail'}
    Send-Request @{command='stop_discovery'}
    Send-Request @{command='receive'; folder='relative'}
    if (!(Read-Event error).receiving) {throw 'Missing receive error'}
    Send-Request @{command='receive'; folder=$dir}
    $mode=Read-Event receive
    if ($mode.folder -ne $dir -or $mode.always -ne $false) {throw 'Expected ten minutes by default'}
    foreach ($always in $true, $false, $true) {
        Send-Request @{command='receive'; folder=$dir; always=$always}
        $mode=Read-Event receive
        if ($mode.folder -ne $dir -or $mode.always -ne $always) {throw 'Duration switch failed'}
    }
    Send-Request @{command='stop_receiving'}
    $off=Read-Event receive
    if ($null -ne $off.folder -or $off.expired -ne $false) {throw 'Still visible or reported as expired'}
    Send-Request @{command='shutdown'}
    $proc.StandardInput.Close()
    if (!$proc.WaitForExit(15000) -or $proc.ExitCode -ne 0) {throw 'Shutdown failed'}
    "PASS protocol, discovery, QR, missing peer, invalid folder, Unicode folder, timed, always, switch back and stop"
} finally {
    if (!$proc.HasExited) { $proc.StandardInput.Close(); if (!$proc.WaitForExit(5000)) { $proc.Kill() } }
    $proc.Dispose()
    # Only delete an empty directory created by this run.
    [IO.Directory]::Delete($dir, $false)
}

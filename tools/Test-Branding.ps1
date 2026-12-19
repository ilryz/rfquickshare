#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Panel,[Parameter(Mandatory)][string]$Helper)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
[xml]$mask=Get-Content -LiteralPath "$root\assets\quick-share.svg" -Raw
[xml]$badge=Get-Content -LiteralPath "$root\docs\icon.svg" -Raw
if (!$mask.svg.g.path.d -or $mask.svg.g.stroke -cne 'currentColor' -or
    $badge.svg.g.stroke -cne '#fafafa' -or $badge.svg.rect.fill -cne '#292929' -or
    $badge.svg.g.transform -cne 'translate(4 4)' -or $badge.svg.g.path.d -cne $mask.svg.g.path.d -or
    $badge.svg.g.'stroke-width' -ne $mask.svg.g.'stroke-width' -or
    $badge.OuterXml -match '(gradient|url\()') {throw 'The monochrome store mark and panel glyph disagree'}
$patch=[IO.File]::ReadAllText("$root\integration\00-package.patch")
foreach ($line in Get-Content -LiteralPath "$root\assets\quick-share.svg") {
    if (!$patch.Contains("+$line")) {throw 'Refresh the RustyFiles glyph in 00-package.patch'}
}
$ico=[IO.File]::ReadAllBytes("$root\assets\quick-share.ico")
$sizes=16,20,24,32,40,48,64,96,128,256
if ([BitConverter]::ToUInt16($ico,2) -ne 1 -or [BitConverter]::ToUInt16($ico,4) -ne $sizes.Count) {
    throw 'Invalid Windows icon directory'
}
# rc.exe embeds each PNG as its own RT_ICON resource. Latin1 is a byte-for-byte mapping.
foreach ($path in $Panel,$Helper) {
    $exe=[Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($path))
    for ($i=0; $i -lt $sizes.Count; $i++) {
        $at=6+16*$i
        $side=$sizes[$i] % 256
        $offset=[BitConverter]::ToInt32($ico,$at+12)
        $len=[BitConverter]::ToInt32($ico,$at+8)
        if ($ico[$at] -ne $side -or $ico[$at+1] -ne $side -or $len -lt 32 -or
            !$exe.Contains([Text.Encoding]::Latin1.GetString($ico,$offset,$len))) {
            throw "Missing $($sizes[$i]) px icon in $path"
        }
    }
}
'PASS monochrome glyph, RustyFiles patch and ten Windows icon sizes in both executables'

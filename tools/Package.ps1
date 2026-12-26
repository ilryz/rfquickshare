#Requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$RustyFiles,
    [string]$Panel = "$PSScriptRoot\..\target\release\rfquickshare.exe",
    [string]$Helper = "$PSScriptRoot\..\helper\target\release\rqs-headless.exe",
    [ValidatePattern('^[A-Za-z0-9][A-Za-z0-9.-]*$')][string]$Owner = 'OWNER',
    [string]$Author = 'AUTHOR',
    [switch]$ReuseNotices
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$dist = Join-Path $root dist
$null = New-Item -ItemType Directory -Force -Path $dist, "$root\integration"
$version = ([regex]::Match((Get-Content "$root\Cargo.toml" -Raw),'(?m)^version = "([^"]+)"')).Groups[1].Value
if (!$version) {throw 'No package version'}
$base = "rfquickshare-$version"
$package = "$base-x64.zip"
$panelExe = (Resolve-Path -LiteralPath $Panel).Path
$helperExe = (Resolve-Path -LiteralPath $Helper).Path
if ($panelExe -eq $helperExe) {throw 'Expected two distinct binaries'}
foreach ($file in $panelExe,$helperExe) {
    $image=[Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($file))
    foreach ($path in @($env:USERPROFILE,$root,'C:\Users\','C:/Users/')) {
        if (!$path) {continue}
        foreach ($encoding in [Text.Encoding]::UTF8,[Text.Encoding]::Unicode) {
            if ($image.Contains([Text.Encoding]::Latin1.GetString($encoding.GetBytes($path)))) {
                throw "Local paths found in $file. Rebuild with tools/Build.ps1."
            }
        }
    }
}
if ((& $helperExe --protocol-version) -ne '2' -or $LASTEXITCODE) {throw 'Wrong helper version'}
& "$PSScriptRoot\Test-Branding.ps1" -Panel $panelExe -Helper $helperExe
if (!$ReuseNotices) { & "$PSScriptRoot\Notices.ps1" -OutFile "$dist\THIRD-PARTY-NOTICES.txt" }

function Write-PackageZip($path, $files) {
    $stream=[IO.File]::Create($path)
    $archive=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in ($files.Keys|Sort-Object)) {
            $entry=$archive.CreateEntry($name.Replace('\','/'), [IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime=[DateTimeOffset]::new(2026,1,1,0,0,0,[TimeSpan]::Zero)
            $src=[IO.File]::OpenRead($files[$name])
            $out=$entry.Open()
            try { $src.CopyTo($out) } finally { $out.Dispose(); $src.Dispose() }
        }
    } finally { $archive.Dispose(); $stream.Dispose() }
}

Write-PackageZip "$dist\$package" @{
    'rfquickshare.exe'=$panelExe
    'rqs-headless.exe'=$helperExe
    'LICENSE'="$root\LICENSE"
    'NOTICE.md'="$root\NOTICE.md"
    'THIRD-PARTY-NOTICES.txt'="$dist\THIRD-PARTY-NOTICES.txt"
    'README.md'="$root\README.md"
    'docs/icon.png'="$root\docs\icon.png"
    'RustyFiles-LICENSE.txt'="$root\RustyFiles-LICENSE.txt"
}
$hash = (Get-FileHash -LiteralPath "$dist\$package" -Algorithm SHA256).Hash.ToLowerInvariant()
$size = (Get-Item "$dist\$package").Length
$sourceUrl = "https://github.com/$Owner/rfquickshare"
$entry = [ordered]@{
    id='rfquickshare'; name='Quick Share'; version=$version; license='GPL-3.0-only'
    by='community'; author=$Author; experimental=$true; source=$sourceUrl
    files=@{x64=[ordered]@{url="$sourceUrl/releases/download/v$version/$package"; sha256=$hash; size=$size}}
    summary='Share files, folders and clipboard text with nearby Android devices on Windows 11 x64.'
    description='Quick Share uses Bluetooth and mDNS to find nearby devices. Searching or receiving opens a TCP listening port, so Windows Firewall may ask you to allow access. For faster transfers, Quick Share may turn on Windows Mobile Hotspot or join your phone''s Wi-Fi network. Folders become ZIP files. Receive for ten minutes or until you switch it off. Approve each incoming transfer. This experimental client is based on rquickshare. Tested locally on Windows 11 x64. Full Android transfers remain unverified for this version. Both programs are unsigned.'
    usage='Drop files or folders onto the panel or a shortcut to rfquickshare.exe, then select a nearby device. The panel follows the appearance of rustyfiles and keeps the code and progress compact. Windows can show incoming requests and transfer results. To receive, check the destination and duration in settings, switch on receiving and compare codes. Close the panel to keep receiving in the background. Stop receiving and finish transfers before updating.'
    icon="https://raw.githubusercontent.com/$Owner/rfquickshare/v$version/docs/icon.svg"
    screenshots=@("https://raw.githubusercontent.com/$Owner/rfquickshare/v$version/docs/panel.png","https://raw.githubusercontent.com/$Owner/rfquickshare/v$version/docs/light.png","https://raw.githubusercontent.com/$Owner/rfquickshare/v$version/docs/options.png")
}
$original = [IO.File]::ReadAllText((Resolve-Path "$RustyFiles\addons.json").Path).Replace([Environment]::NewLine,"`n")
$catalog=ConvertFrom-Json -InputObject $original -AsHashtable
$matchesById=@($catalog.addons | Where-Object id -eq $entry.id)
if ($matchesById.Count -gt 1) {throw 'Duplicate rfquickshare in base catalogue'}
$lf = [string][char]10
$body=($entry|ConvertTo-Json -Depth 20).Replace([string][char]13,'').Split([char]10)
$lines=@($body | ForEach-Object {"    $_"})
if ($matchesById.Count) {
    # Preserve the order and original formatting of every other catalogue entry.
    $pattern='(?ms)^    \{\n      "id": "rfquickshare",.*?^    \}(?=,?\n)'
    if ([regex]::Matches($original,$pattern).Count -ne 1) {throw 'Unknown Quick Share entry layout'}
    $public=[regex]::Replace($original,$pattern, [System.Text.RegularExpressions.MatchEvaluator]{param($match) $lines -join $lf})
} else {
    $index=$original.LastIndexOf("$lf  ]")
    if ($index -lt 0) {throw 'Unknown addons.json layout'}
    $public=$original.Substring(0,$index)+','+$lf+($lines -join $lf)+$original.Substring($index)
}
$catalog=ConvertFrom-Json -InputObject $public -AsHashtable
$tmp=Join-Path ([IO.Path]::GetTempPath()) ("rfqs-manifest-"+[guid]::NewGuid().ToString("N"))
$null=New-Item -ItemType Directory -Path "$tmp\a", "$tmp\b"
[IO.File]::WriteAllText("$tmp\a\addons.json",$original)
[IO.File]::WriteAllText("$tmp\b\addons.json",$public)
Push-Location $tmp
try {
    $diff=git -c core.autocrlf=false diff --no-index --no-prefix -- a/addons.json b/addons.json
    if ($LASTEXITCODE -ne 1) {throw 'Cannot generate catalogue diff'}
    $file=if ($Owner -eq 'OWNER' -or $Author -eq 'AUTHOR') {"$root\integration\01-store.patch.in"} else {"$dist\01-store.patch"}
    [IO.File]::WriteAllText($file,($diff -join $lf)+$lf)
} finally {
    Pop-Location
    foreach ($sub in 'a','b') {
        [IO.File]::Delete("$tmp\$sub\addons.json")
        [IO.Directory]::Delete("$tmp\$sub",$false)
    }
    [IO.Directory]::Delete($tmp,$false)
}
$entry=@($catalog.addons | Where-Object id -eq 'rfquickshare')[0]
$entry.author='Local preview'
$entry.source=''
$entry.screenshots=@()
$entry.Remove('icon')
$entry.files.x64.url="$dist\$package"
$catalog | ConvertTo-Json -Depth 35 | Set-Content -Encoding utf8NoBOM "$dist\addons.local.json"
$files=@{}
foreach ($dir in 'assets','examples','src','locales','helper','tools','.cargo','docs','integration') {
    foreach ($file in (Get-ChildItem -LiteralPath "$root\$dir" -File -Force -Recurse)) {
        $rel=[IO.Path]::GetRelativePath($root,$file.FullName)
        if ($rel -notin 'docs\Upstream.md','integration\01-store.patch.in' -and $rel -notmatch '(^|\\)(target|\.git|node_modules|dist|work)(\\|$)') {$files[$rel]=$file.FullName}
    }
}
foreach ($name in 'LICENSE','NOTICE.md','RustyFiles-LICENSE.txt','README.md','CHANGELOG.md','Cargo.lock','Cargo.toml','build.rs','.gitignore','.gitattributes') { $files[$name]="$root\$name" }
Write-PackageZip "$dist\$base-source.zip" $files
Write-PackageZip "$dist\$base-icons.zip" @{
    'quick-share.svg'="$root\assets\quick-share.svg"
    'quick-share.ico'="$root\assets\quick-share.ico"
    'icon.svg'="$root\docs\icon.svg"
    'icon.png'="$root\docs\icon.png"
    'LICENSE'="$root\LICENSE"
    'NOTICE.md'="$root\NOTICE.md"
}
& "$PSScriptRoot\DependencySources.ps1" -OutFile "$dist\$base-dependencies.zip"
Get-FileHash -LiteralPath "$dist\$package","$dist\$base-source.zip","$dist\$base-icons.zip","$dist\$base-dependencies.zip" -Algorithm SHA256 |
    ForEach-Object { "$($_.Hash.ToLowerInvariant())  $([IO.Path]::GetFileName($_.Path))" } |
    Set-Content -Encoding utf8NoBOM "$dist\SHA256SUMS"
Get-Content "$dist\SHA256SUMS"

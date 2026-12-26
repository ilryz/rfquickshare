#Requires -Version 7.2
param([Parameter(Mandatory)][string]$RustyFiles)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$dist=Join-Path $root dist
$local=(Get-Content "$dist\addons.local.json" -Raw | ConvertFrom-Json -AsHashtable).addons
$original=(Get-Content "$RustyFiles\addons.json" -Raw | ConvertFrom-Json -AsHashtable).addons
$entries=@($local | Where-Object id -eq 'rfquickshare')
if ($entries.Count -ne 1) {throw 'Expected exactly one Quick Share entry'}
$entry=$entries[0]
$local=@($local | Where-Object id -ne 'rfquickshare')
$original=@($original | Where-Object id -ne 'rfquickshare')
if ($original.Count -ne $local.Count) {throw 'Another add-on was added or removed'}
for($index=0;$index -lt $original.Count;$index++) {
    if (($original[$index]|ConvertTo-Json -Depth 35 -Compress) -cne ($local[$index]|ConvertTo-Json -Depth 35 -Compress)) {
        throw 'Existing entry changed'
    }
}
if ($entry.id -ne 'rfquickshare' -or $entry.by -ne 'community' -or !$entry.experimental -or $entry.files.Count -ne 1) {throw 'Bad catalogue entry'}
$binary=Get-Item -LiteralPath "$dist\rfquickshare-$($entry.version)-x64.zip"
if ($entry.files.x64.size -ne $binary.Length -or $entry.files.x64.sha256 -ne (Get-FileHash $binary.FullName).Hash) {throw 'Size or hash mismatch'}
foreach ($line in Get-Content "$dist\SHA256SUMS") {
    $expected,$name=$line.Split('  ',[StringSplitOptions]::RemoveEmptyEntries)
    if ($expected -ne (Get-FileHash -LiteralPath "$dist\$name").Hash) {throw "Mismatch $name"}
}
function Test-ZipEntries($path,$required) {
    $zip=[IO.Compression.ZipFile]::OpenRead($path)
    try {
        $names=@($zip.Entries.FullName)
        if ($names -match '(^[\\/]|^(\w:)|(^|/)\.\.(/|$)|(^|/)(target|\.git|dist|artwork|work)/)') {throw 'Unexpected ZIP entry'}
        foreach ($file in $required) {if ($names -cnotcontains $file) {throw "Missing $file"}}
        if (($names|Sort-Object -Unique).Count -ne $names.Count) {throw 'Duplicate ZIP entries'}
    } finally { $zip.Dispose() }
}
Test-ZipEntries $binary.FullName @('rfquickshare.exe','rqs-headless.exe','docs/icon.png','LICENSE','NOTICE.md','THIRD-PARTY-NOTICES.txt')
Test-ZipEntries "$dist\rfquickshare-$($entry.version)-icons.zip" @('quick-share.svg','quick-share.ico','icon.svg','icon.png','LICENSE','NOTICE.md')
Test-ZipEntries "$dist\rfquickshare-$($entry.version)-dependencies.zip" @('Cargo.lock','helper/Cargo.lock','THIRD-PARTY-NOTICES.txt','crates/option-ext-0.2.0.crate')
$translations = @(Get-ChildItem "$root\locales" -File -Filter '*.json' | ForEach-Object {"locales/$($_.Name)"})
Test-ZipEntries "$dist\rfquickshare-$($entry.version)-source.zip" ($translations + @(
    'Cargo.toml','Cargo.lock','.gitattributes','build.rs','src/i18n.rs','docs/Translations.md','locales/en.json','locales/ru.json','.cargo/config.toml','src/main.rs','src/look.rs','src/native.rs','src/ipc.rs','src/pack.rs','src/panel.rs','src/receive.rs','src/view.rs','src/dock.rs','src/runtime.rs',
    'helper/Cargo.lock','helper/core_lib/src/bin/headless/main.rs','helper/LICENSE','helper/core_lib/build.rs',
    'helper/core_lib/bindings/index.ts','helper/core_lib/src/proto_src/wire_format.proto',
    'assets/quick-share.svg','assets/quick-share.ico','assets/windows.rs','examples/export_icons.rs','tools/Test-Branding.ps1','tools/DependencySources.ps1','tools/licenses/taffy.txt',
    'docs/icon.svg','docs/icon.png','docs/store.png','docs/dock-on.png','docs/dock-absent.png','docs/menu-absent.png','docs/send-to.png','docs/panel.png','docs/options.png','docs/light.png','docs/send.png','tools/Build.ps1','tools/Switch-Dock.ps1','tools/Restore-Dock.cmd','CHANGELOG.md','integration/00-package.patch','integration/02-send-to.patch','integration/03-control-centre.patch','integration/04-key-binding.patch'
))
"PASS $($original.Count) unchanged packages, community entry, size, hashes, icons, binary and source trees"

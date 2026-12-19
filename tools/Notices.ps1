#Requires -Version 7.2
param([Parameter(Mandatory)][string]$OutFile)
$ErrorActionPreference='Stop'
$root = Split-Path $PSScriptRoot
$seen = @{}
$groups = @{}
$lines = [Collections.Generic.List[string]]::new()
$apache=@()
# The .crate archives for these workspace members omit the repository license.
$mit=@{
    'taffy'='taffy'; 'ts-rs'='ts-rs'; 'ts-rs-macros'='ts-rs'
    'rust-i18n-macro'='rust-i18n'; 'rust-i18n-support'='rust-i18n'; 'seahash'='seahash'
}
foreach ($manifest in @("$root\Cargo.toml", "$root\helper\Cargo.toml")) {
    $metadata = cargo +1.100.1 metadata --format-version 1 --manifest-path $manifest --locked --filter-platform x86_64-pc-windows-msvc --offline | ConvertFrom-Json -Depth 100
    if ($LASTEXITCODE) {throw 'Build both workspaces first'}
    foreach ($p in $metadata.packages) {
        if (!$p.source -or $seen.ContainsKey($p.id)) {continue}
        $seen[$p.id]=$true
        $dir=Split-Path $p.manifest_path
        $name="$($p.name) $($p.version)"
        $lines.Add("$name   $($p.license)   $($p.repository)")
        $files=@(Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(COPYING|NOTICE|LICENSE|LICENCE)([-.].*)?$')
        if ($p.license_file -and (Test-Path -LiteralPath $p.license_file)) { $files+=Get-Item -LiteralPath $p.license_file }
        if (!$files -and $p.source.StartsWith("git+")) {
            for ($n=0; $n -lt 4; $n++) {
                $dir=Split-Path $dir
                $files=@(Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(COPYING|NOTICE|LICENSE|LICENCE)([-.].*)?$')
                if ($files -or (Test-Path "$dir\.git")) {break}
            }
        }
        if (!$files -and $mit.ContainsKey($p.name)) {
            $files=@(Get-Item -LiteralPath "$PSScriptRoot\licenses\$($mit[$p.name]).txt")
        }
        if (!$files -and $p.license -match 'Apache-2\.0') {
            $apache+=$name
        } elseif (!$files) {
            throw "Check the missing license text for $name"
        }
        foreach ($file in $files) {
            $value = [IO.File]::ReadAllText($file.FullName).Trim()
            if (!$value) {continue}
            if (!$groups.ContainsKey($value)) {$groups[$value]=@()}
            $groups[$value]+=$name
        }
    }
}
if ($apache.Count) {
    $license=$groups.Keys | Where-Object {$_ -match '^\s*Apache License\s+Version 2\.0,' -and $_.Contains('END OF TERMS AND CONDITIONS')} | Sort-Object Length | Select-Object -First 1
    if (!$license) {throw 'Missing Apache 2.0 text'}
    $groups[$license]+=$apache
}
$text=[Text.StringBuilder]::new()
$null=$text.AppendLine("Dependency inventory, including build tools. License texts follow. See tools/licenses in the source archive for additional attribution.")
foreach ($line in ($lines|Sort-Object)) { $null=$text.AppendLine($line) }
foreach ($key in ($groups.Keys|Sort-Object)) {
    $null=$text.AppendLine().AppendLine('----------------').AppendLine((($groups[$key]|Sort-Object -Unique) -join ', ')).AppendLine($key)
}
[IO.File]::WriteAllText($OutFile,$text.ToString())

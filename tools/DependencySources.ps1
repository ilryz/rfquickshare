#Requires -Version 7.2
param([Parameter(Mandatory)][string]$OutFile)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$seen=@{}
$archives=@{}
$git=@{}
$locked=@{}
foreach ($dir in $root,"$root\helper") {
    $lock=Get-Content -LiteralPath "$dir\Cargo.lock" -Raw
    foreach ($record in ($lock -split '\[\[package\]\]')) {
        if ($record -match '(?s)name = "([^"]+)"\s+version = "([^"]+)"\s+source = "registry\+[^"]+"\s+checksum = "([0-9a-f]{64})"') {
            $locked["$($Matches[1])-$($Matches[2])"]=$Matches[3]
        }
    }
    $meta=cargo +1.100.1 metadata --offline --locked --format-version 1 --manifest-path "$dir\Cargo.toml" --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json -Depth 100
    if ($LASTEXITCODE) {throw 'Build both workspaces first'}
    foreach ($p in $meta.packages) {
        if (!$p.source -or $seen.ContainsKey($p.id)) {continue}
        $seen[$p.id]=$true
        $name="$($p.name)-$($p.version)"
        $src=Split-Path $p.manifest_path
        if ($p.source.StartsWith('registry+')) {
            $cache=(Split-Path $src).Replace('\registry\src\','\registry\cache\')
            $archive=Join-Path $cache "$name.crate"
            if (!$locked[$name] -or (Get-FileHash -LiteralPath $archive).Hash -ne $locked[$name]) {
                throw "Source archive does not match Cargo.lock for $name"
            }
            $archives["crates/$name.crate"]=$archive
        } elseif ($p.source -match '^git\+https://github.com/gelenmedya/(rustyfiles|rf-gpui)\?.*#([a-f0-9]{40})$') {
            $project=$Matches[1]
            $sha=$Matches[2]
            $repo=git -C $src rev-parse --show-toplevel
            if ($LASTEXITCODE -or (git -C $src rev-parse HEAD) -ne $sha) {throw "Wrong Git revision for $name"}
            $rel=[IO.Path]::GetRelativePath($repo,$src).Replace('\','/')
            if (!$rel.StartsWith('crates/') -and $rel -ne 'compat/gpui-component') {throw "Review source directory for $name"}
            if (!$git[$project]) {$git[$project]=@{repo=$repo;sha=$sha;paths=@()}}
            $git[$project].paths+=$rel
        } else {throw "Unrecognized dependency source for $name"}
    }
}
$stream=[IO.File]::Create($OutFile)
$zip=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
$temp=[Collections.Generic.List[string]]::new()
try {
    foreach ($project in $git.Keys) {
        $src=$git[$project]
        $rev=$src.sha
        $dir=$src.repo
        $paths=$src.paths + @('Cargo.toml','Cargo.lock','LICENSE*','README*')
        $file=[IO.Path]::GetTempFileName()
        $temp.Add($file)
        # Export the pinned Git object, never local changes, caches or .git data.
        git -C $dir archive --format=zip --output=$file --prefix="$project-$rev/" $rev -- $paths
        if ($LASTEXITCODE) {throw "Cannot archive $project"}
        $archives["git/$project-$rev.zip"]=$file
    }
    $archives['THIRD-PARTY-NOTICES.txt']="$root\dist\THIRD-PARTY-NOTICES.txt"
    $archives['Cargo.lock']="$root\Cargo.lock"
    $archives['helper/Cargo.lock']="$root\helper\Cargo.lock"
    foreach ($entry in ($archives.Keys | Sort-Object)) {
        $item=$zip.CreateEntry($entry,[IO.Compression.CompressionLevel]::NoCompression)
        $item.LastWriteTime=[DateTimeOffset]::new(2026,1,1,0,0,0,[TimeSpan]::Zero)
        $infile=[IO.File]::OpenRead($archives[$entry])
        $out=$item.Open()
        try {$infile.CopyTo($out)} finally {$infile.Dispose();$out.Dispose()}
    }
    "Verified $($seen.Count) dependency sources for Windows x64"
} finally {
    $zip.Dispose()
    $stream.Dispose()
    foreach ($file in $temp) {[IO.File]::Delete($file)}
}

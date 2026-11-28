param([string]$Archive)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$pin = Get-Content (Join-Path $repo 'config/preview-inputs.json') -Raw | ConvertFrom-Json
if (-not $Archive) {
    if ($PSVersionTable.PSVersion -lt [version]'7.4' -or $env:GITHUB_REPOSITORY -cne 'mayas-alas/quetzalcoatl') { throw 'Approved input download requires repository Actions and PowerShell 7.4' }
    $meta = gh api "repos/$env:GITHUB_REPOSITORY/actions/artifacts/$($pin.artifact_id)" | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $meta.expired -or $meta.workflow_run.id -ne $pin.run_id -or $meta.workflow_run.head_sha -cne $pin.source_commit -or $meta.digest -cne "sha256:$($pin.artifact_sha256)") { throw 'Approved Preview artifact missing, expired or mismatched; no replacement selected' }
    $Archive = Join-Path $env:RUNNER_TEMP 'gnx-preview-input.zip'
    gh api "repos/$env:GITHUB_REPOSITORY/actions/artifacts/$($pin.artifact_id)/zip" > $Archive
    if ($LASTEXITCODE -ne 0) { throw 'Preview input download failed' }
}
if ((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant() -cne $pin.artifact_sha256) { throw 'Preview artifact ZIP differs from approved input' }
$prefix = "gnx-preview-$($pin.version)-$($pin.source_commit)/"
$names = @("gnx-preview-$($pin.version).tar.gz", 'manifest.json', 'provenance.json', 'SHA256SUMS')
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Archive).Path)
$destination = Join-Path $repo 'build/payload/preview'
if (Test-Path -LiteralPath $destination) { throw 'Preview input directory exists; inspect before retrying' }
try {
    if ($zip.Entries.Count -ne 4) { throw 'Preview artifact must contain exactly four files' }
    $seen = @{}
    foreach ($entry in $zip.Entries) {
        $name = $entry.FullName.Substring([Math]::Min($prefix.Length, $entry.FullName.Length))
        if (-not $entry.FullName.StartsWith($prefix, [StringComparison]::Ordinal) -or $name -cnotin $names -or $seen.ContainsKey($name) -or $entry.Length -le 0 -or $entry.Length -gt 1GB -or ($name -notlike '*.tar.gz' -and $entry.Length -gt 64KB)) { throw 'Unexpected Preview input entry' }
        $seen[$name] = $entry
    }
    New-Item -ItemType Directory -Path $destination | Out-Null
    foreach ($name in $names) {
        $target = if ($name -like '*.tar.gz') { 'bundle.tar.gz' } else { $name }
        [IO.Compression.ZipFileExtensions]::ExtractToFile($seen[$name], (Join-Path $destination $target), $false)
    }
} finally { $zip.Dispose() }
foreach ($item in @(@('bundle.tar.gz','bundle_sha256'), @('manifest.json','manifest_sha256'), @('provenance.json','provenance_sha256'))) {
    if ((Get-FileHash -LiteralPath (Join-Path $destination $item[0]) -Algorithm SHA256).Hash.ToLowerInvariant() -cne $pin.($item[1])) { throw 'Preview input checksum mismatch' }
}
$provenance = Get-Content (Join-Path $destination provenance.json) -Raw | ConvertFrom-Json
if ($provenance.commit -cne $pin.source_commit -or $provenance.version -cne $pin.version -or $provenance.source -cne 'https://github.com/mayas-alas/quetzalcoatl') { throw 'Preview provenance mismatch' }
$manifest = Get-Content (Join-Path $destination manifest.json) -Raw | ConvertFrom-Json
if ($manifest.name -cne 'gnx-preview' -or $manifest.version -cne $pin.version -or $manifest.desktop.sha256 -cne '4af141d9a8f48cee8cd5389eed5ff5b3651f681f8c11e2039e9bdd67fd03443f') { throw 'Unexpected Preview desktop input' }
# The clean sealed base is also the offline LXC template; never use an enrolled WSL.
$paths = @(tar.exe -tf (Join-Path $repo 'build/payload/rootfs.tar') | ForEach-Object { $_ -replace '^\./','' })
if ($LASTEXITCODE -ne 0) { throw 'Cannot inspect sealed LXC base' }
foreach ($path in @('usr/bin/podman','usr/bin/jq','usr/bin/bash','usr/bin/tar','usr/bin/sha256sum','usr/bin/systemctl','usr/bin/nmcli','usr/lib/systemd/system-generators/podman-system-generator')) {
    if ($path -cnotin $paths) { throw "Offline guest prerequisite missing from approved sealed base: $path" }
}

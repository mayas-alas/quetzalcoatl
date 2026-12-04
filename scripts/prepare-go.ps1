$ErrorActionPreference = 'Stop'
$directory = Join-Path $env:RUNNER_TEMP 'go-1.27.1-gnx'
New-Item -ItemType Directory -Path $directory | Out-Null
$archive = Join-Path $directory 'go.zip'
Invoke-WebRequest -Uri 'https://go.dev/dl/go1.27.1.windows-amd64.zip' -OutFile $archive
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne 'a3911b5e0e1b1053f25ed0675f4c1c6aad1e2bfcf253df2b9be4caabd2edd95d') { throw 'Official Go archive SHA-256 mismatch' }
tar.exe -xf $archive -C $directory
if ($LASTEXITCODE -ne 0) { throw 'Go toolchain extraction failed' }
"GNX_GO=$(Join-Path $directory 'go/bin/go.exe')" >> $env:GITHUB_ENV
Remove-Item -LiteralPath $archive

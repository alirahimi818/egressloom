# Windows portable preview. Test the extracted executable before uploading.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '../..')
cargo test --locked
cargo build --release --locked --bin egressloom-offline
$triple = (rustc -vV | Select-String '^host: ').Line.Substring(6)
$archive = "target/egressloom-offline-$triple.zip"
$stage = Join-Path 'target' ([guid]::NewGuid().ToString())
try {
    New-Item -ItemType Directory -Path $stage | Out-Null
    Copy-Item -Path 'target/release/egressloom-offline.exe', 'LICENSE', 'docs/offline.md',
        'examples/offline/request.json', 'examples/offline/approval.json', 'examples/offline/deny.json', 'examples/offline/record.json', 'examples/offline/record-schema.json' -Destination $stage
    Compress-Archive -Path "$stage/*" -DestinationPath $archive -Force
    Expand-Archive -Path $archive -DestinationPath "$stage/unpacked"
    & "$stage/unpacked/egressloom-offline.exe" self-test
} finally {
    if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
}

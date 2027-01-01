$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '../..')
cargo build --locked --release --bin egressloom
& ./target/release/egressloom.exe --panel
$version = (& ./target/release/egressloom.exe --version).Split(' ')[1]
$compiler = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Inno Setup 6\ISCC.exe'
& $compiler "/DVersion=$version" packaging/windows/setup.iss
$setup = "target/egressloom-$version-windows-x64-setup.exe"
$dir = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
function Invoke-Installer($Path, $Options) {
    $job = Start-Process -FilePath $Path -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $Options" -Wait -PassThru
    if ($job.ExitCode -ne 0) { throw "Installer exit: $($job.ExitCode)" }
}
Invoke-Installer $setup "/DIR=""$dir"""
try {
    & "$dir\egressloom.exe" self-test
    foreach ($asset in 'panel\index.html','panel\results.js','brand\icon.svg','EgressLoom.ico','packs\clients\catalog.js') {
        if (!(Test-Path "$dir\$asset")) { throw "Missing $asset" }
    }
} finally {
    Invoke-Installer "$dir\unins000.exe" ''
}
if (Test-Path "$dir\egressloom.exe") { throw 'Uninstall failed' }

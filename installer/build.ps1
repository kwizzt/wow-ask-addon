# Builds dist\SagestoneSetup.exe, and dist\SagestoneAddon.zip with only the addon.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$version = ([regex]'(?m)^version = "([0-9.]+(?:-beta\.[0-9]+)?)"').Match((Get-Content app\Cargo.toml -Raw)).Groups[1].Value
Push-Location app
cargo test --release
if ($LASTEXITCODE -ne 0) { throw 'The tests failed.' }
cargo build --release --bin sagestone
if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
Pop-Location
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $iscc)) { choco install innosetup -y --no-progress | Out-Host }
& $iscc /Q "/DVersion=$version" installer\Sagestone.iss
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed.' }
Compress-Archive addon\Sagestone dist\SagestoneAddon.zip -Force
foreach ($file in 'SagestoneSetup.exe', 'SagestoneAddon.zip') { "Built $file $version, {0:n1} MB" -f ((Get-Item "dist\$file").Length / 1MB) }
exit 0

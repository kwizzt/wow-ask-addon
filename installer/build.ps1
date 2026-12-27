# Builds dist\SagestoneSetup.exe, the same again as AskClaudeSetup.exe, which is what versions before 0.13 look for,
# dist\AskClaude.zip for updating from the older Python app, and dist\SagestoneAddon.zip with only the addon.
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
Copy-Item dist\SagestoneSetup.exe dist\AskClaudeSetup.exe -Force
$folder = 'dist\AskClaude'
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item installer\from-python.py "$folder\install.py"
Copy-Item dist\SagestoneSetup.exe, README.txt $folder
Copy-Item addon $folder -Recurse -Force
Compress-Archive $folder dist\AskClaude.zip -Force
Compress-Archive addon\Sagestone dist\SagestoneAddon.zip -Force
foreach ($file in 'SagestoneSetup.exe', 'SagestoneAddon.zip', 'AskClaude.zip') { "Built $file $version, {0:n1} MB" -f ((Get-Item "dist\$file").Length / 1MB) }
# Versions 0.5 to 0.8 refuse a larger download.
if ((Get-Item dist\AskClaude.zip).Length -gt 5000000) { throw 'AskClaude.zip is too large for the older app to update from.' }
exit 0

# Builds dist\AskClaudeSetup.exe. Needs Inno Setup 6 and a standard Python in $env:pythonLocation.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$version = ([regex]'(?m)^VERSION = "([0-9.]+)"').Match((Get-Content app\ask_claude.py -Raw)).Groups[1].Value
$python = 'dist\python'
New-Item -ItemType Directory -Force $python | Out-Null
# Python's own signed files, without the parts the app doesn't use.
robocopy $env:pythonLocation $python /E /NFL /NDL /NJH /NP /XD test idlelib ensurepip site-packages turtledemo __pycache__ include libs Doc Scripts Tools share /XF *.pdb *.whl | Out-Null
if ($LASTEXITCODE -ge 8) { throw 'Copying Python failed.' }
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $iscc)) { choco install innosetup -y --no-progress | Out-Host }
& $iscc /Q "/DVersion=$version" installer\AskClaude.iss
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed.' }
Get-Item dist\AskClaudeSetup.exe | ForEach-Object { "Built $($_.Name) $version, $([math]::Round($_.Length / 1MB, 1)) MB" }
exit 0

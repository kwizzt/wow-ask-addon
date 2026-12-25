# Installs, runs, updates and removes the real thing on a clean Windows machine.
$ErrorActionPreference = 'Stop'
function Check($name, $ok) { if ($ok) { "ok    $name" } else { throw "FAILED: $name" } }
$app = "$env:LOCALAPPDATA\AskClaude"
$addon = 'C:\World of Warcraft\_forever_\Interface\AddOns\AskClaude'
New-Item -ItemType Directory -Force 'C:\World of Warcraft\_forever_\Interface\AddOns' | Out-Null
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Ask Claude.lnk'

$p = Start-Process dist\AskClaudeSetup.exe '/VERYSILENT /SUPPRESSMSGBOXES /LOG=dist\setup.log' -PassThru
if (-not $p.WaitForExit(240000)) { throw 'Setup did not finish.' }
Check 'setup exit code' ($p.ExitCode -eq 0)
Check 'app copied' ((Test-Path "$app\ask_claude.py") -and (Test-Path "$app\lib\customtkinter") -and (Test-Path "$app\icon.ico"))
Check 'addon copied' ((Test-Path "$addon\AskClaude.toc") -and (Test-Path "$addon\Bindings.xml"))
Check 'shortcut made' (Test-Path $desktop)
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($desktop)
Check 'shortcut uses the included Python' ($link.TargetPath -eq "$app\python\pythonw.exe")
Check 'included Python is signed' ((Get-AuthenticodeSignature "$app\python\pythonw.exe").Status -eq 'Valid')

$p = Start-Process $link.TargetPath $link.Arguments -PassThru
Start-Sleep 8
$p.Refresh()
Check 'app window opens' (-not $p.HasExited -and $p.MainWindowTitle -like 'Ask Claude *')
Stop-Process $p

& "$app\python\python.exe" installer\test_app.py "$app"
Check 'app checks' ($LASTEXITCODE -eq 0)

$p = Start-Process "$app\python\pythonw.exe" "`"$app\setup\install.py`"" -PassThru -Wait
Check 'running setup again' ($p.ExitCode -eq 0)

$p = Start-Process "$app\python\pythonw.exe" "`"$PWD\install.py`"" -PassThru -Wait
Check 'updating from a download' ($p.ExitCode -eq 0)

$p = Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES' -PassThru -Wait
Start-Sleep 5
Check 'addon removed' (-not (Test-Path $addon))
Check 'shortcut removed' (-not (Test-Path $desktop))
Check 'app removed' ((-not (Test-Path "$app\ask_claude.py")) -and (-not (Test-Path "$app\lib")))

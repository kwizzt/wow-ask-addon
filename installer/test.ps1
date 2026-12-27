# On a clean Windows machine: installs the last Python version, updates it to this one the way that
# app does, uses it with a stand-in game, updates again, and removes it.
$ErrorActionPreference = 'Stop'
function Check($name, $ok) { if ($ok) { "ok    $name" } else { throw "FAILED: $name" } }
function Wait-For($name, [scriptblock]$test, $seconds = 60) {
    for ($i = 0; $i -lt $seconds * 4; $i++) { if (& $test) { "ok    $name"; return }; Start-Sleep -Milliseconds 250 }
    throw "FAILED: $name"
}
function Setup($file, $options) {
    $p = Start-Process $file "/VERYSILENT /SUPPRESSMSGBOXES /LOG=dist\setup.log $options" -PassThru
    if (-not $p.WaitForExit(240000)) { throw 'Setup did not finish.' }
    Check "setup exit code ($file)" ($p.ExitCode -eq 0)
}
$app = "$env:LOCALAPPDATA\AskClaude"
$exe = "$app\ask-claude.exe"
$addon = 'C:\World of Warcraft\_forever_\Interface\AddOns\AskClaude'
$version = ([regex]'(?m)^version = "([0-9.]+(?:-beta\.[0-9]+)?)"').Match((Get-Content app\Cargo.toml -Raw)).Groups[1].Value
New-Item -ItemType Directory -Force 'C:\World of Warcraft\_forever_\Interface\AddOns' | Out-Null
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Sagestone.lnk'
function Running { @(Get-Process ask-claude -ErrorAction SilentlyContinue).Count -gt 0 }
function Current { (Test-Path "$addon\AskClaude.toc") -and ((Get-Content "$addon\AskClaude.toc" -Raw) -match "## Version: $([regex]::Escape($version))") }

# From the Python version, pressing Install there.
Invoke-WebRequest 'https://github.com/kwizzt/wow-ask-addon/releases/download/v0.8.0/AskClaudeSetup.exe' -OutFile dist\old.exe
Setup 'dist\old.exe'
Check 'the older app is there' ((Test-Path "$app\ask_claude.py") -and (Test-Path "$app\python\python.exe") -and -not (Current))
'{"model": "opus", "effort": "low", "theme": "Dark", "keys": [6, 32]}' | Set-Content "$app\settings.json" -Encoding ascii
@'
import os, subprocess, sys
folder = os.path.join(os.environ["LOCALAPPDATA"], "AskClaude")
sys.path.insert(0, folder)
import ask_claude as a
def fetch(url, limit):
    data = open(r"dist\AskClaude.zip", "rb").read()
    assert len(data) <= limit
    return data
a.fetch = fetch
a.install_update({"url": "", "digest": None})
subprocess.Popen([sys.executable, os.path.join(folder, "ask_claude.py")])
'@ | Set-Content dist\press-install.py -Encoding ascii
& "$app\python\python.exe" dist\press-install.py
Check 'the older app installs the new one' ($LASTEXITCODE -eq 0)
Wait-For 'the new app opens' { Running }
Wait-For 'the older files are gone' { -not ((Test-Path "$app\python") -or (Test-Path "$app\ask_claude.py") -or (Test-Path "$app\lib") -or (Test-Path "$app\setup")) }
Wait-For 'the addon is updated' { Current }
Check 'settings are kept' ((Get-Content "$app\settings.json" -Raw) -match 'opus')
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($desktop)
Check 'the shortcut opens the new app' ($link.TargetPath -eq $exe)
Check 'the shortcut with the old name is gone' (-not (Test-Path ($desktop -replace 'Sagestone', 'Ask Claude')))

# From the last released version with a web engine, while that is running.
Stop-Process -Name ask-claude -Force
Invoke-WebRequest 'https://github.com/kwizzt/wow-ask-addon/releases/download/v0.9.0/AskClaudeSetup.exe' -OutFile dist\web.exe
Setup 'dist\web.exe' '/RELAUNCH=1'
$web = "$env:LOCALAPPDATA\io.github.kwizzt.askclaude"
Wait-For '0.9.0 runs' { (Running) -and (Test-Path $web) }
Start-Sleep 6
Setup 'dist\AskClaudeSetup.exe' '/RELAUNCH=1'
Wait-For 'it is updated from 0.9.0 and opens' { (Running) -and (Get-Item $exe).Length -lt 3MB }
Wait-For 'what the web engine kept is gone' { -not (Test-Path $web) }
Wait-For 'the addon is updated from 0.9.0' { Current }
Check 'settings are still kept' ((Get-Content "$app\settings.json" -Raw) -match 'opus')

# Its own update, while it is running.
Setup 'dist\SagestoneSetup.exe' '/RELAUNCH=1'
Wait-For 'it opens again after an update' { Running }
Start-Sleep 5
Stop-Process -Name ask-claude -Force
Start-Sleep 2

# Moved to another folder while it is running, and set to start with Windows.
function Startup { (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).'Ask Claude' }
Check 'it does not start with Windows by itself' (-not (Startup))
Start-Process $exe '--hidden'
Start-Sleep 5
$old = $app
$app = 'C:\My Apps\Sagestone'
$exe = "$app\ask-claude.exe"
Setup 'dist\SagestoneSetup.exe' "`"/DIR=$app`" /TASKS=startup /RELAUNCH=1" # quoted the way the app does it when you press Move
Wait-For 'it runs from the new folder' { @(Get-Process ask-claude -ErrorAction SilentlyContinue | Where-Object Path -eq $exe).Count -eq 1 }
Check 'the old folder has no program left' (-not ((Test-Path "$old\ask-claude.exe") -or (Test-Path "$old\unins000.exe")))
Check 'settings survive the move' ((Get-Content "$old\settings.json" -Raw) -match 'opus')
Check 'the shortcut follows' ((New-Object -ComObject WScript.Shell).CreateShortcut($desktop).TargetPath -eq $exe)
Check 'it starts with Windows from there' ((Startup) -eq "`"$exe`" --hidden")
Setup 'dist\SagestoneSetup.exe' '/RELAUNCH=1'
Check 'an update stays in that folder' ((Test-Path $exe) -and -not (Test-Path "$old\ask-claude.exe"))
Check 'an update keeps starting with Windows' ((Startup) -eq "`"$exe`" --hidden")
Wait-For 'it opens again there' { Running }
Start-Sleep 5
Stop-Process -Name ask-claude -Force
Start-Sleep 2

python -m pip install -q uiautomation pillow
python app\test\windows.py $exe
Check 'app checks' ($LASTEXITCODE -eq 0)
Start-Sleep 2

Start-Process $exe '--hidden'
Start-Sleep 5
Check 'running before removing' (Running)
$p = Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES' -PassThru -Wait
Wait-For 'addon removed' { -not (Test-Path $addon) }
Wait-For 'shortcut removed' { -not (Test-Path $desktop) }
Wait-For 'app removed' { -not (Test-Path $exe) }
Check 'settings removed' (-not (Test-Path "$old\settings.json"))
Check 'no longer starts with Windows' (-not (Startup))

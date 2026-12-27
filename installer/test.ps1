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
$first = "$env:LOCALAPPDATA\AskClaude" # where it was while it was called Ask Claude
$app = "$env:LOCALAPPDATA\Sagestone"
$exe = "$app\Sagestone.exe"
$addons = 'C:\World of Warcraft\_forever_\Interface\AddOns'
$addon = "$addons\Sagestone"
$saved = 'C:\World of Warcraft\_forever_\WTF\Account\TEST\SavedVariables'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$version = ([regex]'(?m)^version = "([0-9.]+(?:-beta\.[0-9]+)?)"').Match((Get-Content app\Cargo.toml -Raw)).Groups[1].Value
New-Item -ItemType Directory -Force 'C:\World of Warcraft\_forever_\Interface\AddOns' | Out-Null
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Sagestone.lnk'
function Running { @(Get-Process Sagestone -ErrorAction SilentlyContinue).Count -gt 0 }
function Current { -not (Test-Path "$addons\AskClaude") -and (Test-Path "$addon\Sagestone.toc") -and ((Get-Content "$addon\Sagestone.toc" -Raw) -match "## Version: $([regex]::Escape($version))") }

# From the Python version, pressing Install there.
Invoke-WebRequest 'https://github.com/kwizzt/wow-ask-addon/releases/download/v0.8.0/AskClaudeSetup.exe' -OutFile dist\old.exe
Setup 'dist\old.exe'
Check 'the older app is there' ((Test-Path "$first\ask_claude.py") -and (Test-Path "$first\python\python.exe") -and -not (Current))
'{"model": "opus", "effort": "low", "theme": "Dark", "keys": [6, 32]}' | Set-Content "$first\settings.json" -Encoding ascii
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
& "$first\python\python.exe" dist\press-install.py
Check 'the older app installs the new one' ($LASTEXITCODE -eq 0)
Wait-For 'the new app opens' { Running }
Wait-For 'the older files are gone' { -not (Test-Path $first) }
Wait-For 'the addon is updated' { Current }
Check 'settings are kept' ((Get-Content "$app\settings.json" -Raw) -match 'opus')
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($desktop)
Check 'the shortcut opens the new app' ($link.TargetPath -eq $exe)
Check 'the shortcut with the old name is gone' (-not (Test-Path ($desktop -replace 'Sagestone', 'Ask Claude')))

# From the last released version with a web engine, while that is running. It still has the old name everywhere.
Stop-Process -Name Sagestone -Force
Start-Sleep 2
New-Item -ItemType Directory -Force $first, $saved | Out-Null
Move-Item "$app\settings.json", "$app\wow-folder.txt" $first
Remove-Item $app, $addon -Recurse -Force
"`r`nAskClaudeDB = {`r`n[`"storage`"] = true,`r`n}`r`n" | Set-Content "$saved\AskClaude.lua" -Encoding ascii -NoNewline
Invoke-WebRequest 'https://github.com/kwizzt/wow-ask-addon/releases/download/v0.9.0/AskClaudeSetup.exe' -OutFile dist\web.exe
Setup 'dist\web.exe' "/DIR=$first /RELAUNCH=1"
$web = "$env:LOCALAPPDATA\io.github.kwizzt.askclaude"
Wait-For '0.9.0 runs' { (Get-Process ask-claude -ErrorAction SilentlyContinue) -and (Test-Path $web) }
Start-Sleep 6
Wait-For '0.9.0 has the old addon' { Test-Path "$addons\AskClaude\AskClaude.toc" }
if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null } # some machines never had one
Set-ItemProperty $run 'Ask Claude' "`"$first\ask-claude.exe`" --hidden"
Setup 'dist\AskClaudeSetup.exe' '/RELAUNCH=1'
Wait-For 'it is updated from 0.9.0 and opens' { (Running) -and (Get-Item $exe).Length -lt 3MB }
Wait-For 'what the web engine kept is gone' { -not (Test-Path $web) }
Wait-For 'the addon is updated from 0.9.0' { Current }
Check 'settings are still kept' ((Get-Content "$app\settings.json" -Raw) -match 'opus')
Check 'the old program is closed' (-not (Get-Process ask-claude -ErrorAction SilentlyContinue))
Wait-For 'the old folder is gone' { -not (Test-Path $first) }
Check 'the settings in WoW moved' (((Get-Content "$saved\Sagestone.lua" -Raw) -match 'SagestoneDB = ') -and -not (Test-Path "$saved\AskClaude.lua"))
$start = Get-ItemProperty $run
Check 'it still starts with Windows, under its new name' (($start.Sagestone -eq "`"$exe`" --hidden") -and -not $start.'Ask Claude')
Remove-ItemProperty $run Sagestone

# Its own update, while it is running.
Setup 'dist\SagestoneSetup.exe' '/RELAUNCH=1'
Wait-For 'it opens again after an update' { Running }
Start-Sleep 5
Stop-Process -Name Sagestone -Force
Start-Sleep 2

# Moved to another folder while it is running, and set to start with Windows.
function Startup { (Get-ItemProperty $run -ErrorAction SilentlyContinue).Sagestone }
Check 'it does not start with Windows by itself' (-not (Startup))
Start-Process $exe '--hidden'
Start-Sleep 5
$old = $app
$app = 'C:\My Apps\Sagestone'
$exe = "$app\Sagestone.exe"
Setup 'dist\SagestoneSetup.exe' "`"/DIR=$app`" /TASKS=startup /RELAUNCH=1" # quoted the way the app does it when you press Move
Wait-For 'it runs from the new folder' { @(Get-Process Sagestone -ErrorAction SilentlyContinue | Where-Object Path -eq $exe).Count -eq 1 }
Check 'the old folder has no program left' (-not ((Test-Path "$old\Sagestone.exe") -or (Test-Path "$old\unins000.exe")))
Check 'settings survive the move' ((Get-Content "$old\settings.json" -Raw) -match 'opus')
Check 'the shortcut follows' ((New-Object -ComObject WScript.Shell).CreateShortcut($desktop).TargetPath -eq $exe)
Check 'it starts with Windows from there' ((Startup) -eq "`"$exe`" --hidden")
Copy-Item $exe "$app\ask-claude.exe" # as if it was put here before the program was renamed
Setup 'dist\SagestoneSetup.exe' '/RELAUNCH=1'
Check 'the program with the old name is gone' (-not (Test-Path "$app\ask-claude.exe"))
Check 'an update stays in that folder' ((Test-Path $exe) -and -not (Test-Path "$old\Sagestone.exe"))
Check 'an update keeps starting with Windows' ((Startup) -eq "`"$exe`" --hidden")
Wait-For 'it opens again there' { Running }
Start-Sleep 5
Stop-Process -Name Sagestone -Force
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

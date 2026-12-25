# One-command setup for Ask Claude (unofficial). Run in PowerShell:
#   irm https://raw.githubusercontent.com/kwizzt/wow-ask-addon/main/setup.ps1 | iex
# Installs Claude Code and Python if they are missing, then the latest release of the
# addon and app. Safe to run again. It never sees your password: sign-in is in your browser.

function Install-AskClaude {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $repo = 'kwizzt/wow-ask-addon'

    function Find-Claude {
        $local = Join-Path $HOME '.local\bin\claude.exe'
        if (Test-Path $local) { return $local }
        $found = Get-Command claude -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($found) { return $found.Source }
    }

    # Looks for real installs only: plain "python" can be a Microsoft Store placeholder.
    function Find-Python {
        $places = @("$env:LOCALAPPDATA\Programs\Python\Python3*\python.exe", "$env:ProgramFiles\Python3*\python.exe")
        $options = @()
        if (Get-Command py -CommandType Application -ErrorAction SilentlyContinue) {
            $options += (& py -3 -c 'import sys; print(sys.executable)')
        }
        $options += Get-ChildItem $places -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | ForEach-Object { $_.FullName }
        foreach ($exe in $options) {
            if ($exe -and (Test-Path $exe)) {
                & $exe -c 'import sys, importlib.util as u; sys.exit(0 if sys.version_info >= (3, 8) and u.find_spec("tkinter") else 1)'
                if ($LASTEXITCODE -eq 0) { return $exe }
            }
        }
    }

    Write-Host "`n[1/4] Claude Code"
    $claude = Find-Claude
    if (-not $claude) {
        Write-Host 'Installing...'
        # A separate PowerShell, so that installer can't close this window.
        & powershell -NoProfile -ExecutionPolicy Bypass -Command 'irm https://claude.ai/install.ps1 | iex' | Out-Host
        $claude = Find-Claude
        if (-not $claude) { throw 'Claude Code did not install. See the messages above.' }
    }
    Write-Host 'Ready.'

    Write-Host "`n[2/4] Python"
    $python = Find-Python
    if (-not $python) {
        if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
            throw 'Python is missing and winget is not available. Install Python 3.13 from python.org, then run this again.'
        }
        Write-Host 'Installing... Windows may ask for permission.'
        & winget install -e --id Python.Python.3.13 --accept-package-agreements --accept-source-agreements | Out-Host
        $python = Find-Python
        if (-not $python) { throw 'Python did not install. See the messages above.' }
    }
    Write-Host 'Ready.'

    Write-Host "`n[3/4] Ask Claude"
    $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'ask-claude-setup' }
    $asset = $release.assets | Where-Object { $_.name -eq 'AskClaude.zip' } | Select-Object -First 1
    if (-not $asset -or -not $asset.browser_download_url.StartsWith("https://github.com/$repo/releases/download/")) {
        throw 'No download was found in the latest release.'
    }
    $folder = Join-Path ([IO.Path]::GetTempPath()) ('ask-claude-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory $folder | Out-Null
    try {
        $zip = Join-Path $folder 'AskClaude.zip'
        Invoke-WebRequest $asset.browser_download_url -OutFile $zip -UseBasicParsing
        if ($asset.digest -and $asset.digest -ne ('sha256:' + (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower())) {
            throw 'The download was damaged. Run this again.'
        }
        Expand-Archive $zip $folder
        & $python (Join-Path (Join-Path $folder 'AskClaude') 'install.py') | Out-Host
        if ($LASTEXITCODE -ne 0) { throw 'Setup stopped. See the messages above.' }
    } finally {
        Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue
    }

    Write-Host "`n[4/4] Sign in to Claude"
    $status = (& $claude auth status) -join "`n"
    if ($status -notmatch '"loggedIn":\s*true') {
        Write-Host 'Your browser will open. Sign in with the Claude account that has your plan.'
        & $claude auth login --claudeai | Out-Host
        $status = (& $claude auth status) -join "`n"
        if ($status -notmatch '"loggedIn":\s*true') { throw 'Not signed in yet. Run this again to finish.' }
    }
    Write-Host 'Signed in.'

    Write-Host "`nFinished. Two things are left for you:"
    Write-Host '  1. Restart WoW, then set your keys under Options > Keybindings > Ask Claude.'
    Write-Host '  2. Open Ask Claude from your desktop and press Test Claude.'
}

try { Install-AskClaude } catch { Write-Host "`nProblem: $($_.Exception.Message)" -ForegroundColor Red }

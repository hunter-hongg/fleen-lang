# T10 (fleenup D7) — dynamic Windows acceptance for fleenup-init.ps1.
#
# Run this file under both Windows PowerShell 5.1 (`powershell`) and
# PowerShell 7 (`pwsh`): the bootstrap script is then exercised under both
# shells, which is what "PowerShell 5.1 + PowerShell 7 compatible" means. The
# CI job prepares a fixture releases.json (valid + tampered) and a manager
# .zip, and passes their file:// URLs in. Needs Windows; the static contract
# lives in website/tests/fleenup-init-ps1.mjs.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$IndexUrl,
    [Parameter(Mandatory = $true)][string]$BadIndexUrl,
    [Parameter(Mandatory = $true)][string]$HomeDir,
    [Parameter(Mandatory = $true)][string]$FleenVmExe,
    [string]$Version = '9.9.9'
)

$ErrorActionPreference = 'Stop'
$script = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../public/fleenup-init.ps1'))
$shellExe = (Get-Process -Id $PID).Path

function Assert-Equal($Expected, $Actual, [string]$What) {
    if ($Expected -ne $Actual) { throw "$What : expected [$Expected], got [$Actual]" }
}

function Invoke-Init([string[]]$InitArgs) {
    # Only the exit code is asserted; the success-stream output is discarded.
    & $shellExe -NoProfile -ExecutionPolicy Bypass -File $script @InitArgs | Out-Null
    return $LASTEXITCODE
}

function Get-UserPath { return [Environment]::GetEnvironmentVariable('PATH', 'User') }

Remove-Item -LiteralPath $HomeDir -Recurse -Force -ErrorAction SilentlyContinue
$env:FLEENUP_HOME = $HomeDir
Remove-Item Env:FLEENUP_NO_MODIFY_PATH -ErrorAction SilentlyContinue
Remove-Item Env:FLEENUP_VERSION -ErrorAction SilentlyContinue
Remove-Item Env:FLEENUP_TOOLCHAIN -ErrorAction SilentlyContinue

Write-Host "T10 harness: $($PSVersionTable.PSEdition) $($PSVersionTable.PSVersion)"

# 1. damaged archive: exit 1, installs nothing, cleans the scratch dir.
$env:FLEENUP_RELEASES_URL = $BadIndexUrl
Assert-Equal 1 (Invoke-Init @()) 'corrupt archive exit code'
if (Test-Path -LiteralPath $HomeDir) { throw "failed bootstrap left a half-installed home: $HomeDir" }
$leftovers = @(Get-ChildItem -Path ([System.IO.Path]::GetTempPath()) -Filter 'fleenup-init.*' -ErrorAction SilentlyContinue)
if ($leftovers.Count -gt 0) { throw "scratch dirs left behind: $($leftovers.Name -join ', ')" }

# 2. fresh install: manager + shims + user PATH (shims before bin).
$env:FLEENUP_RELEASES_URL = $IndexUrl
Assert-Equal 0 (Invoke-Init @()) 'fresh install exit code'
$manager = [System.IO.Path]::Combine($HomeDir, 'bin', 'fleenup.exe')
if (-not (Test-Path -LiteralPath $manager)) { throw "manager not installed: $manager" }
$userPath = Get-UserPath
$entries = @($userPath -split ';')
$shimsIdx = [Array]::IndexOf($entries, (Join-Path $HomeDir 'shims'))
$binIdx = [Array]::IndexOf($entries, (Join-Path $HomeDir 'bin'))
if ($shimsIdx -lt 0 -or $binIdx -lt 0) { throw "user PATH missing shims/bin: $userPath" }
if ($shimsIdx -gt $binIdx) { throw "shims must precede bin on PATH: $userPath" }

# 3. already installed: early exit 0 and no PATH rewrite. The index URL points
# at a nonexistent file, so any fetch would fail loudly.
$env:FLEENUP_RELEASES_URL = ([System.Uri](Join-Path $env:RUNNER_TEMP 'gone.json')).AbsoluteUri
Assert-Equal 0 (Invoke-Init @()) 'already-installed exit code'
Assert-Equal $userPath (Get-UserPath) 'PATH changed on already-installed run'
$env:FLEENUP_RELEASES_URL = $IndexUrl

# 4. -Force reinstall: PATH stays deduplicated and ordered.
Assert-Equal 0 (Invoke-Init @('-Force')) 'forced reinstall exit code'
Assert-Equal $userPath (Get-UserPath) 'PATH changed on forced reinstall'

# 5. unknown argument: usage error (exit 2), not a binder error (exit 1).
Assert-Equal 2 (Invoke-Init @('-Nope')) 'unknown argument exit code'

# 6. FLEENUP_NO_MODIFY_PATH=1: PATH untouched.
$env:FLEENUP_NO_MODIFY_PATH = '1'
Assert-Equal 0 (Invoke-Init @('-Force')) 'NO_MODIFY_PATH exit code'
Assert-Equal $userPath (Get-UserPath) 'PATH changed with FLEENUP_NO_MODIFY_PATH=1'
Remove-Item Env:FLEENUP_NO_MODIFY_PATH

# 7. fleenup --version.
& $manager --version
if ($LASTEXITCODE -ne 0) { throw "fleenup --version exited $LASTEXITCODE" }

# 8. shims: `.exe` + `.cmd`, argv[0] dispatch through a fabricated toolchain.
$flint = Join-Path $env:RUNNER_TEMP ("flint-" + [System.IO.Path]::GetFileName($HomeDir))
$tc = Join-Path $flint "toolchains/$Version"
New-Item -ItemType Directory -Force -Path (Join-Path $tc 'bin'), (Join-Path $tc 'std') | Out-Null
Copy-Item -LiteralPath $FleenVmExe -Destination ([System.IO.Path]::Combine($tc, 'bin', 'fleen-vm.exe'))
Set-Content -LiteralPath ([System.IO.Path]::Combine($tc, 'std', 'VERSION')) -Value $Version
Set-Content -LiteralPath (Join-Path $HomeDir 'settings.toml') -Value ('default = "' + $Version + '"')
$env:FLINT_HOME = $flint

& ([System.IO.Path]::Combine($HomeDir, 'shims', 'fleen-vm.exe')) --version
if ($LASTEXITCODE -ne 0) { throw "shim fleen-vm.exe exited $LASTEXITCODE" }
& ([System.IO.Path]::Combine($HomeDir, 'shims', 'fleen-vm.cmd')) --version
if ($LASTEXITCODE -ne 0) { throw "shim fleen-vm.cmd exited $LASTEXITCODE" }

Write-Host "T10 harness OK"

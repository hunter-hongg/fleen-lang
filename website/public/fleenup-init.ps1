# fleenup-init.ps1 — fleenup bootstrap for Windows x86_64 (T10, D7).
#
# Windows sibling of fleenup-init.sh (T09). Installs the fleenup manager into
# $FLEENUP_HOME\bin (default $env:USERPROFILE\.fleenup), creates the four shim
# entry points in $FLEENUP_HOME\shims (`.exe` + `.cmd` wrapper per tool, so
# `argv[0]` dispatch works in cmd.exe and PowerShell), registers shims + bin on
# the USER-LEVEL PATH (no profile edit; skippable), and optionally installs +
# selects a toolchain afterwards.
#
# Requires Windows PowerShell 5.1+ or PowerShell 7. Windows x86_64 only
# (release target `x86_64-windows`); Linux / macOS use fleenup-init.sh.
# If your execution policy blocks scripts, run it as
# `powershell -ExecutionPolicy Bypass -File fleenup-init.ps1`, or prefer the
# `irm ... | iex` one-step above (no script file on disk).
#
# One-step (pipe):
#   irm https://fleen-lang.github.io/fleenup-init.ps1 | iex
#
# Two-step (verify the script itself first, D7):
#   irm https://fleen-lang.github.io/fleenup-init.ps1 -OutFile fleenup-init.ps1
#   irm https://fleen-lang.github.io/fleenup-init.ps1.sha256 -OutFile fleenup-init.ps1.sha256
#   $expected = (Get-Content fleenup-init.ps1.sha256).Split()[0]
#   $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath fleenup-init.ps1).Hash.ToLowerInvariant()
#   if ($expected -ne $actual) { throw "fleenup-init.ps1 checksum mismatch" }
#   & .\fleenup-init.ps1
#
# Environment (aligned with fleenup-init.sh, T09):
#   FLEENUP_HOME            manager home (default $env:USERPROFILE\.fleenup; absolute path)
#   FLEENUP_VERSION         manager version to install (default: `latest` from
#                           releases.json; no version is hardcoded here, D6)
#   FLEENUP_TOOLCHAIN       when set, run `fleenup install` + `fleenup use` for
#                           that version after the manager is in place
#   FLEENUP_NO_MODIFY_PATH  =1 skips every user-PATH write (D7 escape hatch)
#   FLEENUP_RELEASES_URL    override the releases.json URL (mirror/test seam)
#   FLEENUP_RELEASES_JSON   set for child `fleenup` calls to the cached index
#                           (mirrors T09; the bootstrap itself reads
#                           FLEENUP_RELEASES_URL)
#
# The manager artifact is read from the generated releases.json (T02/D6), the
# same `manager` entry `fleenup self update` consumes (T08/D8): a
# `x86_64-windows` zip (`.zip`, D6) whose `sha256` is verified with
# Get-FileHash BEFORE anything is extracted. Missing `manager` ->
# "manager artifact for <v> is not published yet". Exit codes follow the
# toolchain contract: 0 success / 1 operation failure / 2 usage.
#
# `-Force` reinstalls even when fleenup is already present.
# Arguments are parsed by hand in Invoke-Main (the `$args` loop) so an
# unknown argument is a usage error (exit 2), not a PowerShell binder error
# (which would exit 1). A [CmdletBinding()] param block would bind first.

$ErrorActionPreference = 'Stop'

# --- constants (must match fleenup::shim::TOOL_NAMES, D3; target x86_64-windows, D7).
$MANAGER_BIN = 'fleenup.exe'
$SHIM_BIN = 'fleenup-shim.exe'
# D3: the fixed four shim names (must match fleenup::shim::create_shim_entries).
$SHIM_TOOLS = @('fleen-vm', 'fleen-compiler', 'fleen-verify', 'flint-cli')
$TARGET = 'x86_64-windows'
$RELEASES_URL = 'https://fleen-lang.github.io/releases.json'
if ($env:FLEENUP_RELEASES_URL) { $RELEASES_URL = $env:FLEENUP_RELEASES_URL }

function Write-Msg([string]$Message) { Write-Host $Message }
function Write-Warn([string]$Message) { [Console]::Error.WriteLine("warning: $Message") }
# Operation failure: throw; Invoke-Main's catch prints, rolls back, exits 1.
function Fail([string]$Message) { throw $Message }
# Usage error (exit 2).
function Fail-Usage([string]$Message) { [Console]::Error.WriteLine("error: $Message"); exit 2 }

function Test-SemVer([string]$Version) { return $Version -match '^[0-9]+\.[0-9]+\.[0-9]+$' }

function Print-Help {
    @'
Usage: fleenup-init.ps1 [-Force] [-Help]

Installs the fleenup manager and its shims. See the file header for the
supported environment variables and the two-step verified download.

Options:
  -Force    reinstall even when fleenup is already present
  -Help     show this help
'@
}

# --- platform guard: Windows x86_64 only (D7; Linux/macOS -> fleenup-init.sh).
function Test-OnWindows {
    if ($PSVersionTable.PSEdition -eq 'Desktop') { return $true }
    $isWin = Get-Variable -Name IsWindows -ValueOnly -ErrorAction SilentlyContinue
    if ($null -ne $isWin) { return [bool]$isWin }
    return $env:OS -eq 'Windows_NT'
}

# PROCESSOR_ARCHITEW6432 is set when a 32-bit process runs on 64-bit Windows;
# fall back to PROCESSOR_ARCHITECTURE otherwise. One probe serves both the
# guard and its error message.
function Get-WindowsArch {
    $arch = $env:PROCESSOR_ARCHITEW6432
    if ([string]::IsNullOrEmpty($arch)) { $arch = $env:PROCESSOR_ARCHITECTURE }
    return $arch
}

function Test-WindowsX64 { return (Get-WindowsArch) -eq 'AMD64' }

# A fully-qualified Windows path: drive-qualified (`C:\...`, `C:/...`) or UNC
# (`\\server\share`). [System.IO.Path]::IsPathRooted alone accepts the
# drive-relative `C:foo`, which is not an absolute path.
function Test-AbsolutePath([string]$Path) {
    return $Path -match '^(?:[A-Za-z]:[\\/]|\\\\)'
}

# --- download. `file://` URLs (and bare local paths) copy locally; everything
# else goes through Invoke-WebRequest. Nothing is written into the destination
# home; callers pass a scratch directory.
function Invoke-Download([string]$Url, [string]$Destination) {
    if ($Url -match '^file:') {
        $src = ([System.Uri]$Url).LocalPath
        Copy-Item -LiteralPath $src -Destination $Destination -Force
        return
    }
    if ($Url -notmatch '://' -and (Test-Path -LiteralPath $Url)) {
        Copy-Item -LiteralPath $Url -Destination $Destination -Force
        return
    }
    Invoke-WebRequest -Uri $Url -OutFile $Destination -UseBasicParsing | Out-Null
}

# --- releases.json reading (D6). The index generated by
# website/scripts/releases.js (T02) carries a leading `//` comment line which
# is not strict JSON; strip leading comment/blank lines before ConvertFrom-Json.
function Read-ReleasesIndex([string]$Path) {
    $raw = [System.IO.File]::ReadAllText($Path)
    $lines = @($raw -split "`n")
    $i = 0
    while ($i -lt $lines.Count) {
        $trimmed = $lines[$i].Trim()
        if ($trimmed.Length -eq 0 -or $trimmed.StartsWith('//')) { $i++; continue }
        break
    }
    if ($i -ge $lines.Count) { throw 'releases index is empty' }
    $json = ($lines[$i..($lines.Count - 1)] -join "`n")
    return $json | ConvertFrom-Json
}

# PowerShell 5.1 unrolls one-element arrays; @(...) re-wraps. $null-safe.
function Get-Prop($Object, [string]$Name) {
    if ($null -eq $Object) { return $null }
    $p = $Object.PSObject.Properties[$Name]
    if ($null -eq $p) { return $null }
    return $p.Value
}

# --- user-level PATH registration (T10: user env, NOT profile edits).
# Idempotent: a directory already on PATH (case-insensitive, trailing
# separators ignored) is not added again. shims first, then bin.
function Normalize-PathEntry([string]$Entry) { return $Entry.Trim().TrimEnd('\', '/').ToLowerInvariant() }

function Get-PathParts([string]$Value) {
    if ([string]::IsNullOrWhiteSpace($Value)) { return @() }
    return @($Value -split ';' | ForEach-Object { $_.Trim() } | Where-Object { $_.Length -gt 0 })
}

function Register-UserPath([string[]]$Directories, $Context) {
    $userPath = [Environment]::GetEnvironmentVariable('PATH', 'User')
    $existing = @(Get-PathParts $userPath)
    $managedNorm = @($Directories | ForEach-Object { Normalize-PathEntry $_ })
    # Drop existing occurrences of the managed directories before prepending
    # them in the requested order: a run that only adds `bin` must not leave
    # it ahead of `shims`, and a re-run must not duplicate either entry.
    $kept = @($existing | Where-Object { $managedNorm -notcontains (Normalize-PathEntry $_) })
    $newValue = @($Directories + $kept) -join ';'
    if ($newValue -eq $userPath) {
        Write-Msg "PATH entry already present; not writing again"
    } else {
        $Context.PreviousUserPath = $userPath
        $Context.PreviousSessionPath = $env:PATH
        [Environment]::SetEnvironmentVariable('PATH', $newValue, 'User')
        $Context.PathRegistered = $true
    }
    # Make the current session see it too.
    $sessionKept = @(Get-PathParts $env:PATH | Where-Object { $managedNorm -notcontains (Normalize-PathEntry $_) })
    $env:PATH = @($Directories + $sessionKept) -join ';'
}

# Warn when a same-name tool is already reachable on PATH outside this home
# (PLAN §6 shim shadowing risk).
function Warn-PathConflicts([string[]]$Tools, [string]$HomeDir) {
    foreach ($tool in $Tools) {
        $found = Get-Command $tool -ErrorAction SilentlyContinue
        if ($null -eq $found) { continue }
        $src = [string]$found.Source
        if ($src -and ($src.IndexOf($HomeDir, [System.StringComparison]::OrdinalIgnoreCase) -lt 0)) {
            Write-Warn "$tool already resolves to $src; the fleenup shim may be shadowed"
        }
    }
}

# --- shims: one shim binary copied under each tool name (`.exe`, Windows
# fallback; no symlinks needed) + a `.cmd` wrapper that re-invokes the sibling
# `.exe`, so `argv[0]` dispatch (fleenup::shim::tool_name_from_argv0, which
# strips `.exe`/`.cmd`) works from cmd.exe, PowerShell, and `.CMD`-only PATHs.
# The two entries installed per tool. Shared by Install-Shims and Rollback so
# the `.exe`/`.cmd` pair can never drift apart.
function Get-ShimEntryPaths([string]$ShimsDir, [string]$Tool) {
    return [pscustomobject]@{
        Exe = Join-Path $ShimsDir "$Tool.exe"
        Cmd = Join-Path $ShimsDir "$Tool.cmd"
    }
}

function Install-Shims([string]$ShimSource, [string]$ShimsDir, [string[]]$Tools) {
    New-Item -ItemType Directory -Path $ShimsDir -Force | Out-Null
    foreach ($tool in $Tools) {
        $entry = Get-ShimEntryPaths $ShimsDir $tool
        Copy-Item -LiteralPath $ShimSource -Destination $entry.Exe -Force
        # `%~dp0` = this script's directory (trailing `\`); `%*` forwards args.
        $content = "@ECHO OFF`r`n""%~dp0$tool.exe"" %*`r`n"
        [System.IO.File]::WriteAllText($entry.Cmd, $content, [System.Text.Encoding]::ASCII)
    }
}

# --- main.
function Invoke-Main([string[]]$Arguments) {
    $force = $false
    $help = $false
    foreach ($arg in $Arguments) {
        switch ($arg) {
            '-Force' { $force = $true }
            '-Help' { $help = $true }
            default { Fail-Usage "unknown argument: $arg (try -Help)" }
        }
    }
    if ($help) { Print-Help; return }

    if (-not (Test-OnWindows)) { Fail-Usage "fleenup-init.ps1 supports Windows only; Linux/macOS use fleenup-init.sh" }
    if (-not (Test-WindowsX64)) {
        Fail-Usage "unsupported Windows architecture: $(Get-WindowsArch) (only x86_64-windows is published)"
    }

    Write-Msg "fleenup bootstrap: target $TARGET"

    # --- home: FLEENUP_HOME (absolute) or $env:USERPROFILE\.fleenup.
    if ($env:FLEENUP_HOME) {
        $fleenupHome = $env:FLEENUP_HOME
    } elseif ($env:USERPROFILE) {
        $fleenupHome = Join-Path $env:USERPROFILE '.fleenup'
    } elseif ($env:HOME) {
        $fleenupHome = Join-Path $env:HOME '.fleenup'
    } else {
        $fleenupHome = '.fleenup'
    }
    if (-not (Test-AbsolutePath $fleenupHome)) {
        Fail-Usage "FLEENUP_HOME must be an absolute path: $fleenupHome"
    }
    $binDir = Join-Path $fleenupHome 'bin'
    $shimsDir = Join-Path $fleenupHome 'shims'
    $managerExe = Join-Path $binDir $MANAGER_BIN

    # --- FLEENUP_TOOLCHAIN: semver check BEFORE any install (usage error).
    $toolchain = $env:FLEENUP_TOOLCHAIN
    if ($toolchain -and -not (Test-SemVer $toolchain)) {
        Fail-Usage "invalid FLEENUP_TOOLCHAIN: $toolchain"
    }

    # --- already installed? exit 0 before any network access (unless -Force).
    if ((Test-Path -LiteralPath $managerExe) -and -not $force) {
        Write-Msg "fleenup is already installed at $managerExe."
        Write-Msg "run ``fleenup self update`` to update it, or re-run with -Force to reinstall."
        return
    }

    # --- scratch + rollback: nothing is materialized unless the download
    # verifies; anything created is removed on failure.
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ('fleenup-init.' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    $ctx = New-RollbackContext $fleenupHome $binDir $shimsDir $managerExe

    try {
        # --- releases.json (D6): read `latest`, find version, read `manager`.
        Write-Msg "fetching release index from $RELEASES_URL"
        $indexPath = Join-Path $tmp 'releases.json'
        Invoke-Download $RELEASES_URL $indexPath
        $index = Read-ReleasesIndex $indexPath

        $latest = Get-Prop $index 'latest'
        if (-not $latest) { Fail "cannot read ``latest`` from the releases index" }

        $version = $latest
        if ($env:FLEENUP_VERSION) { $version = $env:FLEENUP_VERSION }
        if (-not (Test-SemVer $version)) { Fail-Usage "invalid version: $version" }

        $entry = @(Get-Prop $index 'versions') | Where-Object { (Get-Prop $_ 'version') -eq $version } | Select-Object -First 1
        if ($null -eq $entry) { Fail "unknown version in the releases index: $version" }

        $manager = Get-Prop $entry 'manager'
        if ($null -eq $manager) { Fail "manager artifact for $version is not published yet" }

        $mgrTarget = [string](Get-Prop $manager 'target')
        $mgrFile = [string](Get-Prop $manager 'file')
        $mgrUrl = [string](Get-Prop $manager 'url')
        $mgrSha = [string](Get-Prop $manager 'sha256')
        if (-not $mgrTarget -or -not $mgrFile -or -not $mgrUrl -or -not $mgrSha) {
            Fail "manager artifact for $version is malformed (missing target/file/url/sha256)"
        }
        if ($mgrTarget -ne $TARGET) { Fail "no manager artifact for $version on $TARGET (the index offers $mgrTarget)" }
        if ($mgrSha -notmatch '^[0-9a-f]{64}$') { Fail "manager sha256 for $version is malformed" }
        if ($mgrFile -match '[/\\]' -or $mgrFile -match '\.\.') { Fail "manager artifact name is not a bare file name: $mgrFile" }
        # http(s)/file scheme always fine; a bare local path is a mirror/test
        # seam (T09 parity); anything else is malformed.
        if ($mgrUrl -notmatch '^[A-Za-z][A-Za-z0-9+.\-]*://' -and $mgrUrl -notmatch '^file:' -and -not (Test-Path -LiteralPath $mgrUrl)) {
            Fail "manager url is malformed: $mgrUrl"
        }

        Write-Msg "fetching fleenup $version for $TARGET"
        $archive = Join-Path $tmp $mgrFile
        Invoke-Download $mgrUrl $archive

        # --- SHA256 verify BEFORE extraction; mismatch installs nothing.
        $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLowerInvariant()
        if ($actual -ne $mgrSha) { Fail "sha256 mismatch for $mgrFile : expected $mgrSha, got $actual (nothing was installed)" }

        # --- extract the .zip (D6) and locate the manager + shim binaries.
        $extractDir = Join-Path $tmp 'extract'
        New-Item -ItemType Directory -Path $extractDir -Force | Out-Null
        Expand-Archive -LiteralPath $archive -DestinationPath $extractDir -Force
        $managerSrc = Get-ChildItem -Path $extractDir -Recurse -Filter $MANAGER_BIN -File | Select-Object -First 1
        if ($null -eq $managerSrc) { Fail "$mgrFile contains no $MANAGER_BIN binary" }
        $shimSrc = Get-ChildItem -Path $extractDir -Recurse -Filter $SHIM_BIN -File | Select-Object -First 1

        # --- install (only now, after verification).
        $ctx.CreatedArtifacts = $true
        New-Item -ItemType Directory -Path $binDir -Force | Out-Null
        Copy-Item -LiteralPath $managerSrc.FullName -Destination $managerExe -Force

        if ($null -ne $shimSrc) {
            $shimBin = Join-Path $binDir $SHIM_BIN
            Copy-Item -LiteralPath $shimSrc.FullName -Destination $shimBin -Force
            Install-Shims $shimBin $shimsDir $SHIM_TOOLS
        } else {
            Write-Warn "$mgrFile contains no $SHIM_BIN binary; shim entry points were not created"
        }

        # --- cache the index beside the manager (FLEENUP_RELEASES_JSON, T09).
        $indexCache = Join-Path $fleenupHome 'releases.json'
        Copy-Item -LiteralPath $indexPath -Destination $indexCache -Force

        # --- optional toolchain step (semver-checked above; cached index).
        if ($toolchain) {
            Write-Msg "installing toolchain $toolchain via fleenup"
            $env:FLEENUP_HOME = $fleenupHome
            $env:FLEENUP_RELEASES_JSON = $indexCache
            & $managerExe install $toolchain
            if ($LASTEXITCODE -ne 0) { throw "fleenup install $toolchain failed" }
            & $managerExe use $toolchain
            if ($LASTEXITCODE -ne 0) { throw "fleenup use $toolchain failed" }
        }

        # --- user-level PATH (T10; skipped by FLEENUP_NO_MODIFY_PATH=1).
        if ($env:FLEENUP_NO_MODIFY_PATH -eq '1') {
            Write-Msg "FLEENUP_NO_MODIFY_PATH is set; skipping PATH registration"
        } else {
            Warn-PathConflicts $SHIM_TOOLS $fleenupHome
            Register-UserPath @($shimsDir, $binDir) $ctx
        }

        Write-Msg ""
        Write-Msg "fleenup $version installed:"
        Write-Msg "  manager: $managerExe"
        if ($null -ne $shimSrc) { Write-Msg "  shims:   $shimsDir ($($SHIM_TOOLS -join ' '))" }
        if ($env:FLEENUP_NO_MODIFY_PATH -ne '1') {
            Write-Msg "next: open a new shell, then run ``fleenup install`` to get a toolchain."
        }
    } catch {
        [Console]::Error.WriteLine("error: $($_.Exception.Message)")
        Rollback $ctx
        exit 1
    } finally {
        if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

# Everything Rollback needs to undo this run, in one place: install
# locations, whether the home existed before, whether artifacts were
# materialized, and the PATH values captured before registration.
function New-RollbackContext([string]$HomePath, [string]$BinDir, [string]$ShimsDir, [string]$ManagerExe) {
    return [pscustomobject]@{
        Home = $HomePath
        BinDir = $BinDir
        ShimsDir = $ShimsDir
        ManagerExe = $ManagerExe
        HomeWasAbsent = -not (Test-Path -LiteralPath $HomePath)
        CreatedArtifacts = $false
        PathRegistered = $false
        PreviousUserPath = $null
        PreviousSessionPath = $env:PATH
    }
}

# Remove anything this run created; a pre-existing home keeps everything else.
# PATH is restored first: it is registry/process state, not a file under home.
function Rollback($Context) {
    try {
        if ($Context.PathRegistered) {
            [Environment]::SetEnvironmentVariable('PATH', $Context.PreviousUserPath, 'User')
            $env:PATH = $Context.PreviousSessionPath
        }
        if ($Context.CreatedArtifacts) {
            if ($Context.HomeWasAbsent) {
                if (Test-Path -LiteralPath $Context.Home) { Remove-Item -LiteralPath $Context.Home -Recurse -Force -ErrorAction SilentlyContinue }
            } else {
                if (Test-Path -LiteralPath $Context.ManagerExe) { Remove-Item -LiteralPath $Context.ManagerExe -Force -ErrorAction SilentlyContinue }
                $shimBin = Join-Path $Context.BinDir $SHIM_BIN
                if (Test-Path -LiteralPath $shimBin) { Remove-Item -LiteralPath $shimBin -Force -ErrorAction SilentlyContinue }
                if ($Context.ShimsDir) {
                    foreach ($tool in $SHIM_TOOLS) {
                        $entry = Get-ShimEntryPaths $Context.ShimsDir $tool
                        foreach ($p in @($entry.Exe, $entry.Cmd)) {
                            if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue }
                        }
                    }
                }
                $indexCache = Join-Path $Context.Home 'releases.json'
                if (Test-Path -LiteralPath $indexCache) { Remove-Item -LiteralPath $indexCache -Force -ErrorAction SilentlyContinue }
            }
        } elseif ($Context.HomeWasAbsent -and (Test-Path -LiteralPath $Context.Home)) {
            # Nothing installed yet, but we may have created the home directory.
            Remove-Item -LiteralPath $Context.Home -Recurse -Force -ErrorAction SilentlyContinue
        }
    } catch {
        # rollback must never mask the original error
    }
}

Invoke-Main $args

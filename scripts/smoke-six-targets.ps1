# fleenup T12: six-target end-to-end smoke (PLAN §7) — Windows target.
#
# Usage: scripts/smoke-six-targets.ps1 -TargetTriple x86_64-pc-windows-msvc -ShortName x86_64-windows
#
# Windows twin of scripts/smoke-six-targets.sh: builds fleenup (manager + shim)
# and the toolchain for the target triple, packages the archive with
# scripts/package-release.ps1, feeds it to `fleenup install` through a file://
# releases.json fixture, then exercises `fleenup use` -> shim -> fleen-vm
# (compile + run) and flint-cli (--std). See the .sh header for the design notes
# (detect_target runtime mapping, bin/ archive layout, D7 PATH order).

param(
    [Parameter(Mandatory = $true)][string]$TargetTriple,
    [Parameter(Mandatory = $true)][string]$ShortName
)

$ErrorActionPreference = 'Stop'

$RepoRoot = (git rev-parse --show-toplevel).Trim()
Set-Location $RepoRoot
$Version = (Get-Content -Raw (Join-Path $RepoRoot 'std\VERSION')).Trim()

Write-Host "== build toolchain + manager for $TargetTriple =="
rustup target add $TargetTriple
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo build --release -p fleenup -p fleen-vm -p fleen-compiler -p fleen-verify -p flint-cli --target $TargetTriple
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "== package toolchain archive =="
# Windows PowerShell 5.1 host on purpose: the release pipeline invokes
# package-release.ps1 the same way (release.yml "Package archive" step, shell:
# pwsh -> `powershell -File ...`), so the smoke exercises the same packaging
# compatibility surface the published archive was built with.
powershell -ExecutionPolicy Bypass -File scripts/package-release.ps1 -TargetTriple $TargetTriple -Version $Version -ArchiveBase "fleen-$Version-$ShortName"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$Archive = Join-Path $RepoRoot "target\release-artifacts\fleen-$Version-$ShortName.zip"
$Sha = ((Get-Content -Raw "$Archive.sha256").Trim() -split '\s+')[0]

$Work = Join-Path ([System.IO.Path]::GetTempPath()) ("fleenup-smoke-" + [guid]::NewGuid().ToString('N'))
try {
    $FleenupHome = Join-Path $Work 'fleenup-home'
    $FlintHome = Join-Path $Work 'flint-home'
    New-Item -ItemType Directory -Force -Path $FleenupHome, $FlintHome, (Join-Path $Work 'proj') | Out-Null

    # Fixture index in the generated format (leading `//` comment, D6).
    # Windows has no detect_target() nuance (see the .sh header): the binary
    # always reports x86_64-windows, so the fixture labels it $ShortName
    # directly — no DETECTED remapping like the Unix twin.
    $Index = Join-Path $Work 'releases.json'
    $index = @{
        latest   = $Version
        versions = @(@{
            version = $Version
            targets = @(@{
                target = $ShortName
                file   = "fleen-$Version-$ShortName.zip"
                url    = ([System.Uri]::new($Archive)).AbsoluteUri
                sha256 = $Sha
                size   = 1
            })
        })
    } | ConvertTo-Json -Depth 6
    Set-Content -Path $Index -Value ("// T12 smoke fixture for $ShortName`n" + $index) -Encoding UTF8

    # Bootstrap-equivalent layout: manager + shim in bin\, four shim entry points
    # copied from the PERMANENT bin\fleenup-shim (T10/T06 Windows fallback), and
    # FLEENUP_HOME ahead of shims on PATH (D7).
    $BinDir = Join-Path $FleenupHome 'bin'
    $Shims = Join-Path $FleenupHome 'shims'
    New-Item -ItemType Directory -Force -Path $BinDir, $Shims | Out-Null
    Copy-Item (Join-Path $RepoRoot "target\$TargetTriple\release\fleenup.exe") (Join-Path $BinDir 'fleenup.exe')
    Copy-Item (Join-Path $RepoRoot "target\$TargetTriple\release\fleenup-shim.exe") (Join-Path $BinDir 'fleenup-shim.exe')
    foreach ($Tool in @('fleen-vm', 'fleen-compiler', 'fleen-verify', 'flint-cli')) {
        Copy-Item (Join-Path $BinDir 'fleenup-shim.exe') (Join-Path $Shims "$Tool.exe")
    }

    $env:FLEENUP_HOME = $FleenupHome
    $env:FLINT_HOME = $FlintHome
    $env:FLEENUP_RELEASES_JSON = $Index
    $env:PATH = "$BinDir;$Shims;" + $env:PATH

    Write-Host "== fleenup install $Version ($ShortName) =="
    & fleenup install $Version
    if ($LASTEXITCODE -ne 0) { throw "fleenup install failed" }
    if (-not (Test-Path (Join-Path $FlintHome "toolchains\$Version\bin\fleen-vm.exe"))) {
        throw "toolchain binary not installed under bin\"
    }
    if (-not (Test-Path (Join-Path $FlintHome "std\$Version\VERSION"))) {
        throw "std compat link missing"
    }
    if ((Get-Content -Raw (Join-Path $FlintHome "std\$Version\VERSION")).Trim() -ne $Version) {
        throw "std/VERSION mismatch"
    }

    Write-Host "== fleenup use $Version =="
    Push-Location (Join-Path $Work 'proj')
    try {
        & fleenup use $Version
        if ($LASTEXITCODE -ne 0) { throw "fleenup use failed" }
        if (-not (Select-String -Path (Join-Path $FleenupHome 'settings.toml') -Pattern $Version -Quiet)) {
            throw "settings.toml default missing"
        }

        Write-Host "== shim dispatch: fleen-vm (compile + run) =="
        Set-Content -Path hello.fln -Value @'
import std.io;
func main() {
    std.io.println("smoke-ok");
}
'@ -Encoding Ascii
        $vmOut = (& fleen-vm hello.fln 2>&1) -join "`n"
        if ($vmOut -notmatch 'smoke-ok') { throw "fleen-vm output: $vmOut" }

        Write-Host "== shim dispatch: flint-cli (std report) =="
        $flintOut = (& flint-cli check --std 2>&1) -join "`n"
        if ($flintOut -notmatch "Std version: $Version") { throw "flint-cli std report: $flintOut" }
    } finally {
        Pop-Location
    }

    Write-Host "== smoke OK: $ShortName =="
} finally {
    Remove-Item -Recurse -Force $Work -ErrorAction SilentlyContinue
}

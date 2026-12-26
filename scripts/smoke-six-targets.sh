#!/usr/bin/env bash
# fleenup T12: six-target end-to-end smoke (PLAN §7).
#
# Usage: scripts/smoke-six-targets.sh <target-triple> <shortname>
#
# Builds fleenup (manager + shim) AND the toolchain binaries for
# <target-triple>, packages the toolchain archive with
# scripts/package-release.sh, and feeds it to `fleenup install` through a
# file:// releases.json fixture. Then exercises the real dispatch path:
# `fleenup use` -> shim -> fleen-vm (compile + run) and flint-cli (--std).
#
# The target-arch fleenup binary is what maps `detect_target()` to the release
# shortname, so the smoke runs the FULL stack for the target architecture.
# Cross-arch execution is transparent on CI hosts:
#   - aarch64-linux: qemu-user-static binfmt (installed by the CI job)
#   - x86_64-macos:  Rosetta (installed by the CI job)
#   - musl:          static binaries run on the glibc host as-is
#
# musl nuance: detect_target() is a RUNTIME probe (musl loader heuristic), so
# the harness labels the fixture with what the binary actually detects (see
# the DETECTED block below); the archive CONTENT (musl build) is what is under
# test. The same applies to the gnu entry on a host that ships a musl loader
# (as ubuntu-latest does since resolute): the probe wins over the build target.
set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "Usage: $0 <target-triple> <shortname>" >&2
    exit 2
fi
TARGET="$1"
SHORTNAME="$2"

REPO_ROOT="$(git rev-parse --show-toplevel)"
cd "$REPO_ROOT"
VERSION="$(cat std/VERSION)"

# Cross-compilation linkers, same as .github/workflows/release.yml.
case "$TARGET" in
    *-musl) export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc ;;
    aarch64-*-gnu)
        export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
        # qemu-user-static resolves the guest ELF interpreter inside QEMU_LD_PREFIX;
        # without it the aarch64 smoke fails with "Could not open
        # '/lib/ld-linux-aarch64.so.1'" on the x86_64 CI host.
        export QEMU_LD_PREFIX=/usr/aarch64-linux-gnu
        ;;
esac

echo "== build toolchain + manager for $TARGET =="
rustup target add "$TARGET"
cargo build --release -p fleenup -p fleen-vm -p fleen-compiler -p fleen-verify -p flint-cli --target "$TARGET"

echo "== package toolchain archive =="
bash scripts/package-release.sh "$TARGET" "$VERSION" "fleen-$VERSION-$SHORTNAME"
ARCHIVE="$REPO_ROOT/target/release-artifacts/fleen-$VERSION-$SHORTNAME.tar.gz"
SHA="$(cut -d' ' -f1 "$ARCHIVE.sha256")"

# The shortname the target-arch fleenup binary reports at runtime (see header).
# Mirror the manager's detect_target() probe EXACTLY (fleenup/src/install.rs:
# musl loader at EITHER /lib/ld-musl-x86_64.so.1 or /lib/ld-musl-x86_64.so —
# the first CI run failed because the harness only checked .so.1 while the
# runner image ships the latter, so the binary asked for a musl artifact the
# fixture labelled gnu). Whatever the probe says, the fixture labels; the
# archive CONTENT is what is under test.
DETECTED="$SHORTNAME"
case "$TARGET" in
    x86_64-unknown-linux-*)
        if [ -e /lib/ld-musl-x86_64.so.1 ] || [ -e /lib/ld-musl-x86_64.so ]; then
            DETECTED="x86_64-linux-musl"
        else
            DETECTED="x86_64-linux-gnu"
        fi
        ;;
esac

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
FLEENUP_HOME="$WORK/fleenup-home"
FLINT_HOME="$WORK/flint-home"
mkdir -p "$FLEENUP_HOME" "$FLINT_HOME" "$WORK/proj"

# Fixture index in the generated format (leading `//` comment, D6).
INDEX="$WORK/releases.json"
cat > "$INDEX" <<EOF
// T12 smoke fixture for $SHORTNAME
{
  "latest": "$VERSION",
  "versions": [
    {
      "version": "$VERSION",
      "targets": [
        {
          "target": "$DETECTED",
          "file": "fleen-$VERSION-$SHORTNAME.tar.gz",
          "url": "file://$ARCHIVE",
          "sha256": "$SHA",
          "size": 1
        }
      ]
    }
  ]
}
EOF

# Bootstrap-equivalent layout: manager + shim in bin/, four entry points in
# shims/ linking the PERMANENT bin/fleenup-shim (T09/T06 convention), and
# FLEENUP_HOME ahead of shims on PATH (D7).
export FLEENUP_HOME FLINT_HOME FLEENUP_RELEASES_JSON="$INDEX"
export PATH="$FLEENUP_HOME/bin:$FLEENUP_HOME/shims:$PATH"

mkdir -p "$FLEENUP_HOME/bin" "$FLEENUP_HOME/shims"
cp "target/$TARGET/release/fleenup" "$FLEENUP_HOME/bin/fleenup"
cp "target/$TARGET/release/fleenup-shim" "$FLEENUP_HOME/bin/fleenup-shim"
for tool in fleen-vm fleen-compiler fleen-verify flint-cli; do
    # Hardlink first (T09 layout); if the filesystem refuses hardlinks (some
    # container/overlay setups), fall back to a symlink — same dispatch either
    # way, and the fallback cause is stated here instead of being swallowed.
    ln "$FLEENUP_HOME/bin/fleenup-shim" "$FLEENUP_HOME/shims/$tool" 2>/dev/null ||
        ln -s "$FLEENUP_HOME/bin/fleenup-shim" "$FLEENUP_HOME/shims/$tool"
done

echo "== fleenup install $VERSION ($DETECTED) =="
fleenup install "$VERSION"
test -x "$FLINT_HOME/toolchains/$VERSION/bin/fleen-vm" || {
    echo "FAIL: toolchain binary not installed under bin/" >&2
    exit 1
}
test -e "$FLINT_HOME/std/$VERSION/VERSION" || {
    echo "FAIL: std compat link missing" >&2
    exit 1
}
grep -q "^$VERSION$" "$FLINT_HOME/std/$VERSION/VERSION" ||
    { echo "FAIL: std/VERSION mismatch" >&2; exit 1; }

echo "== fleenup use $VERSION =="
cd "$WORK/proj"
fleenup use "$VERSION"
grep -q "$VERSION" "$FLEENUP_HOME/settings.toml" ||
    { echo "FAIL: settings.toml default missing" >&2; exit 1; }

echo "== shim dispatch: fleen-vm (compile + run) =="
cat > hello.fln <<'EOF'
import std.io;
func main() {
    std.io.println("smoke-ok");
}
EOF
fleen-vm hello.fln | tee "$WORK/vm.out"
grep -q "smoke-ok" "$WORK/vm.out" || { echo "FAIL: fleen-vm output" >&2; exit 1; }

echo "== shim dispatch: flint-cli (std report) =="
flint-cli check --std | tee "$WORK/flint.out"
grep -q "Std version: $VERSION" "$WORK/flint.out" ||
    { echo "FAIL: flint-cli std report" >&2; exit 1; }

echo "== smoke OK: $SHORTNAME =="

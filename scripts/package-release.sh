#!/usr/bin/env bash
# Package a Fleen release archive for one target triple.
#
# Usage: scripts/package-release.sh <target-triple> <version> <archive-base>
set -euo pipefail

if [ "$#" -ne 3 ]; then
    echo "Usage: $0 <target-triple> <version> <archive-base>" >&2
    exit 2
fi

TARGET="$1"
VERSION="$2"
ARCHIVE_BASE="$3"

REPO_ROOT="$(git rev-parse --show-toplevel)"
STD_VERSION="$(cat "$REPO_ROOT/std/VERSION")"

if [ "$STD_VERSION" != "$VERSION" ]; then
    echo "error: std/VERSION ($STD_VERSION) does not match version ($VERSION)" >&2
    exit 1
fi

STAGING="$(mktemp -d)"
trap 'rm -rf "$STAGING"' EXIT

# fleenup T12: the four toolchain binaries are staged under `bin/` — the layout
# the fleenup manager's install path and shim dispatch both expect after
# extraction (`$FLINT_HOME/toolchains/<v>/bin/<tool>`, D3/D5).
mkdir -p "$STAGING/bin"
BINARIES=(fleen-vm fleen-compiler fleen-verify flint-cli)
for bin in "${BINARIES[@]}"; do
    SRC="$REPO_ROOT/target/$TARGET/release/$bin"
    if [ ! -f "$SRC" ]; then
        echo "error: missing binary $SRC" >&2
        exit 1
    fi
    cp "$SRC" "$STAGING/bin/$bin"
done

cp -R "$REPO_ROOT/std" "$STAGING/std"

cat > "$STAGING/README.md" <<EOF
# Fleen $VERSION — $TARGET

This archive contains the Fleen $VERSION toolchain for $TARGET.

## Contents

- \`bin/\` — the four toolchain binaries (fleen-vm, fleen-compiler, fleen-verify, flint-cli)
- \`std/\` — the Fleen standard library (must match the compiler version)
- \`README.md\` — this file

## Install

1. Add the four binaries to your PATH (copy \`bin/*\` to a directory already on PATH).
2. Copy \`std/\` to \`\$FLINT_HOME/std/$VERSION/\`:
   \`mkdir -p "\$FLINT_HOME/std/$VERSION" && cp -R std/* "\$FLINT_HOME/std/$VERSION/"\`.
   The default \`\$FLINT_HOME\` is \`~/.flint\`.
   \`std/VERSION\` must equal \`$VERSION\`; a mismatch is a hard error.
EOF

ARTIFACTS_DIR="$REPO_ROOT/target/release-artifacts"
mkdir -p "$ARTIFACTS_DIR"
OUTPUT="$ARTIFACTS_DIR/$ARCHIVE_BASE.tar.gz"
tar -czf "$OUTPUT" -C "$STAGING" .

# fleenup T01 (D6): emit a sha256 checksum sidecar next to every archive so the
# manager (and users) can verify before unpacking. The checksum line carries the
# BARE file name (no directory prefix) so `sha256sum -c` works from the download
# directory and the same sidecar format is produced on Windows by
# scripts/package-release.ps1.
SHA_OUTPUT="$OUTPUT.sha256"
HASH="$(sha256sum "$OUTPUT" | awk '{ print $1 }')"
printf '%s  %s\n' "$HASH" "$ARCHIVE_BASE.tar.gz" > "$SHA_OUTPUT"
echo "$OUTPUT"
echo "$SHA_OUTPUT"

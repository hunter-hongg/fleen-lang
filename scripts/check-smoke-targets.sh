#!/usr/bin/env bash
# fleenup T12: the six-target smoke matrix in .github/workflows/ci.yml must
# cover every release shortname (website/scripts/download.js TARGETS). A
# missing target fails this check and NAMES it, so the pipeline points at the
# gap instead of silently smoking one target fewer.
set -euo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
CI="$REPO_ROOT/.github/workflows/ci.yml"

# Slice out only the fleenup-smoke job block (ends at the next 2-space-indented
# job id) so an unrelated `shortname:` line elsewhere in ci.yml can't
# false-pass the guard.
JOB_BLOCK="$(awk '/^  fleenup-smoke:/{f = 1; next} f && /^  [A-Za-z_-]+:/{f = 0} f' "$CI")"
if [ -z "$JOB_BLOCK" ]; then
    echo "MISSING fleenup-smoke job in ci.yml" >&2
    exit 1
fi

TARGETS=(
    x86_64-linux-gnu
    x86_64-linux-musl
    aarch64-linux
    x86_64-macos
    aarch64-macos
    x86_64-windows
)

missing=0
for target in "${TARGETS[@]}"; do
    # [[:space:]] not \s: grep -E \s is a GNU extension.
    if ! grep -qE "shortname: ${target}[[:space:]]*$" <<<"$JOB_BLOCK"; then
        echo "MISSING six-target smoke entry: $target" >&2
        missing=1
    fi
done

if [ "$missing" -ne 0 ]; then
    echo "six-target smoke matrix incomplete: add the listed shortnames to the fleenup-smoke job matrix" >&2
    exit 1
fi
echo "six-target smoke matrix complete: ${TARGETS[*]}"

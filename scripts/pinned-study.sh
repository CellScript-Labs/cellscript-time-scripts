#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Signed experiments bind exact source trees, compiler versions and receipts.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
study=$1
case "$study" in checkpoint|admission|records) ;; *) echo "Unknown archived experiment" >&2; exit 2 ;; esac
shift
pin=$(cat "$root/research/admission/translation.rev")
mkdir -p "$root/target"
work=$(mktemp -d "$root/target/$study.XXXXXXXX")
echo "Replaying $pin in $work"
git -C "$root" archive "$pin" | tar -xf - -C "$work"
cd "$work"
if [[ "$study" == records ]]; then
    exec node research/admission/check.mjs --records-only
fi
"$root/scripts/study-deps.sh" "$root"
if [[ "$study" == admission ]]; then ./scripts/reference.sh; fi
exec "./research/$study/replay.sh" "$@"

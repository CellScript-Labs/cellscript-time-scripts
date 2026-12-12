#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Optional diagnostic for the historical VM. A future improvement must be reviewed.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
sha256sum -c docs/oracle.sha256
unset CARGO_TARGET_DIR
export OPENSSL_DIR="$(cat tools/openssl-host/prefix)" OPENSSL_STATIC=1 CARGO_PROFILE_DEV_DEBUG=0
export CXXFLAGS="-include cstdint -include limits" CARGO_HOME="$root/target/cargo-2020"
cd .deps/time-scripts
out=build/release
restore() {
  cp "$root"/target/oracle/{index-state-type,info-type} "$out/"
}
for f in index-state-type info-type; do cmp "$out/$f" "$root/target/oracle/$f"; done
trap restore EXIT
for f in index-state-type info-type; do cp "$root/target/artifacts/$f.elf" "$out/$f"; done
log="$root/target/legacy-swap.log"
if CAPSULE_TEST_ENV=release cargo +1.74.0 test --frozen -p tests -- --test-threads=1 >"$log" 2>&1; then
  echo 'Legacy VM result changed. Review the entire run.' >&2
  exit 1
fi
grep -F 'test result: FAILED. 0 passed; 22 failed;' "$log"
grep -Fq 'VMInternalError("InvalidPermission")' "$log"

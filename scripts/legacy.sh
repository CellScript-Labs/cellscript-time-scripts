#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
unset CARGO_TARGET_DIR
cargo +1.97.1 build --locked --manifest-path tools/openssl-host/Cargo.toml
export OPENSSL_DIR="$(cat tools/openssl-host/prefix)" OPENSSL_STATIC=1
export CXXFLAGS="-include cstdint -include limits" CARGO_HOME="$PWD/target/cargo-2020"
export CAPSULE_TEST_ENV=release
cd .deps/time-scripts
for f in index-state-type info-type; do
  cmp "build/release/$f" "../../target/oracle/$f"
done
cargo +1.74.0 test --frozen -p tests -- --test-threads=1 | tee ../../target/legacy.log
grep -Fq 'test result: ok. 22 passed; 0 failed;' ../../target/legacy.log

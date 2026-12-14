#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
unset CARGO_TARGET_DIR TIME_IMPLEMENTATION
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} CARGO_PROFILE_DEV_DEBUG=0
mkdir -p target
./scripts/reference.sh
sha256sum -c docs/oracle.sha256
./scripts/legacy.sh
./scripts/scenarios.sh
cmp src/checked.cell .deps/cellscript/examples/checked-bytes/checked.cell
cargo fmt --check
cargo run --locked
cmp docs/inventory.json target/inventory.json
for arm in rust native; do
  TIME_IMPLEMENTATION="$arm" cargo test --locked --test upstream -- --test-threads=1 | tee "target/modern-$arm.log"
  grep -Fq 'test result: ok. 22 passed; 0 failed;' "target/modern-$arm.log"
done
for n in 1 2; do
  cargo test --locked --test paired -- --test-threads=1 | tee "target/paired-$n.log"
  grep -Fq 'test result: ok. 1 passed; 0 failed;' "target/paired-$n.log"
  cmp docs/paired.json target/paired.json
done

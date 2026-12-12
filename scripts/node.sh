#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
./scripts/prepare.sh --node
sha256sum -c docs/oracle.sha256
cargo run --locked
cmp docs/inventory.json target/inventory.json
if [[ -z ${CKB_BIN:-} ]]; then
  (export CARGO_TARGET_DIR="$PWD/target/ckb-host"; cd .deps/ckb && cargo +1.95.0 build --locked --bin ckb)
  CKB_BIN="$PWD/target/ckb-host/debug/ckb"
fi
export CKB_BIN
RUN_DIR=$(mktemp -d "$PWD/target/devnet.XXXXXXXX")
export RUN_DIR
printf 'Local evidence directory %s\n' "$RUN_DIR"
cargo run --locked --manifest-path node/Cargo.toml
cargo test --locked --manifest-path node/Cargo.toml receipts::fresh -- --ignored --exact --nocapture | tee "$RUN_DIR/replay.log"
grep -Fq 'test result: ok. 1 passed;' "$RUN_DIR/replay.log"

#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
study=research/checkpoint
case "$*" in
  "") live=false ;;
  --fresh) live=true ;;
  *) echo 'Usage: ./research/checkpoint/replay.sh [--fresh]' >&2; exit 2 ;;
esac
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
unset CARGO_TARGET_DIR
./scripts/prepare.sh --node
./scripts/reference.sh
sha256sum -c docs/oracle.sha256
"$study/prepare.sh"
export SDK_CLI="$PWD/target/checkpoint-host/debug/examples/cellc"
host=target/checkpoint-host/debug/time-admission
export CARGO_TARGET_DIR="$PWD/target/checkpoint-node"
if "$live"; then
  : "${CKB_BIN:?Provide the CKB binary pinned by node/ckb.rev}"
  "$host" --checkpoint build
  RUN_DIR=$(mktemp -d "$PWD/target/checkpoint-live.XXXXXXXX")
  export RUN_DIR
  echo "Fresh deployment in $RUN_DIR"
  cargo run --manifest-path node/Cargo.toml --locked -- --checkpoint
else
  export RUN_DIR="$PWD/$study"
fi
"$host" --checkpoint "$RUN_DIR/signed.json"
cargo test --manifest-path node/Cargo.toml --locked -- --ignored --exact receipts::checkpoint::signed_checkpoint --test-threads=1 |
  tee target/checkpoint-vm.log
grep -Fq 'test result: ok. 1 passed;' target/checkpoint-vm.log
node "$study/check.mjs"
if "$live"; then
  cp target/checkpoint/{evidence,costs}.json "$RUN_DIR/"
else
  for f in evidence costs; do cmp "$study/$f.json" "target/checkpoint/$f.json"; done
fi

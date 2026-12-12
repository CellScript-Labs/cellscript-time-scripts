#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab=research/admission
compiler=$(realpath "${1:?supply a checkout containing the research compiler revision}")
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
if [[ -z ${2:-} ]]; then ./scripts/prepare.sh --sdk; fi
sdk=$(realpath "${2:-.deps/ckb-sdk-rust}")
./scripts/prepare.sh --node
sha256sum -c docs/oracle.sha256
cargo run --locked
cmp docs/inventory.json target/inventory.json
cargo test --locked --manifest-path node/Cargo.toml -- --test-threads=1 | tee target/archive.log
grep -Fq 'test result: ok. 2 passed;' target/archive.log
"$lab/prepare.sh" "$compiler" "$sdk"
export CARGO_TARGET_DIR="$PWD/target/admission-host"
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo build --locked --manifest-path "$lab/Cargo.toml" --bins --examples
"$CARGO_TARGET_DIR/debug/time-admission"
cmp "$lab/evidence.json" target/admission-review/evidence.json
node "$lab/check.mjs"

#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
study=research/checkpoint
stage=target/checkpoint-project
mkdir -p target/oracle
if [[ -z ${UNIQUE_REPO:-} ]]; then
  UNIQUE_REPO="$PWD/target/unique.git"
  git init -q --bare "$UNIQUE_REPO"
  git -C "$UNIQUE_REPO" fetch -q --no-tags --depth=1 https://github.com/utxostack/unique-cell.git "$(cat "$study/upstream.rev")"
fi
git -C "$UNIQUE_REPO" show "$(cat "$study/upstream.rev"):deloyments/mainnet/deloyments/2024-04-03-info.json" |
  node -e 'process.stdout.write(Buffer.from(JSON.parse(require("node:fs").readFileSync(0)).cell_tx.outputs_data[0].slice(2),"hex"))' > target/oracle/unique-type
mkdir -p "$stage/research/admission"
# Isolate both the 0.40 compiler and the original development replay.
cp -R research/admission/{Cargo.toml,Cargo.lock,prepare.sh,sdk.rev,src,examples} "$stage/research/admission/"
cp "$study/compiler.rev" "$stage/research/admission/"
if [[ -z ${CELLSCRIPT_REPO:-} ]]; then
  CELLSCRIPT_REPO="$PWD/$stage/compiler.git"
  git init -q --bare "$CELLSCRIPT_REPO"
  git -C "$CELLSCRIPT_REPO" fetch -q --no-tags --depth=1 https://github.com/CellScript-Labs/CellScript.git "$(cat "$study/compiler.rev")"
fi
if [[ -z ${CKB_SDK_REPO:-} ]]; then
  CKB_SDK_REPO="$PWD/$stage/sdk.git"
  git init -q --bare "$CKB_SDK_REPO"
  git -C "$CKB_SDK_REPO" fetch -q --no-tags --depth=1 https://github.com/nervosnetwork/ckb-sdk-rust.git "$(cat research/admission/sdk.rev)"
fi
"$stage/research/admission/prepare.sh" "$CELLSCRIPT_REPO" "$CKB_SDK_REPO"
export CARGO_TARGET_DIR="$PWD/target/checkpoint-host"
cargo build --locked --manifest-path "$stage/research/admission/Cargo.toml" --bins --examples

#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
unset CARGO_TARGET_DIR
export CARGO_NET_GIT_FETCH_WITH_CLI=true
./scripts/prepare.sh
./scripts/zig.sh
mkdir -p target/{cargo-2020,oracle}
cargo +1.97.1 build --locked --manifest-path .deps/ckb-binary-patcher/Cargo.toml
llvm=$(rustc +1.97.1 --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin
cd .deps/time-scripts
# A modern Cargo fetches the precise Cargo.lock into a legacy-readable source tree.
vendor="$PWD/../../target/vendor"
cargo +1.97.1 vendor --locked --versioned-dirs "$vendor" > "$root/target/cargo-2020/config"
export CARGO_HOME="$root/target/cargo-2020"
export TARGET_CC="$root/scripts/riscv-clang" TARGET_AR="$root/scripts/riscv-ar"
export ZIG_GLOBAL_CACHE_DIR="$root/target/zig-cache" CARGO_TARGET_DIR="$root/target/guest-zig-0.14.1"
unset TARGET_CFLAGS CFLAGS_riscv64imac_unknown_none_elf
# Match Capsule 0.4.3's release flags, normalizing the absolute vendor location.
export RUSTFLAGS="-Z pre-link-arg=-zseparate-code -Z pre-link-arg=-zseparate-loadable-segments -C link-arg=-s --remap-path-prefix=$vendor=/vendor"
cargo +nightly-2020-09-28 build --frozen --release --target riscv64imac-unknown-none-elf -p index-state-type -p info-type
mkdir -p build/release
for name in index-state-type info-type; do
  file="build/release/$name"
  "$llvm/llvm-objcopy" --remove-section=.comment --remove-section=.riscv.attributes "$CARGO_TARGET_DIR/riscv64imac-unknown-none-elf/release/$name" "$file"
  "$root/.deps/ckb-binary-patcher/target/debug/ckb-binary-patcher" -i "$file" -o "$file"
  cp "$file" "$root/target/oracle/$name"
done
cd "$root"
sha256sum target/oracle/{index-state-type,info-type}

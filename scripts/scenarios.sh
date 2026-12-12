#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/scenarios
# Compile the original 22 transaction builders against the current VM host.
# Only the old simulator's optional dump is removed. Keep all verdicts,
# failure locations, exit codes, budgets and transaction payloads.
for file in info_tests index_state_tests; do
  src=.deps/time-scripts/tests/src/$file.rs
  sed -E '
    s/ckb_tool::/ckb_testtool::/g
    s/\.as_slice\(\)\.clone\(\)/.as_slice()/g
    /use ckb_testtool::ckb_error::assert_error_eq;/d
    /use ckb_x64_simulator::RunningSetup;/d
    /use std::collections::HashMap;/d
    /let setup = RunningSetup \{/,/^    \);$/d
    s/ScriptError::ValidationFailure\(/ScriptError::ValidationFailure(String::new(), /
    /\.build_script\($/{N;}
    s/\.build_script\(([^,]+),/.build_script_with_hash_type(\1, deployment(),/
    s/\.capacity\(([0-9]+u64)\.pack\(\)\)/.capacity(\1)/
    s/\.since\(since.pack\(\)\)/.since(since)/
  ' "$src" > "target/scenarios/$file.rs"
  test "$(grep -c '^fn test_' "$src")" = "$(grep -c '^fn test_' "target/scenarios/$file.rs")"
  test "$(grep -c 'verify_tx' "$src")" = "$(grep -c 'verify_tx' "target/scenarios/$file.rs")"
done

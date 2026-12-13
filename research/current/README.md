# Signed deployment on CellScript 0.40

The two Type programs participate in six native or mixed creations and updates. The two Rust-only records stay outside native admission. Both SDKs preserve the signed Lock field and all trailing raw slots.

The [new deployment](signed.json) uses [compiler b52e7e278](https://github.com/CellScript-Labs/CellScript/commit/b52e7e27804424cbd42f3ed31f51051c5a4ad73a) and the same pinned SDK and application source as the [control](../admission/). The [comparison](comparison.json) checks 8 transactions. Developer and Architect each admit 6. The comparison checks transaction lengths, per-mode outcomes, compiler effects and ProofPlan counts. The [evidence](evidence.json) and node replay bind the exact packed bytes to this deployment.

| Entry | Previous ELF bytes | Current ELF bytes | Change | ProofPlan records |
| --- | ---: | ---: | ---: | ---: |
| index-state-type | 5072 | 5000 | -72 | 24 |
| info-type | 4616 | 4544 | -72 | 21 |

Both ELFs shrink by 72 bytes each. The replay builds and hashes both upstream reference files before checking the inventory so it can start with an empty target directory. Each program has a new data hash. Existing Cells still depend on their original scripts. The measurements cover one corpus and leave general equivalence and execution cost open.

## Reproduce

Use a full Git clone with the [project prerequisites](../../README.md), Node 22.18 or later and Bash. Run `./research/current/replay.sh`. It extracts [the original translation](translation.rev) under `target`, replays the public reference, and stages the new deployment in that directory. The [build helper](current.rs) requires equal ELF bytes from both compiler paths and zero strict issues before VM replay. The final checks reproduce the archived SDK report and test the generated builders. Set `CELLSCRIPT_REPO` and `CKB_SDK_REPO` to absolute checkout paths to reuse local Git objects.

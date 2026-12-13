# Issuing an immutable time record

A wallet advances a Nervina index and info pair and creates a Unique Cell in the same transaction. Its next update spends just the two time outputs. The record stays live. **Always verify the record against the originating transaction.** A correct Unique ID establishes no relation between the payload and the time pair.

## Experiment

One local [CKB 0.207.0 node](../../node/ckb.rev) deployed six Data2 programs. The two implementations of each of three Types give eight combinations. Each uses a separate funding outpoint, a single wallet and a new time pair. The [signed archive](signed.json) holds one deployment, 24 confirmed transitions, 56 negative dry runs and eight accepted counterexamples. The latter were never submitted.

1. Create slot 11 of 12 with block number 1. Both Types bind to the funding outpoint in this fixture.
2. Wrap to slot 0 and advance the info value to 2 with absolute block-number `since` 2. Output 2 receives the nine info bytes, one slot byte and a big-endian u64. Its Unique ID uses the first 20 bytes of the CKB hash of the packed first input followed by 2 as a little-endian u64. The outputs hold 149, 300 and 150 CKB. The last amount remains locked in the record. The 1 CKB fee is a test parameter.
3. Advance to slot 1 with block number 3. Only outputs 0 and 1 are consumed. The transaction drops the Unique code dependency. The node checks the original record is still live after confirmation.

The three Types take no action parameters. Each issuance occupies 1,015 serialized bytes. The existing wallet signs an 85-byte WitnessArgs, an empty continuation and the four raw bytes `cbff007e`. These cases exercise placement and transport. They add no CSARG or CSPOL encoding and provide no evidence for changing either format.

## What the checks establish

The [node harness](../../node/src/checkpoint.rs) and [CKB-VM replay](../../node/src/receipts/checkpoint.rs) agree on the following refusals for every combination. The first four and final controls carry fresh owner signatures. Both witness controls reuse the signature from the committed transaction.

| Change | First rejecting group | Exit |
| --- | --- | ---: |
| Compute the Unique ID for output 1 | Unique | 6 |
| Give info the wrong slot | Info | 9 |
| Lower info input `since` to 1 | Info | 12 |
| Skip the expected index successor | Index | 10 |
| Modify the extra witness | Wallet | −31 |
| Replace the empty continuation with one zero byte | Wallet | −31 |
| Spend the record without a successor | Unique | 4 |

**Counterexample.** The owner signs the same update again with 3 in the record and 2 in info. All eight proposals pass node dry run and VM verification. A wallet signature covers the selected bytes even when the owner selects inconsistent data. The [application check](../admission/src/checkpoint.rs) requires the nine-byte payloads to match. It rejects all eight proposals. This check presupposes authenticated inputs, script identities, positions and a valid update. A reader must find the issuance transaction, verify those conditions and apply the check before using the record. A future protocol requiring consensus enforcement would need an explicit on-chain rule and its own deployment analysis.

The [Recipe replay](evidence.json) binds the original time inputs and all three outputs. Developer and Architect independently reproduce the exact signed bytes of seven native or mixed issuances and seven counterexamples each. The Rust-only pair has no native artifact and remains outside ProtocolBundle admission. External groups are verified in the VM. Structural admission cannot supply a missing application invariant. The replay also checks changed commitments, missing raw writers, dependency collisions and cross-mode report rejection.

Both modes generate TypeScript builders and compare the three zero-argument entries, EffectFacts and 64 ProofPlan records. Strict metadata checks report zero issues. [VM replay](costs.json) reconstructs deployment bytes, validates transaction hashes, owner signatures, header commitments and group costs. It does not reconstruct chain fork choice, independently attest historical liveness or prove full protocol equivalence.

## Cost of the issuance

The wallet and two time inputs are held to the same shape. Each row below occurs in four combinations with identical group measurements. Instruction stepping must match the standard group verifier on guest digest, exit and cycles. Stack is observed entry-to-minimum SP displacement. Pages count distinct guest bytes at page granularity, including initialization. Neither metric measures host RSS.

| Program | Type cycles | ELF bytes | Observed stack bytes | Touched page bytes | Occupied code CKB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust index | 38,223 | 21,120 | 1,888 | 561,152 | 21,161 |
| CellScript index | 12,279 | 5,000 | 1,888 | 16,384 | 5,041 |
| Rust info | 45,518 | 21,120 | 1,936 | 561,152 | 21,161 |
| CellScript info | 17,579 | 4,544 | 2,096 | 16,384 | 4,585 |
| Rust Unique | 54,923 | 29,528 | 2,144 | 573,440 | 29,569 |
| CellScript Unique | 23,243 | 12,968 | 2,448 | 24,576 | 13,009 |

All three Type groups together cost 138,664 cycles for Rust and 53,101 for CellScript, a 61.7% reduction. The corresponding archived whole transactions cost 1,833,360 and 1,753,922 cycles. Wallet costs vary with the signature. Only the Type totals isolate the selected scripts. Combined ELF size falls from 71,768 to 22,512 bytes. The code Cells use an empty-args always-success Lock and no Type. Funding exceeds occupied capacity by 59 CKB per code Cell. These results compare implementations under one workload. They cannot isolate compiler optimization or establish zero cost for arbitrary abstractions.

## Reproduce

Use the [project prerequisites](../../README.md) and Node 22.18 or later from the repository root.

```bash
./research/checkpoint/replay.sh
CKB_BIN=/absolute/path/to/ckb ./research/checkpoint/replay.sh --fresh
```

The first command rebuilds both time references, extracts the archived Unique binary, checks all [six digests](hashes.json), rebuilds both assurance modes, executes the VM and compares both reports byte for byte. The second runs a fresh isolated integration chain with a newly generated wallet and saves separate reports under `target/checkpoint-live.*`. Only that command needs the [pinned node](../../node/ckb.rev) binary. Wallet, hashes, header commitments and whole transaction costs may differ.

Optional `CELLSCRIPT_REPO`, `CKB_SDK_REPO` and `UNIQUE_REPO` point at local Git repositories containing the [compiler](compiler.rev), [SDK](../admission/sdk.rev) and [upstream Unique](upstream.rev) commits. The VM observation harness uses the root [tools revision](../../compiler.rev). The native ELFs use `b52e7e278`. The [earlier admission study](../admission/) retains its own compiler and signed records.

## Attribution

Nervina Labs owns the [time reference](https://github.com/nervina-labs/ckb-time-scripts/tree/b76c7913a92e98bec880edacb20cec932a50c870). See its [MIT notice](../../licenses/Time-Scripts-MIT). CELL Studio and contributors Dylan Duan and Tom Wang authored [Unique Cell](https://github.com/utxostack/unique-cell/tree/beabe978910be29e89930e2ab75f43bd8daf47de). Its [MIT notice](licenses/unique-cell-MIT.txt) accompanies the binary reference. The [vendored package](unique/) uses the unchanged CellScript source and manifests from [the independent translation](https://github.com/CellScript-Labs/cellscript-unique-cell/tree/afde0a14d901460d745f4a1d554b1aac26eb00b1), under [MIT](LICENSE). No deployed identity, maintainer endorsement or production suitability is assumed.

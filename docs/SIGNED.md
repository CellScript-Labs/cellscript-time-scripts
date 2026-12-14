# Signed mixed deployments

A disposable integration chain from [CKB 0.207.0](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea) committed an initial deployment, then eight signed transactions. The [receipt](signed.json) binds the executable digest, genesis, public transaction data and block evidence. The [runner](../node/src/main.rs) generates a fresh signing key in memory. The initial code Cells and funding use integration fixtures. Rust and CellScript both run as Data2.

| Index | Info | Creation cycles | Update cycles |
| --- | --- | ---: | ---: |
| Rust | Rust | 1,783,799 | 1,807,361 |
| CellScript | CellScript | 1,751,178 | 1,756,604 |
| Rust | CellScript | 1,768,963 | 1,742,672 |
| CellScript | Rust | 1,760,699 | 1,756,579 |

Each creation spends a 601 CKB funding output, uses its OutPoint as both Type arguments and creates two 300 CKB outputs. The index starts at 11 and the block value at 1. Each update spends the actual preceding pair with the second input since set to 2, rotates the index to 0 and advances the block to 2. The resulting capacities are 299 and 300 CKB. Each application fee is 1 CKB.

There is one original secp256k1-blake160 Lock group. Witness lengths are `[85, 4]` at creation and `[85, 0, 4]` at update. The signature covers the length-prefixed extra `0xcbff007e` and, when present, the length of the empty group continuation. Both Types take zero entry bytes. No additional argument envelope or synthetic signature is needed.

Six node dry-run controls per pairing reproduce a missing signature (−2), a modified extra witness (−31), an incorrect info slot (9), a wrong since (12), a wrong successor (10) and a modified continuation (−31). The Type controls carry fresh signatures. The signature controls use either an empty witness or a changed slot after signing. The 24 rejections stay outside the chain.

The [independent replay](../node/src/receipts.rs) reconstructs prior outputs, checks transaction and block commitments, recovers the signer, and replays the Lock and Types. The sum of all three group costs must match the recorded transaction cycles. For example the native update costs 1,726,680 + 12,313 + 17,611 cycles. Fresh keys can change the signature cost. Compare the [individual Type measurements](VERIFICATION.md) to isolate each implementation.

## Reproduction

After `./scripts/check.sh`, run the following from the repository root.

```bash
./scripts/prepare.sh --node
CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --manifest-path node/Cargo.toml -- --test-threads=1
CKB_BIN=/absolute/path/to/pinned/ckb ./scripts/node.sh
```

The first test command replays the archive and tests altered evidence. The last starts a separate chain and checks the new receipts in its printed evidence directory. Omit `CKB_BIN` to build the node from its pin using Rust 1.95.0 with CKB's native build prerequisites. A local block receipt does not prove network finality or grant access to any existing deployed Cell.

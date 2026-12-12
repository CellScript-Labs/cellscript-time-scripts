# Reconstructing signed transactions with Recipe and ProtocolBundle

The [recorded experiment](evidence.json) uses local development compiler [revision](compiler.rev) `c4a998a8` and [CKB SDK Rust](https://github.com/nervosnetwork/ckb-sdk-rust/tree/1fbf3d4c9b35ef90bdb9e6621a8d26edde6325ce). Each Type has a locked development package. The two generated ELFs exactly match the [public build](../../docs/inventory.json) and [signed node deployment](../../docs/SIGNED.md). The metadata is version-specific. The development artifacts carry 24 and 21 ProofPlan records. The replay checks full ordinary and independently verified plans and requires on-chain coverage. It also loads both generated TypeScript SDKs, encodes empty arguments and rejects a Lock entry selector for each Type.

After the public checks, run from the repository root with Node 22.18 or later and a Git checkout containing the exact development commit.

```bash
node research/admission/check.mjs --records-only
./research/admission/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The SDK path is optional. The [setup](prepare.sh) uses pinned Git contents. The development compiler object may require a local checkout. Public CI checks the receipt and evidence relationships without recompiling this revision. The full command also regenerates the [admission records](src/main.rs) and requires an exact comparison.

| Deployment | Active CellScript groups per transaction | Developer and Architect |
| --- | ---: | --- |
| Both native | 2 | Both transactions reproduced |
| Original index | 1 | Both transactions reproduced |
| Original info | 1 | Both transactions reproduced |
| Both original | 0 | Both transactions refused by the bundle check |

Each admitted creation matches 735 bytes and each update matches 787. Developer uses compiled source. Architect uses independent artifact validation. Both materialize the full signed bytes and agree on the one CKB fee. An all-Rust transaction remains a valid external transaction. The checker currently requires an executing CellScript artifact. We keep that pair on the external path and replay it independently.

## Witness and signing boundary

The wallet writes the first Lock field. The builder associated with the first active native Type packs each remaining raw slot under a whole-slot ownership declaration. These Type programs neither read those witnesses nor authorize signing. Slots retain their original index, exact length and bytes. The admission checks reject stale commitments, missing whole-slot writers and duplicate dependency names (PB203 for the collision). Deployment-specific names keep the two dependencies distinct.

A second experiment updates both the raw bytes and their declared commitments. This creates a structurally valid new proposal with a distinct bundle hash. Both builders reproduce the exact altered transaction from the rejection archive. The raw transaction hash stays equal. The existing signature fails with −31 in the external Lock. Reported group execution remains `not-executed` during admission. Only the separate VM and node checks establish the signed result. Reuse of a signature requires validation against the actual covered data.

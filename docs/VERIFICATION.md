# Time index and info verification

## Reference and comparison

The [pinned Rust source](https://github.com/nervina-labs/ckb-time-scripts/tree/b76c7913a92e98bec880edacb20cec932a50c870) includes the March 2021 change to info creation. The [provenance notes](../NOTICE.md) describe the earlier rule. All four programs in this study are freshly built. No production OutPoint or permission to migrate existing Cells is inferred from a matching byte layout.

[Reference construction](../scripts/reference.sh) vendors the upstream lock with Cargo 1.97.1 for a frozen nightly-2020-09-28 guest build. It applies Capsule 0.4.3 release flags, maps the vendor path to `/vendor`, removes the non-loadable comment and architecture attribute sections with pinned LLVM tools and applies the pinned CKB binary patcher. The [reference digests](oracle.sha256) bind those exact release files. The pinned [Zig 0.14.1](../scripts/zig.sh) compiler and archiver assemble the syscall bridge and compile the C routines inside ckb-std. Two clean builds under different paths reproduced both ELF digests. The [first build](https://github.com/CellScript-Labs/cellscript-time-scripts/tree/8982ad9759a44921f72b99a5fb2ec47d1660f22e) used host Clang 23. Its Rust binaries differed on a clean runner. The pinned build repeats the entire experiment with new signatures. All 86 CellScript VM records are identical across the two builds and every Rust group verdict and exit is unchanged. The Rust cycle sums rose by 23,450 and 18,067 respectively. This difference comes from the reference toolchain. The [legacy host](../scripts/legacy.sh) uses Rust 1.74.0 with isolated OpenSSL and two C++ header includes. These are historical host dependencies.

| Exercise | Rust | CellScript |
| --- | ---: | ---: |
| Unchanged upstream tests on the original host | 22/22 | 0/22 in the optional direct swap |
| Same scenario builders on the current Data2 host | 22/22 | 22/22 |
| Independent paired VM transactions | 35 accepted, 51 rejected | 35 accepted, 51 rejected |
| Individually measured groups | 54 index, 38 info | 92/92 verdict and exit matches |

Run [the public checks](../scripts/check.sh) first. The optional `./scripts/legacy-swap.sh` temporarily substitutes the modern files in the prepared reference directory, checks for the historical failure and restores both files on exit. The legacy VM reports `InvalidPermission`. Several negative assertions obscure the underlying error. This experiment does not demonstrate any business rule difference.

[Scenario adaptation](../scripts/scenarios.sh) changes host imports, builders, deployment hash type and error plumbing and removes the old simulator dump. The [host test](../tests/upstream.rs) retains the expected failing group and numeric exit. Guest Rust code is unchanged. The primary differential [suite](../tests/paired.rs) uses ckb-testtool 1.1.1, CKB-VM 0.24.14, Data2 and a 10,000,000 cycle limit. It separately executes each selected group even on rejection. Six joint cases also run with each possible mixed pairing, adding 12 executions. All 86 pairs and both mixed variants retain equal expected verdicts. The two suite runs must each match the complete [ledger](paired.json).

## Semantics exercised

- The index originates from absolute input zero's 36-byte OutPoint. The last four bytes give the little-endian output number. Data is exactly two bytes. The slot must be below twelve and the count must be twelve. The first group input advances by one modulo twelve.
- Both programs select update when any input Type shares the code hash. Group membership is a separate condition. Differing args can select update without supplying a group input.
- Info creation compares args against the Type of absolute output zero. Upstream does not require a particular code hash for that Type. The update reads two bytes from output zero and checks the first byte against the new info slot.
- The old and new info lengths must match. The value following the slot is big-endian. Timestamps use four bytes and require `since = (1 << 62) + value`. Block numbers use eight bytes and require raw equality. Both increase strictly. The suite isolates ordering when a stale value also has an incorrect since.
- Extra outputs, unexpected slots, extreme integer values, missing group members, altered origin bytes and opaque witnesses exercise the actual boundary. Selected VM cases use `[0xcbff, 0x, 4097 opaque bytes]`. Neither Type consumes entry payloads. Some raw since values are meaningful only at script level. The node run separately checks live block-number updates.

Clients relying on a particular pair should bind both Type identities themselves. Neither the first-output convention nor a valid update proves that all twelve records exist. A stricter protocol would require a new specification and deployment.

## Cost and review evidence

Each column gives Rust followed by CellScript. Cycles are summed over the same selected Type groups including rejections. Peak observed stack displacement and touched guest pages are maxima across those runs. They measure different resources. They exclude host RSS, memory used by a node and unrelated groups.

| Program | Group cycles | ELF bytes | Stack bytes | Touched bytes | Code Cell CKB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Index | 1,948,083 → 683,324 | 21,120 → 5,064 | 1,888 → 2,208 | 561,152 → 16,384 | 21,181 → 5,125 |
| Info | 1,524,083 → 564,382 | 21,120 → 4,656 | 1,936 → 2,144 | 561,152 → 16,384 | 21,181 → 4,717 |

All 92 selected groups used fewer cycles. Both native programs used more peak stack. Each instruction trace must agree with the authoritative cycle count and program digest. Occupied capacity assumes a code Cell with a 20-byte Lock argument and no Type. Actual deployment funding is independent. The [signed trials](SIGNED.md) include signature costs and a different transaction shape.

The index and info entries have 57 and 69 lines including comments. Both import the same 284-line [byte library](../src/checked.cell). The corresponding Rust `entry.rs` files have 92 and 156, excluding startup and separate error modules. Both CellScript programs use ordinary private predicates and explicit byte reads. Keeping the same code-hash predicate in two independently compiled files creates a small maintenance cost. The library owns the Script header and OutPoint byte order. The info program reads its big-endian data after checking the two permitted lengths.

The [compiler inventory](inventory.json) records 20 and 21 ProofPlan entries, 8 and 10 context reads, no process calls and zero strict issues on the public compiler. Both artifacts passed independent checking. The [development replay](../research/admission/README.md) compares two generated SDKs and signed transaction materialization. This evidence covers a finite sample and does not establish unrestricted protocol equivalence.

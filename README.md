# Nervina Time Scripts in CellScript

[Signed replay on 0.40](research/checked-v17/) covers 2 entries and 41 proof records in each admission mode. Both modes passed 20 generated SDK tests. The report identifies the programs exercised on a fresh local chain.

Both default Types now use named v17 errors and schema-derived widths. The [current measurements](docs/VERIFICATION.md) and [eight signed transactions](docs/SIGNED.md) cover the new artifacts. The [v16 deployment](research/admission/) retains its original compiler and identities.

This independent Grand Translation project implements the two time Types by [Nervina Labs](https://github.com/nervina-labs/ckb-time-scripts/tree/b76c7913a92e98bec880edacb20cec932a50c870), with upstream contributions by duanyytop and Dylan. The Rust reference is `b76c7913`. The [upstream license](licenses/Time-Scripts-MIT) and [new code license](LICENSE) are MIT.

**Research status.** The [index](src/index-state-type.cell) and [info](src/info-type.cell) programs agree with Rust on 86 paired CKB-VM transactions, including every selected exit in 92 Type groups. Six cases also run both mixed deployments. A [signed local node trial](docs/SIGNED.md) committed all eight application transactions across the four pairings. The historical VM cannot directly load the new ELFs. Existing deployments retain their code identities. Production replacement and mainnet use require separate review.

**[Time Scripts with Unique Cell](research/checkpoint/)** · Eight original and native combinations issue a permanent record and continue updating the pair independently. All eight also accept a separately signed record with the wrong height. The reader must check the original time outputs before relying on the payload.

## Maintainer Invitation

We invite the original authors and maintainers to claim this implementation, contribute to its development, or take over long-term maintenance. We can arrange maintainer access, hand over responsibility and, by mutual agreement, transfer this repository with its Git history to your preferred GitHub organisation. We would be happy to keep supporting the work through CellScript and its development tools.

This project remains independent until such an arrangement is agreed. It implies no endorsement or affiliation with the upstream team.

## How the two programs interact

The index rotates through twelve slots. An info record carries a slot number and either a four-byte timestamp or an eight-byte block number. During an update the first output supplies the new slot. The previous info input supplies the signed transaction's `since` value. A client should verify both Type identities and its own time policy. The original checks alone do not require a full twelve-Cell history.

Both actions take zero entry arguments. Ordinary wallet witnesses, empty continuations and raw extra bytes survive the transaction unchanged. A legacy index can be updated together with a new info program, and the reverse pairing works too. The [combined trials](research/admission/) keep the original program in each mixed transaction.

## Reproduce

Use x86-64 Linux, Node 22.18 or later, Git, Bash, GNU utilities, curl, tar, xz, rustup, Clang, LLVM, libclang, a C++ toolchain, Make, Perl and pkg-config. Run from a checkout without spaces in its path. The commands fetch Zig 0.14.1 with a SHA-256 check and pinned sources and build the Rust references locally.

```bash
rustup toolchain install 1.97.1 --profile minimal --component rustfmt,clippy,llvm-tools-preview
rustup toolchain install 1.74.0 --profile minimal
rustup toolchain install nightly-2020-09-28 --profile minimal --target riscv64imac-unknown-none-elf
./scripts/check.sh
./research/admission/replay.sh
CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings
./scripts/prepare.sh --node
CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --manifest-path node/Cargo.toml -- --test-threads=1
```

The [verification report](docs/VERIFICATION.md) separates the 2020 VM, the Data2 host adapter and the differential corpus. See [signed reproduction](docs/SIGNED.md), [Recipe and ProtocolBundle](research/admission/README.md), [compiler feedback](CELLSCRIPT_FEEDBACK.md) and [attribution and handover](NOTICE.md). Generated files stay in ignored paths. Full development-mode reproduction also needs local compiler history.

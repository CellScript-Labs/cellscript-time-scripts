# CellScript feedback

## Current build

[Compiler e98a6b3c8](compiler.rev) builds the default [signed evidence](docs/SIGNED.md) and the [Developer and Architect replay](research/admission/). The checks compare the library source against the compiler checkout and record its digest.

## TS-05 follow-up · Exact Type arguments

[The pinned compiler](compiler.rev) supplies two [checked predicates](src/checked.cell). The [index](src/index-state-type.cell) compares the first input OutPoint in a single call. The [info program](src/info-type.cell) compares complete payloads even when the Type identities differ. The original field ordering and errors are unchanged. Run `./scripts/check.sh` to test all [86 paired cases](docs/paired.json), including each changed index byte, short and long arguments and the empty case.

On the 54 index groups, a trial with a 32-byte prefix comparison and a four-byte little-endian `read_word` over the complete 36-byte window cost 1,028,348 cycles and an 11,848-byte ELF. The dedicated predicate used 683,324 cycles and 5,064 bytes. The [previous default](https://github.com/CellScript-Labs/cellscript-time-scripts/tree/39168095fd4b5a352493a819e43b7875d91efd6a/docs/paired.json) used 681,475 cycles and 5,072 bytes. Stack fell from 4,432 to 2,208 bytes. Prefer the specialized check when no caller needs a decoded value. The info peak dropped from 3,136 to 2,144 bytes while its ELF grew by 40 bytes. Deployment hashes changed.

## Historical studies

The notes below describe [the earlier release of this experiment](https://github.com/CellScript-Labs/cellscript-time-scripts/tree/39168095fd4b5a352493a819e43b7875d91efd6a), including its pinned programs, test runs and open questions. The [v16 syntax comparison](research/authoring-v16/) predates the source changes above.

All 2 selected entries retained their ELF and EffectFacts digests. Rebuild the package interface, typed evidence and scheduling sidecars together. See the [pinned comparison and reproduction](research/authoring-v16/README.md). The scheduler now requires instance binding. Preserve the historical compiler pin when replaying earlier evidence.

[Earlier public revision](https://github.com/CellScript-Labs/cellscript-time-scripts/tree/39168095fd4b5a352493a819e43b7875d91efd6a/compiler.rev) `1f465296` and [development revision](https://github.com/CellScript-Labs/cellscript-time-scripts/tree/39168095fd4b5a352493a819e43b7875d91efd6a/research/admission/compiler.rev) `c4a998a8` have separate evidence. The issues below concern portability, interoperability and cost. The sampled verdicts agree.

## TS-01 · High for a historical deployment · VM generation

Run `./scripts/check.sh` followed by `./scripts/legacy-swap.sh`. Rust passes the 22 original cases. Direct replacement with the public Data2 ELFs passes zero on the historical VM. The old harness reports `InvalidPermission`, including cases that never reach the intended Type checks. The modern Data2 host passes all 22 on both programs. Deployment tools should report incompatible VM and ELF requirements before substitution. Preserve historical coverage alongside a modern comparison. No legacy backend is required for this new deployment.

## TS-02 · Medium · Peak stack

Run the [paired suite](tests/paired.rs) and inspect [group traces](docs/paired.json). A small state record and a no-argument entry should need little stack. Peak observed stack grows by 2,544 bytes for the index and 1,200 for info relative to Rust, even though every paired group costs fewer cycles. Compare frame allocation and the lifetimes of script views at fixed semantics. This cross-language result alone cannot attribute a compiler regression. The development replay emits identical ELFs.

## TS-03 · High for signing integrations · Covered bytes

Run [the signed checks](docs/SIGNED.md) and [development replay](research/admission/README.md). Replacing slot 1 without changing its commitment fails structural validation. Rebinding the commitment produces a distinct valid bundle with the same raw transaction hash. Reusing the signature fails with −31 on the system Lock. This is expected separation between structure and execution. Surface the signing coverage and stale signature status before dispatch. Keep both the extra-witness and empty-continuation cases for [#145](https://github.com/CellScript-Labs/CellScript/issues/145).

## TS-04 · Medium · External transport and ownership

The two Rust-only transactions execute successfully but both development modes require a CellScript artifact. The six mixed or native transactions materialize exactly. Removing the raw writer fails even for empty continuation bytes carried by the wallet. Two dependency aliases named `program` produce PB203, resolved here by distinct names. Retain collision detection. Consider a separate transport and external validation path with an explicit wallet packer for [#144](https://github.com/CellScript-Labs/CellScript/issues/144). Never invent an executing Type or claim that writing a slot proves authority over it.

## TS-05 · Low · Type argument views and build hygiene

[Origin checking](src/index-state-type.cell) requires a manual offset of 53, a 32-byte comparison and a four-byte little-endian index loop. [Info creation](src/info-type.cell) repeats the layout offset. A bounded Type-args view with exact length and endian-aware reads would simplify both and allow group-by-group cost checks. Keep raw access for external formats. Building the public CLI dependency also warns about deprecated `GenericArray::as_slice` at `src/cli/commands.rs:1402`. The locked project passes its own clippy checks. Prefer a slice reference on a compiler refresh.

## TS-06 · Medium for reproducibility · Reference toolchain

The initial [CI run](https://github.com/CellScript-Labs/cellscript-time-scripts/actions/runs/49032562392) failed both Rust reference digests despite the pinned nightly. Rebuilding with a different C compiler changed linked instructions inside the guest. The [new recipe](scripts/reference.sh) pins the C compiler and archiver and isolates the guest target directory. Rebuilding in two local paths matched both hashes, and signed and unsigned tests were repeated. Keep C and assembly tools in reproducibility manifests. The CellScript ELFs did not change.

## 0.40 deployment identity · high migration impact

Run [the signed replay](research/current/) on `b52e7e278` and compare with `c4a998a8`. The original signed archive binds a different executable. Keeping that check requires deploying the changed code and signing again. Both ELFs shrink by 72 bytes each. The replay builds and hashes both upstream reference files before checking the inventory so it can start with an empty target directory. The two Type programs participate in six native or mixed creations and updates. The two Rust-only records stay outside native admission. Both SDKs preserve the signed Lock field and all trailing raw slots. Retain the original code references for existing Cells and compare hashes during deployment review.

## TS-07 · High for readers · Independent Type checks leave a cross-output condition to the application

Run [the checkpoint replay](research/checkpoint/) at `b52e7e278`. Change only the archived height from 2 to 3 and sign again. A reader expects output 2 to match the info payload at output 1. All eight original and native combinations pass node and VM checks. Both assurance modes reconstruct all seven proposals with a native participant. All eight fail the additional reader check. The Types and Recipe never declare this equality. The result is an application boundary, with no evidence of a false Checker verdict. Show application checks separately from group execution and structural admission. Keep this case as a regression for any future cross-output data relation in Recipe. A mandatory on-chain condition would change the protocol.

## TS-08 · Medium · Group stack in a mixed update

The [same replay](research/checkpoint/costs.json) measures each selected program four times with unchanged results. At `b52e7e278` the index matches Rust at 1,888 bytes. Info grows from 1,936 to 2,096 and Unique grows from 2,144 to 2,448. All three reduce cycles and touched guest pages. Include these exact three-output shapes in stack lifetime studies. Compare identical CellScript sources across compiler revisions before attributing the differences to a regression. The earlier TS-02 matrix covers other shapes.

## TS-09 · Medium for reproducibility · Clean staging

[The initial checkpoint CI job](https://github.com/CellScript-Labs/cellscript-time-scripts/actions/runs/49052514617/job/150884663551) stopped before host compilation. The staging list omitted the admission preparation script and SDK revision. A populated local directory still contained both files. A new staging directory reproduced the omission. [The corrected list](research/checkpoint/prepare.sh) carries both inputs. Keep the empty-directory check in CI. This was a harness error on the `b52e7e278` study.

## Frozen source and SDK replay at 48f9aa41b

The [dual-mode replay](research/dual-sdk/) fixes each package to
the same source closure as the signed artifact. A lock for the earlier
source failed with E2610. Regenerating the dependency-free locks once
and verifying the resulting ELF and metadata in both modes allows
reproduction without changing the earlier evidence.

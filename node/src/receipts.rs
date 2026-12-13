// SPDX-License-Identifier: MIT
//! Recover wallet signatures, rebuild commitments and replay every signed path.
//! Adapted from the MIT iCKB local replay utilities, see NOTICE.md.
use super::*;
use cost_measurement::{CycleObservation, measure_group};
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;
mod checkpoint;
use secp256k1::ecdsa::{RecoverableSignature, RecoveryId};

pub(super) fn verify_signature(receipt: &Value, index: usize, source: &Value, output: usize) -> Result<()> {
    let tx = &receipt["tx"];
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(tx["inputs"][index]["previous_output"] == out_point(committed_transaction_hash(source)?, output as u64));
    ensure!(packed.raw().inputs().len() + 1 == packed.witnesses().len() && index == 0);
    let witness_args = packed::WitnessArgs::from_slice(&packed.witnesses().get(index).unwrap().raw_data())?;
    let bytes = witness_args.lock().to_opt().context("signature missing")?.raw_data();
    ensure!(bytes.len() == 65 && witness_args.as_slice() == witness(&bytes));
    let sig = RecoverableSignature::from_compact(&bytes[..64], RecoveryId::try_from(i32::from(bytes[64]))?)?;
    let placeholder = witness(&[0; 65]);
    let mut data = packed.calc_tx_hash().as_slice().to_vec();
    data.extend((placeholder.len() as u64).to_le_bytes());
    data.extend(placeholder);
    for field in packed.witnesses().into_iter().skip(1) {
        let bytes = field.raw_data();
        data.extend((bytes.len() as u64).to_le_bytes());
        data.extend(bytes);
    }
    let digest = Message::from_digest(ckb_hash(&data));
    let public = Secp256k1::new().recover_ecdsa(&digest, &sig)?;
    let lock = &source["tx"]["outputs"][output]["lock"];
    ensure!(lock["hash_type"] == "data");
    ensure!(lock["args"] == hex0x(&ckb_hash(&public.serialize())[..20]));
    ensure!(lock["code_hash"] == "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649");
    Ok(())
}

pub(super) fn unpack(raw: &Value) -> Result<packed::Transaction> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Transaction>(raw.clone())?.into())
}

pub(super) fn insert(vm: &mut Vm, raw: &Value, receipt: &Value) -> Result<packed::Transaction> {
    let tx = unpack(raw)?;
    let hash = tx.calc_tx_hash();
    ensure!(receipt["tx_hash"] == hex0x(hash.as_slice()));
    for (i, cell) in tx.raw().outputs().into_iter().enumerate() {
        let out = packed::OutPoint::new(hash.clone(), u32::try_from(i)?);
        ensure!(vm.get_cell(&out).is_none());
        let data = tx.raw().outputs_data().get(i).context("output data")?.raw_data();
        vm.create_cell_with_out_point(out, cell, data);
    }
    Ok(tx)
}

use ckb_testtool::{ckb_chain_spec::ChainSpec, ckb_script::ScriptGroupType, context::Context as Vm};
use ckb_types::core::{BlockBuilder, HeaderView, TransactionView};

const LIMIT: u64 = 100_000_000;

fn genesis(root: &Path, network: &Value, run: &Value) -> Result<Vm> {
    let path = root.join(".deps/ckb/test/template/specs/integration.toml");
    let resource = serde_json::from_value(json!({"file":path}))?;
    let genesis =
        ChainSpec::load_from(&resource).and_then(|spec| spec.build_genesis()).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    ensure!(network == &json!({"chain_id":"ckb_integration_test","genesis_hash":hex0x(genesis.hash().as_slice())}));
    let mut vm = Vm::new_with_deterministic_rng();
    let transactions = genesis.transactions();
    ensure!(transactions.len() == 2);
    for (i, tx) in transactions.iter().enumerate() {
        let hash = hex0x(tx.hash().as_slice());
        ensure!(run[["genesis_cellbase", "genesis_dep_groups"][i]] == hash);
        for (index, (cell, bytes)) in tx.outputs_with_data_iter().enumerate() {
            vm.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), index as u32), cell, bytes);
        }
    }
    Ok(vm)
}

fn block(receipt: &Value, tx: &TransactionView) -> Result<HeaderView> {
    let status = &receipt["status"];
    let raw = &receipt["header"];
    let header: HeaderView = serde_json::from_value::<ckb_jsonrpc_types::HeaderView>(raw.clone())?.into();
    ensure!(raw["hash"] == hex0x(header.hash().as_slice()));
    ensure!(status["block_hash"] == raw["hash"] && status["block_number"] == raw["number"]);
    ensure!(status["status"] == "committed" && status["tx_index"] == "0x1");
    let rpc: ckb_jsonrpc_types::TransactionView = serde_json::from_value(receipt["cellbase"].clone())?;
    let cellbase: packed::Transaction = rpc.inner.into();
    ensure!(receipt["cellbase"]["hash"] == hex0x(cellbase.calc_tx_hash().as_slice()));
    let cellbase = cellbase.into_view();
    ensure!(cellbase.is_cellbase() && receipt["cellbase"]["inputs"][0]["since"] == raw["number"]);
    let block = BlockBuilder::default().transaction(cellbase).transaction(tx.clone()).build();
    ensure!(block.transactions_root() == header.transactions_root());
    Ok(header)
}

fn replay_groups(vm: &Vm, name: &str, receipt: &Value, tx: &TransactionView) -> Result<Vec<u64>> {
    let total = vm.verify_tx(tx, LIMIT)?;
    ensure!(receipt["cycles"] == format!("0x{total:x}"));
    let mut costs = Vec::new();
    let mut inputs = Vec::new();
    let mut locks = Vec::new();
    for input in tx.inputs() {
        let cell = vm.get_cell(&input.previous_output()).context("parent cell")?.0;
        if !locks.contains(&cell.lock()) {
            locks.push(cell.lock());
        }
        inputs.push(cell);
    }
    let mut types = Vec::new();
    for cell in inputs.into_iter().chain(tx.outputs()) {
        if let Some(script) = cell.type_().to_opt()
            && !types.contains(&script)
        {
            types.push(script);
        }
    }
    let groups = locks.iter().map(|s| (s, ScriptGroupType::Lock)).chain(types.iter().map(|s| (s, ScriptGroupType::Type)));
    for (script, role) in groups {
        let measured = measure_group(vm, tx, script, role, LIMIT);
        let CycleObservation::Measured { cycles, exit_code: 0 } = measured.observation else {
            bail!("unexpected {name} group result {measured:?}");
        };
        costs.push(cycles);
    }
    ensure!(costs.iter().sum::<u64>() == total);
    eprintln!("{name} {} {costs:?} = {total}", receipt["tx_hash"]);
    Ok(costs)
}

fn replay(report: &Value) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let data = &report["run"];
    let revision = include_str!("../ckb.rev").trim();
    ensure!(
        report["revision"] == revision
            && report["ckb"].as_str().context("version")?.starts_with(&format!("ckb 0.207.0 ({} ", &revision[..7]))
    );
    ensure!(decode_hex(report["binary_sha256"].as_str().context("hash")?)?.len() == 32);
    let mut vm = genesis(root, &report["network"], data)?;
    let groups = data["genesis_dep_groups"].as_str().context("dep group")?;
    let code = binaries(root)?;
    let hashes = code.each_ref().map(|v| ckb_hash_hex(v));
    let deployment = &data["deployment"];
    let mut raw = deployment["tx"].clone();
    for (i, elf) in code.iter().enumerate() {
        ensure!(raw["outputs_data"][i] == json!({"sha256":sha256_hex(elf)}));
        raw["outputs_data"][i] = json!(hex0x(elf));
        ensure!(raw["outputs"][i] == output((elf.len() as u64 + 100) * SHANNONS, &always_success_lock("0x")));
    }
    let wallet = &raw["outputs"][4]["lock"];
    ensure!(wallet["code_hash"] == SECP && wallet["hash_type"] == "data");
    for i in 4..8 {
        ensure!(raw["outputs"][i] == output(FUND, wallet) && raw["outputs_data"][i] == "0x");
    }
    let mut height = block(deployment, &insert(&mut vm, &raw, deployment)?.into_view())?.number();
    ensure!(data["trials"].as_object().context("trials")?.len() == MODES.len());
    for (offset, (name, programs)) in MODES.into_iter().enumerate() {
        let slot = 4 + offset;
        let trial = &data["trials"][name];
        let created = &trial["created"];
        let updated = &trial["updated"];
        let a = creation(&hashes, deployment, groups, slot, programs)?;
        let b = advance(created)?;
        for (receipt, source, output, mut expected) in
            [(created, deployment, slot, a.clone()), (updated, created, 0, b.clone())]
        {
            expected["witnesses"][0] = receipt["tx"]["witnesses"][0].clone();
            ensure!(receipt["tx"] == expected);
            verify_signature(receipt, 0, source, output)?;
            let tx = insert(&mut vm, &expected, receipt)?.into_view();
            let header = block(receipt, &tx)?;
            ensure!(header.number() > height);
            height = header.number();
            replay_groups(&vm, name, receipt, &tx)?;
        }
        let denied = trial["rejections"].as_array().context("rejections")?;
        ensure!(denied.len() == 6);
        for (i, (label, location, hash, exit)) in [
            ("missing signature", "Inputs[0].Lock", SECP, -2),
            ("changed extra witness", "Inputs[0].Lock", SECP, -31),
            ("wrong info slot", "Inputs[1].Type", &hashes[programs[1]], 9),
            ("wrong since", "Inputs[1].Type", &hashes[programs[1]], 12),
            ("wrong successor", "Inputs[0].Type", &hashes[programs[0]], 10),
            ("changed group continuation", "Inputs[0].Lock", SECP, -31),
        ]
        .into_iter()
        .enumerate()
        {
            let row = &denied[i];
            let evidence = &row["expected"];
            ensure!(row["label"] == label && row["status"] == "rejected" && row["matched_expected"] == true);
            ensure!(
                row["expected_exit"] == exit && evidence == &json!({"source":location,"data_hash":hash,"error_code":exit})
            );
            let mut expected = if i < 2 { a.clone() } else { b.clone() };
            match i {
                0 => (),
                1 => {
                    expected = created["tx"].clone();
                    expected["witnesses"][1] = json!("0xcbff007f");
                }
                2 => expected["outputs_data"][1] = json!("0x010000000000000002"),
                3 => expected["inputs"][1]["since"] = json!("0x1"),
                4 => expected["outputs_data"] = json!(["0x010c", "0x010000000000000002"]),
                5 => {
                    expected = updated["tx"].clone();
                    expected["witnesses"][1] = json!("0x00");
                }
                _ => unreachable!(),
            }
            if (2..=4).contains(&i) {
                expected["witnesses"][0] = row["tx"]["witnesses"][0].clone();
                verify_signature(row, 0, created, 0)?;
            }
            ensure!(row["tx"] == expected);
            let tx = unpack(&expected)?.into_view();
            if i == 1 || i == 5 {
                let valid = if i == 1 { created } else { updated };
                ensure!(valid["tx_hash"] == hex0x(tx.hash().as_slice()));
                ensure!(block(valid, &tx).is_err());
            }
            let error = vm.verify_tx(&tx, LIMIT).err().context("control passed")?.to_string();
            for message in [error.as_str(), row["reason"].as_str().context("node rejection")?] {
                ensure!(
                    message.contains(location)
                        && message.contains(&hash[2..])
                        && message.contains(&format!("error code {exit} ")),
                    "{label}: {message}"
                );
            }
        }
    }
    Ok(())
}
fn saved() -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/signed.json"))?)?)
}
#[test]
fn signed_transitions() -> Result<()> {
    replay(&saved()?)
}
#[test]
fn reject_rebound_evidence() -> Result<()> {
    let report = saved()?;
    for path in [
        "/run/trials/rust/created/tx/witnesses/1",
        "/run/trials/cellscript/updated/tx/inputs/1/since",
        "/run/trials/original_info/updated/header/hash",
        "/run/trials/original_index/rejections/2/tx/outputs_data/1",
    ] {
        let mut changed = report.clone();
        *changed.pointer_mut(path).context("test path")? = json!("0x10");
        ensure!(replay(&changed).is_err());
    }
    Ok(())
}
#[test]
#[ignore = "requires a freshly generated or independently compiled signed record"]
fn fresh() -> Result<()> {
    let path = Path::new(&std::env::var("RUN_DIR")?).join("signed.json");
    replay(&serde_json::from_slice(&fs::read(path)?)?)
}

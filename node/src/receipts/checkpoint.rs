// SPDX-License-Identifier: MIT
use super::*;
use crate::checkpoint::{consume, issue, next, programs};
use ckb_types::core::Capacity;

fn measure(vm: &Vm, tx: &TransactionView, cycles: &[u64], ids: [usize; 3], code: &[Vec<u8>]) -> Result<Value> {
    ensure!(cycles.len() == 4);
    let mut groups = vec![];
    for (index, program) in ids.into_iter().enumerate() {
        let ty = tx.outputs().get(index).unwrap().type_().to_opt().context("type")?;
        let trace = cost_trace::measure(vm, tx, &ty, ScriptGroupType::Type, LIMIT);
        ensure!(trace.status == "measured" && trace.exit_code == Some(0));
        ensure!(trace.stepped_cycles == Some(cycles[index + 1]) && trace.authoritative_cycles == trace.stepped_cycles);
        let [guest] = trace.vms.as_slice() else { bail!("expected one guest") };
        ensure!(guest.vm_version == 2 && guest.program_sha256 == sha256_hex(&code[program])[2..]);
        groups.push(json!({"program":program,"cycles":cycles[index+1],"stack_bytes":guest.observed_stack_bytes,
            "touched_bytes":guest.touched_guest_page_bytes}));
    }
    Ok(json!({"wallet_cycles":cycles[0],"type_cycles":cycles[1..].iter().sum::<u64>(),"groups":groups}))
}

fn controls(vm: &Vm, trial: &Value, hashes: [&str; 3]) -> Result<()> {
    let created = &trial["created"];
    let updated = &trial["updated"];
    let rows = trial["rejections"].as_array().context("controls")?;
    ensure!(rows.len() == 7);
    for (i, (label, location, hash, exit)) in [
        ("wrong record index", "Outputs[2].Type", hashes[2], 6),
        ("wrong info slot", "Inputs[1].Type", hashes[1], 9),
        ("wrong since", "Inputs[1].Type", hashes[1], 12),
        ("wrong successor", "Inputs[0].Type", hashes[0], 10),
        ("changed extra witness", "Inputs[0].Lock", SECP, -31),
        ("changed group continuation", "Inputs[0].Lock", SECP, -31),
        ("consume record", "Inputs[0].Type", hashes[2], 4),
    ]
    .into_iter()
    .enumerate()
    {
        let row = &rows[i];
        ensure!(row["label"] == label && row["status"] == "rejected" && row["matched_expected"] == true);
        ensure!(
            row["expected_exit"] == exit && row["expected"] == json!({"source":location,"data_hash":hash,"error_code":exit})
        );
        let mut tx = updated["tx"].clone();
        match i {
            0 => {
                let first = unpack(&tx)?.raw().inputs().get(0).unwrap();
                let mut data = first.as_slice().to_vec();
                data.extend_from_slice(&1u64.to_le_bytes());
                tx["outputs"][2]["type"]["args"] = json!(hex0x(&ckb_hash(&data)[..20]));
            }
            1 => tx["outputs_data"][1] = json!("0x010000000000000002"),
            2 => tx["inputs"][1]["since"] = json!("0x1"),
            3 => tx["outputs_data"] = json!(["0x010c", "0x010000000000000002", "0x010000000000000002"]),
            4 => tx["witnesses"][2] = json!("0xcbff007f"),
            5 => tx["witnesses"][1] = json!("0x00"),
            6 => tx = consume(updated)?,
            _ => unreachable!(),
        }
        if i == 4 || i == 5 {
            ensure!(updated["tx_hash"] == hex0x(unpack(&tx)?.calc_tx_hash().as_slice()));
            ensure!(block(updated, &unpack(&tx)?.into_view()).is_err());
        } else {
            tx["witnesses"][0] = row["tx"]["witnesses"][0].clone();
            let (parent, index) = if i == 6 { (updated, 2) } else { (created, 0) };
            verify_signature(row, 0, parent, index)?;
        }
        ensure!(row["tx"] == tx);
        let err = vm.verify_tx(&unpack(&tx)?.into_view(), LIMIT).err().context("unexpected acceptance")?.to_string();
        for msg in [err.as_str(), row["reason"].as_str().context("reason")?] {
            ensure!(
                msg.contains(location) && msg.contains(&hash[2..]) && msg.contains(&format!("error code {exit} ")),
                "{label}: {msg}"
            );
        }
    }
    let other = &trial["unbound"];
    let mut tx = updated["tx"].clone();
    tx["outputs_data"][2] = json!("0x000000000000000003");
    tx["witnesses"][0] = other["tx"]["witnesses"][0].clone();
    ensure!(tx == other["tx"] && tx["outputs_data"][2] != tx["outputs_data"][1]);
    verify_signature(other, 0, created, 0)?;
    let cycles = replay_groups(vm, "unbound", other, &unpack(&tx)?.into_view())?;
    ensure!(cycles.len() == 4);
    Ok(())
}

#[test]
#[ignore = "requires the checkpoint ELFs and signed record"]
fn signed_checkpoint() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let file = fs::read(Path::new(&std::env::var("RUN_DIR")?).join("signed.json"))?;
    let report: Value = serde_json::from_slice(&file)?;
    let revision = include_str!("../../ckb.rev").trim();
    ensure!(
        report["revision"] == revision
            && report["ckb"].as_str().context("version")?.starts_with(&format!("ckb 0.207.0 ({} ", &revision[..7]))
    );
    ensure!(decode_hex(report["binary_sha256"].as_str().context("binary hash")?)?.len() == 32);
    let data = &report["run"];
    let mut vm = genesis(root, &report["network"], data)?;
    let groups = data["genesis_dep_groups"].as_str().context("dep group")?;
    let code = programs(root)?;
    let hashes = code.each_ref().map(|v| ckb_hash_hex(v));
    let deployment = &data["deployment"];
    let mut raw = deployment["tx"].clone();
    let mut inventory = vec![];
    for (i, elf) in code.iter().enumerate() {
        ensure!(raw["outputs_data"][i] == json!({"sha256":sha256_hex(elf)}));
        raw["outputs_data"][i] = json!(hex0x(elf));
        ensure!(raw["outputs"][i] == output((elf.len() as u64 + 100) * SHANNONS, &always_success_lock("0x")));
        let cell: packed::CellOutput =
            serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(raw["outputs"][i].clone())?.into();
        let occupied = cell.occupied_capacity(Capacity::bytes(elf.len())?)?.as_u64();
        inventory
            .push(json!({"elf_bytes":elf.len(),"occupied_shannons":occupied,"funded_shannons":u64::from(cell.capacity())}));
    }
    let wallet = &raw["outputs"][6]["lock"];
    for i in 6..14 {
        ensure!(raw["outputs"][i] == output(FUND, wallet) && raw["outputs_data"][i] == "0x");
    }
    let mut height = block(deployment, &insert(&mut vm, &raw, deployment)?.into_view())?.number();
    ensure!(data["trials"].as_object().context("trials")?.len() == 8);
    let mut costs = json!({});
    for (i, (mode, time)) in MODES.into_iter().enumerate() {
        for (j, kind) in ["rust", "native"].iter().enumerate() {
            let name = format!("{mode}_{kind}_record");
            let trial = &data["trials"][&name];
            let slot = 6 + 2 * i + j;
            let record = 4 + j;
            let created = &trial["created"];
            let updated = &trial["updated"];
            let dep = dependencies(deployment, groups, &[record])?;
            for (action, parent, index, mut tx) in [
                ("created", deployment, slot, creation(&hashes, deployment, groups, slot, time)?),
                ("updated", created, 0, issue(created, &dep[1], &hashes[record])?),
                ("advanced", updated, 0, next(updated)?),
            ] {
                let receipt = &trial[action];
                tx["witnesses"][0] = receipt["tx"]["witnesses"][0].clone();
                ensure!(receipt["tx"] == tx);
                verify_signature(receipt, 0, parent, index)?;
                let view = insert(&mut vm, &tx, receipt)?.into_view();
                let header = block(receipt, &view)?;
                ensure!(header.number() > height);
                height = header.number();
                let cycles = replay_groups(&vm, &name, receipt, &view)?;
                costs[&name][action] = json!(cycles);
                if action == "updated" {
                    ensure!(tx["outputs_data"][2] == tx["outputs_data"][1]);
                    costs[&name]["issue"] = measure(&vm, &view, &cycles, [time[0], time[1], record], &code)?;
                } else {
                    ensure!(cycles.len() == 3);
                }
            }
            let live = &trial["live_record"];
            let content = &updated["tx"]["outputs_data"][2];
            ensure!(live["output"] == updated["tx"]["outputs"][2] && live["data"]["content"] == *content);
            ensure!(live["data"]["hash"] == ckb_hash_hex(&decode_hex(content.as_str().context("record data")?)?));
            controls(&vm, trial, [&hashes[time[0]], &hashes[time[1]], &hashes[record]])?;
        }
    }
    let output = json!({"signed_sha256":sha256_hex(&file),"programs":inventory,"trials":costs});
    fs::write(root.join("target/checkpoint/costs.json"), serde_json::to_string_pretty(&output)? + "\n")?;
    Ok(())
}

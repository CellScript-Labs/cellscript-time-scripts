// SPDX-License-Identifier: MIT
//! Issue one immutable record while advancing the time pair, then advance without it.
use super::*;

pub(super) fn programs(root: &Path) -> Result<[Vec<u8>; 6]> {
    let files = [
        "target/oracle/index-state-type",
        "target/oracle/info-type",
        "target/checkpoint/index-state-type.elf",
        "target/checkpoint/info-type.elf",
        "target/oracle/unique-type",
        "target/checkpoint/unique.elf",
    ];
    let mut code = [const { Vec::new() }; 6];
    let pins: [String; 6] = serde_json::from_slice(&fs::read(root.join("research/checkpoint/hashes.json"))?)?;
    for (i, file) in files.iter().enumerate() {
        code[i] = fs::read(root.join(file))?;
        ensure!(sha256_hex(&code[i]) == pins[i], "wrong hash: {file}");
    }
    Ok(code)
}

fn identity(tx: &Value, index: u64) -> Result<String> {
    let first: packed::CellInput = serde_json::from_value::<ckb_jsonrpc_types::CellInput>(tx["inputs"][0].clone())?.into();
    Ok(hex0x(&ckb_hash(&[first.as_slice(), &index.to_le_bytes()].concat())[..20]))
}

pub(super) fn issue(created: &Value, dep: &Value, hash: &str) -> Result<Value> {
    let mut tx = advance(created)?;
    tx["outputs"][0]["capacity"] = json!(format!("0x{:x}", 149 * SHANNONS));
    let mut record = output(150 * SHANNONS, &tx["outputs"][0]["lock"]);
    record["type"] = json!({"code_hash":hash,"hash_type":"data2","args":identity(&tx,2)?});
    tx["outputs"].as_array_mut().unwrap().push(record);
    let data = tx["outputs_data"][1].clone();
    tx["outputs_data"].as_array_mut().unwrap().push(data);
    tx["cell_deps"].as_array_mut().unwrap().push(dep.clone());
    Ok(tx)
}

pub(super) fn next(updated: &Value) -> Result<Value> {
    let mut tx = advance(updated)?;
    tx["outputs"].as_array_mut().unwrap().truncate(2);
    tx["cell_deps"].as_array_mut().unwrap().truncate(3);
    tx["inputs"][1]["since"] = json!("0x3");
    tx["outputs"][0]["capacity"] = json!(format!("0x{:x}", 148 * SHANNONS));
    tx["outputs_data"] = json!(["0x010c", "0x010000000000000003"]);
    Ok(tx)
}

pub(super) fn consume(updated: &Value) -> Result<Value> {
    let tx = &updated["tx"];
    transaction(
        &[input(updated, 2)],
        vec![output(149 * SHANNONS, &tx["outputs"][2]["lock"])],
        vec!["0x".into()],
        vec![tx["cell_deps"][0].clone(), tx["cell_deps"][3].clone()],
        vec!["0x".into(), EXTRA.into()],
        vec![],
    )
}

pub(super) fn run(net: &mut CkbDevnet, genesis: &Value) -> Result<Value> {
    let code = programs(Path::new("."))?;
    let hashes = code.each_ref().map(|v| ckb_hash_hex(v));
    let base = &genesis["transactions"][0];
    let cellbase = base["hash"].as_str().context("cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("dep group")?;
    ensure!(ckb_hash_hex(&decode_hex(base["outputs_data"][1].as_str().context("secp")?)?) == SECP);
    let (key, wallet) = user()?;
    let mut deployment = deploy(net, cellbase, &code, &wallet, 8)?;
    let mut rows = json!({});
    for (i, (mode, time)) in MODES.into_iter().enumerate() {
        for (j, kind) in ["rust", "native"].iter().enumerate() {
            let name = format!("{mode}_{kind}_record");
            let record = 4 + j;
            let mut tx = creation(&hashes, &deployment, groups, 6 + 2 * i + j, time)?;
            sign(&mut tx, &key)?;
            let created = commit(net, &tx, &format!("{name} create"))?;
            let dep = dependencies(&deployment, groups, &[record])?;
            let mut tx = issue(&created, &dep[1], &hashes[record])?;
            sign(&mut tx, &key)?;
            let mut denied = vec![];
            let mut bad = tx.clone();
            bad["outputs"][2]["type"]["args"] = json!(identity(&tx, 1)?);
            sign(&mut bad, &key)?;
            denied.push(reject(net, &bad, "wrong record index", "Outputs[2].Type", &hashes[record], 6)?);
            let mut bad = tx.clone();
            bad["outputs_data"][1] = json!("0x010000000000000002");
            sign(&mut bad, &key)?;
            denied.push(reject(net, &bad, "wrong info slot", "Inputs[1].Type", &hashes[time[1]], 9)?);
            let mut bad = tx.clone();
            bad["inputs"][1]["since"] = json!("0x1");
            sign(&mut bad, &key)?;
            denied.push(reject(net, &bad, "wrong since", "Inputs[1].Type", &hashes[time[1]], 12)?);
            let mut bad = tx.clone();
            bad["outputs_data"] = json!(["0x010c", "0x010000000000000002", "0x010000000000000002"]);
            sign(&mut bad, &key)?;
            denied.push(reject(net, &bad, "wrong successor", "Inputs[0].Type", &hashes[time[0]], 10)?);
            for (slot, value, label) in
                [(2, "0xcbff007f", "changed extra witness"), (1, "0x00", "changed group continuation")]
            {
                let mut bad = tx.clone();
                bad["witnesses"][slot] = json!(value);
                denied.push(reject(net, &bad, label, "Inputs[0].Lock", SECP, -31)?);
            }
            // Both protocols allow arbitrary record data. Never broadcast this counterexample.
            let mut other = tx.clone();
            other["outputs_data"][2] = json!("0x000000000000000003");
            sign(&mut other, &key)?;
            let dry = net.dry_run(&other)?;
            ensure!(dry["cycles"].is_string());
            let updated = commit(net, &tx, &format!("{name} issue"))?;
            let mut bad = consume(&updated)?;
            sign(&mut bad, &key)?;
            denied.push(reject(net, &bad, "consume record", "Inputs[0].Type", &hashes[record], 4)?);
            let mut next_tx = next(&updated)?;
            sign(&mut next_tx, &key)?;
            let advanced = commit(net, &next_tx, &format!("{name} advance"))?;
            let live = net.wait_live_cell(committed_transaction_hash(&updated)?, 2)?;
            ensure!(live["cell"]["output"] == tx["outputs"][2] && live["cell"]["data"]["content"] == tx["outputs_data"][2]);
            rows[name] = json!({"created":created,"updated":updated,"advanced":advanced,"rejections":denied,
                "unbound":{"tx":other,"cycles":dry["cycles"]},"live_record":live["cell"]});
        }
    }
    for (i, elf) in code.iter().enumerate() {
        deployment["tx"]["outputs_data"][i] = json!({"sha256":sha256_hex(elf)});
    }
    Ok(json!({"deployment":deployment,"genesis_cellbase":cellbase,"genesis_dep_groups":groups,"trials":rows}))
}

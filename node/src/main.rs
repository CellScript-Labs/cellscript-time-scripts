// SPDX-License-Identifier: MIT
//! Isolated local CKB transactions. Shared signing and node helpers adapted
//! from the MIT CellScript iCKB research harness, see NOTICE.md.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};

fn user() -> Result<(SecretKey, Value)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    let key = SecretKey::from_byte_array(&bytes)?;
    let pk = key.public_key(&Secp256k1::new()).serialize();
    let lock = json!({"code_hash":SECP,"hash_type":"data","args":hex0x(&ckb_hash(&pk)[..20])});
    Ok((key, lock))
}

fn witness(signature: &[u8]) -> Vec<u8> {
    packed::WitnessArgs::new_builder().lock(Some(Bytes::copy_from_slice(signature)).pack()).build().as_slice().to_vec()
}

fn output(capacity: u64, lock: &Value) -> Value {
    json!({"capacity":format!("0x{capacity:x}"), "lock":lock,"type":null})
}

fn input(tx: &Value, index: u64) -> Value {
    json!({"tx_hash":tx["tx_hash"],"index":index})
}

fn build(inputs: &[Value], outputs: Vec<Value>, deps: Vec<Value>) -> Result<Value> {
    let data = vec!["0x".into(); outputs.len()];
    transaction(inputs, outputs, data, deps, vec!["0x".into(); inputs.len()], vec![])
}

fn commit(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let dry = net.dry_run(tx).with_context(|| format!("dry run {label}"))?;
    ensure!(dry["cycles"].is_string(), "missing cycles {dry}");
    net.wait_tx_pool_tip(label)?;
    let hash = net.rpc("send_transaction", vec![tx.clone()]).with_context(|| format!("submit {label}"))?;
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(hash == hex0x(packed.calc_tx_hash().as_slice()), "transaction hash mismatch");
    for _ in 0..80 {
        let status = net.rpc("get_transaction", vec![hash.clone()])?;
        let state = &status["tx_status"];
        ensure!(state["status"] != "rejected", "{label}: {state}");
        if state["status"] == "committed" {
            net.wait_tx_pool_tip(label)?;
            ensure!(status["transaction"]["witnesses"] == tx["witnesses"], "committed witnesses differ");
            let hash = hash.as_str().context("transaction hash")?;
            for (i, expected) in tx["outputs"].as_array().context("outputs")?.iter().enumerate() {
                let live = net.wait_live_cell(hash, i as u64)?;
                ensure!(live["cell"]["output"] == *expected);
                ensure!(live["cell"]["data"]["content"] == tx["outputs_data"][i]);
            }
            for inp in tx["inputs"].as_array().context("inputs")? {
                let prev = net.rpc("get_live_cell", vec![inp["previous_output"].clone(), json!(false)])?;
                ensure!(prev["status"] != "live");
            }
            eprintln!("{label}: {hash} {}", dry["cycles"]);
            let block = net.get_block(state["block_hash"].as_str().context("block hash")?)?;
            let txs = block["transactions"].as_array().context("transactions")?;
            ensure!(txs.len() == 2 && txs[1]["hash"] == hash);
            return Ok(json!({"tx_hash":hash, "status":state, "cycles":dry["cycles"], "tx":tx,
                "header":block["header"],"cellbase":txs[0]}));
        }
        net.rpc("generate_block", vec![])?;
        thread::sleep(Duration::from_millis(60));
    }
    bail!("{label} did not commit")
}

const SECP: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";
fn deploy(net: &mut CkbDevnet, base: &str, code: &[Vec<u8>], wallet: &Value, funded: usize) -> Result<Value> {
    let always = always_success_lock("0x");
    let caps: Vec<_> = code.iter().map(|v| (v.len() as u64 + 100) * SHANNONS).collect();
    let need = caps.iter().sum::<u64>() + funded as u64 * FUND;
    let funding = net.collect_spendable(need + 1000 * SHANNONS)?;
    let mut outputs: Vec<_> = caps.into_iter().map(|cap| output(cap, &always)).collect();
    outputs.extend(vec![output(FUND, wallet); funded]);
    outputs.push(output(funding["total_capacity"].as_u64().context("funding")? - need, &always));
    let mut tx = build(funding_cells(&funding), outputs, vec![always_success_dep(base)])?;
    for (i, bytes) in code.iter().enumerate() {
        tx["outputs_data"][i] = json!(hex0x(bytes));
    }
    commit(net, &tx, "deploy programs and fund wallet inputs")
}
fn dependencies(deploy: &Value, groups: &str, programs: &[usize]) -> Result<Vec<Value>> {
    let mut deps = vec![json!({"dep_type":"dep_group","out_point":out_point(groups,0)})];
    for i in programs {
        deps.push(json!({"dep_type":"code","out_point":out_point(committed_transaction_hash(deploy)?,*i as u64)}));
    }
    Ok(deps)
}

fn reject(net: &CkbDevnet, tx: &Value, label: &str, source: &str, code: &str, exit: i64) -> Result<Value> {
    let mut record = net.dry_run_rejects(tx, label, Some(source), Some(code), Some(exit))?;
    record["tx"] = tx.clone();
    record["expected_exit"] = json!(exit);
    Ok(record)
}
const FUND: u64 = 601 * SHANNONS;
const MODES: [(&str, [usize; 2]); 4] =
    [("rust", [0, 1]), ("cellscript", [2, 3]), ("original_index", [0, 3]), ("original_info", [2, 1])];
const EXTRA: &str = "0xcbff007e";

fn binaries(root: &Path) -> Result<[Vec<u8>; 4]> {
    let dir = "target/artifacts";
    let code = [
        fs::read(root.join("target/oracle/index-state-type"))?,
        fs::read(root.join("target/oracle/info-type"))?,
        fs::read(root.join(dir).join("index-state-type.elf"))?,
        fs::read(root.join(dir).join("info-type.elf"))?,
    ];
    let pin = "docs/hashes.json";
    let expected: Vec<String> = serde_json::from_slice(&fs::read(root.join(pin))?)?;
    ensure!(code.each_ref().map(|elf| sha256_hex(elf)).as_slice() == expected);
    Ok(code)
}

fn sign(tx: &mut Value, key: &SecretKey) -> Result<()> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let tx_view: packed::Transaction = rpc.into();
    let count = tx_view.raw().inputs().len();
    ensure!((1..=2).contains(&count) && tx_view.witnesses().len() == count + 1);
    // One same-owner group, followed by one external opaque witness.
    let mut preimage = tx_view.calc_tx_hash().as_slice().to_vec();
    for (i, w) in tx_view.witnesses().into_iter().enumerate() {
        let field = if i == 0 { witness(&[0; 65]) } else { w.raw_data().to_vec() };
        preimage.extend((field.len() as u64).to_le_bytes());
        preimage.extend(field);
    }
    let message = Message::from_digest(ckb_hash(&preimage));
    let (id, sig) = Secp256k1::new().sign_ecdsa_recoverable(&message, key).serialize_compact();
    let mut raw = sig.to_vec();
    raw.push(i32::from(id) as u8);
    tx["witnesses"][0] = json!(hex0x(&witness(&raw)));
    Ok(())
}

fn creation(hashes: &[String], deployment: &Value, groups: &str, slot: usize, programs: [usize; 2]) -> Result<Value> {
    let point: packed::OutPoint = serde_json::from_value::<ckb_jsonrpc_types::OutPoint>(out_point(
        committed_transaction_hash(deployment)?,
        slot as u64,
    ))?
    .into();
    let args = hex0x(point.as_slice());
    let owner = &deployment["tx"]["outputs"][slot]["lock"];
    let outputs = programs.map(|i| {
        let mut o = output(300 * SHANNONS, owner);
        o["type"] = json!({"code_hash":hashes[i],"hash_type":"data2","args":args});
        o
    });
    transaction(
        &[input(deployment, slot as u64)],
        outputs.to_vec(),
        vec!["0x0b0c".into(), "0x0b0000000000000001".into()],
        dependencies(deployment, groups, &programs)?,
        vec!["0x".into(), EXTRA.into()],
        vec![],
    )
}

fn advance(parent: &Value) -> Result<Value> {
    let mut tx = parent["tx"].clone();
    tx["inputs"] = json!([{"previous_output":out_point(committed_transaction_hash(parent)?,0),"since":"0x0"},
        {"previous_output":out_point(committed_transaction_hash(parent)?,1),"since":"0x2"}]);
    tx["outputs"][0]["capacity"] = json!(format!("0x{:x}", 299 * SHANNONS));
    tx["outputs_data"] = json!(["0x000c", "0x000000000000000002"]);
    tx["witnesses"] = json!(["0x", "0x", EXTRA]);
    Ok(tx)
}

fn run(net: &mut CkbDevnet, genesis: &Value, code: &[Vec<u8>; 4]) -> Result<Value> {
    let base = &genesis["transactions"][0];
    let cellbase = base["hash"].as_str().context("cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("dep group")?;
    ensure!(ckb_hash_hex(&decode_hex(base["outputs_data"][1].as_str().context("secp")?)?) == SECP);
    let (key, wallet) = user()?;
    let mut deployment = deploy(net, cellbase, code, &wallet, 4)?;
    let hashes = code.each_ref().map(|v| ckb_hash_hex(v));
    let mut rows = json!({});
    for (offset, (name, programs)) in MODES.into_iter().enumerate() {
        let mut tx = creation(&hashes, &deployment, groups, 4 + offset, programs)?;
        let mut denied = vec![reject(net, &tx, "missing signature", "Inputs[0].Lock", SECP, -2)?];
        sign(&mut tx, &key)?;
        let mut changed = tx.clone();
        changed["witnesses"][1] = json!("0xcbff007f");
        denied.push(reject(net, &changed, "changed extra witness", "Inputs[0].Lock", SECP, -31)?);
        let created = commit(net, &tx, &format!("{name} create"))?;
        let mut update = advance(&created)?;
        let mut bad = update.clone();
        bad["outputs_data"][1] = json!("0x010000000000000002");
        sign(&mut bad, &key)?;
        denied.push(reject(net, &bad, "wrong info slot", "Inputs[1].Type", &hashes[programs[1]], 9)?);
        let mut bad = update.clone();
        bad["inputs"][1]["since"] = json!("0x1");
        sign(&mut bad, &key)?;
        denied.push(reject(net, &bad, "wrong since", "Inputs[1].Type", &hashes[programs[1]], 12)?);
        let mut bad = update.clone();
        bad["outputs_data"] = json!(["0x010c", "0x010000000000000002"]);
        sign(&mut bad, &key)?;
        denied.push(reject(net, &bad, "wrong successor", "Inputs[0].Type", &hashes[programs[0]], 10)?);
        sign(&mut update, &key)?;
        let mut bad = update.clone();
        bad["witnesses"][1] = json!("0x00");
        denied.push(reject(net, &bad, "changed group continuation", "Inputs[0].Lock", SECP, -31)?);
        let updated = commit(net, &update, &format!("{name} advance"))?;
        rows[name] = json!({"created":created,"updated":updated,"rejections":denied});
    }
    for (i, elf) in code.iter().enumerate() {
        deployment["tx"]["outputs_data"][i] = json!({"sha256":sha256_hex(elf)});
    }
    Ok(json!({"deployment":deployment,"genesis_cellbase":cellbase,"genesis_dep_groups":groups,"trials":rows}))
}
mod checkpoint;
fn main() -> Result<()> {
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = String::from_utf8(Command::new(&binary).arg("--version").output()?.stdout)?;
    let pin = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &pin[..7])), "wrong version");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let checkpoint = std::env::args().nth(1).as_deref() == Some("--checkpoint");
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let network = json!({"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]});
    let run =
        if checkpoint { checkpoint::run(&mut net, &genesis)? } else { run(&mut net, &genesis, &binaries(Path::new("."))?)? };
    let report = json!({"ckb":version.trim(),"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),"network":network,"run":run});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod receipts;

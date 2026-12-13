// SPDX-License-Identifier: MIT
use super::*;

const ROOTS: [&str; 3] = [TYPES[0], TYPES[1], "unique"];

// Additional client condition on a resolved, validated update with known roles.
fn matches_info(tx: &Value) -> bool {
    let Some(data) = tx["outputs_data"].as_array() else { return false };
    data.len() == 3
        && data[1].as_str().is_some_and(|s| s.len() == 20 && s.starts_with("0x") && hex::decode(&s[2..]).is_ok())
        && data[1] == data[2]
}

pub(super) fn run() {
    let source = std::env::args().nth(2).expect("build or signed file");
    let build = source == "build";
    let input = fs::read(if build { "docs/signed.json" } else { &source }).unwrap();
    let record: Value = serde_json::from_slice(&input).unwrap();
    let network = &record["network"];
    let work = Path::new("target/checkpoint");
    let artifacts =
        [prepare(work, ROOTS[0], 2, network), prepare(work, ROOTS[1], 3, network), prepare(work, ROOTS[2], 5, network)];
    let hashes: Value = serde_json::from_slice(&fs::read("research/checkpoint/hashes.json").unwrap()).unwrap();
    let elfs = [
        "target/oracle/index-state-type",
        "target/oracle/info-type",
        "target/checkpoint/index-state-type.elf",
        "target/checkpoint/info-type.elf",
        "target/oracle/unique-type",
        "target/checkpoint/unique.elf",
    ]
    .map(|path| fs::read(path).unwrap());
    for (i, elf) in elfs.iter().enumerate() {
        assert_eq!(hashes[i], sha(elf));
    }
    if build {
        return;
    }
    let mut saved = record["run"].clone();
    // A dry run has no block receipt. Compute its raw hash solely for reconstruction.
    for trial in saved["trials"].as_object_mut().unwrap().values_mut() {
        let proposal = &mut trial["unbound"];
        assert!(proposal.get("status").is_none() && proposal.get("tx_hash").is_none());
        proposal["tx_hash"] = json!(bytes(unpack(&proposal["tx"]).calc_tx_hash().as_slice()));
    }
    let mut deployment = saved["deployment"]["tx"].clone();
    for (i, elf) in elfs.iter().enumerate() {
        assert_eq!(deployment["outputs_data"][i], json!({"sha256":sha(elf)}));
        deployment["outputs_data"][i] = json!(bytes(elf));
    }
    assert_eq!(saved["deployment"]["tx_hash"], bytes(unpack(&deployment).calc_tx_hash().as_slice()));
    let mut steps = vec![];
    for (i, (mode, time)) in MODES.into_iter().enumerate() {
        for (j, kind) in ["rust", "native"].iter().enumerate() {
            let name = format!("{mode}_{kind}_record");
            let trial = &saved["trials"][&name];
            let tx = &trial["updated"]["tx"];
            let other = &trial["unbound"]["tx"];
            assert!(matches_info(tx));
            assert!(!matches_info(other));
            let mut normalized = other.clone();
            normalized["outputs_data"][2] = tx["outputs_data"][2].clone();
            normalized["witnesses"][0] = tx["witnesses"][0].clone();
            assert_eq!(&normalized, tx);
            let id = cellscript::ckb_blake2b256(
                &[unpack(tx).raw().inputs().get(0).unwrap().as_slice(), &2u64.to_le_bytes()].concat(),
            );
            assert_eq!(tx["outputs"][2]["type"]["args"], bytes(&id[..20]));
            let review = Review {
                work,
                network,
                saved: &saved,
                artifacts: &artifacts,
                name: &name,
                slot: 6 + 2 * i + j,
                programs: &[time[0], time[1], 4 + j],
                types: &ROOTS,
                code: &deployment["outputs_data"],
            };
            let mut step = review.step("updated", Some(&trial["rejections"][5]));
            let different = review.step("unbound", None);
            assert_ne!(different["tx_hash"], step["tx_hash"]);
            for mode in ["developer", "architect"] {
                assert_eq!(step[mode]["admitted"], different[mode]["admitted"]);
            }
            step["different_height_proposal"] = different;
            step["client_check"] =
                json!({"matching":true,"different_height":false,"different_signed_sha256":sha(unpack(other).as_slice())});
            steps.push(step);
        }
    }
    write(
        &work.join("evidence.json"),
        &json!({"compiler":include_str!("../compiler.rev").trim(),"sdk":include_str!("../sdk.rev").trim(),"signed_sha256":sha(&input),"programs":artifacts,"steps":steps}),
    );
}

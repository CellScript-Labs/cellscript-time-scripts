// SPDX-License-Identifier: MIT
//! Rebuild signed time-index transactions with Recipe and both ProtocolBundle checkers.
//! Based on the MIT iCKB admission study, see NOTICE.md.
use cellscript::{
    package::frozen_interface::{EntrySelection, compile_module, compile_ordinary_module},
    protocol_bundle::{
        check_compiled_protocol_bundle_file, check_protocol_bundle_file,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::{materialize_compiled_protocol_bundle_report, materialize_protocol_bundle_report};
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn hash(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(cellscript::ckb_blake2b256(bytes)))
}
fn decode(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
fn number(x: &Value) -> u64 {
    u64::from_str_radix(x.as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap()
}
fn point(x: &Value) -> Value {
    json!({"index":number(&x["index"]),"tx_hash":x["tx_hash"]})
}
fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_string_pretty(data).unwrap() + "\n").unwrap()
}

fn cell(tx: &Value, i: usize) -> Value {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput = serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone()).unwrap().into();
    let commitment = hash(&[packed.as_slice(), &decode(data)].concat());
    json!({"cell_commitment":commitment,"capacity":number(&out["capacity"]),"lock":out["lock"],"type":out["type"],"data":data})
}
fn bytes(v: &[u8]) -> String {
    format!("0x{}", hex::encode(v))
}
fn sha(v: &[u8]) -> String {
    bytes(&Sha256::digest(v))
}
fn unpack(tx: &Value) -> packed::Transaction {
    serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone()).unwrap().into()
}
fn script_hash(script: &Value) -> String {
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(script.clone()).unwrap().into();
    bytes(script.calc_script_hash().as_slice())
}

const TYPES: [&str; 2] = ["index-state-type", "info-type"];
const MODES: [(&str, [usize; 2]); 4] =
    [("rust", [0, 1]), ("cellscript", [2, 3]), ("original_index", [0, 3]), ("original_info", [2, 1])];

fn prepare(work: &Path, name: &str, index: usize, network: &Value) -> Value {
    let package = work.join(name);
    let (manifest, source) = if name == "unique" {
        let dir = Path::new("research/checkpoint/unique");
        (dir.to_owned(), dir.join("main.cell"))
    } else {
        (Path::new("research/admission").join(name), format!("src/{name}.cell").into())
    };
    fs::create_dir_all(package.join("src")).unwrap();
    fs::copy(&source, package.join("src/main.cell")).unwrap();
    fs::copy("src/checked.cell", package.join("src/checked.cell")).unwrap();
    for f in ["Cell.toml", "Cell.lock"] {
        fs::copy(manifest.join(f), package.join(f)).unwrap();
    }
    let canonical = package.canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&canonical).unwrap();
    let entry = EntrySelection::Action("verify".into());
    let module = compile_ordinary_module(root, "dev", Default::default(), entry.clone()).unwrap();
    let independent = compile_module(root, "dev", Default::default(), entry).unwrap();
    let [elf, metadata, record, map] = independent.bundle();
    assert_eq!(module.artifact(), elf);
    let (chain, genesis) = module.deployment_network();
    assert_eq!(*network, json!({"chain_id":chain,"genesis_hash":genesis}));
    let meta = module.metadata();
    assert_eq!(cellscript::proof_plan::soundness::check_metadata(meta, true).issue_count, 0);
    assert_eq!(meta.target_profile.minimum_vm_version, 2);
    assert_eq!(meta.target_profile.deployment_hash_types, ["data2"]);
    let action = &meta.actions[0];
    assert!(action.params.is_empty() && action.name == "verify");
    let dir = work.join(format!("{name}-files"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(work.join(format!("{name}.elf")), elf).unwrap();
    fs::write(dir.join("metadata.json"), metadata).unwrap();
    fs::write(dir.join("record.json"), record).unwrap();
    fs::write(dir.join("map.json"), map).unwrap();
    write(&dir.join("ordinary.json"), &serde_json::to_value(meta).unwrap());
    let mut per_mode = json!({});
    for (mode, file) in [("developer", "ordinary.json"), ("architect", "metadata.json")] {
        let sdk = format!("{mode}-sdk");
        let status = Command::new(std::env::var("SDK_CLI").unwrap())
            .current_dir(&dir)
            .args(["gen-builder", "--metadata", file, "--target", "typescript", "--output", &sdk])
            .status()
            .unwrap();
        assert!(status.success());
        let mut descriptor = json!({"id":name,"package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
          "entry":{"kind":"action","name":"verify"},"script_role":"type",
          "files":{"artifact":format!("{name}.elf"),"metadata":format!("{name}-files/{file}"),
              "builder_manifest":format!("{name}-files/{sdk}/cellscript-builder-manifest.json")},
          "deployment":{"network":network,"artifact_hash":hex::encode(cellscript::ckb_blake2b256(elf)),"script":null,
            "code_cell_dep":{"out_point":{"tx_hash":null,"index":index},"dep_type":"code"}}});
        if mode == "developer" {
            descriptor["compiled_source"] = json!({"package":name,"environment":"dev"});
        } else {
            descriptor["files"]["lowering_record"] = json!(format!("{name}-files/record.json"));
            descriptor["files"]["source_map"] = json!(format!("{name}-files/map.json"));
        }
        per_mode[mode] = descriptor;
    }
    println!("{name} {} bytes {}", elf.len(), sha(elf));
    json!({"program":name,"elf_bytes":elf.len(),"elf_sha256":sha(elf),"source_sha256":sha(&fs::read(source).unwrap()),
        "proof_records":meta.runtime.proof_plan.len(),"effects":action.effects,"descriptors":per_mode})
}

mod checkpoint;
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--checkpoint") {
        return checkpoint::run();
    }
    let source = "docs/signed.json";
    let record: Value = serde_json::from_slice(&fs::read(source).unwrap()).unwrap();
    let network = &record["network"];
    let work = Path::new("target/admission-review");
    let artifacts = [prepare(work, TYPES[0], 2, network), prepare(work, TYPES[1], 3, network)];
    let mut hashes = vec![];
    for f in TYPES {
        hashes.push(sha(&fs::read(format!("target/oracle/{f}")).unwrap()));
    }
    for a in &artifacts {
        hashes.push(a["elf_sha256"].as_str().unwrap().into());
    }
    write(&work.join("hashes.json"), &json!(hashes));
    assert_eq!(json!(hashes), serde_json::from_slice::<Value>(&fs::read("docs/hashes.json").unwrap()).unwrap());
    for name in TYPES {
        assert_eq!(
            fs::read(work.join(format!("{name}.elf"))).unwrap(),
            fs::read(format!("target/artifacts/{name}.elf")).unwrap()
        );
    }
    let saved = &record["run"];
    let mut restored = saved["deployment"]["tx"].clone();
    for (i, f) in TYPES.into_iter().enumerate() {
        for (j, file) in [(i, format!("target/oracle/{f}")), (i + 2, format!("target/artifacts/{f}.elf"))] {
            let code = fs::read(file).unwrap();
            assert_eq!(restored["outputs_data"][j], json!({"sha256":sha(&code)}));
            restored["outputs_data"][j] = json!(bytes(&code));
        }
    }
    assert_eq!(saved["deployment"]["tx_hash"], bytes(unpack(&restored).calc_tx_hash().as_slice()));
    let mut steps = vec![];
    for (offset, (name, programs)) in MODES.into_iter().enumerate() {
        let input = Review {
            work,
            network,
            saved,
            artifacts: &artifacts,
            name,
            slot: 4 + offset,
            programs: &programs,
            types: &TYPES,
            code: &restored["outputs_data"],
        };
        for action in ["created", "updated"] {
            let stale = &saved["trials"][name]["rejections"][if action == "created" { 1 } else { 5 }];
            steps.push(input.step(action, Some(stale)));
        }
    }
    let evidence = json!({"compiler":include_str!("../compiler.rev").trim(),"sdk":include_str!("../sdk.rev").trim(),
        "checked_bytes_sha256":sha(&fs::read("src/checked.cell").unwrap()),"signed_sha256":sha(&fs::read(source).unwrap()),"programs":artifacts,"steps":steps});
    write(&work.join("evidence.json"), &evidence);
}

struct Review<'a> {
    work: &'a Path,
    network: &'a Value,
    saved: &'a Value,
    artifacts: &'a [Value],
    name: &'a str,
    slot: usize,
    programs: &'a [usize],
    types: &'a [&'a str],
    code: &'a Value,
}
impl Review<'_> {
    fn step(&self, action: &str, stale_slot: Option<&Value>) -> Value {
        let Self { work, network, saved, artifacts, name, slot, programs, types, code } = *self;
        let trial = &saved["trials"][name];
        let create = action == "created";
        let receipt = &trial[action];
        let parent = if create { &saved["deployment"] } else { &trial["created"] };
        let tx = &receipt["tx"];
        let packed = unpack(tx);
        let count = if create { 1 } else { 2 };
        assert_eq!(packed.raw().inputs().len(), count);
        assert_eq!(packed.raw().outputs().len(), programs.len());
        assert_eq!(receipt["tx_hash"], bytes(packed.calc_tx_hash().as_slice()));
        let inputs: Vec<_> = (0..count)
            .map(|i| {
                let index = if create { slot } else { i };
                let input = &tx["inputs"][i];
                let prev = point(&input["previous_output"]);
                assert_eq!(prev, json!({"tx_hash":parent["tx_hash"],"index":index}));
                let mut value = cell(&parent["tx"], index);
                value["out_point"] = prev;
                value["since"] = json!(number(&input["since"]));
                value
            })
            .collect();
        assert_eq!(types.len(), programs.len());
        let outputs: Vec<_> = (0..programs.len()).map(|i| cell(tx, i)).collect();
        let deps: Vec<_> = tx["cell_deps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| json!({"out_point":point(&d["out_point"]),"dep_type":d["dep_type"]}))
            .collect();
        let mut recipe = json!({"roots":types,"actions":{}});
        let mut roles = vec![];
        let mut claims = vec![];
        let mut active = vec![];
        let mut ins = std::collections::BTreeMap::new();
        let mut outs = std::collections::BTreeMap::new();
        for (i, program) in programs.iter().copied().enumerate() {
            let id = types[i];
            let selected = &outputs[i]["type"];
            assert_eq!(selected["code_hash"], hash(&decode(&code[program])));
            assert_eq!(selected["hash_type"], "data2");
            if !create && i < count {
                assert_eq!(inputs[i]["type"], *selected);
            }
            assert_eq!(
                deps[i + 1],
                json!({"out_point":{"tx_hash":saved["deployment"]["tx_hash"],"index":program},"dep_type":"code"})
            );
            let has_input = i < count;
            let mut action = json!({"outputs":["after"]});
            outs.insert(RecipeRole::new(id, "after"), outputs[i].clone());
            if has_input {
                action["inputs"] = json!(["before"]);
                ins.insert(RecipeRole::new(id, "before"), inputs[i].clone());
            }
            if artifacts[i]["elf_sha256"] == sha(&decode(&code[program])) {
                active.push(i);
                let (port, location) = if create || !has_input { ("after", "output") } else { ("before", "input") };
                action["entry"] = json!({"entry":{"kind":"action","name":"verify"},"location":location,"port":port,"script_role":"type","script":selected});
                for (loc, cells) in [("input", inputs.as_slice()), ("output", outputs.as_slice())] {
                    for (n, c) in cells.iter().enumerate() {
                        roles.push(json!({"artifact":id,"name":format!("{loc}-{n}"),"location":loc,"index":n,
                        "ownership":"shared-read","expected_lock":c["lock"],"expected_type":c["type"],"cell_commitment":c["cell_commitment"],"exact_capacity":c["capacity"]}));
                    }
                }
                claims.push(json!({"artifact":id,"name":id,"index":i+1,"cell_dep":deps[i+1]}));
            }
            recipe["actions"][id] = action;
        }
        let plan = serde_json::from_value::<Recipe>(recipe.clone()).unwrap().plan().unwrap();
        let inputs = plan.bind_inputs(ins).unwrap();
        let outputs = plan.bind_outputs(outs).unwrap();
        assert_eq!(packed.witnesses().len(), count + 1);
        let first = packed::WitnessArgs::from_slice(&packed.witnesses().get(0).unwrap().raw_data()).unwrap();
        assert!(first.input_type().is_none() && first.output_type().is_none());
        let sig = first.lock().to_opt().unwrap().raw_data();
        assert_eq!(sig.len(), 65);
        let mut slots = vec![json!({"lock":hash(&sig),"lock_bytes":bytes(&sig)})];
        let mut owners = vec![];
        // The transaction builder for the first executing native Type packs the other slots.
        // No Type consumes them. The external secp Lock signs both slots.
        for j in 1..=count {
            let content = decode(&tx["witnesses"][j]);
            let (label, expected) = if j == count { ("extra", vec![0xcb, 0xff, 0, 0x7e]) } else { ("continuation", vec![]) };
            assert_eq!(content, expected);
            let abi = hash(label.as_bytes());
            let digest = hash(&content);
            slots.push(json!({"raw":{"bytes":bytes(&content),"schema_hash":abi,"commitment":digest}}));
            if let Some(&packer) = active.first() {
                owners.push(
                    json!({"name":label,"artifact":types[packer],"field":"raw","index":j,"ownership":"exclusive-write",
                "abi":abi,"value_commitment":digest,"signing_domain":"secp256k1-blake160-sighash-all"}),
                );
            }
        }
        let mut input = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network,
        "transaction":{"version":0,"inputs":inputs,"outputs":outputs,"cell_deps":deps,"header_deps":[],"witnesses":slots,
            "fee_policy_hash":hash(b"exact-100000000"),"change_policy_hash":hash(b"exact-outputs")},
        "roles":roles,"cell_deps":claims,"witnesses":owners,"header_deps":[]});
        let mut out = json!({"deployment":name,"action":action,"recipe":recipe,"tx_hash":receipt["tx_hash"],"signed_sha256":sha(packed.as_slice()),
        "bytes":packed.as_slice().len(),"witness_lengths":packed.witnesses().into_iter().map(|w|w.raw_data().len()).collect::<Vec<_>>()});
        let mut reports = vec![];
        for mode in ["developer", "architect"] {
            let items: Vec<_> = active
                .iter()
                .map(|&i| {
                    let mut d = artifacts[i]["descriptors"][mode].clone();
                    d["deployment"]["script"] = tx["outputs"][i]["type"].clone();
                    d["deployment"]["code_cell_dep"]["out_point"]["tx_hash"] = saved["deployment"]["tx_hash"].clone();
                    d
                })
                .collect();
            input["artifacts"] = json!(items);
            let path = work.join(format!("{name}-{action}-{mode}.json"));
            write(&path, &input);
            let check = |p: &Path| {
                if mode == "developer" { check_compiled_protocol_bundle_file(p) } else { check_protocol_bundle_file(p) }
            };
            let result = check(&path);
            if active.is_empty() {
                let error = result.unwrap_err();
                assert!(error.message.contains("ProtocolBundle must contain between 1 and"), "{error:?}");
                out[mode] = json!({"admitted":false,"reason":error.message});
                continue;
            }
            let report = result.unwrap();
            assert_eq!(report.status, "ok", "{:?}", report.conflicts);
            for &i in &active {
                assert_eq!(report.evidence.metadata_transaction_validation[types[i]].status, "ok");
            }
            let probe = work.join("changed.json");
            for j in 1..=count {
                let mut changed = input.clone();
                changed["transaction"]["witnesses"][j]["raw"]["bytes"] = json!("0x00");
                write(&probe, &changed);
                assert!(check(&probe).unwrap_err().message.contains(&format!("witness[{j}].raw_bytes does not match")));
            }
            let mut changed = input.clone();
            changed["witnesses"] = json!([]);
            write(&probe, &changed);
            assert!(check(&probe).unwrap_err().message.contains("exactly one whole-slot writer"));
            if active.len() >= 2 {
                let mut collision = input.clone();
                for d in collision["cell_deps"].as_array_mut().unwrap() {
                    d["name"] = json!("program");
                }
                write(&probe, &collision);
                assert!(check(&probe).unwrap().conflicts.iter().any(|c| c.code == "PB203"));
            }
            // Rebinding both the payload and its commitment is a new proposal.
            // The VM checks the old signature against exactly these altered bytes.
            let mut changed = input.clone();
            if let Some(row) = stale_slot {
                let altered = &row["tx"]["witnesses"][1];
                let commitment = hash(&decode(altered));
                changed["transaction"]["witnesses"][1]["raw"]["bytes"] = altered.clone();
                changed["transaction"]["witnesses"][1]["raw"]["commitment"] = json!(commitment);
                changed["witnesses"][0]["value_commitment"] = json!(commitment);
                write(&probe, &changed);
                let rebound = check(&probe).unwrap();
                assert_eq!(rebound.status, "ok");
                assert_ne!(rebound.bundle_hash, report.bundle_hash);
                let msg = serde_json::to_vec(&rebound).unwrap();
                let (repacked, _) = if mode == "developer" {
                    materialize_compiled_protocol_bundle_report(&msg, &rebound.bundle_hash).unwrap()
                } else {
                    materialize_protocol_bundle_report(&msg).unwrap()
                };
                assert_eq!(repacked.data().as_slice(), unpack(&row["tx"]).as_slice());
                assert_eq!(repacked.hash(), packed.calc_tx_hash());
                assert_eq!(row["expected_exit"], -31);
                out["changed_signed_slot"] = json!({"bytes_sha256":sha(repacked.data().as_slice()),"same_raw_hash":true,
                "new_bundle":true,"lock_exit":-31,"admission":"structural"});
            }
            reports.push(report);
        }
        if active.is_empty() {
            return out;
        }
        let [dev, arch] = reports.as_slice() else { unreachable!() };
        plan.check_compiled_projection(&dev.bundle).unwrap();
        plan.check_bundle(&arch.bundle).unwrap();
        let d = serde_json::to_vec(dev).unwrap();
        let a = serde_json::to_vec(arch).unwrap();
        assert_ne!(dev.bundle_hash, arch.bundle_hash);
        assert!(materialize_protocol_bundle_report(&d).is_err());
        assert!(materialize_compiled_protocol_bundle_report(&d, &arch.bundle_hash).is_err());
        let (x, ordinary) = materialize_compiled_protocol_bundle_report(&d, &dev.bundle_hash).unwrap();
        let (y, independent) = materialize_protocol_bundle_report(&a).unwrap();
        assert_eq!(ordinary.script_groups, independent.script_groups);
        assert_eq!(ordinary.artifact_assurance, "compiled-source");
        assert_eq!(independent.artifact_assurance, "independent");
        for (mode, built, ev) in [("developer", x, ordinary), ("architect", y, independent)] {
            assert_eq!(built.data().as_slice(), packed.as_slice());
            assert_eq!(ev.raw_transaction_hash, receipt["tx_hash"]);
            assert_eq!(ev.network_chain_id, network["chain_id"]);
            assert_eq!(ev.network_genesis_hash, network["genesis_hash"]);
            assert_eq!(ev.fee_shannons, 100_000_000);
            assert_eq!(ev.script_groups.len(), active.len());
            for &i in &active {
                let expected = script_hash(&tx["outputs"][i]["type"]);
                let group = ev.script_groups.iter().find(|g| g.script_hash == expected).unwrap();
                assert_eq!(group.script_role, "type");
                assert_eq!(group.output_indexes.iter().map(|x| x.global_index as usize).collect::<Vec<_>>(), [i]);
                let before: Vec<_> = group.input_indexes.iter().map(|x| x.global_index as usize).collect();
                assert_eq!(before, if create || i >= count { vec![] } else { vec![i] });
            }
            out[mode] =
                json!({"admitted":true,"assurance":ev.artifact_assurance,"groups":ev.script_groups,"fee":ev.fee_shannons});
        }
        out
    }
}

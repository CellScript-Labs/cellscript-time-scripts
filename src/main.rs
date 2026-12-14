// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript::{CompileEntryScope, CompileOptions, ExecutableSurfacePolicy};
use cellscript_artifact_checker::{CheckerBudgets, check_bundle};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;

fn main() {
    let dir = Utf8Path::new("target/artifacts");
    fs::create_dir_all(dir).unwrap();
    let mut inventory = vec![];
    for name in ["index-state-type", "info-type"] {
        let src = format!("src/{name}.cell");
        let file = dir.join(format!("{name}.elf"));
        let options =
            CompileOptions { target: Some("riscv64-elf".into()), target_profile: Some("ckb".into()), ..Default::default() };
        let program = cellscript::compile_path_with_executable_surface_policy(
            src.as_str(),
            options,
            Some(CompileEntryScope::Action("verify".into())),
            ExecutableSurfacePolicy::DenyFailClosed,
        )
        .unwrap_or_else(|error| panic!("{src}: {error:?}"));
        program.validate().unwrap();
        program.write_to_path(&file).unwrap();
        let meta = program.default_metadata_path(&file);
        program.write_metadata_to_path(&meta).unwrap();
        let (record, map) = program.write_verified_artifact_sidecars(&file).unwrap().unwrap();
        let report = check_bundle(
            &fs::read(&file).unwrap(),
            &fs::read(meta).unwrap(),
            &fs::read(record).unwrap(),
            &fs::read(map).unwrap(),
            &CheckerBudgets::default(),
        )
        .unwrap();
        assert!(!report.semantic_equivalence_claimed);
        let strict = cellscript::proof_plan::soundness::check_metadata(&program.metadata, true);
        assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
        let plan = &program.metadata.runtime.proof_plan;
        assert!(
            !plan.is_empty() && plan.iter().all(|item| item.on_chain_checked && item.codegen_coverage_status == "covered")
        );
        let entry = &program.metadata.actions[0];
        assert_eq!(entry.name, "verify");
        let elf = &program.artifact_bytes;
        let digest = hex::encode(Sha256::digest(elf));
        println!("{name} {} bytes, {} check records, sha256 {digest}", elf.len(), plan.len());
        inventory.push(json!({"program":name,"elf_bytes":elf.len(),"elf_sha256":digest,"compiler":include_str!("../compiler.rev").trim(),
            "checked_bytes_sha256":hex::encode(Sha256::digest(include_bytes!("checked.cell"))),
           "source_sha256":hex::encode(Sha256::digest(fs::read(src).unwrap())),"plan_sha256":hex::encode(Sha256::digest(serde_json::to_vec(&plan).unwrap())),
           "records":plan.len(),"effects":entry.effects,"strict_issues":strict.issue_count,"checker_accepted":true,"semantic_equivalence_claimed":false}));
    }
    fs::write("target/inventory.json", serde_json::to_string_pretty(&inventory).unwrap() + "\n").unwrap();
}

// SPDX-License-Identifier: MIT
use cellscript::package::frozen_interface::{EntrySelection, compile_module, compile_ordinary_module};
use std::{fs, path::Path};

fn build(package: &Path, entry: EntrySelection, destination: &str) {
    let path = package.canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&path).unwrap();
    let module = compile_ordinary_module(root, "dev", Default::default(), entry.clone()).unwrap();
    let independent = compile_module(root, "dev", Default::default(), entry).unwrap();
    let [elf, _, _, _] = independent.bundle();
    assert_eq!(module.artifact(), elf);
    assert_eq!(cellscript::proof_plan::soundness::check_metadata(module.metadata(), true).issue_count, 0);
    fs::write(destination, elf).unwrap();
}

fn main() {
    for name in ["index-state-type", "info-type"] {
        let dir = Path::new("target/admission-review").join(name);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::copy(format!("src/{name}.cell"), dir.join("src/main.cell")).unwrap();
        for file in ["Cell.toml", "Cell.lock"] {
            fs::copy(Path::new("research/admission").join(name).join(file), dir.join(file)).unwrap();
        }
        build(&dir, EntrySelection::Action("verify".into()), &format!("target/artifacts/{name}.elf"));
    }
}

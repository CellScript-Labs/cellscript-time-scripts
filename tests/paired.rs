// SPDX-License-Identifier: MIT
//! Deterministic guest execution. The input Cells are fixtures, not node receipts.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;
use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{Capacity, ScriptHashType, TransactionBuilder, TransactionView},
        packed::{CellInput, CellOutput, OutPoint, Script},
        prelude::*,
    },
    context::Context,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs};

const BUDGET: u64 = 10_000_000;
const TIME: u64 = 1 << 62;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Plain,
    Unrelated,
    Index,
    Info,
}
use Role::*;

#[derive(Clone)]
struct Sample {
    name: String,
    args: Vec<u8>,
    inputs: Vec<(Role, Vec<u8>, u64)>,
    outputs: Vec<(Role, Vec<u8>)>,
    groups: Vec<(Role, i8)>,
    raw: bool,
}

fn prev(i: usize) -> OutPoint {
    OutPoint::new([0x36 + i as u8; 32].pack(), 0x8765_4321 + i as u32)
}
fn origin() -> Vec<u8> {
    prev(0).as_slice().to_vec()
}
fn height(slot: u8, number: u64) -> Vec<u8> {
    [&[slot][..], &number.to_be_bytes()].concat()
}
fn stamp(slot: u8, seconds: u32) -> Vec<u8> {
    [&[slot][..], &seconds.to_be_bytes()].concat()
}

fn examples() -> Vec<Sample> {
    let mut rows = vec![];
    let index = |name: &str, before: Option<Vec<u8>>, after: Vec<u8>, exit| {
        let mut inputs = vec![(Plain, vec![], 0)];
        if let Some(value) = before {
            inputs.push((Index, value, 0));
        }
        Sample {
            name: name.into(),
            args: origin(),
            inputs,
            outputs: vec![(Index, after)],
            groups: vec![(Index, exit)],
            raw: false,
        }
    };
    for slot in 0..12 {
        rows.push(index(&format!("advance-{slot}"), Some(vec![slot, 12]), vec![(slot + 1) % 12, 12], 0));
        rows.push(index(&format!("stale-{slot}"), Some(vec![slot, 12]), vec![slot, 12], 10));
    }
    for (name, output, code) in [
        ("create-first", vec![0, 12], 0),
        ("create-last", vec![11, 12], 0),
        ("empty", vec![], 7),
        ("one-byte", vec![0], 7),
        ("suffix", vec![0, 12, 0], 7),
        ("index-12", vec![12, 12], 9),
        ("slot-first", vec![255, 0], 9),
        ("wrong-count", vec![1, 13], 8),
    ] {
        rows.push(index(name, None, output, code))
    }
    for n in [0, 1, 31, 32, 33, 34, 35] {
        let mut c = index(&format!("origin-byte-{n}"), None, vec![0, 12], 5);
        c.args[n] ^= 1;
        rows.push(c)
    }
    for n in [0, 35, 37] {
        let mut c = index(&format!("origin-length-{n}"), None, vec![0, 12], 5);
        c.args.resize(n, 0);
        rows.push(c)
    }
    rows.push(index("bad-source-length", Some(vec![1]), vec![], 7));
    rows.push(index("bad-source-priority", Some(vec![12, 0]), vec![], 9));
    rows.push(index("bad-source-count", Some(vec![1, 0]), vec![255, 12], 8));
    let mut c = index("remove-index", Some(vec![0, 12]), vec![], 6);
    c.outputs[0].0 = Plain;
    rows.push(c);
    let mut c = index("update-with-short-args", Some(vec![11, 12]), vec![0, 12], 0);
    c.args.clear();
    rows.push(c);
    let mut c = index("second-group-output-unchecked", None, vec![0, 12], 0);
    c.outputs.push((Index, vec![255]));
    rows.push(c);

    let create = |name: &str, head, body: Vec<u8>, exit| Sample {
        name: name.into(),
        args: origin(),
        inputs: vec![(Plain, vec![], 0)],
        outputs: vec![(head, vec![4, 12]), (Info, body)],
        groups: vec![(Info, exit)],
        raw: false,
    };
    rows.push(create("unrelated-head", Unrelated, stamp(255, 0), 0));
    rows.push(create("missing-head-type", Plain, height(0, 0), 13));
    rows.push(create("different-head-args", Unrelated, height(0, 0), 5));
    rows.push(create("info-creation-length", Unrelated, vec![0; 8], 6));
    let mut c = create("info-first-output", Unrelated, height(12, u64::MAX), 0);
    c.outputs.remove(0);
    rows.push(c);
    let mut c = create("empty-common-args", Unrelated, stamp(0, 0), 0);
    c.args.clear();
    rows.push(c);
    let mut c = create("additional-info-output", Unrelated, stamp(0, 0), 0);
    c.outputs.push((Info, vec![0; 3]));
    rows.push(c);

    let update = |name: &str, before, after, since, exit| Sample {
        name: name.into(),
        args: origin(),
        inputs: vec![(Plain, vec![], 0), (Info, before, since)],
        outputs: vec![(Plain, vec![4, 12]), (Info, after)],
        groups: vec![(Info, exit)],
        raw: false,
    };
    for n in [1u32, 256, 65536, 0x80000000, u32::MAX] {
        rows.push(update(&format!("seconds-{n}"), stamp(2, n - 1), stamp(4, n), TIME + u64::from(n), 0));
    }
    for n in [1u64, 256, 65536, 1 << 32, 1 << 56, 1 << 63, u64::MAX] {
        rows.push(update(&format!("height-{n}"), height(4, n - 1), height(4, n), n, 0));
    }
    rows.push(update("timestamp-equal", stamp(2, 1), stamp(4, 1), TIME + 1, 10));
    rows.push(update("timestamp-before-since", stamp(2, 2), stamp(4, 1), 0, 10));
    rows.push(update("missing-timestamp-flag", stamp(2, 1), stamp(4, 2), 2, 12));
    rows.push(update("wrong-timestamp-unit", stamp(2, 1), stamp(4, 2), TIME + 2000, 12));
    rows.push(update("wrong-height-flag", height(3, 1), height(4, 2), TIME + 2, 12));
    rows.push(update("height-equal", height(3, 2), height(4, 2), 2, 11));
    rows.push(update("height-before-since", height(3, 3), height(4, 2), 1, 11));
    rows.push(update("index-before-height", height(3, 3), height(2, 2), 1, 9));
    rows.push(update("width-change", height(3, 1), stamp(4, 2), TIME + 2, 6));
    rows.push(update("empty-info", vec![], vec![], 0, 6));
    let mut c = update("head-before-info", vec![], vec![255], 0, 7);
    c.outputs[0].1.push(0);
    rows.push(c);
    let mut c = update("remove-info", height(3, 1), height(4, 2), 2, 8);
    c.outputs.pop();
    rows.push(c);
    let mut c = update("opaque-witness-vector", stamp(0, 1), stamp(4, 2), TIME + 2, 0);
    c.raw = true;
    rows.push(c);
    let mut c = create("joint-creation", Index, stamp(0, 0), 0);
    c.groups.insert(0, (Index, 0));
    rows.push(c);
    for (name, head, info, since, a, b) in [
        ("joint-advance", 4, 4, 2, 0, 0),
        ("joint-wrong-since", 4, 4, 1, 0, 12),
        ("joint-wrong-slot", 4, 3, 2, 0, 9),
        ("joint-wrong-index", 5, 5, 2, 10, 0),
        ("joint-both-stale", 3, 3, 1, 10, 11),
    ] {
        let mut c = update(name, height(3, 1), height(info, if name == "joint-both-stale" { 1 } else { 2 }), since, b);
        c.inputs[0] = (Index, vec![3, 12], 0);
        c.outputs[0] = (Index, vec![head, 12]);
        c.groups.insert(0, (Index, a));
        rows.push(c);
    }
    rows
}
fn digest(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}
struct Deployment {
    bytes: Bytes,
    name: &'static str,
    native: bool,
}
impl Deployment {
    fn new(name: &'static str, native: bool) -> Self {
        let path = if native { format!("target/artifacts/{name}.elf") } else { format!("target/oracle/{name}") };
        Self { bytes: fs::read(path).unwrap().into(), name, native }
    }
    fn inventory(&self) -> Value {
        let lock = Script::new_builder().args(Bytes::from(vec![0; 20]).pack()).build();
        let cell = CellOutput::new_builder().lock(lock).build();
        let capacity = cell.occupied_capacity(Capacity::bytes(self.bytes.len()).unwrap()).unwrap().as_u64();
        json!({"name":self.name,"native":self.native,"elf_bytes":self.bytes.len(),"sha256":digest(&self.bytes),"code_cell_shannons":capacity})
    }
}

fn group(ctx: &Context, tx: &TransactionView, ty: &Script, elf: &Deployment, code: i8) -> Value {
    let trace = cost_trace::measure(ctx, tx, ty, ScriptGroupType::Type, BUDGET);
    assert_eq!(trace.status, "measured", "{:?}", trace.unavailable_reason);
    let [vm] = trace.vms.as_slice() else { panic!("expected a single guest") };
    assert_eq!(vm.program_sha256, digest(&elf.bytes));
    assert_eq!(vm.vm_version, 2);
    assert_eq!(trace.exit_code, Some(code));
    assert_eq!(trace.authoritative_cycles, trace.stepped_cycles);
    json!({"group_cycles":trace.authoritative_cycles.unwrap(),"exit":code,
        "stack_bytes":vm.observed_stack_bytes,"touched_bytes":vm.touched_guest_page_bytes,
        "script_hash":hex::encode(ty.calc_script_hash().as_slice())})
}

fn run(sample: &Sample, index: &Deployment, info: &Deployment) -> Value {
    let mut ctx = Context::new_with_deterministic_rng();
    let success = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let type_id = ScriptHashType::Data2;
    let lock = ctx.build_script_with_hash_type(&success, type_id, Bytes::new()).unwrap();
    let mut bind = |program: &Deployment| {
        let point = ctx.deploy_cell(program.bytes.clone());
        ctx.build_script_with_hash_type(&point, type_id, sample.args.clone().into()).unwrap()
    };
    let a = bind(index);
    let b = bind(info);
    let mut other_args = sample.args.clone();
    if sample.name == "different-head-args" {
        other_args[35] ^= 1;
    }
    let other = ctx.build_script_with_hash_type(&success, type_id, other_args.into()).unwrap();
    let cell = |role, capacity: u64| {
        let ty = match role {
            Plain => None,
            Unrelated => Some(other.clone()),
            Index => Some(a.clone()),
            Info => Some(b.clone()),
        };
        CellOutput::new_builder().capacity(capacity).lock(lock.clone()).type_(ty.pack()).build()
    };
    let mut builder = TransactionBuilder::default();
    for (i, (role, data, since)) in sample.inputs.iter().enumerate() {
        let point = prev(i);
        ctx.create_cell_with_out_point(point.clone(), cell(*role, 1000 * 100_000_000), data.clone().into());
        builder = builder.input(CellInput::new_builder().previous_output(point).since(*since).build());
    }
    for (role, data) in &sample.outputs {
        builder = builder.output(cell(*role, 200 * 100_000_000)).output_data(Bytes::copy_from_slice(data).pack());
    }
    if sample.raw {
        for w in [vec![0xcb, 0xff], vec![], vec![0xb7; 4097]] {
            builder = builder.witness(Bytes::from(w).pack());
        }
    }
    let tx = ctx.complete_tx(builder.build());
    let whole = ctx.verify_tx(&tx, BUDGET);
    assert_eq!(
        whole.is_ok(),
        sample.groups.iter().all(|g| g.1 == 0),
        "{} {} {} {whole:?}",
        sample.name,
        index.native,
        info.native
    );
    let mut result = json!({"transaction_cycles":whole.ok(),"tx_bytes":tx.data().as_slice().len(),
        "tx_sha256":digest(tx.data().as_slice())});
    for &(role, code) in &sample.groups {
        let (name, ty, elf) = match role {
            Index => ("index", &a, index),
            Info => ("info", &b, info),
            _ => unreachable!(),
        };
        result[name] = group(&ctx, &tx, ty, elf, code);
    }
    result
}

#[test]
fn paired_state_transitions() {
    let index = [false, true].map(|n| Deployment::new("index-state-type", n));
    let info = [false, true].map(|n| Deployment::new("info-type", n));
    let mut pairs = vec![];
    let mut names = BTreeSet::new();
    for c in examples() {
        assert!(names.insert(c.name.clone()));
        eprintln!("{}", c.name);
        let mut row = json!({"case":c.name,"rust":run(&c,&index[0],&info[0]),"cellscript":run(&c,&index[1],&info[1])});
        assert_eq!(row["rust"]["tx_bytes"], row["cellscript"]["tx_bytes"]);
        if c.groups.len() == 2 {
            row["original_index"] = run(&c, &index[0], &info[1]);
            row["original_info"] = run(&c, &index[1], &info[0]);
        }
        pairs.push(row)
    }
    let evidence =
        json!({"artifacts":index.iter().chain(&info).map(Deployment::inventory).collect::<Vec<_>>(),"pairs":pairs});
    let bytes = serde_json::to_string_pretty(&evidence).unwrap() + "\n";
    fs::write("target/paired.json", &bytes).unwrap();
    let saved = fs::read_to_string("docs/paired.json").expect("reviewed pairs");
    assert!(bytes == saved, "paired evidence changed");
}

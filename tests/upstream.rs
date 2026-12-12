// SPDX-License-Identifier: MIT
// Current host adapter for the MIT-licensed upstream tests. See scripts/scenarios.sh.
use ckb_testtool::{
    ckb_error::Error,
    ckb_script::{ScriptError, TransactionScriptError},
    ckb_types::{bytes::Bytes, core::ScriptHashType},
};
fn deployment() -> ScriptHashType {
    ScriptHashType::Data2
}

#[derive(Default)]
struct Loader;
impl Loader {
    fn load_binary(&self, name: &str) -> Bytes {
        let path = match std::env::var("TIME_IMPLEMENTATION").as_deref() {
            Ok("rust") => format!("target/oracle/{name}"),
            Ok("native") | Err(std::env::VarError::NotPresent) => format!("target/artifacts/{name}.elf"),
            _ => panic!("unknown TIME_IMPLEMENTATION"),
        };
        std::fs::read(path).unwrap().into()
    }
}

fn failure(error: &Error) -> &TransactionScriptError {
    error.root_cause().downcast_ref().unwrap_or_else(|| panic!("not a script error {error:?}"))
}
fn matches_failure(actual: &TransactionScriptError, expected: &TransactionScriptError) -> bool {
    actual.originating_script() == expected.originating_script()
        && matches!((actual.script_error(),expected.script_error()),
          (ScriptError::ValidationFailure(_,a),ScriptError::ValidationFailure(_,b)) if a==b)
}
macro_rules! assert_error_eq {
    ($error:expr,$expected:expr $(,)?) => {{
        let actual = failure(&$error);
        let expected = $expected;
        assert!(matches_failure(actual, &expected), "actual {actual:?}, expected {expected:?}");
    }};
}
fn assert_type_script_error(error: Error, code: i8, index: usize) {
    let actual = failure(&error);
    let expected = ScriptError::ValidationFailure(String::new(), code);
    assert!(
        matches_failure(actual, &expected.clone().input_type_script(index))
            || matches_failure(actual, &expected.output_type_script(index)),
        "{actual:?}, expected {code} on Type #{index}"
    );
}

#[allow(clippy::all)]
mod index {
    include!("../target/scenarios/index_state_tests.rs");
}
#[allow(clippy::all)]
mod info {
    include!("../target/scenarios/info_tests.rs");
}

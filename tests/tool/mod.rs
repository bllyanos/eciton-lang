//! Which Eciton the tests start. `ci/run.py` also has them start `tests/as_built.py` in its place.

pub fn tool() -> String {
    std::env::var("ECITON_TOOL").unwrap_or(env!("CARGO_BIN_EXE_eciton").into())
}

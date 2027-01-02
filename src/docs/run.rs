//! Runs a piece of code from a text, in a process of its own: this program again, which gets the
//! code over stdin. A copy of the one that makes the pages would be slower, as that is large.

use crate::check::{self, Project};
use crate::compile;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

/// What this program is called with then. Nobody types it.
pub const PIECE: &str = "docs-piece";
const SECONDS: u32 = 10;

/// How the program ends, and what it prints, also to the error output if that is wanted.
pub fn apart(project: &Project, with_errors: bool) -> (i32, String) {
    let data = json!({ "root": project.root, "name": project.name, "main": project.main, "tests": project.tests, "open": project.open, "is_nowhere": project.assets.is_some() });
    let done = (|| {
        let mut child = Command::new(std::env::current_exe()?).arg(PIECE).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        child.stdin.take().unwrap().write_all(data.to_string().as_bytes())?;
        child.wait_with_output()
    })();
    match done {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
            if with_errors { text += &String::from_utf8_lossy(&out.stderr) }
            if out.status.code().is_none() { text += &format!("\nit was stopped, after at most {SECONDS} seconds") }
            (out.status.code().unwrap_or(1), text)
        }
        Err(why) => (1, format!("it cannot be run: {why}")),
    }
}

/// The other side: what the new process does.
pub fn piece() -> i32 {
    unsafe { libc::alarm(SECONDS) };
    let data: Value = std::io::read_to_string(std::io::stdin()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let project = Project {
        root: text(&data["root"]).into(),
        name: text(&data["name"]),
        main: data["main"].as_str().map(str::to_string),
        tests: data["tests"].as_array().into_iter().flatten().map(text).collect(),
        open: data["open"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), text(v))).collect(),
        shows: true,
        assets: data["is_nowhere"].as_bool().unwrap_or(false).then(super::snippets::samples),
        ..Project::default()
    };
    let program = match check::check(&project).map_err(|all| all[0].error.message.clone()).and_then(compile::lower) {
        Ok(tree) => compile::compile(tree, false),
        Err(why) => {
            println!("{why}");
            return 1;
        }
    };
    if program.main.is_some() { crate::start(&project, program, 1) } else { crate::test(program.tests, 1, false) }
}

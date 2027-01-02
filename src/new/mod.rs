//! `eciton new`: the first files of a project. They stand beside this one, for a project that is called
//! `app_name` and an Eciton 0.0.

use crate::packages::is_name;
use crate::{release, syntax};
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::Path;

const COMMON: &[(&str, &str)] = &[
    ("eciton.toml", include_str!("eciton.toml")), (".gitignore", include_str!("gitignore")), ("AGENTS.md", include_str!("AGENTS.md")),
    (".dockerignore", include_str!("dockerignore")), ("Dockerfile", include_str!("Dockerfile")),
];
const PLAIN: &[(&str, &str)] = &[
    ("src/main.etn", include_str!("plain/src/main.etn")), ("src/greetings.etn", include_str!("plain/src/greetings.etn")),
    ("tests/greetings_test.etn", include_str!("plain/tests/greetings_test.etn")),
];
const WEB: &[(&str, &str)] = &[
    ("src/main.etn", include_str!("web/src/main.etn")), ("src/web.etn", include_str!("web/src/web.etn")),
    ("tests/web_test.etn", include_str!("web/tests/web_test.etn")),
];

/// Makes a folder for a project, which is called like it.
pub fn run(path: &str, is_web: bool) -> Result<(), String> {
    let folder = Path::new(path);
    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if !is_name(name) {
        let better: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let hint = if is_name(&better) { format!(". `{better}` would do") } else { String::new() };
        return Err(format!("a project cannot be called `{name}`, as imports start with its name: it has small letters, digits and _, and starts with a letter{hint}"));
    }
    if crate::check::is_library(name) { return Err(format!("`{name}` is a module of Eciton itself, so a project needs another name")) }
    // Only a new folder, so nothing in there can be anybody's.
    if let Some(around) = folder.parent() { std::fs::create_dir_all(around).map_err(|e| format!("cannot make {}: {e}", around.display()))? }
    std::fs::create_dir(folder).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => format!("{path} is there already, and Eciton writes over nothing. Give another name"),
        _ => format!("cannot make {path}: {e}"),
    })?;
    let (a, b) = release::own().line();
    let version = format!("{a}.{b}");
    for (file, text) in COMMON.iter().chain(if is_web { WEB } else { PLAIN }) {
        let text = text.replace("app_name", name).replace("eciton:0.0", &format!("eciton:{version}")).replace("eciton = \"0.0\"", &format!("eciton = \"{version}\"")).replace("Eciton 0.0", &format!("Eciton {version}"));
        // The order of the imports depends on the name.
        let text = if file.ends_with(".etn") { syntax::format(syntax::keep(text)).map_err(|e| e.message)? } else { text };
        let at = folder.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).and_then(|()| File::create_new(&at)?.write_all(text.as_bytes())).map_err(|e| format!("cannot write {}: {e}", at.display()))?;
    }
    println!("{path} is ready:\n\n  cd {path}\n  eciton test\n  eciton run{}", if is_web { " --watch      # http://localhost:8080" } else { "" });
    Ok(())
}

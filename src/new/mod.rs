//! `amerta new`: the first files of a project. They stand beside this one, for a project that is called
//! `app_name` and an Amerta 0.0.

use crate::packages::is_name;
use crate::{release, syntax};
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::Path;

const COMMON: &[(&str, &str)] = &[
    ("amerta.toml", include_str!("amerta.toml")), (".gitignore", include_str!("gitignore")),
    (".dockerignore", include_str!("dockerignore")), ("Dockerfile", include_str!("Dockerfile")),
];
const PLAIN: &[(&str, &str)] = &[
    ("src/main.amt", include_str!("plain/src/main.amt")), ("src/greetings.amt", include_str!("plain/src/greetings.amt")),
    ("tests/greetings_test.amt", include_str!("plain/tests/greetings_test.amt")),
];
const WEB: &[(&str, &str)] = &[
    ("src/main.amt", include_str!("web/src/main.amt")), ("src/web.amt", include_str!("web/src/web.amt")),
    ("tests/web_test.amt", include_str!("web/tests/web_test.amt")),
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
    if crate::check::is_library(name) { return Err(format!("`{name}` is a module of Amerta itself, so a project needs another name")) }
    // Only a new folder, so nothing in there can be anybody's.
    if let Some(around) = folder.parent() { std::fs::create_dir_all(around).map_err(|e| format!("cannot make {}: {e}", around.display()))? }
    std::fs::create_dir(folder).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => format!("{path} is there already, and Amerta writes over nothing. Give another name"),
        _ => format!("cannot make {path}: {e}"),
    })?;
    let (a, b) = release::own().line();
    let version = format!("{a}.{b}");
    for (file, text) in COMMON.iter().chain(if is_web { WEB } else { PLAIN }) {
        let text = text.replace("app_name", name).replace("amerta:0.0", &format!("amerta:{version}")).replace("amerta = \"0.0\"", &format!("amerta = \"{version}\""));
        // The order of the imports depends on the name.
        let text = if file.ends_with(".amt") { syntax::format(syntax::keep(text)).map_err(|e| e.message)? } else { text };
        let at = folder.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).and_then(|()| File::create_new(&at)?.write_all(text.as_bytes())).map_err(|e| format!("cannot write {}: {e}", at.display()))?;
    }
    println!("{path} is ready:\n\n  cd {path}\n  amerta test\n  amerta run{}", if is_web { " --watch      # http://localhost:8080" } else { "" });
    Ok(())
}

//! Which Eciton this is, and whether it is the one that a project is written for. Until 1.0 the second
//! number says what fits together: 0.2 can break what works with 0.1.

use crate::packages::{Manifest, Version};
use std::path::{Path, PathBuf};

pub fn own() -> Version {
    Version::read(env!("CARGO_PKG_VERSION")).expect("a version in Cargo.toml")
}

/// `eciton 0.1.0`, and the commit if it was made by `ci/release.py`.
pub fn shown() -> String {
    let commit = option_env!("ECITON_COMMIT").map(|c| format!(" ({c})")).unwrap_or_default();
    format!("eciton {}{commit}", own())
}

pub fn fits(wanted: Version) -> Result<(), String> {
    let own = own();
    if own.fits(wanted) { return Ok(()) }
    let (a, b) = wanted.line();
    let line = if a == 0 { format!("0.{b}") } else { a.to_string() };
    Err(if own.line() == wanted.line() { format!("this needs Eciton {wanted} or a later {line}, and this is {own}") } else { format!("this is written for Eciton {line}, and this is {own}. CHANGELOG.md of Eciton says what to change. Then write `eciton = \"{own}\"` in eciton.toml") })
}

/// Where versions stand beside each other: `~/.local/share/eciton/0.1.0/eciton`. The same version for
/// another system can be there too, as `eciton-aarch64-linux`.
pub fn shelf() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    Some(var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?.join("eciton"))
}

/// If a project is written for another Eciton that is installed too, that one goes on from here.
pub fn hand_over(root: &Path) {
    let Ok(Some(Manifest { eciton: Some(wanted), .. })) = Manifest::of(root) else { return };
    if own().fits(wanted) || std::env::var_os("ECITON_HANDED_OVER").is_some() { return }
    let all = shelf().and_then(|s| s.read_dir().ok()).into_iter().flatten().flatten();
    let best = all.filter_map(|e| Some((Version::read(e.file_name().to_str()?)?, e.path().join("eciton")))).filter(|(v, file)| v.fits(wanted) && file.is_file()).max();
    let Some((version, file)) = best else { return };
    // Not in what a program reads: that is on the standard output.
    if !std::env::args().any(|a| a == "lsp") { eprintln!("this project uses Eciton {version}, as eciton.toml says, and not {}", own()) }
    let why = std::os::unix::process::CommandExt::exec(std::process::Command::new(&file).args(std::env::args_os().skip(1)).env("ECITON_HANDED_OVER", "1"));
    crate::fail(format!("cannot start {}: {why}", file.display()))
}

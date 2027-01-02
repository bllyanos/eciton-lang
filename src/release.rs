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

/// Whether this is one of those that a project or a package is written for.
pub fn fits(wanted: &[Version]) -> Result<(), String> {
    let own = own();
    if wanted.is_empty() || wanted.iter().any(|w| own.fits(*w)) { return Ok(()) }
    Err(match wanted.iter().find(|w| w.line() == own.line()) {
        Some(w) => format!("this needs Eciton {w} or a later {}, and this is {own}", w.short()),
        None => format!("this is written for Eciton {}, and this is {own}. CHANGELOG.md of Eciton says what to change. Then write `eciton = \"{own}\"` in eciton.toml", listed(wanted)),
    })
}

/// `0.11, 0.12 and 0.13`
pub fn listed(wanted: &[Version]) -> String {
    let mut all: Vec<String> = wanted.iter().map(|w| w.short()).collect();
    match all.pop() {
        Some(last) if !all.is_empty() => format!("{} and {last}", all.join(", ")),
        last => last.unwrap_or_default(),
    }
}

/// Where versions stand beside each other: `~/.local/share/eciton/0.1.0/eciton`. The same version for
/// another system can be there too, as `eciton-aarch64-linux`.
pub fn shelf() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    Some(var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?.join("eciton"))
}

/// If a project is written for another Eciton that is installed too, that one goes on from here.
pub fn hand_over(root: &Path) {
    let Ok(Some(Manifest { eciton: wanted, .. })) = Manifest::of(root) else { return };
    if fits(&wanted).is_ok() || std::env::var_os("ECITON_HANDED_OVER").is_some() { return }
    let all = shelf().and_then(|s| s.read_dir().ok()).into_iter().flatten().flatten();
    let best = all.filter_map(|e| Some((Version::read(e.file_name().to_str()?)?, e.path().join("eciton")))).filter(|(v, file)| wanted.iter().any(|w| v.fits(*w)) && file.is_file()).max();
    let Some((version, file)) = best else { return };
    // Not in what a program reads: that is on the standard output.
    if !std::env::args().any(|a| a == "lsp") { eprintln!("this project uses Eciton {version}, as eciton.toml says, and not {}", own()) }
    let why = std::os::unix::process::CommandExt::exec(std::process::Command::new(&file).args(std::env::args_os().skip(1)).env("ECITON_HANDED_OVER", "1"));
    crate::fail(format!("cannot start {}: {why}", file.display()))
}

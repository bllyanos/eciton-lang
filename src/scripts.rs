//! The programs in `scripts/`, beside the one that a project is: `eciton do seed` runs
//! `scripts/seed.etn`, and `eciton do orm.migrate` that of a package. `eciton build` puts those into the
//! program that `[build]` in eciton.toml lists, where `./shop do seed` runs them.

use crate::check::Project;
use crate::packages::{self, is_name, Manifest};
use crate::program;
use std::path::Path;

pub const FOLDER: &str = "scripts";

/// The file of a script, as the compiler calls it.
fn file_of(name: &str) -> Option<String> {
    let file = match name.split_once('.') {
        Some((package, script)) if is_name(package) && is_name(script) => format!("packages/{package}/{FOLDER}/{script}.etn"),
        None if is_name(name) => format!("{FOLDER}/{name}.etn"),
        _ => return None,
    };
    Some(file)
}

/// What somebody types to run a file.
fn name_of(file: &str) -> Option<String> {
    let (folder, name) = file.strip_suffix(".etn")?.rsplit_once('/')?;
    let package = folder.strip_suffix(FOLDER)?.strip_prefix("packages/").and_then(|p| p.strip_suffix('/'));
    let name = package.map_or(name.to_string(), |p| format!("{p}.{name}"));
    (file_of(&name)? == file).then_some(name)
}

/// The names of the files in a folder that are scripts.
fn in_folder(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = folder.read_dir().into_iter().flatten().flatten().filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".etn").filter(|n| is_name(n)).map(str::to_string)).collect();
    all.sort();
    all
}

/// The files of the project itself.
pub fn own(root: &Path) -> Vec<String> {
    in_folder(&root.join(FOLDER)).iter().filter_map(|n| file_of(n)).collect()
}

/// All that `eciton do` can run in a project.
fn all(project: &Project) -> Vec<String> {
    let mut files = own(&project.root);
    for need in Manifest::of(&project.root).ok().flatten().unwrap_or_default().needs {
        files.extend(in_folder(&project.place(&format!("packages/{}/{FOLDER}", need.name))).iter().filter_map(|n| file_of(&format!("{}.{n}", need.name))));
    }
    files
}

/// The name of a script, and what it is for: the first line of its first comment.
pub fn about(project: &Project, file: &str) -> (String, String) {
    let code = std::fs::read_to_string(project.place(file)).unwrap_or_default();
    (name_of(file).unwrap_or_default(), code.lines().next().and_then(|l| l.strip_prefix("# ")).unwrap_or("").into())
}

fn unknown(name: &str, files: &[String]) -> String {
    let names: Vec<String> = files.iter().filter_map(|f| name_of(f)).collect();
    program::unknown(name, &names.iter().map(String::as_str).collect::<Vec<_>>(), "This project")
}

/// The script that `eciton do` runs, or the list of all if there is no name.
pub fn find(root: &Path, name: Option<&String>) -> Result<Project, String> {
    let mut project = Project { root: root.into(), name: crate::name_of(root), calls_c: packages::may_call_c(root), ..Project::default() };
    let files = all(&project);
    let Some(name) = name else {
        if files.is_empty() { return Err(format!("there are no scripts yet. {FOLDER}/seed.etn is what `eciton do seed` runs")) }
        println!("{}", program::listed(&files.iter().map(|f| about(&project, f)).collect::<Vec<_>>()));
        std::process::exit(0)
    };
    let file = file_of(name).filter(|f| files.contains(f)).ok_or_else(|| unknown(name, &files))?;
    project.main = Some(file);
    Ok(project)
}

/// The files that `[build]` lists.
pub fn to_build(project: &Project) -> Result<Vec<String>, String> {
    let all = all(project);
    let asked = Manifest::of(&project.root)?.unwrap_or_default().scripts;
    asked.iter().map(|name| file_of(name).filter(|f| all.contains(f)).ok_or_else(|| format!("eciton.toml, `[build]`: {}", unknown(name, &all)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_files() {
        for (name, file) in [("seed", "scripts/seed.etn"), ("orm.migrate", "packages/orm/scripts/migrate.etn")] {
            assert_eq!(file_of(name).as_deref(), Some(file));
            assert_eq!(name_of(file).as_deref(), Some(name));
        }
        for name in ["", ".", "a.", ".a", "a.b.c", "../a", "a/b", "A", "a-b"] { assert_eq!(file_of(name), None, "{name}") }
        for file in ["src/main.etn", "scripts/a/b.etn", "packages/a/src/b.etn", "packages/a/packages/b/scripts/c.etn", "scripts/A.etn"] { assert_eq!(name_of(file), None, "{file}") }
    }
}

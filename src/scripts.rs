//! The programs in `scripts/`, beside the one that a project is: `terium do seed` runs
//! `scripts/seed.terium`, and `terium do orm.migrate` that of a package. `terium build` puts those into the
//! program that `[build]` in terium.toml lists, where `./shop do seed` runs them.

use crate::check::Project;
use crate::packages::{self, is_name, Manifest};
use std::path::Path;

pub const FOLDER: &str = "scripts";

/// The file of a script, as the compiler calls it.
fn file_of(name: &str) -> Option<String> {
    let file = match name.split_once('.') {
        Some((package, script)) if is_name(package) && is_name(script) => format!("packages/{package}/{FOLDER}/{script}.terium"),
        None if is_name(name) => format!("{FOLDER}/{name}.terium"),
        _ => return None,
    };
    Some(file)
}

/// What somebody types to run a file.
fn name_of(file: &str) -> Option<String> {
    let (folder, name) = file.strip_suffix(".terium")?.rsplit_once('/')?;
    let package = folder.strip_suffix(FOLDER)?.strip_prefix("packages/").and_then(|p| p.strip_suffix('/'));
    let name = package.map_or(name.to_string(), |p| format!("{p}.{name}"));
    (file_of(&name)? == file).then_some(name)
}

/// The names of the files in a folder that are scripts.
fn in_folder(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = folder.read_dir().into_iter().flatten().flatten().filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".terium").filter(|n| is_name(n)).map(str::to_string)).collect();
    all.sort();
    all
}

/// The files of the project itself.
pub fn own(root: &Path) -> Vec<String> {
    in_folder(&root.join(FOLDER)).iter().filter_map(|n| file_of(n)).collect()
}

/// All that `terium do` can run in a project.
fn all(project: &Project) -> Vec<String> {
    let mut files = own(&project.root);
    for need in Manifest::of(&project.root).ok().flatten().unwrap_or_default().needs {
        files.extend(in_folder(&project.place(&format!("packages/{}/{FOLDER}", need.name))).iter().filter_map(|n| file_of(&format!("{}.{n}", need.name))));
    }
    files
}

/// The names, and what each is for: the first line of its first comment.
fn listed(files: &[String], code: impl Fn(&str) -> String) -> String {
    let names: Vec<String> = files.iter().filter_map(|f| name_of(f)).collect();
    let width = names.iter().map(String::len).max().unwrap_or(0);
    let lines = names.iter().zip(files).map(|(name, file)| {
        let code = code(file);
        let about = code.lines().next().and_then(|l| l.strip_prefix("# ")).unwrap_or("");
        format!("  {name:width$}  {about}").trim_end().to_string()
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn unknown(name: &str, files: &[String], place: &str) -> String {
    let names: Vec<String> = files.iter().filter_map(|f| name_of(f)).collect();
    let rest = if names.is_empty() { "no scripts".into() } else { names.join(", ") };
    format!("there is no script `{name}`. {place} has {rest}")
}

/// The script that `terium do` runs, or the list of all if there is no name.
pub fn find(root: &Path, name: Option<&String>) -> Result<Project, String> {
    let mut project = Project { root: root.into(), name: crate::name_of(root), calls_c: packages::may_call_c(root), ..Project::default() };
    let files = all(&project);
    let Some(name) = name else {
        if files.is_empty() { return Err(format!("there are no scripts yet. {FOLDER}/seed.terium is what `terium do seed` runs")) }
        println!("{}", listed(&files, |f| std::fs::read_to_string(project.place(f)).unwrap_or_default()));
        std::process::exit(0)
    };
    let file = file_of(name).filter(|f| files.contains(f)).ok_or_else(|| unknown(name, &files, "This project"))?;
    project.main = Some(file);
    Ok(project)
}

/// The files that `[build]` lists.
pub fn to_build(project: &Project) -> Result<Vec<String>, String> {
    let all = all(project);
    let asked = Manifest::of(&project.root)?.unwrap_or_default().scripts;
    asked.iter().map(|name| file_of(name).filter(|f| all.contains(f)).ok_or_else(|| format!("terium.toml, `[build]`: {}", unknown(name, &all, "This project")))).collect()
}

/// What a program from `terium build` runs: itself, or one of its scripts if somebody asks for one. Without
/// any scripts, `do` is a word like all others.
pub fn inside(project: &mut Project, files: &[String], args: &mut Vec<String>) -> Result<(), String> {
    if files.is_empty() || args.first().is_none_or(|a| a != "do") { return Ok(()) }
    let Some(name) = args.get(1) else {
        println!("{}", listed(files, |f| project.open.get(f).cloned().unwrap_or_default()));
        std::process::exit(0)
    };
    // It does not start the program instead: that is not what somebody wanted.
    let file = file_of(name).filter(|f| files.contains(f)).ok_or_else(|| unknown(name, files, "This program"))?;
    project.main = Some(file);
    args.drain(..2);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_files() {
        for (name, file) in [("seed", "scripts/seed.terium"), ("orm.migrate", "packages/orm/scripts/migrate.terium")] {
            assert_eq!(file_of(name).as_deref(), Some(file));
            assert_eq!(name_of(file).as_deref(), Some(name));
        }
        for name in ["", ".", "a.", ".a", "a.b.c", "../a", "a/b", "A", "a-b"] { assert_eq!(file_of(name), None, "{name}") }
        for file in ["src/main.terium", "scripts/a/b.terium", "packages/a/src/b.terium", "packages/a/packages/b/scripts/c.terium", "scripts/A.terium"] { assert_eq!(name_of(file), None, "{file}") }
    }
}

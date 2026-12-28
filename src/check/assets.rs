//! Files that become part of a program: `assets.text("page.html")`. The path is written out, so all of
//! this happens before the program runs, and `amerta build` knows what belongs to it.

use super::*;
use crate::syntax::keep;
use std::io::Read;

/// Everything ends up in the memory and in the file of a built program.
const MOST_BYTES: usize = 64 << 20;
const MOST_FILES: usize = 10_000;

/// The files that a program has inside, by their paths from the root.
pub type Assets = BTreeMap<String, &'static [u8]>;

impl Checker<'_> {
    /// What a function of the module `assets` stands for.
    pub fn asset(&mut self, name: &str, path: &Expr, ty: Ty, loc: Loc) -> Expr {
        let Kind::Text(path) = path.kind else {
            if path.ty.is(Head::Invalid) { return self.nothing(loc) }
            return self.report(loc, format!("`assets.{name}` needs a path that is written out here, as the file becomes a part of the program. `files.read` takes any path while the program runs"));
        };
        match self.asset_at(name, path) {
            Ok(kind) => Expr { loc, ty, kind },
            Err(why) => self.report(loc, why),
        }
    }

    fn asset_at(&mut self, name: &str, path: &str) -> Result<Kind, String> {
        if path.split('/').any(|p| p.is_empty() || p == "." || p == "..") || path.contains(['\\', '\0']) {
            return Err(format!("\"{path}\" is no path for `assets`: it starts at the folder of the project and stays in there, like \"public/logo.png\""));
        }
        // A package has its own.
        let home = module::package_of(self.m.file);
        let full = if home.is_empty() { path.to_string() } else { format!("{home}/{path}") };
        if name != "folder" {
            let data = self.data_of(&full, path)?;
            if name == "bytes" { return Ok(Kind::Bytes(data)) }
            return std::str::from_utf8(data).map(Kind::Text).map_err(|_| format!("{path} is no text in UTF-8. `assets.bytes` takes any file"));
        }
        let mut names = vec![];
        if self.project.assets.is_none() { self.project.sees(&self.project.place(&full), Watched::Folder) }
        self.names_in(&full, path, &mut names)?;
        names.sort();
        if names.is_empty() { return Err(format!("there are no files in the folder {path}")) }
        let expr = |head, kind| Expr { loc: Loc::default(), ty: basic(head), kind };
        let all: Result<Vec<_>, String> = names.iter().map(|n| {
            let short = &n[full.len() + 1..];
            // An editor only wants to know whether they are there.
            let data = if self.project.is_part { &[] } else { self.data_of(n, &format!("{path}/{short}"))? };
            Ok((expr(Head::Text, Kind::Text(keep(short.into()))), expr(Head::Bytes, Kind::Bytes(data))))
        }).collect();
        Ok(Kind::Map(all?))
    }

    /// The files in a folder and in those inside of it. Hidden ones stay out, wherever the program is.
    fn names_in(&self, full: &str, path: &str, out: &mut Vec<String>) -> Result<(), String> {
        if let Some(all) = &self.project.assets {
            let inside = |n: &&String| n.strip_prefix(full).is_some_and(|r| r.starts_with('/') && !r.contains("/."));
            out.extend(all.keys().filter(inside).cloned());
            return Ok(());
        }
        let there = self.place_of(full, path)?;
        if !there.is_dir() { return Err(format!("{path} is a file, and no folder. `assets.text` and `assets.bytes` take one file")) }
        for entry in there.read_dir().map_err(|e| format!("cannot read {path}: {e}"))? {
            let entry = entry.map_err(|e| format!("cannot read {path}: {e}"))?;
            let name = entry.file_name().into_string().map_err(|n| format!("the name of {path}/{} is no UTF-8", n.to_string_lossy()))?;
            if name.starts_with('.') { continue }
            let (full, path) = (format!("{full}/{name}"), format!("{path}/{name}"));
            if !entry.path().is_dir() { out.push(full) }
            // One that leads to a folder around it would never end.
            else if entry.path().is_symlink() { return Err(format!("{path} is a link to a folder, and `assets.folder` only takes real ones")) }
            else { self.names_in(&full, &path, out)? }
            if out.len() > MOST_FILES { return Err(format!("there are more than {MOST_FILES} files in there. So many do not belong into a program: read them with `files.read_bytes` while it runs")) }
        }
        Ok(())
    }

    fn data_of(&mut self, full: &str, path: &str) -> Result<&'static [u8], String> {
        if let Some(data) = self.assets.get(full) { return Ok(data) }
        let missing = || format!("there is no file {path}. A path in `assets` starts at the folder of the project");
        let data = if let Some(all) = &self.project.assets {
            all.get(full).copied().ok_or_else(missing)?
        } else if let Some(text) = self.project.open.get(full) {
            keep(text.clone()).as_bytes()
        } else {
            self.project.sees(&self.project.place(full), Watched::File);
            let there = self.place_of(full, path)?;
            if there.is_dir() { return Err(format!("{path} is a folder. `assets.folder` takes all that is in there")) }
            // Reading a pipe could take forever.
            if !there.is_file() { return Err(format!("{path} is no usual file")) }
            let left = MOST_BYTES - self.assets.values().map(|d| d.len()).sum::<usize>();
            let mut data = vec![];
            std::fs::File::open(&there).and_then(|f| f.take(left as u64 + 1).read_to_end(&mut data)).map_err(|e| format!("cannot read {path}: {e}"))?;
            if data.len() > left { return Err(format!("with {path} the files of `assets` have more than {} MB, and they stay in the memory all the time. Read large ones with `files` while the program runs", MOST_BYTES >> 20)) }
            data.leak()
        };
        self.assets.insert(full.into(), data);
        Ok(data)
    }

    /// Where a file is, which can be a link, but only to somewhere inside of the project or package.
    fn place_of(&self, full: &str, path: &str) -> Result<PathBuf, String> {
        let root = self.project.place(module::package_of(self.m.file).as_str());
        let there = self.project.place(full).canonicalize().map_err(|_| format!("there is no {path}. A path in `assets` starts at the folder of the project"))?;
        if root.canonicalize().is_ok_and(|root| there.starts_with(root)) { Ok(there) } else { Err(format!("{path} is a link that leads out of the project, so it cannot be a part of the program")) }
    }
}

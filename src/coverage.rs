//! Which parts of a project its tests come to. The checker gives every statement a number, and the
//! compiled program notes that number when it comes by.

use crate::check::{self, Project};
use crate::syntax::{Loc, Str};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// A statement, or what stands behind an arrow or `do:`.
#[derive(Clone)]
pub struct Point {
    pub file: Str,
    pub loc: Loc,
    pub is_branch: bool, // the first of a version, an arm, or a side of an `if`
}

/// By the numbers of the points. Compiled code writes a 1 in there.
static SEEN: OnceLock<Vec<AtomicU8>> = OnceLock::new();

/// Comes before the compiler, if somebody asks. `wanted` is what `report` gets too.
pub fn begin(project: &Project, count: usize, wanted: &[String]) -> Result<(), String> {
    SEEN.set((0..count).map(|_| AtomicU8::new(0)).collect()).unwrap();
    match wanted.iter().find(|w| !w.ends_with(".info") && !project.root.join(w).exists()) {
        Some(w) => Err(format!("there is no {w} in this project. `--coverage=src` shows the lines of all files")),
        None => Ok(()),
    }
}

/// Where the program notes that it came by.
pub fn place(point: usize) -> i64 { SEEN.get().unwrap()[point].as_ptr() as i64 }

#[derive(Default)]
struct File {
    points: Vec<(Point, bool)>, // with whether a test came by
    is_used: bool,
}

impl File {
    /// Each line, with how many points stand there and how many of them were seen.
    fn lines(&self) -> BTreeMap<u32, (usize, usize)> {
        let mut lines = BTreeMap::new();
        for (p, is_seen) in &self.points {
            let l: &mut (usize, usize) = lines.entry(p.loc.line).or_default();
            l.0 += 1;
            l.1 += *is_seen as usize;
        }
        lines
    }

    /// Lines that were seen, and all. Then the same for branches.
    fn counts(&self) -> [usize; 4] {
        let lines = self.lines();
        let branches = || self.points.iter().filter(|p| p.0.is_branch);
        [lines.values().filter(|l| l.0 == l.1).count(), lines.len(), branches().filter(|p| p.1).count(), branches().count()]
    }
}

/// Says how much of each file the tests came to. `wanted` are files and folders to show line by line, and
/// what ends with .info is a file to write for other tools.
pub fn report(project: &Project, points: Vec<Point>, wanted: &[String]) -> Result<(), String> {
    let mut files: BTreeMap<Str, File> = BTreeMap::new();
    let seen = SEEN.get().unwrap().iter().map(|s| s.load(Ordering::Relaxed) == 1);
    for (p, is_seen) in points.into_iter().zip(seen) {
        let f = files.entry(p.file).or_default();
        f.is_used = true;
        f.points.push((p, is_seen));
    }
    // What no test imports was not in the program at all.
    let mut all = Project { root: project.root.clone(), name: project.name.clone(), calls_c: project.calls_c.clone(), measures: true, ..Project::default() };
    crate::names::find(&project.root, "src", &mut all.also);
    match check::check(&all) {
        Ok(program) => for p in program.points {
            let f = files.entry(p.file).or_default();
            if !f.is_used { f.points.push((p, false)) }
        },
        Err(_) => eprintln!("some files that no test imports have mistakes, so they are not in here. `amerta check` shows them"),
    }
    let (to_write, to_show): (Vec<&String>, Vec<&String>) = wanted.iter().partition(|w| w.ends_with(".info"));
    for path in to_write { std::fs::write(path, lcov(project, &files)).map_err(|e| format!("cannot write {path}: {e}"))? }
    for name in to_show {
        let name = name.trim_start_matches("./").trim_end_matches('/');
        let mut found = files.iter().filter(|(f, _)| **f == name || f.strip_prefix(name).is_some_and(|r| r.starts_with('/'))).peekable();
        if found.peek().is_none() { return Err(format!("{name} is no code of this project. `--coverage=src` shows the lines of all files")) }
        for (path, f) in found { details(project, path, f) }
    }
    summary(&files);
    Ok(())
}

fn summary(files: &BTreeMap<Str, File>) {
    let width = files.keys().map(|f| f.len()).max().unwrap_or(0).max("together".len());
    let show = |name: &str, [seen, all, branches, all_branches]: [usize; 4], note: &str| {
        // Only what is complete is 100 %.
        let branches = if all_branches == 0 { String::new() } else { format!(", {branches} of {all_branches} branches") };
        println!("  {name:width$}  {:>3} %  {seen} of {all} lines{branches}{note}", (seen * 100).checked_div(all).unwrap_or(100));
    };
    println!("\nwhat the tests came to");
    let mut sum = [0; 4];
    for (path, f) in files {
        let counts = f.counts();
        for (s, c) in sum.iter_mut().zip(counts) { *s += c }
        show(path, counts, if f.is_used { "" } else { ", and no test imports it" });
    }
    show("together", sum, "");
}

/// The lines that no test came to, or not to all of what stands there.
fn details(project: &Project, path: &str, f: &File) {
    let code = std::fs::read_to_string(project.place(path)).unwrap_or_default();
    let code: Vec<&str> = code.lines().collect();
    let missed: Vec<_> = f.lines().into_iter().filter(|(_, (all, seen))| seen < all).collect();
    if missed.is_empty() { return println!("\n{path}: the tests came to everything") }
    println!("\n{path}: no test came to");
    let width = missed.last().unwrap().0.to_string().len();
    let mut last = missed[0].0;
    for (line, (_, seen)) in missed {
        if line > last + 1 { println!("  {:width$} |", "") }
        last = line;
        let text = code.get(line as usize - 1).copied().unwrap_or("");
        println!("  {line:width$} | {text}");
        if seen == 0 { continue }
        // Only to these parts of the line. Columns count as in JavaScript, and tabs stay tabs.
        let mut marks = String::new();
        let at: Vec<u32> = f.points.iter().filter(|(p, is_seen)| p.loc.line == line && !is_seen).map(|(p, _)| p.loc.col).collect();
        let mut col = 1;
        for c in text.chars() {
            marks.push(if at.contains(&col) { '^' } else if c == '\t' { '\t' } else { ' ' });
            col += c.len_utf16() as u32;
        }
        println!("  {:width$} | {}", "", marks.trim_end());
    }
}

/// The format of `lcov`, which editors and services read. It counts how often, and we only know whether.
fn lcov(project: &Project, files: &BTreeMap<Str, File>) -> String {
    let mut out = String::new();
    for (path, f) in files {
        out += &format!("SF:{}\n", project.place(path).display());
        let lines = f.lines();
        for (line, (all, seen)) in &lines { out += &format!("DA:{line},{}\n", (all == seen) as u8) }
        for (i, (p, is_seen)) in f.points.iter().filter(|p| p.0.is_branch).enumerate() { out += &format!("BRDA:{},0,{i},{}\n", p.loc.line, *is_seen as u8) }
        let [seen, all, branches, all_branches] = f.counts();
        out += &format!("BRF:{all_branches}\nBRH:{branches}\nLF:{all}\nLH:{seen}\nend_of_record\n");
    }
    out
}

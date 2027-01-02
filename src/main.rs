//! The one tool of Eciton: it reads and checks programs, turns them into machine code,
//! and runs them.

mod bundle;
mod chain;
mod check;
mod compile;
mod coverage;
mod docs;
#[cfg(feature = "fuzz")]
mod fuzz;
mod help;
mod image;
mod lsp;
mod names;
mod new;
mod pack;
mod packages;
mod profile;
mod release;
mod repl;
mod rt;
mod scripts;
mod suggest;
mod syntax;
mod top;
mod watch;

use check::{Problem, Project};
use serde_json::{json, Value};
use std::path::Path;
use std::process::exit;
use std::time::Instant;
use watch::{Look, Seen};

/// Deep trees need a deep stack. Only what is used of it takes memory.
pub const STACK: usize = 512 << 20;

fn main() {
    let work = std::thread::Builder::new().stack_size(STACK).spawn(|| exit(run()));
    // It ends the program itself, so it only comes back if something is wrong in here.
    let _ = work.expect("a thread").join();
    exit(101)
}

pub fn fail(what: impl std::fmt::Display) -> ! {
    let _ = std::io::Write::write_all(&mut std::io::stderr(), format!("{what}\n").as_bytes());
    exit(1)
}

/// Runs the program that `eciton build` put into this file.
fn run_own(mut project: Project, scripts: &[String], mut args: Vec<String>) -> i32 {
    scripts::inside(&mut project, scripts, &mut args).unwrap_or_else(|e| fail(e));
    rt::system::ARGS.set(args).unwrap();
    let threads = match std::env::var("ECITON_THREADS").map(|t| t.parse()) {
        Err(_) => cores(),
        Ok(Ok(n @ 1..=1024)) => n,
        Ok(_) => fail("ECITON_THREADS has to be a number from 1 to 1024"),
    };
    let program = check::check(&project).unwrap_or_else(|problems| {
        show(&project, &problems, "");
        exit(1)
    });
    start(&project, compile::compile(compile::lower(program).unwrap_or_else(|e| fail(e)), false), threads)
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// What a program is called: a file on its own by its name, and else the project.
fn own_name(project: &Project) -> String {
    let main = project.main.as_deref().unwrap_or("");
    let own = Path::new(main).file_stem().filter(|_| !main.contains('/')).map(|n| n.to_string_lossy().into_owned());
    own.unwrap_or(project.name.clone())
}

pub fn start(project: &Project, program: compile::Compiled, threads: usize) -> i32 {
    rt::otlp::NAME.set(own_name(project)).unwrap();
    rt::metrics::start();
    let (code, problem) = rt::actors::run(program.main.unwrap(), false, threads);
    if !problem.is_empty() { rt::actors::say_why(&problem) }
    profile::report();
    // What is left has a few seconds to go out.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    rt::traces::close(until);
    rt::log::close(until);
    rt::metrics::close(until);
    code
}

fn build(project: &Project, program: check::Program, to: Option<&String>, system: Option<&str>) -> i32 {
    let eciton = bundle::eciton_for(system).unwrap_or_else(|e| fail(e));
    let to = to.cloned().unwrap_or_else(|| own_name(project));
    // They belong to the project, and not to a single file of it.
    let scripts = if project.main.as_deref() == Some("src/main.etn") { scripts::to_build(project).unwrap_or_else(|e| fail(e)) } else { vec![] };
    let mut all = vec![program];
    for file in &scripts {
        let script = Project { root: project.root.clone(), name: project.name.clone(), main: Some(file.clone()), calls_c: project.calls_c.clone(), ..Project::default() };
        all.push(check::check(&script).unwrap_or_else(|problems| {
            show(&script, &problems, "");
            exit(1)
        }));
        show(&script, &all.last().unwrap().warnings, "warning: ");
    }
    let (mut files, mut assets) = (std::collections::BTreeMap::new(), check::Assets::new());
    for program in all {
        files.extend(program.modules.iter().filter(|m| !m.is_library).flat_map(|m| m.texts.as_ref().map_or(vec![(m.file, m.code)], |t| t.files.clone())));
        assets.extend(program.assets.clone());
        // Some mistakes only show up here, and must not wait for the first start.
        let lowered = compile::lower(program).unwrap_or_else(|e| fail(e));
        for (f, own) in lowered.c.iter().filter_map(|f| Some((f, f.own.as_ref()?))) {
            if assets.contains_key(&own.full) { continue }
            let data = own.read().unwrap_or_else(|why| fail(format!("{}:{}: cannot take the C library `{}` along: {why}", f.file, f.line, f.library)));
            assets.insert(own.full.clone(), data.leak());
        }
    }
    let files: Vec<_> = files.into_iter().collect();
    for (name, path) in packages::local_folders(&project.root) { eprintln!("`{name}` in there is the folder {path}, as eciton.local.toml says") }
    let size = bundle::write(project, &scripts, &files, &assets, eciton, Path::new(&to)).unwrap_or_else(|e| fail(e));
    println!("{to}  {:.1} MB", size as f64 / 1e6);
    0
}

fn run() -> i32 {
    let mut all: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if let Some((project, scripts)) = bundle::inside() { return run_own(project, &scripts, all) }
    if all.len() == 1 && all[0] == docs::PIECE { return docs::piece() }
    if matches!(all[..], [ref one] if ["version", "--version", "-V", "-v"].contains(&one.as_str())) {
        println!("{}", release::shown());
        return 0;
    }
    // What stands behind the program is its own, also if it looks like something for Eciton.
    let mut words = (0..all.len()).filter(|i| !all[*i].starts_with("--"));
    if let (Some(command), Some(file)) = (words.next(), words.next()) && ["run", "do"].contains(&all[command].as_str()) {
        rt::system::ARGS.set(all.split_off(file + 1)).unwrap();
    }
    if let Some(at) = all.iter().position(|a| ["help", "--help", "-h"].contains(&a.as_str())).filter(|at| *at == 0 || all[*at] != "help") {
        all.remove(at);
        let words: Vec<&str> = all.iter().filter(|a| !a.starts_with('-')).map(String::as_str).collect();
        return if at == 0 { help::show(&words) } else { help::show(&words[..words.len().min(1)]) };
    }
    // The only flag whose value can stand behind it.
    let system = all.iter().position(|a| a == "--for" || a.starts_with("--for=")).filter(|_| all.iter().any(|a| a == "build")).map(|i| {
        let flag = all.remove(i);
        flag.strip_prefix("--for=").map(str::to_string).unwrap_or_else(|| if i < all.len() { all.remove(i) } else { String::new() })
    });
    if system.as_deref() == Some("") { return help::wrong("build") }
    let (flags, args): (Vec<String>, Vec<String>) = all.into_iter().partition(|a| a.starts_with("--"));
    let Some((command, args)) = args.split_first() else {
        return match flags.first() { Some(flag) => help::wrong(flag), None => help::show(&[]) };
    };
    let asked = command.as_str();
    // A script runs like every other program, only that its name says where it is.
    let is_script = command == "do" && args.len() < 2;
    let command = if is_script { "run" } else { command.as_str() };
    let (threads, flags): (Vec<String>, Vec<String>) = flags.into_iter().partition(|f| f.starts_with("--threads=") && matches!(command, "run" | "test" | "repl"));
    let threads = match threads.last().map(|t| t["--threads=".len()..].parse()) {
        None => cores(),
        Some(Ok(n @ 1..=1024)) => n,
        Some(_) => return help::wrong(asked),
    };
    let (coverage, flags): (Vec<String>, Vec<String>) = flags.into_iter().partition(|f| (f == "--coverage" || f.starts_with("--coverage=")) && command == "test");
    let (only, flags): (Vec<String>, Vec<String>) = flags.into_iter().partition(|f| f.starts_with("--only=") && command == "test");
    let only: Vec<&str> = only.iter().map(|f| &f["--only=".len()..]).collect();
    if only.contains(&"") { return help::wrong(asked) }
    let (profile, flags): (Vec<String>, Vec<String>) = flags.into_iter().partition(|f| (f == "--profile" || f.starts_with("--profile=")) && command == "run");
    if let Some(f) = profile.last() { profile::begin(f.strip_prefix("--profile=").unwrap_or("profile.folded").into()) }
    let has = |flag: &str| flags.iter().any(|f| f == flag);
    let known: &[&str] = match command { "run" => &["--time", "--ir", "--watch"], "test" => &["--time", "--ir", "--watch", "--json"], "check" => &["--json"], "parse" => &["--json"], "format" | "fmt" => &["--check"], "new" => &["--web"], "docs" => &["--check", "--serve"], "top" => &["--once", "--json"], "add" | "remove" => &["--local"], _ => &[] };
    if flags.iter().any(|f| !known.contains(&f.as_str())) { return help::wrong(asked) }
    #[cfg(feature = "fuzz")]
    if command == "fuzz" { return fuzz::run(&args) }
    match command {
        "parse" if !args.is_empty() => return parse(args, has("--json")),
        "format" | "fmt" => return format(args, has("--check")),
        "new" if args.len() == 1 => {
            new::run(&args[0], has("--web")).unwrap_or_else(|e| fail(e));
            return 0;
        }
        "docs" if args.len() < 3 => return docs::run(args, has("--check"), has("--serve")),
        "top" if args.len() < 2 => {
            top::run(args.first(), has("--once"), has("--json")).unwrap_or_else(|e| fail(e));
            return 0;
        }
        "lsp" if args.is_empty() => return lsp::serve(),
        "repl" if args.len() < 2 => {
            let path = args.first().map_or(".", |a| a);
            let here = Path::new(path).canonicalize().ok().filter(|p| p.is_dir()).unwrap_or_else(|| fail(format!("there is no folder {path}")));
            let root = here.ancestors().find(|p| p.join("eciton.toml").is_file()).unwrap_or(&here);
            release::hand_over(root);
            packages::ensure(root).unwrap_or_else(|e| fail(e));
            let project = Project { root: root.into(), name: name_of(root), calls_c: packages::may_call_c(root), ..Project::default() };
            return repl::run(project, threads);
        }
        "add" | "remove" if args.len() == 1 => return packages(command, args, has("--local")),
        "fetch" if args.is_empty() => return packages(command, args, has("--local")),
        "update" => return packages(command, args, has("--local")),
        "run" | "check" if args.len() < 2 => {}
        "test" => {}
        "build" if args.len() < 3 => {}
        _ => return help::wrong(asked),
    }
    let path = args.first().map_or(".", |a| a);
    if is_script {
        let here = std::env::current_dir().unwrap_or_else(|e| fail(format!("cannot tell which folder this is: {e}")));
        let root = here.ancestors().find(|d| d.join("eciton.toml").is_file()).unwrap_or_else(|| fail("scripts belong to a project, and there is no eciton.toml here or above"));
        release::hand_over(root);
        packages::ensure(root).unwrap_or_else(|e| fail(e));
        // It finds its files wherever somebody stands.
        std::env::set_current_dir(root).unwrap_or_else(|e| fail(format!("cannot go to {}: {e}", root.display())));
    }
    let find = |path: &str, command: &str| {
        if !is_script { return if command == "test" { find_tested(args) } else { find(path, command) } }
        std::env::current_dir().map_err(|e| e.to_string()).and_then(|root| scripts::find(&root, args.first()))
    };
    let mut gate = None;
    if has("--watch") {
        let project = find(path, command).unwrap_or_else(|e| fail(e));
        release::hand_over(&project.root);
        let mut g = watch::begin(&project.root, command == "test");
        for file in packages::manifests(&project.root) { g.send(Seen::now(file, Look::File)) }
        match project.main.as_deref() {
            Some(main) => g.send(Seen::now(project.place(main), Look::File)),
            None if args.iter().any(|a| Path::new(a).is_file()) => project.tests.iter().for_each(|t| g.send(Seen::now(project.place(t), Look::File))),
            None => g.send(Seen::now(project.place("tests"), Look::Tests)),
        }
        gate = Some(g);
    }
    let begin = Instant::now();
    let mut project = find(path, command).unwrap_or_else(|e| fail(e));
    if gate.is_some() { project.seen = Some(Default::default()) }
    project.measures = !coverage.is_empty();
    release::hand_over(&project.root);
    packages::ensure(&project.root).unwrap_or_else(|e| fail(e));
    let program = check::check(&project);
    if let Some(gate) = &mut gate { gate.saw(&project) }
    let program = match program {
        Ok(program) => program,
        Err(problems) => {
            if has("--json") { println!("{}", as_json(&project, &problems, &[])) } else { show(&project, &problems, "") }
            return 1;
        }
    };
    if has("--json") && command == "check" { println!("{}", as_json(&project, &[], &program.warnings)) } else { show(&project, &program.warnings, "warning: ") }
    if command == "check" {
        if project.main.as_deref() == Some("src/main.etn") { scripts::to_build(&project).unwrap_or_else(|e| fail(e)); }
        return 0;
    }
    if matches!(command, "run" | "build") && program.main.is_none() {
        eprintln!("this file is a part of Eciton itself, and nothing to run");
        return 1;
    }
    if command == "build" { return build(&project, program, args.get(1), system.as_deref()) }
    let points = program.points.clone();
    let wanted: Vec<String> = coverage.iter().filter_map(|f| f.strip_prefix("--coverage=")).map(str::to_string).collect();
    if project.measures { coverage::begin(&project, points.len(), &wanted).unwrap_or_else(|e| fail(e)) }
    let mut program = compile::compile(compile::lower(program).unwrap_or_else(|e| fail(e)), has("--ir"));
    if !only.is_empty() {
        program.tests.retain(|(name, ..)| only.iter().any(|o| name.contains(o)));
        if program.tests.is_empty() { fail(format!("no test has {} in its name", only.iter().map(|o| format!("\"{o}\"")).collect::<Vec<_>>().join(" or "))) }
    }
    let compiled = begin.elapsed();
    if let Some(gate) = gate { gate.wait() }
    let begin = Instant::now();
    let code = if command == "test" { test(program.tests, threads, has("--json")) } else { start(&project, program, threads) };
    if project.measures { coverage::report(&project, points, &wanted).unwrap_or_else(|e| fail(e)) }
    if has("--time") {
        eprintln!("compiled in {compiled:.2?}, ran in {:.2?}, used at most {} MB", begin.elapsed(), most_memory() / 1024);
    }
    code
}

/// In KB. `getrusage` would also count what the program held that started this one.
fn most_memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status.lines().find_map(|l| l.strip_prefix("VmHWM:")?.trim().strip_suffix(" kB")?.parse().ok()).unwrap_or(0)
}

fn packages(command: &str, args: &[String], is_local: bool) -> i32 {
    if let Ok(here) = std::env::current_dir() && let Some(root) = here.ancestors().find(|d| d.join("eciton.toml").is_file()) { release::hand_over(root) }
    packages::run(command, args, is_local).unwrap_or_else(|e| fail(e));
    0
}

/// Finds a program: one file, or a folder with src/main.etn.
fn find(path: &str, command: &str) -> Result<Project, String> {
    let full = Path::new(path).canonicalize().map_err(|_| format!("there is no {path}"))?;
    if full.is_file() {
        let (root, main) = home_of(&full);
        return Ok(Project { root: root.into(), name: name_of(root), main: Some(main), calls_c: packages::may_call_c(root), ..Project::default() });
    }
    let mut p = Project { name: name_of(&full), main: Some("src/main.etn".into()), calls_c: packages::may_call_c(&full), root: full, ..Project::default() };
    if matches!(command, "run" | "build") { return Ok(p) }
    // A package that others import does not have to start anywhere.
    if command == "check" && !p.root.join("src/main.etn").is_file() && p.root.join(format!("src/{}.etn", p.name)).is_file() {
        return Ok(names::whole(&p.root.join(format!("src/{}.etn", p.name)), &Default::default()));
    }
    if command == "check" {
        p.also = scripts::own(&p.root);
        // Others can import every file of a package.
        let own = if p.root.join(format!("src/{}.etn", p.name)).is_file() { &mut p.also } else { &mut p.own };
        names::find(&p.root, "src", own);
    }
    find_tests(&p.root, "tests", &mut p.tests).map_err(|e| format!("cannot look for tests: {e}"))?;
    p.tests.sort();
    if command == "test" {
        p.main = None; // tests stand on their own
        if p.tests.is_empty() { return Err("there are no tests: they go into files like tests/users_test.etn".into()) }
    }
    Ok(p)
}

/// The tests of a project, or only those in some of its files.
fn find_tested(paths: &[String]) -> Result<Project, String> {
    let mut found: Option<Project> = None;
    for path in paths {
        let full = Path::new(path).canonicalize().map_err(|_| format!("there is no {path}"))?;
        if !full.is_file() {
            if paths.len() > 1 { return Err(format!("{path} is a folder, and `eciton test` takes one folder or several files")) }
            continue;
        }
        if !path.ends_with("_test.etn") { return Err(format!("{path} is no file with tests: their names end in _test.etn")) }
        let (home, _) = home_of(&full);
        // Without an eciton.toml, the project is what the folder `tests` is in.
        let root = if home.join("eciton.toml").is_file() { home } else { full.ancestors().skip(1).find(|p| p.ends_with("tests")).and_then(Path::parent).unwrap_or(home) };
        let file = full.strip_prefix(root).unwrap_or(&full).to_string_lossy().into_owned();
        if !file.starts_with("tests/") { return Err(format!("{path} is not in the folder `tests` of a project")) }
        let p = found.get_or_insert_with(|| Project { root: root.into(), name: name_of(root), calls_c: packages::may_call_c(root), ..Project::default() });
        if p.root != root { return Err(format!("{path} belongs to another project than {}", paths[0])) }
        if !p.tests.contains(&file) { p.tests.push(file) }
    }
    match found {
        Some(p) => Ok(p),
        None => find(paths.first().map_or(".", |p| p), "test"),
    }
}

/// The root of the project that a file stands in, and the path from there. Without a
/// eciton.toml, that is the folder around src, or else its own.
fn home_of(file: &Path) -> (&Path, String) {
    let folder = file.parent().unwrap_or(file);
    let above = |test: &dyn Fn(&Path) -> bool| folder.ancestors().find(|p| test(p));
    let root = above(&|p| p.join("eciton.toml").is_file()).or(above(&|p| p.ends_with("src")).and_then(Path::parent)).unwrap_or(folder);
    (root, file.strip_prefix(root).unwrap_or(file).to_string_lossy().into_owned())
}

fn find_tests(root: &Path, dir: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    let Ok(list) = root.join(dir).read_dir() else { return Ok(()) };
    for entry in list {
        let entry = entry?;
        let file = format!("{dir}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            find_tests(root, &file, out)?;
        } else if file.ends_with("_test.etn") {
            out.push(file);
        }
    }
    Ok(())
}

/// What eciton.toml calls the project, or else the name of its folder.
pub fn name_of(root: &Path) -> String {
    let text = std::fs::read_to_string(root.join("eciton.toml")).unwrap_or_default();
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') { section = line }
        if let Some((key, value)) = line.split_once('=') {
            if section == "[package]" && key.trim() == "name" {
                return value.split('#').next().unwrap().trim().trim_matches(['"', '\'']).into();
            }
        }
    }
    root.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

fn show(project: &Project, list: &[Problem], kind: &str) {
    for p in list {
        let code = std::fs::read_to_string(project.place(p.file)).unwrap_or_default();
        let message = format!("{kind}{}", p.error.message);
        eprintln!("{}", syntax::Error { message, ..p.error }.show(&project.shown(p.file), &code));
    }
}

/// The same for other programs, like editors and coding agents.
fn as_json(project: &Project, errors: &[Problem], warnings: &[Problem]) -> Value {
    let all: Vec<Value> = errors.iter().map(|p| (p, "error")).chain(warnings.iter().map(|p| (p, "warning"))).map(|(p, severity)| {
        json!({ "file": project.shown(p.file), "line": p.error.loc.line, "column": p.error.loc.col, "severity": severity, "message": p.error.message })
    }).collect();
    json!({ "ok": errors.is_empty(), "problems": all })
}

/// The output for somebody who reads JSON. What the program itself prints goes to the error output from then on.
fn kept_apart() -> std::fs::File {
    use std::os::fd::FromRawFd;
    unsafe {
        let own = libc::dup(1);
        if own < 0 || libc::dup2(2, 1) < 0 { fail("cannot divide the output") }
        std::fs::File::from_raw_fd(own)
    }
}

const SLOW: std::time::Duration = std::time::Duration::from_secs(3);

/// Every test runs in a program of its own.
pub fn test(tests: Vec<(&str, &str, rt::actors::Entry)>, threads: usize, as_json: bool) -> i32 {
    let mut out = as_json.then(kept_apart);
    let mut told = vec![];
    let (mut failed, count, mut last) = (0, tests.len(), "");
    for (name, file, entry) in tests {
        if file != last && !as_json { println!("{file}") }
        let begin = Instant::now();
        last = file;
        let (done, is_done) = std::sync::mpsc::channel::<()>();
        let shown = name.to_string();
        // Whoever waits for long wants to know what for. It is no part of the result.
        let teller = std::thread::spawn(move || if is_done.recv_timeout(SLOW) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            eprintln!("  ...     {shown} (still running after {} s)", SLOW.as_secs());
        });
        let (code, problem) = rt::actors::run(entry, true, threads);
        drop(done);
        let _ = teller.join();
        if code != 0 { failed += 1 }
        let problem = problem.trim_start_matches("main crashed: ");
        if as_json {
            told.push(json!({ "file": file, "name": name, "ok": code == 0, "milliseconds": begin.elapsed().as_millis() as u64, "message": problem.lines().map(str::trim_start).collect::<Vec<_>>().join("\n") }));
            continue;
        }
        println!("  {}  {name}", if code == 0 { "ok    " } else { "FAILED" });
        if code != 0 {
            problem.lines().for_each(|l| println!("          {}", l.trim_start()));
        }
    }
    if let Some(out) = &mut out {
        use std::io::Write;
        let _ = writeln!(out, "{}", json!({ "ok": failed == 0, "passed": count - failed, "failed": failed, "tests": told }));
        return (failed > 0) as i32;
    }
    println!("{} passed, {failed} failed", count - failed);
    (failed > 0) as i32
}

/// Writes files in the style of Eciton, or only says which ones are not. `-` stands for
/// what comes in, which goes out again.
fn format(paths: &[String], only_checks: bool) -> i32 {
    if paths == ["-"] {
        let text = std::io::read_to_string(std::io::stdin()).unwrap_or_else(|e| fail(format!("cannot read what comes in: {e}")));
        let text = syntax::keep(text);
        let new = syntax::format(text).unwrap_or_else(|e| fail(e.show("-", text)));
        if !only_checks { print!("{new}") }
        return (only_checks && new != text) as i32;
    }
    let mut files = vec![];
    let here = [".".to_string()];
    for path in if paths.is_empty() { &here } else { paths } {
        find_files(Path::new(path), true, &mut files).unwrap_or_else(|e| fail(format!("cannot read {path}: {e}")));
    }
    files.sort();
    let (mut is_wrong, mut changed) = (false, 0);
    for file in &files {
        let name = file.display().to_string();
        let name = name.trim_start_matches("./");
        let text = syntax::keep(std::fs::read_to_string(file).unwrap_or_else(|e| fail(format!("cannot read {name}: {e}"))));
        match syntax::format(text) {
            Ok(new) if new == text => {}
            Ok(new) => {
                changed += 1;
                println!("{name}");
                if !only_checks { std::fs::write(file, new).unwrap_or_else(|e| fail(format!("cannot write {name}: {e}"))) }
            }
            Err(e) => {
                eprintln!("{}", e.show(name, text));
                is_wrong = true;
            }
        }
    }
    println!("{changed} of {} files {}", files.len(), if only_checks { "need formatting" } else { "changed" });
    (is_wrong || only_checks && changed > 0) as i32
}

/// The files of Eciton in a folder. Packages belong to somebody else.
fn find_files(path: &Path, is_asked_for: bool, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    if path.is_dir() {
        let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        if !is_asked_for && (name.starts_with('.') || name == "packages" || name == "target" || path.is_symlink()) { return Ok(()) }
        for entry in path.read_dir()? { find_files(&entry?.path(), false, out)? }
    } else if is_asked_for || path.extension().is_some_and(|e| e == "etn") {
        path.metadata()?;
        out.push(path.into());
    }
    Ok(())
}

fn parse(files: &[String], as_json: bool) -> i32 {
    let mut code = 0;
    for file in files {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => syntax::keep(text),
            Err(e) => fail(format!("cannot read {file}: {e}")),
        };
        match syntax::parse(text) {
            Ok(program) if as_json => println!("{}", syntax::json(&program)),
            Ok(program) => {
                println!("{file}");
                syntax::outline(&program).iter().for_each(|line| println!("  {line}"));
            }
            Err(e) => {
                eprintln!("{}", e.show(file, text));
                code = 1;
            }
        }
    }
    code
}

//! What `eciton help` says: all commands at a glance, and everything about one of them.
use crate::release;

struct Command {
    name: &'static str,
    usage: &'static [&'static str],
    /// For the list, where a line has 80 columns.
    what: &'static str,
    more: &'static str,
    options: &'static [(&'static str, &'static str)],
}

const LOCAL: (&str, &str) = ("--local", "only on this computer, in eciton.local.toml");
const THREADS: (&str, &str) = ("--threads=<n>", "use this many threads, instead of one for each core");
const WATCH: (&str, &str) = ("--watch", "start again whenever a file of the program changes");
const TIME: (&str, &str) = ("--time", "show how long it took, and the memory it used");
const JSON: (&str, &str) = ("--json", "print it as JSON");
const IR: (&str, &str) = ("--ir", "show what the compiler gives to Cranelift");

const GROUPS: &[(&str, &[Command])] = &[
    ("Programs", &[
        Command { name: "new", usage: &["new [--web] <name>"], what: "Create a project", more: "", options: &[("--web", "start with an HTTP server")] },
        Command { name: "run", usage: &["run [options] [file | folder] [arguments]"], what: "Run a program", more: "Options stand before the file. Everything after it goes to the program.", options: &[
            WATCH, THREADS, TIME, ("--profile[=<file>]", "show which functions took the time, and write a file\nfor https://speedscope.app (default: profile.folded)"), IR,
        ] },
        Command { name: "build", usage: &["build [options] [file | folder] [output]"], what: "Build an executable that runs without Eciton", more: "", options: &[("--for <system>", "build for aarch64-linux or x86_64-linux")] },
        Command { name: "do", usage: &["do [name] [arguments]"], what: "Run a script of the project", more: "It runs scripts/<name>.etn, or <package>.<name> of a package.\nWithout a name, it lists the scripts.", options: &[] },
        Command { name: "repl", usage: &["repl [folder]"], what: "Run code line by line", more: "In a project, the code can import its files.", options: &[] },
        Command { name: "top", usage: &["top [options] [pid]"], what: "Inspect a running program", more: "It shows its actors, messages, memory and requests.", options: &[("--once", "print one snapshot and stop"), ("--json", "print it as JSON")] },
    ]),
    ("Code", &[
        Command { name: "test", usage: &["test [options] [folder | files]"], what: "Run tests", more: "", options: &[
            ("--only=<text>", "run only the tests with this text in their name"), WATCH,
            ("--coverage", "show how much of each file the tests ran"), ("--coverage=<path>", "show the lines they missed in a file or a folder"), ("--coverage=lcov.info", "write that file for other tools"),
            JSON, THREADS, TIME, IR,
        ] },
        Command { name: "check", usage: &["check [file | folder]"], what: "Find mistakes without running anything", more: "", options: &[JSON] },
        Command { name: "format", usage: &["format [--check] [files | folders]"], what: "Format code", more: "", options: &[("--check", "change nothing, and fail if a file needs it")] },
        Command { name: "docs", usage: &["docs [options] [folder] [output]"], what: "Generate documentation", more: "It is made from the comments in the code and from docs/*.md.", options: &[("--check", "only look for mistakes"), ("--serve", "show it at http://localhost:4400")] },
        Command { name: "parse", usage: &["parse [--json] <files>"], what: "Print the syntax tree of a file", more: "", options: &[JSON] },
    ]),
    ("Packages", &[
        Command { name: "add", usage: &["add <repository>[@version]", "add [--local] <folder>"], what: "Add a package", more: "For example: eciton add github.com/ana/greetings", options: &[LOCAL] },
        Command { name: "remove", usage: &["remove [--local] <name>"], what: "Remove a package", more: "", options: &[LOCAL] },
        Command { name: "update", usage: &["update [names]"], what: "Update packages to the newest compatible versions", more: "Without a name, it updates all of them.", options: &[] },
        Command { name: "fetch", usage: &["fetch"], what: "Download all packages of the project", more: "run, test, check and build download what is missing on their own.", options: &[] },
    ]),
    ("Other", &[
        Command { name: "lsp", usage: &["lsp"], what: "Start the language server for editors", more: "It speaks over standard input and output.", options: &[] },
        Command { name: "version", usage: &["version"], what: "Print the version", more: "", options: &[] },
        Command { name: "help", usage: &["help [command]", "help <module | name | words>", "help language"], what: "Explain a command, or look something up", more: "For example: eciton help lists.map, or eciton help \"random number\".\nIn a project, it also knows the packages.", options: &[] },
    ]),
];

fn named(name: &str) -> Option<&'static Command> {
    let name = if name == "fmt" { "format" } else { name };
    GROUPS.iter().flat_map(|(_, all)| *all).find(|c| c.name == name)
}

fn all() -> String {
    let mut out = format!("{}\n\nUsage: eciton <command> [arguments]\n", release::shown());
    for (group, commands) in GROUPS {
        out += &format!("\n{group}:\n");
        for c in *commands { out += &format!("  {:<9}{}\n", c.name, c.what) }
    }
    out + "\n`eciton help <command>` shows its options, and `eciton help lists.map` looks\nsomething up.\n"
}

fn about(c: &Command) -> String {
    let mut out = format!("{}.\n\n", c.what);
    for (i, usage) in c.usage.iter().enumerate() { out += &format!("{} eciton {usage}\n", if i == 0 { "Usage:" } else { "      " }) }
    if !c.more.is_empty() { out += &format!("\n{}\n", c.more) }
    if c.options.is_empty() { return out }
    let wide = c.options.iter().map(|(name, _)| name.len()).max().unwrap_or(0) + 2;
    out += "\nOptions:\n";
    for (name, what) in c.options { out += &format!("  {name:<wide$}{}\n", what.replace('\n', &format!("\n{}", " ".repeat(wide + 2)))) }
    out
}

/// For somebody who asked, about a command or about something in the library.
pub fn show(words: &[&str]) -> i32 {
    let Some(first) = words.first() else {
        print!("{}", all());
        return 0;
    };
    if words.len() == 1 && let Some(command) = named(first) {
        print!("{}", about(command));
        return 0;
    }
    let asked = words.join(" ");
    let here = std::env::current_dir().ok();
    let root = here.as_deref().and_then(|d| d.ancestors().find(|d| d.join("eciton.toml").is_file()));
    match crate::docs::lookup(&asked, root) {
        Some(text) => {
            print!("{text}");
            0
        }
        None => {
            eprintln!("nothing here is called `{asked}`, or has these words. `eciton help` lists the commands, `eciton help lists` shows a module, and `eciton help language` the whole language");
            2
        }
    }
}

/// For somebody who wrote something that Eciton does not know.
pub fn wrong(name: &str) -> i32 {
    match named(name) {
        Some(command) => eprint!("`eciton {name}` cannot be used like that.\n\n{}", about(command)),
        None => eprintln!("there is no command `{name}`. `eciton help` lists all of them"),
    }
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_a_terminal() {
        let texts = GROUPS.iter().flat_map(|(_, all)| *all).map(about).chain([all()]);
        for line in texts.flat_map(|t| t.lines().map(str::to_string).collect::<Vec<_>>()) { assert!(line.chars().count() <= 80, "{line}") }
    }
}

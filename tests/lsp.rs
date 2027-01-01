//! Talks to `eciton lsp` as an editor does.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

struct Editor {
    server: Child,
    from: BufReader<ChildStdout>,
    root: PathBuf,
    problems: Vec<(String, Vec<Value>)>, // as they came
    count: u64,
}

impl Editor {
    /// Starts the server in a new project with these files.
    fn new(name: &str, files: &[(&str, &str)]) -> Editor {
        let root = std::env::temp_dir().join(format!("eciton-lsp-{}-{name}", std::process::id()));
        for (file, text) in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let root = root.canonicalize().unwrap();
        let mut server = Command::new(env!("CARGO_BIN_EXE_eciton")).arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let from = BufReader::new(server.stdout.take().unwrap());
        let mut e = Editor { server, from, root, problems: vec![], count: 0 };
        let can = json!({ "textDocument": { "completion": { "completionItem": { "snippetSupport": true } } } });
        assert_eq!(e.ask("initialize", json!({ "capabilities": can }))["capabilities"]["hoverProvider"], true);
        e.tell("initialized", json!({}));
        e
    }

    fn uri(&self, file: &str) -> String {
        format!("file://{}", self.root.join(file).display())
    }

    fn write(&mut self, m: Value) {
        let body = m.to_string();
        write!(self.server.stdin.as_mut().unwrap(), "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    }

    fn read(&mut self) -> Value {
        let mut length = 0;
        loop {
            let mut line = String::new();
            assert!(self.from.read_line(&mut line).unwrap() > 0, "the server is gone");
            if line.trim().is_empty() { break }
            length = line.trim().strip_prefix("Content-Length: ").unwrap().parse().unwrap();
        }
        let mut body = vec![0; length];
        self.from.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    fn tell(&mut self, method: &str, params: Value) {
        self.write(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.whole(method, params)["result"].take()
    }

    /// The whole answer, which can be an error.
    fn whole(&mut self, method: &str, params: Value) -> Value {
        self.count += 1;
        let id = self.count;
        self.write(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let m = self.read();
            if m["id"] == id { return m }
            assert_eq!(m["method"], "textDocument/publishDiagnostics");
            let uri = m["params"]["uri"].as_str().unwrap().rsplit('/').next().unwrap().to_string();
            self.problems.push((uri, m["params"]["diagnostics"].as_array().unwrap().clone()));
        }
    }

    fn open(&mut self, file: &str) {
        let text = std::fs::read_to_string(self.root.join(file)).unwrap();
        let uri = self.uri(file);
        self.tell("textDocument/didOpen", json!({ "textDocument": { "uri": uri, "languageId": "eciton", "version": 1, "text": text } }));
    }

    fn change(&mut self, file: &str, text: &str) {
        let uri = self.uri(file);
        self.tell("textDocument/didChange", json!({ "textDocument": { "uri": uri, "version": 2 }, "contentChanges": [{ "text": text }] }));
    }

    /// Asks about a place. Lines and columns count from 0.
    fn at(&mut self, what: &str, file: &str, line: u32, col: u32) -> Value {
        let uri = self.uri(file);
        self.ask(&format!("textDocument/{what}"), json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": col } }))
    }

    fn hover(&mut self, file: &str, line: u32, col: u32) -> String {
        self.at("hover", file, line, col)["contents"]["value"].as_str().unwrap_or("").replace("```eciton\n", "").replace("\n```", "")
    }

    /// The file and the line that a definition leads to.
    fn definition(&mut self, file: &str, line: u32, col: u32) -> (String, u64, u64) {
        let d = self.at("definition", file, line, col);
        let start = &d["range"]["start"];
        let uri = d["uri"].as_str().unwrap_or("").rsplit('/').next().unwrap().to_string();
        (uri, start["line"].as_u64().unwrap_or(0), start["character"].as_u64().unwrap_or(0))
    }

    fn offers(&mut self, file: &str, line: u32, col: u32) -> Vec<String> {
        let mut list: Vec<String> = self.items(file, line, col).iter().map(|o| o["label"].as_str().unwrap().to_string()).collect();
        list.sort();
        list
    }

    /// The same with everything that an editor hears about them, the best first.
    fn items(&mut self, file: &str, line: u32, col: u32) -> Vec<Value> {
        let mut list = self.at("completion", file, line, col)["items"].as_array().cloned().unwrap_or_default();
        list.sort_by_key(|o| o["sortText"].as_str().unwrap_or("9").to_string());
        list
    }

    /// What is shown about a file now.
    fn messages(&mut self, file: &str) -> Vec<String> {
        self.at("documentSymbol", file, 0, 0);
        let last = self.problems.iter().rev().find(|p| p.0 == file.rsplit('/').next().unwrap());
        last.map_or(vec![], |p| p.1.iter().map(|d| d["message"].as_str().unwrap().to_string()).collect())
    }

    fn leave(mut self) {
        self.ask("shutdown", Value::Null);
        self.tell("exit", Value::Null);
        assert!(self.server.wait().unwrap().success());
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

const MAIN: &str = r#"import hello.users
import io
## How many there are.
LIMIT = 3

type Shape = Circle(radius: Float) | Dot
registry counters: Counter

actor Counter(first: Int) do
  state total: Int = first

  on Add(n: Int) do
    next with (total: total + n)
  end

  on Total() Int, do: total
end

fn main() do
  user = users.find("👋", LIMIT)
  counter = spawn Counter(1) as counters("a")
  counter ! Add(user.age)
  sum = counter !? Total()
  match Circle(radius: 1.5) do
    Circle(radius: r) -> io.print(r, sum, user.name)
    Dot -> io.print("dot")
  end
end
"#;

const USERS: &str = r#"pub struct User do
  name: String
  age: Int
end

## Looks somebody up.
## There is always one.
pub fn find(name: String, age: Int) User, do: User(name:, age:)

fn hidden() Int, do: 1
"#;

fn files() -> [(&'static str, &'static str); 4] {
    [("eciton.toml", "[package]\nname = \"hello\"\n"), ("src/main.etn", MAIN), ("src/users.etn", USERS),
        ("tests/users_test.etn", "import hello.users\nimport assert\ntest \"age\" do\n  assert.equal(users.find(\"a\", 2).age, 2)\nend\n")]
}

#[test]
fn knows_every_name() {
    let mut e = Editor::new("names", &files());
    e.open("src/main.etn");
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new());
    let cases = [
        (0, 14, "module users", ("users.etn", 0, 0)),
        (19, 3, "user: User", ("main.etn", 19, 2)),
        (19, 10, "module users", ("users.etn", 0, 0)),
        (19, 16, "fn find(name: String, age: Int) User\n\nfrom `hello.users`\n\nLooks somebody up.\nThere is always one.", ("users.etn", 7, 7)),
        (19, 26, "LIMIT: Int\n\nHow many there are.", ("main.etn", 3, 0)),
        (20, 20, "actor Counter(first: Int)\n  on Add(n: Int)\n  on Total() Int", ("main.etn", 8, 6)),
        (20, 34, "registry counters: Counter", ("main.etn", 6, 9)),
        (21, 13, "on Add(n: Int)", ("main.etn", 11, 5)),
        (21, 22, "age: Int\n\nfrom `hello.users`", ("users.etn", 2, 2)),
        (22, 19, "on Total() Int", ("main.etn", 15, 5)),
        (12, 16, "state total: Int", ("main.etn", 9, 8)),
        (12, 30, "n: Int", ("main.etn", 11, 9)),
        (9, 22, "first: Int", ("main.etn", 8, 14)),
        (23, 10, "Circle(radius: Float)\n# a shape of Shape", ("main.etn", 5, 13)),
        (24, 35, "r: Float", ("main.etn", 24, 19)),
        (24, 29, "fn print(values, ...)\n\nfrom `io`\n\nWrites its arguments on one line, with spaces between them. It takes any number of values, of any types, which only\nthis function can. A function of your own takes a list or a tuple.", ("io.etn", 4, 14)),
        (18, 0, "", ("", 0, 0)),
    ];
    for (line, col, show, (file, to, at)) in cases {
        assert_eq!(e.hover("src/main.etn", line, col), show, "at {line}:{col}");
        assert_eq!(e.definition("src/main.etn", line, col), (file.to_string(), to, at), "at {line}:{col}");
    }
    e.open("tests/users_test.etn");
    assert_eq!(e.definition("tests/users_test.etn", 3, 25), ("users.etn".into(), 7, 7));
    let symbols = e.at("documentSymbol", "src/main.etn", 0, 0);
    let names: Vec<&str> = symbols.as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["LIMIT", "Shape", "counters", "Counter", "main"]);
    assert_eq!(symbols[3]["children"].as_array().unwrap().len(), 3);
    e.leave();
}

#[test]
fn shows_mistakes_while_typing() {
    let mut e = Editor::new("mistakes", &files());
    e.open("src/main.etn");
    e.open("src/users.etn");
    // The text in the editor counts, and not the one on the disk.
    e.change("src/users.etn", &USERS.replace("age: Int) User, do: User(name:, age:)", "age: String) User, do: User(name:, age: 1)"));
    assert_eq!(e.messages("src/main.etn"), ["`age` in `find` expects String, got Int"]);
    e.change("src/users.etn", "pub fn find(");
    assert_eq!(e.messages("src/users.etn").len(), 1);
    e.change("src/users.etn", USERS);
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new());
    assert_eq!(e.messages("src/users.etn"), Vec::<String>::new());
    e.change("src/main.etn", &MAIN.replace("  user = ", "  unused = 1\n  user = "));
    assert_eq!(e.messages("src/main.etn"), ["`unused` is never used. Take it out, write `_` for it, or end the line with `# --ignore`"]);
    e.leave();
}

#[test]
fn offers_what_fits() {
    let mut e = Editor::new("offers", &files());
    e.open("src/main.etn");
    let with = |line: &str| MAIN.replace("  sum = counter", &format!("  {line}\n  sum = counter"));
    let has = |list: &[String], name: &str| list.iter().any(|l| l == name);
    e.change("src/main.etn", &with("users."));
    assert_eq!(e.offers("src/main.etn", 22, 8), ["User", "find"]);
    e.change("src/main.etn", &with("io.print(user.a)"));
    assert_eq!(e.offers("src/main.etn", 22, 17), ["age", "io.print", "json.write", "name", "strings.from"]);
    e.change("src/main.etn", &with("time."));
    assert_eq!(e.offers("src/main.etn", 22, 7), ["Date", "Zone", "date", "format", "infinity", "local_zone", "moment", "now", "offset", "parse", "parse_iso", "pause", "sleep", "ticks", "to_iso", "weekday", "zone"]);
    e.change("src/main.etn", &with("user.name |> strings.up"));
    let list = e.offers("src/main.etn", 22, 25);
    assert!(has(&list, "upper") && !has(&list, "sort"), "{list:?}");
    e.change("src/main.etn", &with("counter ! "));
    assert!(has(&e.offers("src/main.etn", 22, 12), "Add"));
    e.change("src/main.etn", &with("x = us"));
    let list = e.offers("src/main.etn", 22, 8);
    assert!(["user", "users", "counter", "LIMIT", "io", "panic", "Circle", "match"].iter().all(|n| has(&list, n)), "{list:?}");
    assert!(!has(&list, "total") && !has(&list, "eciton_is_here"));
    // Nothing of a module can stand between the messages of an actor, and this file is broken
    // further down. What the module has is offered all the same.
    let inside = MAIN.replace("  on Add(n", "  lists.\n\n  on Add(n");
    for text in [inside.clone(), with("lists.").replace("Dot ->", "Dot = ->")] {
        let line = text.lines().position(|l| l == "  lists.").unwrap() as u32;
        e.change("src/main.etn", &text);
        assert!(has(&e.offers("src/main.etn", line, 8), "map"));
    }
    e.change("src/main.etn", &inside.replace("lists.", "users."));
    assert_eq!(e.offers("src/main.etn", 11, 8), ["User", "find"]);
    // Nothing fits after this, but the names of the file are known from before.
    e.change("src/main.etn", &with("x = = us"));
    assert!(has(&e.offers("src/main.etn", 22, 10), "main"));
    e.leave();
}

/// The text after an edit of an action or of something that was offered.
fn edited(text: &str, edit: &Value) -> String {
    let line = edit["range"]["start"]["line"].as_u64().unwrap() as usize;
    assert_eq!((&edit["range"]["start"], &edit["range"]["start"]["character"]), (&edit["range"]["end"], &json!(0)));
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    lines.insert(line, edit["newText"].as_str().unwrap());
    lines.concat()
}

#[test]
fn allows_names_nobody_uses() {
    let code = "import io\n\nfn main() do\n  a = 1\n  b = 2 # two\n  io.print(3)\nend\n";
    let mut e = Editor::new("unused", &files());
    e.open("src/main.etn");
    e.change("src/main.etn", code);
    let uri = e.uri("src/main.etn");
    assert_eq!(e.messages("src/main.etn").len(), 2);
    let mut text = code.to_string();
    for line in [3, 4] {
        let at = json!({ "line": line, "character": 3 });
        let all = e.ask("textDocument/codeAction", json!({ "textDocument": { "uri": uri }, "range": { "start": at, "end": at }, "context": { "diagnostics": [] } })).as_array().unwrap().clone();
        assert_eq!(all.len(), 1);
        // It is put at the end of the line.
        let edit = &all[0]["edit"]["changes"][&uri][0];
        let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
        let end = json!({ "line": line, "character": lines[line].len() });
        assert_eq!(edit["range"], json!({ "start": end, "end": end }));
        lines[line] += edit["newText"].as_str().unwrap();
        text = lines.join("\n");
    }
    assert_eq!(text, code.replace("a = 1", "a = 1  # --ignore").replace("# two", "# two  # --ignore"));
    e.change("src/main.etn", &text);
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new());
    e.leave();
}

#[test]
fn adds_imports() {
    let code = "# About this file.\n\nfn main() do\n  io.print(lists.sum([1]))\n  io.print(users.find(\"a\", 1))\nend\n";
    let mut e = Editor::new("imports", &files());
    e.open("src/main.etn");
    e.change("src/main.etn", code);
    let uri = e.uri("src/main.etn");
    let mut actions = |line: u32, context: Value| {
        let at = json!({ "line": line, "character": 3 });
        e.ask("textDocument/codeAction", json!({ "textDocument": { "uri": uri }, "range": { "start": at, "end": at }, "context": context })).as_array().unwrap().clone()
    };
    let titles = |l: &[Value]| l.iter().map(|a| a["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let quick = json!({ "diagnostics": [], "only": ["quickfix"] });
    assert_eq!(titles(&actions(3, quick.clone())), ["Add `import io`", "Add `import lists`", "Add all missing imports"]);
    // `io` is only a mistake where it is used first, but can be added here as well.
    let here = actions(4, quick.clone());
    assert_eq!(titles(&here), ["Add `import io`", "Add `import hello.users`", "Add all missing imports"]);
    let edit = |a: &Value| a["edit"]["changes"][&uri][0].clone();
    assert_eq!(edited(code, &edit(&here[0])), code.replace("fn main", "import io\n\nfn main"));
    assert_eq!(titles(&actions(0, quick)), Vec::<String>::new());
    let all = actions(0, json!({ "diagnostics": [], "only": ["source"] }));
    assert_eq!(titles(&all), ["Add all missing imports"]);
    let mended = edited(code, &edit(&all[0]));
    assert_eq!(mended, code.replace("fn main", "import hello.users\nimport io\nimport lists\n\nfn main"));
    e.change("src/main.etn", &mended);
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new());

    // Whoever takes something of a module gets the import too, below the others.
    let code = MAIN.replace("  sum = counter", "  strings.\n  sum = counter");
    e.change("src/main.etn", &code);
    let list = e.items("src/main.etn", 22, 10);
    let upper = list.iter().find(|o| o["label"] == "upper").unwrap();
    assert_eq!(edited(&code, &upper["additionalTextEdits"][0]), code.replace("import io\n", "import io\nimport strings\n"));
    e.change("src/main.etn", &code.replace("strings.", "io."));
    let list = e.items("src/main.etn", 22, 5);
    assert!(list.iter().all(|o| o.get("additionalTextEdits").is_none()), "{list:?}");
    e.change("src/main.etn", &code.replace("strings.", "x = stri"));
    let list = e.items("src/main.etn", 22, 10);
    let of = |name: &str| list.iter().find(|o| o["label"] == name).unwrap()["additionalTextEdits"][0]["newText"].clone();
    assert_eq!((of("strings"), of("io")), ("import strings\n".into(), Value::Null));
    e.leave();
}

#[test]
fn survives_nonsense() {
    let mut e = Editor::new("nonsense", &files());
    e.open("src/main.etn");
    for (i, _) in MAIN.char_indices().step_by(23) {
        e.change("src/main.etn", &MAIN[..i]);
        let line = MAIN[..i].matches('\n').count() as u32;
        e.offers("src/main.etn", line, 3);
        e.hover("src/main.etn", line, 3);
        e.hover("src/main.etn", 9999, 9999);
    }
    assert_eq!(e.ask("eciton/unknown", json!({})), Value::Null);
    e.leave();
}

#[test]
fn knows_packages() {
    let main = "import greet\nimport loud\n\nfn main() do\n  greet.hello()\nend\n";
    let toml = "[package]\nname = \"app\"\n\n[dependencies]\nloud = { git = \"x.y/loud\", version = \"1.0.0\" }\n";
    let mut e = Editor::new("packages", &[("eciton.toml", toml), ("src/main.etn", main), ("packages/greet/src/greet.etn", "import greet.words\n\n## Says it.\npub fn hello() String, do: words.all()\n"), ("packages/greet/src/words.etn", "pub fn all() String, do: \"hi\"\n")]);
    e.open("src/main.etn");
    let all = e.messages("src/main.etn");
    assert!(all.iter().any(|m| m.contains("cannot find `loud`. Looked for packages/loud/loud.etn. `eciton fetch` gets this package")), "{all:?}");
    e.change("src/main.etn", &main.replace("import loud\n", ""));
    assert!(e.hover("src/main.etn", 3, 9).contains("Says it."));
    assert_eq!(e.definition("src/main.etn", 3, 9).0, "greet.etn");
    e.leave();
}

/// A package that is a folder beside the project is looked at there, also what is not saved yet.
#[test]
fn knows_packages_in_folders() {
    let greet = "## Says it.\npub fn hello() String, do: \"hi\"\n";
    let mut e = Editor::new("folders", &[
        ("app/eciton.toml", "[package]\nname = \"app\"\n\n[dependencies]\ngreet = { path = \"../greet\" }\nlost = { path = \"../lost\" }\n"),
        ("app/src/main.etn", "import greet\nimport io\n\nfn main() do\n  io.print(greet.hello())\nend\n"),
        ("greet/eciton.toml", "[package]\nname = \"greet\"\n"), ("greet/src/greet.etn", greet),
    ]);
    e.open("app/src/main.etn");
    assert_eq!(e.messages("app/src/main.etn"), [""; 0]);
    assert!(e.hover("app/src/main.etn", 4, 18).contains("Says it."));
    let to = e.at("definition", "app/src/main.etn", 4, 18);
    assert_eq!(to["uri"], e.uri("greet/src/greet.etn").as_str());
    e.open("greet/src/greet.etn");
    e.change("greet/src/greet.etn", &greet.replace("hello", "hallo"));
    let all = e.messages("app/src/main.etn");
    assert!(all.iter().any(|m| m.contains("hello")), "{all:?}");
    e.change("greet/src/greet.etn", greet);
    assert_eq!(e.messages("app/src/main.etn"), [""; 0]);
    // It has other users, whose places nobody here knows.
    let uri = e.uri("app/src/main.etn");
    let refused = e.whole("textDocument/rename", json!({ "textDocument": { "uri": uri }, "position": { "line": 4, "character": 18 }, "newName": "hallo" }));
    assert!(refused["error"]["message"].as_str().unwrap().contains("`hello` belongs to the package `greet`"), "{refused}");
    e.change("app/src/main.etn", "import lost\n\nfn main(), do: lost.f()\n");
    let all = e.messages("app/src/main.etn");
    assert!(all.iter().any(|m| m.contains("cannot find `lost`") && m.contains("There is no folder ../lost, where the package `lost` should be")), "{all:?}");
    e.leave();
}

#[test]
fn a_project_hides_a_package_with_its_name() {
    let mut e = Editor::new("hides", &[
        ("app/eciton.toml", "[package]\nname = \"game\"\n\n[dependencies]\ngame = { path = \"../game\" }\n"),
        ("app/src/main.etn", "import game.physics\n\nfn main(), do: physics.fall()\n"),
        ("game/eciton.toml", "[package]\nname = \"game\"\n"), ("game/src/game.etn", ""), ("game/src/physics.etn", "pub fn fall() do\nend\n"),
    ]);
    e.open("app/src/main.etn");
    let all = e.messages("app/src/main.etn");
    assert!(all.iter().any(|m| m.contains("This project has the same name as the package `game`, and so hides it")), "{all:?}");
    e.leave();
}

#[test]
fn knows_protocols() {
    let code = "protocol Heard do\n  on Heard(text: String)\n  on Count() Int\nend\n\nfn tell(to: Address[Heard]) do\n  to ! He\nend\n\nfn main() do\nend\n";
    let mut e = Editor::new("protocols", &[("a.etn", code)]);
    e.open("a.etn");
    let shown = "protocol Heard\n  on Heard(text: String)\n  on Count() Int";
    assert_eq!(e.hover("a.etn", 0, 11), shown);
    assert_eq!(e.hover("a.etn", 5, 21), shown);
    assert_eq!(e.definition("a.etn", 5, 21), ("a.etn".into(), 0, 9));
    let list = e.offers("a.etn", 6, 9);
    assert_eq!(list[..2], ["Count", "Heard"]);
    e.leave();
}

#[test]
fn knows_traits() {
    let code = "trait Shape do\n  ## In square metres\n  fn area(shape: Self) Int\nend\n\nimpl Shape for Int do\n  fn area(n), do: n\nend\n\nfn twice[T: Shape](x: T) Int do\n  Shape.area(x)\nend\n\nfn main() do\n  Shape.ar\nend\n";
    let mut e = Editor::new("traits", &[("a.etn", code)]);
    e.open("a.etn");
    let shown = "trait Shape\n  fn area(shape: Self) Int";
    assert_eq!(e.hover("a.etn", 0, 7), shown);
    assert_eq!(e.hover("a.etn", 5, 6), shown);
    assert_eq!(e.hover("a.etn", 9, 13), shown);
    assert!(e.hover("a.etn", 10, 9).starts_with("fn area(shape: Self) Int"));
    assert_eq!(e.definition("a.etn", 10, 3), ("a.etn".into(), 0, 6));
    assert_eq!(e.definition("a.etn", 10, 9), ("a.etn".into(), 2, 5));
    assert_eq!(e.definition("a.etn", 6, 6), ("a.etn".into(), 2, 5));
    assert_eq!(e.offers("a.etn", 14, 10), ["area"]);
    e.leave();
}

#[test]
fn knows_messages_of_functions() {
    let code = "actor Sum() do\n  on Add(n: Int), do: io.print(n)\n  on Total() Int, do: 1\nend\n\nfn main() do\n  sum = spawn Sum()\n  sum |> actors.cast(Ad(1))\n  sum |> actors.call(Total()) |> io.print\nend\n";
    let mut e = Editor::new("calls", &[("a.etn", code)]);
    e.open("a.etn");
    assert!(e.hover("a.etn", 7, 17).starts_with("fn cast(to: Address[A], message, delay?) Address[A]"));
    assert_eq!(e.hover("a.etn", 8, 22), "on Total() Int");
    assert_eq!(e.definition("a.etn", 8, 22), ("a.etn".into(), 2, 5));
    let list = e.offers("a.etn", 7, 23);
    assert!(list[..2] == ["Add", "Total"], "{list:?}");
    e.leave();
}

/// Every name of the library says what it is for, on hover, in completions and in calls.
#[test]
fn explains_the_library() {
    let mut e = Editor::new("library", &files());
    e.open("src/main.etn");
    let modules = ["actors", "assert", "bytes", "csv", "files", "http", "ids", "io", "json", "lists", "maps", "math", "options", "queues", "random", "reflection", "results", "sets", "sqlite", "strings", "system", "tasks", "tcp", "time", "urls", "validations", "yaml", "args"];
    for m in modules {
        let text = format!("import {m}\n\nfn main() do\n  {m}.\nend\n");
        e.change("src/main.etn", &text.replace(&format!("  {m}.\n"), ""));
        assert!(!e.hover("src/main.etn", 0, 8).trim_start_matches(&format!("module {m}")).is_empty(), "{m}");
        e.change("src/main.etn", &text);
        let list = e.items("src/main.etn", 3, m.len() as u32 + 3);
        assert!(!list.is_empty());
        for o in list {
            // The shapes of Json say it themselves.
            assert!(o["documentation"]["value"].is_string() || o["kind"] == 20, "{m}: {o}");
        }
    }
    let text = "import http\nimport tcp\n\nfn f(r: Request, s: Address[Socket], n: Option[Int]) U8 do\n  s ! Send(b\"a\")\n  x = None\n  panic(r.path, x, n, Some(1))\nend\n";
    e.change("src/main.etn", text);
    for (line, col, want) in [(3, 9, "An HTTP request"), (3, 22, "A typed reference to an actor"), (3, 31, "A TCP connection."), (3, 42, "An optional value"), (3, 49, "A signed 64-bit integer"),
        (3, 55, "An unsigned 8-bit integer, from 0 to 255"), (4, 7, "Sends bytes."), (5, 7, "without a value"), (6, 3, "Crashes the current actor"), (6, 24, "that contains a value")] {
        let shown = e.hover("src/main.etn", line, col);
        assert!(shown.contains(want), "at {line}:{col}: {shown}");
    }
    e.leave();
}

#[test]
fn shows_what_a_call_takes() {
    let mut e = Editor::new("calls-files", &files());
    e.open("src/main.etn");
    let mut at = |line: &str| {
        e.change("src/main.etn", &MAIN.replace("  sum = counter", &format!("  {line}\n  sum = counter")));
        let help = e.at("signatureHelp", "src/main.etn", 22, 2 + line.encode_utf16().count() as u32);
        let Some(n) = help["activeSignature"].as_u64() else { return "nothing".to_string() };
        let one = &help["signatures"][n as usize];
        let label = one["label"].as_str().unwrap();
        let part = &one["parameters"][help["activeParameter"].as_u64().unwrap() as usize]["label"];
        let part = part[0].as_u64().map_or("-", |a| &label[a as usize..part[1].as_u64().unwrap() as usize]);
        format!("{label} | {part} | {}", one["documentation"]["value"].as_str().unwrap().lines().next().unwrap_or(""))
    };
    assert_eq!(at("lists.map("), "map[A, B](list: List[A], f: fn(A) B) List[B] | list: List[A] | Applies a function to every item.");
    assert!(at("[1] |> lists.map(").contains("| f: fn(A) B |"));
    assert!(at("io.print(1, 2, 3, ").starts_with("print(values, ...) | ... | Writes"));
    assert_eq!(at("io.print(users.find(\"👋\", "), "find(name: String, age: Int) User | age: Int | Looks somebody up.");
    assert!(at("counter |> actors.cast(").contains("| message |"));
    assert!(at("counter ! Add(").starts_with("on Add(n: Int) | n: Int |"));
    assert!(at("cast Add(").starts_with("on Add(n: Int) | n: Int |"));
    assert!(at("counter |> cast Add(").starts_with("on Add(n: Int) | n: Int |"));
    assert!(at("spawn Counter(").starts_with("actor Counter(first: Int) | first: Int |"));
    assert!(at("x = Circle(").starts_with("Circle(radius: Float) | radius: Float |"));
    assert!(at("panic(").ends_with("Crashes the current actor with `message` as the reason. A supervisor can restart it."));
    assert_eq!(at("x = ("), "nothing");
    e.leave();
    // A file that never could be read knows the library anyway.
    let mut e = Editor::new("calls-broken", &[("a.etn", "import b\nfn main() do\n  io.print(b.f("), ("packages/b/b.etn", "pub fn f(n: Int) Int, do: n\n")]);
    e.open("a.etn");
    assert_eq!(e.at("signatureHelp", "a.etn", 2, 11)["signatures"][0]["label"], "print(values, ...)");
    assert_eq!(e.at("signatureHelp", "a.etn", 2, 15)["signatures"][0]["label"], "f(n: Int) Int");
    e.leave();
}

#[test]
fn formats_a_file() {
    let mut e = Editor::new("format", &files());
    e.open("src/main.etn");
    let mut edits = |text: &str| {
        e.change("src/main.etn", text);
        e.at("formatting", "src/main.etn", 0, 0)
    };
    // Only what is different is sent, so the cursor and folds elsewhere stay.
    let list = edits("fn main() do\n  a = 1\n b=\"👋\"\n  c = 3\nend\n");
    assert_eq!(list, json!([{ "range": { "start": { "line": 2, "character": 0 }, "end": { "line": 2, "character": 7 } }, "newText": "  b = \"👋\"" }]));
    assert_eq!(edits("x = 1\n\n\n\ny = 2")[0]["newText"], "y = 2\n");
    assert_eq!(edits("x = 1\n"), json!([]));
    assert_eq!(edits("fn main( do\n"), json!([]), "a mistake");
    e.leave();
}

/// Whoever works on Eciton itself opens its library, whose files may do more than others.
#[test]
fn checks_files_of_the_library() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/library");
    let mut files: Vec<(String, String)> = std::fs::read_dir(dir).unwrap().map(|f| {
        let path = f.unwrap().path();
        (format!("src/library/{}", path.file_name().unwrap().to_str().unwrap()), std::fs::read_to_string(path).unwrap())
    }).collect();
    assert!(files.len() > 15);
    let names: Vec<String> = files.iter().map(|f| f.0.clone()).collect();
    files.push(("src/rt/library.rs".into(), String::new()));
    let all: Vec<(&str, &str)> = files.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    let mut e = Editor::new("whole-library", &all);
    // All of them first: the server looks at every open file again after each change.
    for name in &names { e.open(name) }
    for name in &names {
        assert_eq!(e.messages(name), Vec::<String>::new(), "{name}");
        // It has been looked at, and did not only say nothing.
        assert!(e.at("documentSymbol", name, 0, 0).is_array(), "{name}");
    }
    // What is typed counts, and not what this Eciton was built with.
    let code = "## Twice.\npub fn twice(n: Int) Int, do: n * 2\n\npub fn more(n: Int) Int, do: twice(n) + lists.length([n])\n\npub extern fn sqrt(x: Float) Float\n";
    e.change("src/library/math.etn", code);
    assert_eq!(e.messages("src/library/math.etn"), Vec::<String>::new());
    assert!(e.hover("src/library/math.etn", 3, 31).starts_with("fn twice(n: Int) Int"));
    assert_eq!(e.definition("src/library/math.etn", 3, 31), ("math.etn".into(), 1, 7));
    let list = e.items("src/library/math.etn", 3, 48);
    let length = list.iter().find(|o| o["label"] == "length").unwrap();
    assert!(length["additionalTextEdits"].is_null());
    e.change("src/library/math.etn", &code.replace("n * 2", "\"\""));
    assert_eq!(e.messages("src/library/math.etn"), ["`twice` expects Int, got String"]);
    e.change("src/library/math.etn", "pub fn (");
    assert_eq!(e.messages("src/library/math.etn").len(), 1);
    e.leave();

    // Anywhere else it is a file like any other.
    let mut e = Editor::new("own-library", &[("src/library/math.etn", "pub extern fn sqrt(x: Float) Float\n")]);
    e.open("src/library/math.etn");
    assert_eq!(e.messages("src/library/math.etn"), ["a function of C stands with its library: extern \"libz.so.1\" do ... end"]);
    e.leave();
}

#[test]
fn knows_annotations() {
    let code = "import json\n\nannotation Column(name: String)\n\npub struct User do\n  @json.Name(\"userName\")\n  name: String\nend\n";
    let mut e = Editor::new("notes", &[("src/main.etn", code)]);
    e.open("src/main.etn");
    assert!(e.hover("src/main.etn", 5, 9).starts_with("annotation Name(value: String)"));
    e.change("src/main.etn", &code.replace("json.Name(\"userName\")", "json."));
    assert_eq!(e.offers("src/main.etn", 5, 8), ["Name"]);
    e.change("src/main.etn", &code.replace("json.Name(\"userName\")", ""));
    let all = e.offers("src/main.etn", 5, 3);
    assert!(["Column", "json", "yaml"].iter().all(|n| all.iter().any(|o| o == n)), "{all:?}");
    e.leave();
}

/// Where it is clear what fits, nothing else is offered.
/// Two modules have a `Failed`, so a pattern may say whose it means, and is told how.
#[test]
fn knows_shapes_of_modules() {
    let code = "import hello.a\nimport hello.b\nimport io\n\nfn main() do\n  match a.go() do\n    a.Failed -> io.print(1)\n    _ -> io.print(2)\n  end\nend\n";
    let one = "pub type One =\n  | Failed\n  | Fine\npub fn go() One, do: Failed\n";
    let mut e = Editor::new("shapes", &[("eciton.toml", "[package]\nname = \"hello\"\n"), ("src/main.etn", code), ("src/a.etn", one), ("src/b.etn", "pub type Two =\n  | Failed\n")]);
    e.open("src/main.etn");
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new());
    let to = e.at("definition", "src/main.etn", 6, 7);
    assert!(to["uri"].as_str().unwrap().ends_with("a.etn") && to["range"]["start"]["line"] == 1, "{to}");
    e.change("src/main.etn", &code.replace("a.Failed ->", "a. ->"));
    let list = e.offers("src/main.etn", 6, 6);
    assert!(list.iter().any(|l| l == "Fine"), "{list:?}");
    e.change("src/main.etn", &code.replace("a.Failed ->", "Failed ->").replace("io.print(2)", "io.print(Failed)"));
    assert_eq!(e.messages("src/main.etn"), ["more than one module has a `Failed`: write `a.Failed` or `b.Failed`"]);
}

/// Structs and actors of an imported module are offered as they can be written.
#[test]
fn offers_structs_and_actors_of_others() {
    let code = "import hello.a\nimport io\n\nfn main() do\n  io.print(Sea)\n  spawn Ro\nend\n";
    let a = "pub struct Seat do\n  row: Int\nend\nstruct Secret do\n  n: Int\nend\npub actor Room do\nend\n";
    let mut e = Editor::new("others", &[("eciton.toml", "[package]\nname = \"hello\"\n"), ("src/main.etn", code), ("src/a.etn", a)]);
    e.open("src/main.etn");
    let list = e.offers("src/main.etn", 4, 14);
    assert!(list.iter().any(|l| l == "Seat") && !list.iter().any(|l| l == "Secret"), "{list:?}");
    let list = e.offers("src/main.etn", 5, 10);
    assert!(list.iter().any(|l| l == "Room") && !list.iter().any(|l| l == "a.Room"), "{list:?}");
    e.leave();
}

/// `User.age` is a field without a value that has it.
#[test]
fn knows_fields_alone() {
    let users = "pub struct User do\n  name: String\n  age: Int = 1\nend\n";
    let main = "import hello.users\nimport io\n\nstruct Dog do\n  legs: Int\nend\n\nfn main() do\n  io.print(users.User.age.name, Dog.legs.kind, users.User(name: \"a\").age)\nend\n";
    let mut e = Editor::new("alone", &[("eciton.toml", "[package]\nname = \"hello\"\n"), ("src/main.etn", main), ("src/users.etn", users)]);
    e.open("src/main.etn");
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new());
    let to = e.at("definition", "src/main.etn", 8, 23);
    assert!(to["uri"].as_str().unwrap().ends_with("users.etn") && to["range"]["start"]["line"] == 2, "{to}");
    assert_eq!(e.at("definition", "src/main.etn", 8, 18)["range"]["start"]["line"], 0);
    let all = renamed(&mut e, "src/main.etn", 8, 23, "years").unwrap();
    assert!(all.iter().any(|f| f.0 == "users.etn" && f.1.contains("years: Int = 1")), "{all:?}");
    assert!(all.iter().any(|f| f.0 == "main.etn" && f.1.contains("users.User.years.name") && f.1.contains(").years)")), "{all:?}");
    e.change("src/main.etn", &main.replace("users.User.age.name", "users.User."));
    assert_eq!(e.offers("src/main.etn", 8, 22), ["age", "name"]);
    e.change("src/main.etn", &main.replace("Dog.legs.kind", "Dog."));
    assert_eq!(e.offers("src/main.etn", 8, 36), ["legs"]);
}

#[test]
fn knows_texts() {
    let main = "import io\nimport locales\nimport texts\n\nfn main() do\n  io.print(texts.hello(locales.Locale(tag: \"id-ID\"), name: \"Ana\"))\nend\n";
    let files = [("eciton.toml", "[package]\nname = \"tea\"\n"), ("src/main.etn", main), ("locales/en.yaml", "# Tea\nbye: Bye\nhello: \"Hello, {name}!\"\n"), ("locales/id.yaml", "bye: Dah\nhello: \"Halo, {name}!\"\n")];
    let mut e = Editor::new("texts", &files);
    e.open("src/main.etn");
    assert_eq!(e.messages("src/main.etn"), [""; 0]);
    assert!(e.hover("src/main.etn", 5, 19).starts_with("fn hello(locale: Locale, name: String) String"), "{}", e.hover("src/main.etn", 5, 19));
    let to = e.at("definition", "src/main.etn", 5, 19);
    assert!(to["uri"].as_str().unwrap().ends_with("locales/en.yaml") && to["range"]["start"]["line"] == 2, "{to}");
    let refused = renamed(&mut e, "src/main.etn", 5, 19, "hi").unwrap_err();
    assert!(refused.contains("in every file of the folder `locales`"), "{refused}");
    e.change("src/main.etn", &main.replace("texts.hello(", "texts.("));
    assert_eq!(e.offers("src/main.etn", 5, 17), ["bye", "hello", "offered"]);
    e.change("src/main.etn", &main.replace("import texts\n", ""));
    let all = e.messages("src/main.etn");
    assert!(all.iter().any(|m| m.contains("`import texts`")), "{all:?}");
}

/// The files after an answer to `rename`, put into the editor and checked there.
fn renamed(e: &mut Editor, file: &str, line: u32, col: u32, new: &str) -> Result<Vec<(String, String)>, String> {
    let uri = e.uri(file);
    let m = e.whole("textDocument/rename", json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": col }, "newName": new }));
    if let Some(why) = m["error"]["message"].as_str() { return Err(why.into()) }
    let mut out = vec![];
    for (uri, edits) in m["result"]["changes"].as_object().unwrap() {
        let path = uri.strip_prefix("file://").unwrap();
        let mut lines: Vec<String> = std::fs::read_to_string(path).unwrap().split('\n').map(str::to_string).collect();
        // From the end, so the places before stay right. All of these files are ASCII.
        for edit in edits.as_array().unwrap().iter().rev() {
            let (at, to) = (&edit["range"]["start"], &edit["range"]["end"]);
            let col = |p: &Value| p["character"].as_u64().unwrap() as usize;
            lines[at["line"].as_u64().unwrap() as usize].replace_range(col(at)..col(to), edit["newText"].as_str().unwrap());
        }
        out.push((path.rsplit('/').next().unwrap().to_string(), lines.join("\n")));
    }
    Ok(out)
}

#[test]
fn gives_other_names() {
    let store = "pub struct Row do\n  name: String\n  size: Int\nend\n\npub protocol Keeper do\n  on Put(row: Row)\nend\n\npub fn made(name: String) Row\npub fn made(\"\"), do: made(\"none\")\npub fn made(name), do: Row(name:, size: 1)\n\npub fn made(name: String, size: Int) Row, do: Row(name:, size:)\n";
    let main = "import hello.store\nimport io\n\nactor Shelf do\n  state count: Int = 0\n  on Put(row: store.Row) do\n    io.print(row.name)\n    next with (count: count + 1)\n  end\nend\n\nfn put(keeper: Address[store.Keeper]) do\n  cast Put(store.made(\"a\", 2)) on keeper\nend\n\nfn main() do\n  name = \"x\"\n  other = \"1\"\n  store.Row(name:, size:) = store.made(name)\n  io.print(\"#{name}\", size, other)\n  put(spawn Shelf())\nend\n";
    let test = "import assert\nimport hello.store\ntest \"made\" do\n  assert.equal(store.made(\"a\").name, \"a\")\nend\n";
    let mut e = Editor::new("rename", &[("eciton.toml", "[package]\nname = \"hello\"\n"), ("src/main.etn", main), ("src/store.etn", store), ("tests/store_test.etn", test)]);
    e.open("src/main.etn");
    e.open("src/store.etn");
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new());
    let count = |all: &[(String, String)], file: &str, text: &str| all.iter().find(|f| f.0 == file).map_or(0, |f| f.1.matches(text).count());

    // Every version of a function, the one with more arguments, and the tests, which are not open.
    let all = renamed(&mut e, "src/store.etn", 9, 8, "make").unwrap();
    assert_eq!((count(&all, "store.etn", "make("), count(&all, "main.etn", "store.make("), count(&all, "store_test.etn", "store.make(")), (5, 2, 1));
    // A field that is written short becomes `label: name`, and what it holds keeps its name.
    let all = renamed(&mut e, "src/store.etn", 1, 3, "label").unwrap();
    assert_eq!((count(&all, "store.etn", "Row(label: name,"), count(&all, "store.etn", "made(name"), count(&all, "main.etn", "Row(label: name, size:)")), (2, 3, 1));
    assert_eq!((count(&all, "main.etn", "row.label"), count(&all, "store_test.etn", ").label")), (1, 1));
    // The other way round for a variable. The name before is another variable.
    let all = renamed(&mut e, "src/main.etn", 19, 14, "label").unwrap();
    assert_eq!((all.len(), count(&all, "main.etn", "Row(name: label, size:) = store.made(name)"), count(&all, "main.etn", "\"#{label}\"")), (1, 1, 1));
    // A message in the protocol and in the actor that keeps it, and a type.
    let all = renamed(&mut e, "src/main.etn", 12, 8, "Store").unwrap();
    assert_eq!((count(&all, "store.etn", "on Store("), count(&all, "main.etn", "on Store("), count(&all, "main.etn", "cast Store(")), (1, 1, 1));
    let all = renamed(&mut e, "src/store.etn", 0, 12, "Entry").unwrap();
    assert_eq!((count(&all, "main.etn", "store.Entry"), count(&all, "store.etn", "Entry")), (2, 6));

    for (line, col, new, why) in [
        (17, 3, "name", "called `name` already"), (17, 3, "Other", "starts with a small letter"), (17, 3, "end", "cannot be a name"), (17, 3, "a b", "cannot be a name"),
        (19, 6, "show", "belongs to the library"), (0, 16, "shop", "the name of its file"), (4, 8, "io", "io"), (15, 4, "start", "main"),
    ] {
        let got = renamed(&mut e, "src/main.etn", line, col, new);
        assert!(got.as_ref().is_err_and(|e| e.contains(why)), "{line}:{col} {new}: {got:?}");
    }

    let places = |all: &Value| all.as_array().unwrap().iter().map(|l| l["uri"].as_str().unwrap().rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(places(&e.at("references", "src/store.etn", 1, 3)), ["main.etn", "main.etn", "store.etn", "store.etn", "store.etn", "store_test.etn"]);
    assert_eq!(places(&e.at("references", "src/main.etn", 19, 5)).len(), 2);
    assert!(e.at("prepareRename", "src/main.etn", 19, 6).is_null());
    assert_eq!(e.at("prepareRename", "src/main.etn", 17, 3)["placeholder"], "other");
}

#[test]
fn offers_only_what_fits() {
    let code = "import actors\nimport io\nimport validations\n\ntype Color =\n  | Red\n  | Blue\n\nactor Lamp do\n  state color: Color = Red\n  on Dim(n: Int), do: io.print(n, color)\n  on Shade() Int, do: 1\nend\n\nstruct Room do\n  @HERE\n  size: Int\nend\n\nfn paint(c: Color) Int, do: 1\n\nfn main() do\n  size = 3\n  io.print(paint(Red), size)\nend\n";
    let mut e = Editor::new("fits", &[("src/main.etn", code)]);
    e.open("src/main.etn");
    let mut at = |text: &str, old: &str, new: &str| {
        let new = code.replace("  @HERE\n", if old == "@HERE" { text } else { "" }).replace(if old.is_empty() { "\0" } else { old }, new);
        let i = new.find('$').unwrap();
        let line = new[..i].matches('\n').count();
        let col = i - new[..i].rfind('\n').map_or(0, |n| n + 1);
        e.change("src/main.etn", &new.replace('$', ""));
        let list = e.items("src/main.etn", line as u32, col as u32);
        list.iter().map(|o| (o["label"].as_str().unwrap().to_string(), o["sortText"].as_str().unwrap_or("").to_string())).collect::<Vec<_>>()
    };
    let names = |l: Vec<(String, String)>| {
        let mut names = l.into_iter().map(|o| o.0).collect::<Vec<_>>();
        names.sort();
        names
    };
    let mut note = |text: &str| names(at(&format!("  {text}\n"), "@HERE", "@HERE"));
    // In an annotation, also while it is written.
    assert_eq!(note("@validations.Max($)"), ["Config", "Fixed"]);
    assert_eq!(note("@validations.Max($"), ["Config", "Fixed"]);
    assert_eq!(note("@validations.Max(Fi$)"), ["Config", "Fixed"]);
    assert_eq!(note("@validations.Max(Fixed($))"), ["value"]);
    // Types.
    let types = names(at("", "size: Int", "size: $"));
    assert!(["Int", "List", "Color", "Room", "Problem", "fn"].iter().all(|n| types.iter().any(|t| t == n)), "{types:?}");
    assert!(!["io", "paint", "Red", "do"].iter().any(|n| types.iter().any(|t| t == n)), "{types:?}");
    assert_eq!(names(at("", "size: Int", "size: Address[$]")), ["Lamp"]);
    // Patterns.
    assert_eq!(names(at("", "size = 3", "size = match Red do\n    $ -> 1\n    _ -> 2\n  end")), ["Blue", "Red"]);
    // Messages, before anybody knows who gets them, and after.
    let has = |list: &[String], name: &str| list.iter().any(|l| l == name);
    let mut main = |code: &str| at("", "size = 3", &format!("lamp = spawn Lamp()\n  {code}"));
    let casts = names(main("cast $"));
    assert!(has(&casts, "Dim on lamp") && has(&casts, "Shade on lamp") && !has(&casts, "size"), "{casts:?}");
    let calls = names(main("size = call Sh$"));
    assert!(has(&calls, "Shade on lamp") && !has(&calls, "size"), "{calls:?}");
    assert_eq!(names(main("size = call $ on lamp")), ["Dim", "Shade"]);
    assert_eq!(names(main("cast $ on lamp")), ["Dim", "Shade"]);
    assert_eq!(names(main("lamp |> cast $")), ["Dim", "Shade"]);
    assert_eq!(names(main("size = lamp |> cast Dim(1) |> call $")), ["Dim", "Shade"]);
    for code in ["cast Dim(1) on $", "size = call Shade() on $", "size = call Shade() on la$ + 1"] {
        let first: Vec<String> = main(code).into_iter().filter(|o| o.1.starts_with('0')).map(|o| o.0).collect();
        assert_eq!(first, ["lamp"], "{code}");
    }
    assert_eq!(names(at("", "  on Shade()", "  on $\n  on Shade()")), ["Down", "Shutdown", "Start"]);
    let all = names(at("", "size = 3", "size = strings.$"));
    assert!(["slice", "find", "pad_start", "parse_float"].iter().all(|n| has(&all, n)), "{all:?}");
    // Other values can be the start of something that fits, so they only come later.
    let all = at("", "paint(Red)", "paint($)");
    let first: Vec<&str> = all.iter().filter(|o| o.1.starts_with('0')).map(|o| o.0.as_str()).collect();
    assert_eq!(first, ["Blue", "Red"]);
    assert!(all.iter().any(|o| o.0 == "paint"));
    let all = at("", "paint(Red), size", "paint(Red) + $, size");
    assert!(all.iter().any(|o| o.0 == "size"));
    e.leave();
}

#[test]
fn knows_tuples_and_starts() {
    let code = "import io\nimport lists\n\nactor Lamp do\n  on Start, do: io.print(1)\nend\n\nfn main() do\n  spawn Lamp()\n  io.print(lists.map([(1, \"a\")], (_, name) -> name))\n  x = lists.map([(1, (2, 2.5))], (_, (_, deep)) -> deep)\n  io.print(x)\nend\n";
    let mut e = Editor::new("tuples", &[("src/main.etn", code)]);
    e.open("src/main.etn");
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new());
    assert_eq!(e.hover("src/main.etn", 9, 37), "name: String");
    assert_eq!(e.definition("src/main.etn", 9, 46), ("main.etn".into(), 9, 37));
    assert_eq!(e.hover("src/main.etn", 10, 41), "deep: Float");
    assert_eq!(e.definition("src/main.etn", 10, 51), ("main.etn".into(), 10, 41));
    assert!(e.offers("src/main.etn", 10, 53).iter().all(|n| !n.starts_with('(')));
    assert_eq!(e.hover("src/main.etn", 4, 6), "on Start()\n\nRuns once when the actor starts, before its first message, and again after every restart. Nobody can send it.");
    assert!(renamed(&mut e, "src/main.etn", 4, 6, "Begin").unwrap_err().contains("always has this name"));
    e.leave();
}

/// Names of the library lead into its files.
#[test]
fn goes_into_the_library() {
    let code = "import args\nimport io\nimport validations\n\nstruct Room do\n  @args.Short(\"s\")\n  @validations.Max(Fixed(5))\n  size: Int\nend\n\nfn main() do\n  io.print(Room(size: 1))\nend\n";
    let mut e = Editor::new("into", &[("src/main.etn", code)]);
    e.open("src/main.etn");
    let code_of = |name: &str| std::fs::read_to_string(format!("{}/src/library/{name}.etn", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for (line, col, file, start) in [(5, 9, "args", "pub annotation Short"), (6, 17, "validations", "pub annotation Max"), (6, 21, "validations", "  | Fixed("), (11, 6, "io", "pub extern fn print"), (0, 8, "args", "#")] {
        let (to, at, _) = e.definition("src/main.etn", line, col);
        assert_eq!(to, format!("{file}.etn"));
        assert!(code_of(file).lines().nth(at as usize).unwrap().starts_with(start), "{file}:{at}");
    }
    assert!(e.hover("src/main.etn", 6, 21).starts_with("Fixed(value: Int)"), "{}", e.hover("src/main.etn", 6, 21));
    e.leave();
}

/// What is offered first depends on the types around the cursor.
#[test]
fn knows_what_comes_next() {
    let code = "import io\nimport lists\n\ntype State =\n  | On(level: Int)\n  | Off\n\nstruct User do\n  name: String\n  age: Int = 1\n  mail: String\nend\n\nactor Lamp(room: String) do\n  state level: Int = 1\n\n  on Dim(by: Int) Int do\n    @HANDLER\n    reply level + by\n  end\n  on Leave, do: io.print(room)\nend\n\nfn show(s: State) String\nfn show(Off), do: \"off\"\n@CLAUSE\n\nfn main() do\n  count = 1\n  names = [\"a\"]\n  lamp = spawn Lamp(\"x\")\n  @MAIN\n  io.print(count, names, lamp)\nend\n";
    let mut e = Editor::new("next", &[("src/main.etn", code)]);
    e.open("src/main.etn");
    // The labels in the order in which an editor shows them, and what they write.
    let mut at = |place: &str, text: &str| {
        let new = ["@HANDLER", "@CLAUSE", "@MAIN"].iter().fold(code.to_string(), |c, p| c.replace(p, if *p == place { text } else { "" }));
        let i = new.find('$').unwrap();
        let line = new[..i].matches('\n').count();
        let col = i - new[..i].rfind('\n').map_or(0, |n| n + 1);
        e.change("src/main.etn", &new.replace('$', ""));
        e.items("src/main.etn", line as u32, col as u32).into_iter().map(|o| (o["label"].as_str().unwrap().to_string(), o["insertText"].as_str().unwrap_or("").to_string(), o["additionalTextEdits"].as_array().map_or(0, Vec::len))).collect::<Vec<_>>()
    };
    let labels = |l: &[(String, String, usize)], n: usize| l.iter().take(n).map(|o| o.0.clone()).collect::<Vec<_>>();
    // Values of the type that is wanted, the nearest first.
    assert_eq!(labels(&at("@MAIN", "lists.take(names, $)"), 1), ["count"]);
    assert_eq!(labels(&at("@MAIN", "lists.take($"), 1), ["names"]);
    assert_eq!(labels(&at("@HANDLER", "x = by + $"), 1), ["by"]);
    assert_eq!(labels(&at("@MAIN", "show($)"), 2), ["Off", "On"]);
    assert_eq!(labels(&at("@MAIN", "current = On(1)\n  if current == $"), 1), ["current"]);
    // A function without a name, for each of the names.
    assert_eq!(at("@MAIN", "lists.map(names, $)")[0].1, "${1:name} -> $0");
    // What takes the value before the cursor.
    let steps = at("@MAIN", "names |> $");
    assert!(steps[..5].iter().all(|o| o.0.starts_with("lists.")), "{steps:?}");
    let of_text = at("@MAIN", "room = \"a\"\n  room.$");
    let upper = of_text.iter().find(|o| o.0 == "strings.upper").unwrap();
    assert_eq!((upper.1.as_str(), upper.2), ("strings.upper(room)", 2));
    // Without the name of its module.
    let found = at("@MAIN", "uppe$");
    assert!(found.iter().any(|o| o.0 == "strings.upper" && o.2 == 1), "{found:?}");
    // Fields that are missing, and all of those that have to be there.
    let fields = at("@MAIN", "User($)");
    assert_eq!((fields[0].1.as_str(), fields.len()), ("name: $1, mail: $2", 4));
    assert_eq!(labels(&at("@MAIN", "User(name: \"a\", $"), 9), ["age", "mail"]);
    assert_eq!(labels(&at("@HANDLER", "next with ($)"), 9), ["level"]);
    // Branches and clauses that are not there yet.
    let arms = at("@MAIN", "match On(1) do\n    $\n  end");
    assert_eq!(arms[0].1, "On(${1:level}) -> $2\nOff -> $3");
    assert_eq!(labels(&at("@MAIN", "match On(1) do\n    Off -> 1\n    $\n  end"), 9), ["On"]);
    assert_eq!(at("@CLAUSE", "$")[0].1, "fn show(On(${1:_})) do\n  $0\nend");
    // Messages with somebody who accepts them. `call` waits for a reply, so `Dim` comes first.
    let calls = at("@MAIN", "call $");
    assert_eq!((labels(&calls, 9), calls[0].1.as_str()), (vec!["Dim on lamp".into(), "Leave on lamp".into()], "Dim(${1:by}) on lamp"));
    assert_eq!(labels(&at("@MAIN", "cast $"), 1), ["Leave on lamp"]);
    assert_eq!(at("@MAIN", "spawn $")[0].1, "Lamp($0)");
    // Nothing in a comment, in a text, for a new name, and in a number.
    for text in ["# he$", "io.print(\"he$\")", "for $", "x = 1$"] { assert_eq!(labels(&at("@MAIN", text), 9), Vec::<String>::new(), "{text}") }
    assert_eq!(labels(&at("@MAIN", "io.print(\"#{$}\")"), 1), ["lamp"]);
    // After a whole value.
    assert_eq!(labels(&at("@MAIN", "if count $"), 1), ["do"]);
    e.leave();
}

/// One mistake does not hide another, and does not make up new ones.
#[test]
fn looks_past_mistakes() {
    let code = "import io\n\nfn first(n: Int) Int do\n  n + + 1 = \nend\n\nfn second() String do\n  1\nend\n\nfn main() do\n  io.print(first(1), second())\nend\n";
    let mut e = Editor::new("past", &[("src/main.etn", code)]);
    e.open("src/main.etn");
    let all = e.messages("src/main.etn");
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all.iter().any(|m| m.contains("second") || m.contains("String")), "{all:?}");
    assert!(e.hover("src/main.etn", 11, 12).starts_with("fn first(n: Int) Int"));
    // A new name could miss places in there.
    let uri = e.uri("src/main.etn");
    let no = e.whole("textDocument/rename", json!({ "textDocument": { "uri": uri }, "position": { "line": 6, "character": 4 }, "newName": "other" }));
    assert!(no["error"]["message"].as_str().unwrap().contains("mend this first"), "{no}");
    e.leave();
}

#[test]
fn mends_mistakes() {
    let code = "import io\n\ntype State =\n  | On(level: Int)\n  | Off\n\nfn show(s: State) String\nfn show(Off) do\n  \"off\"\nend\n\nfn main() do\n  colour = Off\n  io.prnt(show(colur))\n  match colour do\n    Off -> io.print(1)\n  end\nend\n";
    let mut e = Editor::new("mends", &[("src/main.etn", code)]);
    e.open("src/main.etn");
    let uri = e.uri("src/main.etn");
    let mut text = code.to_string();
    for (line, title) in [(13, "Write `print`"), (13, "Write `colour`"), (6, "Add the missing clauses"), (15, "Add the missing branches")] {
        let at = json!({ "line": line, "character": 3 });
        let list = e.ask("textDocument/codeAction", json!({ "textDocument": { "uri": uri }, "range": { "start": at, "end": at }, "context": { "diagnostics": [] } }));
        let action = list.as_array().unwrap().iter().find(|a| a["title"] == title).unwrap_or_else(|| panic!("{title}: {list}"));
        let edit = &action["edit"]["changes"][&uri][0];
        let place = |end: &str| {
            let at = &edit["range"][end];
            text.split_inclusive('\n').take(at["line"].as_u64().unwrap() as usize).map(str::len).sum::<usize>() + at["character"].as_u64().unwrap() as usize
        };
        let (from, to) = (place("start"), place("end"));
        text.replace_range(from..to, edit["newText"].as_str().unwrap());
        e.change("src/main.etn", &text);
    }
    assert_eq!(e.messages("src/main.etn"), Vec::<String>::new(), "{text}");
    let marked = e.at("documentHighlight", "src/main.etn", 12 + 1, 4);
    assert_eq!(marked.as_array().unwrap().len(), 3, "{text}\n{marked}");
    e.leave();
}

/// An editor shows an error each time that the cursor moves, so nothing under it is none.
#[test]
fn nothing_is_no_error() {
    let mut e = Editor::new("nothing", &[("src/main.etn", "fn main() do\n\n  1\nend\n")]);
    e.open("src/main.etn");
    for file in ["src/main.etn", "src/not_open.etn"] {
        let uri = e.uri(file);
        for what in ["hover", "definition", "references", "documentHighlight", "prepareRename", "documentSymbol", "codeAction", "formatting", "signatureHelp", "completion"] {
            let at = json!({ "line": 1, "character": 0 });
            let whole = e.whole(&format!("textDocument/{what}"), json!({ "textDocument": { "uri": uri }, "position": at, "range": { "start": at, "end": at }, "context": { "diagnostics": [] } }));
            assert!(whole["error"].is_null() && whole.as_object().unwrap().contains_key("result"), "{what}: {whole}");
        }
    }
    assert_eq!(e.whole("textDocument/moniker", json!({}))["error"]["code"], -32601);
    e.leave();
}

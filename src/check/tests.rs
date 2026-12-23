use super::*;

/// The code goes into main.
fn mistakes(name: &str, code: &str) -> Vec<Problem> {
    mistakes_in(name, &format!("fn main() do\n {code}\nend\n"))
}

fn mistakes_in(name: &str, code: &str) -> Vec<Problem> {
    let root = std::env::temp_dir().join(format!("swarm-check-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.swr"), code).unwrap();
    let out = check(&Project { root: root.clone(), name: "a".into(), main: Some("a.swr".into()), ..Default::default() });
    std::fs::remove_dir_all(root).unwrap();
    out.err().unwrap_or_default()
}

#[test]
fn finds_mistakes() {
    let fine = "";
    let cases = [
        ("x = 1\n io.print(x + \"a\")", "cannot apply `+` to Int and String; convert with strings.from(...)"),
        ("io.print(1 + 2.5, 1 < 2.5, 1 == 1.0)", fine),
        ("io.print(U8(1) + 1000)", "1000 does not fit in a U8, which goes from 0 to 255"),
        ("x = 1\n io.print(U8(1) + x)", "U8 and Int do not mix by themselves. Convert one of them, as in math.to_int(...)"),
        ("io.print(9223372036854775808)", "9223372036854775808 does not fit in an Int, which has 64 bits"),
        ("io.print(-9223372036854775808)", fine),
        ("x: List[Float] = [1, 2.5]\n io.print(x)", fine),
        ("io.print([1, \"a\"])", "a list holds values of one type, and this one has Int and String"),
        ("io.print(lists.map([1, 2], x => x + \"a\"))", "cannot apply `+` to Int and String; convert with strings.from(...)"),
        ("io.print([1, 2] |> lists.map(x => strings.from(x)) |> lists.join(\", \"))", fine),
        ("f = x => x + 1\n io.print(f(2))", fine),
        ("total = 0\n for x in [1] do\n total = total + x\n end\n io.print(total)", "`total` has a value outside this block"),
        ("x = 1\n x = x + 1\n io.print(x)", fine),
        ("files.open(\"a\")", "this can fail, and nobody looks at the result"),
        ("_ = files.open(\"a\")", fine),
        ("match [1] do\n [] -> io.print(\"none\")\n [_] -> io.print(\"one\")\n end", "match is not exhaustive: `[_, _ | _]` not covered"),
        ("match Some(true) do\n Some(true) -> io.print(1)\n None -> io.print(2)\n end", "match is not exhaustive: `Some(false)` not covered"),
        ("match 1 do\n _ -> io.print(1)\n 1 -> io.print(2)\n end", "this never runs, because what stands above covers it already"),
        ("x = if true do\n 1\n else\n \"a\"\n end\n io.print(x)", "this value is Int or String, depending on the branch. It needs one type"),
        ("io.print(let_me)", "`let_me` is not defined"),
        ("io.print(\"abc\"[0])", "a String has no positions in swarm"),
        ("x = []\n io.print(lists.length(lists.append(x, 1)))", fine),
        ("io.print(lists.sort_by([\"b\", \"a\"], strings.length))", fine),
        ("io.print(sort_with([1], [2]))", "`sort_with` is not defined"),
        ("io.print(lists.map([\"b\", \"a\"], strings.upper) |> lists.length)", fine),
        ("io.print(lists.map([1, 2], strings.from))", fine),
        ("io.print(lists.sort([Some(1)]))", "`sort` needs a type that can be compared, and Option[Int] cannot"),
        ("io.print(strings.parse_int(\"4\") |> options.unwrap_or(\"a\"))", "`other` in `unwrap_or` expects Int, got String"),
        ("x = files.open(\"a\")?\n files.close(x)", "`?` leaves `main` with the error, so `main` has to return a Result, not nothing"),
        ("a, b = (1, \"x\")\n io.print(a, b)", fine),
        ("io.print({\"a\": 1}[\"a\"], maps.get({\"a\": 1}, \"b\"))", fine),
        ("time.sleep(time.infinity)\n time.sleep(1.5)", "a time is a whole number of milliseconds, not Float"),
        ("return 1", "`main` gives nothing back, so `return` stands alone"),
        ("io.print(math.max(1, 2.5), math.min(\"a\", \"b\"), math.abs(-3), lists.sum([1.5]), math.to_int(2.7), math.round(2.5))", fine),
        ("io.print(lists.reduce([1, 2], 0, (a, b) => a + b))", fine),
        ("assert.equal(1, \"a\")", "`want` in `equal` expects Int, got String"),
        ("x = lists.map([1], n => do\n if n > 1 do\n return \"big\"\n end\n \"small\"\n end)\n io.print(x)", fine),
        ("print(1)", "`print` belongs to module `io`: write `io.print`"),
        ("io.print(length([1]))", "`length` belongs to the modules lists, maps and strings: write `strings.length`, for example"),
        ("io.print(str(1))", "`str` is called `strings.from`"),
        ("time.sleep(infinity)", "`infinity` is called `time.infinity`"),
        ("assert(true)", "`assert` is a module: write `assert.` and one of its functions"),
        ("io.shout(1)", "module `io` has no `shout`"),
        ("lists.sort_with([1], [2])", "`sort_with` is private to module `lists`"),
        ("files = [1]\n _ = files.open(\"a\")", "List[Int] has no method `open`. `files` is a value here and hides the module `files`, so give it another name"),
        ("io.print(lists.sort_by([\"a\"], lists.length))", "`list` in `length` expects List[_], got String"),
        ("io.print(maps.put({}, x => 1, 2))", "a key has to be comparable, and functions are not"),
        ("io.print(maps.from([(\"a\", 1)]) |> maps.keys |> lists.join(\"\"), options.unwrap(Some(1)), lists.sum([]))", fine),
        ("[1, 2] |> lists.for_each(io.print)\n math.min(1)", "`min` takes 2 arguments, got 1"),
        ("x = json.parse(\"1\") |> results.unwrap\n io.print(json.as_int(x), json.get(x, \"a\"), yaml.write(x), json.write([Some(1)]))", fine),
        ("io.print(json.write(x => 1))", "fn(Unit) Int cannot be written as data"),
        ("io.print(yaml.write({\"a\": [Ok(1), Err(\"x\")]}))", "Result[Int, String], which is in Map[String, List[Result[Int, String]]], cannot be written as data"),
        ("io.print(json.write({1.5: 1}))", "Map[Float, Int] cannot be written as data"),
        ("x = json.from(1)\n io.print(x.nope())", "Json has no method `nope`"),
        ("match json.from(1) do\n Null -> io.print(1)\n Text(value:) -> io.print(value)\n end", "match is not exhaustive: `Flag(..)`"),
        ("io.print([1].length())", "List[Int] has no method `length`. Functions of the library stand in modules: write `lists.length(...)`"),
        ("x = json.from(1)\n io.print(x.as_int())", "Json has no method `as_int`. Functions of the library stand in modules: write `json.as_int(...)`"),
        ("x = lists.map([json.from(1)], v => do\n w = v |> json.get(\"a\")? |> json.get(\"b\")?\n Some(w)\n end)\n io.print(x)", fine),
        ("x = \"a\" |> strings.parse_int?\n io.print(x)", "`?` leaves `main` with None, so `main` has to return an Option, not nothing"),
        ("spawn Listener(0, 1)", "`start` in `Listener` expects fn(Address[Socket]) Address[Connection], got Int"),
        ("spawn Socket(1, _ => panic(\"no\"))", "`handle` in `Socket` expects Handle, got Int"),
        ("x = spawn Listener(0, s => panic(\"no\"))\n x ! Ready()", "Listener does not accept Ready. It accepts Port, Close"),
        ("tcp.listen(80)", "`listen` is private to module `tcp`"),
        ("for _ in 1..2 do\n defer break\n end", "`break` only works inside a loop"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes(&i.to_string(), code);
        let good = if *want == fine { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn compares_servers_with_protocols() {
    let start = "protocol Heard do\n cast Heard(text: String)\n call Count() Int\nend\nregistry all: Heard\nregistry others: Other\nfn tell(to: Address[Heard]) do\n to ! Heard(\"hi\")\nend\n";
    let good = "server Other do\n call Count() Int, do: 1\n cast Heard(text: String), do: io.print(text)\n cast More() do\n stop\n end\nend\n";
    let main = |code: &str| format!("{good}fn main() do\n {code}\nend\n");
    let other = |body: &str| format!("server Other do\n {body}\nend\nfn main() do\n tell(others(\"x\"))\nend\n");
    let cases = [
        (main("tell(others(\"x\"))\n spawn Other() as all(\"x\")\n tell(all(\"x\"))\n io.print(all(\"x\") !? Count())"), ""),
        (main("start: fn(Int) Address[Heard] = _ => spawn Other()\n tell(start(1))"), ""),
        (main("all(\"x\") ! More()"), "Heard does not accept More. It accepts Heard, Count"),
        (main("x: Address[Other] = all(\"x\")\n x ! More()"), "`x` expects Address[Other], got Address[Heard]"),
        (main("spawn Heard()"), "Heard is a protocol, which nothing can start. Start a server that accepts its messages"),
        (main("x: Heard = 1\n io.print(x)"), "`Heard` is a protocol. What leads to it is an Address[Heard]"),
        (other("call Count() Int, do: 1"), "`to` in `tell` expects Address[Heard], got Address[Other]. Other has no `cast Heard(text: String)`"),
        (other("call Count() String, do: \"\"\n cast Heard(text: String), do: io.print(text)"), "`to` in `tell` expects Address[Heard], got Address[Other]. Other has `call Count() String`, not `call Count() Int`"),
        (other("call Count() Int, do: 1\n cast Heard(text: Int), do: io.print(text)"), "`to` in `tell` expects Address[Heard], got Address[Other]. Other has `cast Heard(text: Int)`, not"),
        (format!("{}server Not do\n cast Go(), do: io.print(1)\nend\nfn main() do\n spawn Not() as all(\"x\")\nend\n", good), "this registry holds what keeps the protocol Heard. Not has no `cast Heard(text: String)`"),
        (format!("protocol A do\n cast X()\n cast X()\nend\n{}", main("tell(all(\"x\"))")), "A lists X twice"),
        (format!("protocol A do\n cast X(n)\nend\n{}", main("tell(all(\"x\"))")), "`n` in `X` needs a type"),
        (format!("protocol A do\n cast X() do\n stop\n end\nend\n{}", main("tell(all(\"x\"))")), "a protocol only names its messages"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes_in(&format!("protocol-{i}"), &format!("{start}{code}"));
        let good = if want.is_empty() { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
        assert!(good, "{code}\n  gives: {found:?}\n  wants: {want:?}");
    }
}

#[test]
fn accepts_the_examples() {
    let project = |root: &str, name: &str, main: String, tests| Project { root: root.into(), name: name.into(), main: Some(main), tests, ..Default::default() };
    for name in ["values", "data_types", "control_flow", "health_check", "user_service", "crashes"] {
        match check(&project("examples", name, format!("{name}.swr"), vec![])) {
            Ok(p) => assert_eq!(p.warnings, [], "{name}"),
            Err(e) => panic!("{name}: {e:?}"),
        }
    }
    let found = check(&project("examples/project", "hello", "src/main.swr".into(), vec!["tests/users_test.swr".into()]));
    assert_eq!(found.ok().unwrap().tests.len(), 1);
}

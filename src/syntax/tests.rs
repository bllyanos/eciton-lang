use super::*;
use serde_json::Value;

fn examples() -> Vec<(String, Str)> {
    let mut out = vec![];
    let mut dirs = vec!["programs".to_string(), "programs/project/src".into(), "programs/project/tests".into()];
    for f in std::fs::read_dir("examples").unwrap() {
        for part in ["src", "tests"] { dirs.push(format!("{}/{part}", f.as_ref().unwrap().path().display())) }
    }
    for dir in dirs {
        for f in std::fs::read_dir(dir).unwrap() {
            let path = f.unwrap().path();
            if path.extension().is_some_and(|e| e == "etn") { out.push((path.display().to_string(), keep(std::fs::read_to_string(&path).unwrap()))) }
        }
    }
    assert!(out.len() > 8);
    out
}

#[test]
fn reads_the_examples() {
    for (file, code) in examples() {
        if let Err(e) = parse(code) { panic!("{}", e.show(&file, code)) }
    }
}

#[test]
fn finds_every_mistake() {
    let lines = |code: &'static str| super::mistakes(code).iter().map(|e| e.loc.line).collect::<Vec<_>>();
    assert!(lines("fn a(), do: 1\n").is_empty());
    assert_eq!(lines("fn a() do\n x = = 1\n y = = 2\nend\n\nfn b(), do: 1\nfn c(_), do: )\npub fn d(), do: 1 1\n"), [2, 7, 8]);
    // An `end` too few is one mistake, and what comes after it is none.
    assert_eq!(lines("fn a() do\n if true do\n  1\nend\n\nfn b(), do: 1\n\nfn c(), do: 2\n").len(), 1);
}

#[test]
fn explains_mistakes() {
    deep(|| {
        for (code, want) in [
            ("let x = 1", "1:5: `let` is not a word in Eciton"),
            ("fn main() do\n  print(1", "expected `)`"),
            ("fn main() do\n  x = 1\n", "to close the block opened on line 1"),
            ("fn main() do\n  if a do\n    b\n  c\nend\n\nfn f() do\n  1\nend\n", "2:3: this `if` seems to have no `end`"),
            ("fn main() do\n  x = 1\n\nfn f() do\n  1\nend\n", "1:1: this `fn` seems to have no `end`"),
            ("match x do\n  1 ->\n    a = 2\n    a\n  _ -> 3\nend", "4:5: a branch with several lines needs a block"),
            ("match x do\n  1 -> a = 2\n    f(a)\n  _ -> 3\nend", "3:5: a branch with several lines needs a block"),
            ("match x do\n  1 | 2 -> 3\nend", "2:5: `or` stands between two patterns"),
            ("match x do\n  Some(a) or None -> 3\nend", "2:8: `a` stands on one side of `or` only"),
            ("spawn A() under b as c(1)", "the name comes before the supervisor"),
            ("x = \"abc", "1:5: unterminated string"),
            ("x = map([1], n -> do n)", "1:19: this `do` seems to have no `end`, as the `)` on line 1 comes before it"),
            ("fn f() do\n  each(xs, x -> do\n    g(x)\n  )\nend", "2:17: this `do` seems to have no `end`, as the `)` on line 4"),
            ("fn f() do\n  each(xs, x -> do\n    if x do\n      g(x)\n  end)\nend", "3:5: this `if` seems to have no `end`"),
            ("actor A do\n  on X do\n    g()\n\n  on Y, do: 1\nend", "2:3: this `on` seems to have no `end`, as `on` on line 5 begins something new"),
            ("actor A do\n  on X do\n    if a do\n      g()\n    end\n    end\n  end\n  on Y, do: 1\nend", "6:5: this `end` seems to be one too many"),
            ("fn f() do\n  if a do\n    1\n  end\n  end\n  3\nend", "5:3: this `end` seems to be one too many"),
            // An odd line does not make a block that has its `end` guilty.
            ("fn f() do\n    if a do\n  g()\n    end\n  for x in y do\n      g(x)\nend\n", "5:3: this `for` seems to have no `end`"),
            // The `do` of an `elsif` needs no `end`.
            ("fn f() do\n  if a do\n    1\n  elsif b do\n    2\n  end\n  g(1))\nend", "7:7: unexpected `)`"),
            ("struct A do\n  type: String\nend", "2:3: `type` is a keyword"),
            ("f = (state, n) -> n", "1:6: `state` is a keyword"),
            ("fn f(n: Int) Int\nfn f(_ as n), do: n", "one name is enough"),
            ("match x do Some(1 | 2) -> 1 end", "`or` stands between two patterns"),
            ("match x do (\"a\" | \"b\") -> 1 end", "`or` stands between two patterns"),
            ("fn f(a: (Int String)), do: 1", "1:14: expected `)`"),
            ("fn f(x, x) do 1 end\nfn f(1, y), do: 2", "stands for two parts"),
            ("match x do Some(n) as n -> 1 end", "stands for two parts"),
            ("match x do n as m -> 1 end", "one name is enough"),
            ("match x do Some(n) as M -> 1 end", "expected a name for the whole value"),
            ("x = r\"abc\\\"\"", "unterminated string"),
            ("x = r\"a\nb\"", "1:5: unterminated string"),
            ("x = \"a\\d\"", "1:5: there is no escape `\\d`"),
            ("x = \"\\u{zz}\"", "there is no escape `\\u`"),
            ("x = b\"a", "1:5: unterminated bytes"),
            ("x = html\"a", "1:5: unterminated HTML"),
            ("x = html\"\\d\"", "1:5: there is no escape `\\d`"),
            ("x = html\"a#{}\"", "1:5: nothing to insert here"),
            ("fn f() do\n match x do\n  html\"a\" -> 1\n end\nend", "3:3: a page cannot be a pattern"),
            ("x = b\"\\xg0\"", "needs two digits"),
            ("x = n => n", "1:5: functions without a name look like `n -> n * 2` in Eciton"),
            ("x = @", "1:5: unexpected `@`"),
            // What people write who come from another language.
            ("x = fn(a) -> a end", "1:5: functions without a name look like"),
            ("x = a ? 1 : 2", "Eciton has no `a ? b : c`"),
            ("x = a ++ b", "Eciton has no `++`"),
            ("x = a <> b", "`+` joins strings"),
            ("x = a ?? 1", "write `options.unwrap_or(value, other)`"),
            ("x = f(a)??", "write `(x?)?`"),
            ("x = f\"{a}\"", "#{"),
            ("fn f() -> Int do\n 1\nend", "right after the parameters: `fn double(n: Int) Int do`"),
            ("fn f() do\n for (i = 0; i < 1; i++) do 1 end\nend", "`for i in 0..9 do`"),
            ("fn f() do\n for a, b, c in d do 1 end\nend", "`for (a, b, c) in list do`"),
            ("x = a\n  with (b: 1)", "2:3: a line cannot begin with `with`"),
            ("match x do A(a, b, ..) -> 1 end", "a pattern with `..` names its parts"),
            ("match x do A(a, b: c) -> 1 end", "either all parts of a pattern have a name or none"),
            ("x = a === b", "Eciton has no `===`"),
            ("x = a ** b", "Eciton has no `**`"),
            ("x = 1 << 2", "no signs for single bits"),
            ("x = f(1 & 2)", "no signs for single bits"),
            ("x = f(1 as Float)", "`math.to_float(n)`"),
            ("x = :ok", "Eciton has no `:ok`"),
            ("x = %{a: 1}", "without a `%`"),
            ("x = {1, 2}", "A tuple looks like `(1, 2)`"),
            ("x = .5", "write `0.5`"),
            ("x = a.0", "counted from 0: write `[0]`"),
            ("x = [i for i in y]", "lists.map"),
            ("x = a[0:1]", "lists.slice"),
            ("x = User{name: 1}", "`User(field: value)`"),
            ("x = a\n  + b", "2:3: a line cannot begin with `+`"),
            ("x = a |> b -> b", "a function that has a name"),
            ("x = y = 1", "only one name can stand before a `=`"),
            ("// a", "comments begin with `#`"),
            ("fn f() do\n x += 1\nend", "Eciton has no `+=`"),
            ("fn f() do\n x++\nend", "Eciton has no `++`"),
            ("fn f() do\n go g()\nend", "`spawn work()`"),
            ("fn f() do\n print \"a\"\nend", "called with parentheses, like `print(...)`"),
            ("fn f() do\n (a, b) = g()\nend", "without parentheses: `a, b = pair`"),
            ("fn f() do\n [a, b] = g()\nend", "`match` takes it apart"),
            ("fn f() do\n match a, b do\n  1, 2 -> 3\n end\nend", "`match (a, b) do`"),
            ("fn f() { 1 }", "a block begins with `do` and ends with `end` in Eciton"),
            ("fn f() do\n if a then 1\nend", "a block begins with `do`"),
            ("fn f() do\n if a = 1 do 1 end\nend", "`==` compares two values"),
            ("fn f() do\n if a in b do 1 end\nend", "lists.contains"),
            ("fn f() do\n for (a in b) do 1 end\nend", "a loop has no parentheses"),
            ("fn f() do\n for i = 0; i < 1; i++ do 1 end\nend", "`for i in 0..9 do`"),
            ("fn f() do\n for i in 0...3 do 1 end\nend", "the last number belongs to them"),
            ("match x do 1 => 2 end", "a branch has `->`"),
            ("x: int = 1", "1:4: types begin with a capital letter: write `Int`"),
            ("x: List<Int> = []", "stands in brackets: `List[...]`"),
            ("x: Int[] = []", "`List[Int]`"),
            ("fn f(a: Int?), do: 1", "`Option[Int]`"),
            ("fn f(a: (Int) -> Int), do: 1", "written as `fn(Int) String`"),
            ("x = $", "1:5: unexpected character"),
            ("match x do \"#{y}\" -> 1 end", "a string in a pattern holds no values"),
            ("type A = A(x: Int)", "write `struct A`"),
            (keep(format!("x = {}", "(".repeat(1_000_000))), "nested too deeply"),
        ] {
            let got = parse(code).err().map_or("no mistake".into(), |e| format!("{}:{}: {}", e.loc.line, e.loc.col, e.message));
            assert!(got.contains(want), "{code:.60}: {got}, wanted {want}");
        }
    });
}

#[test]
fn a_line_goes_on_behind_a_long_text() {
    for code in ["A = \"\"\"\n  a\n  \"\"\" + B\nB = 1\n", "fn f() do\n  x = \"\"\"\n    a\n    \"\"\" |> g()\n  x\nend\n", "A = \"\"\"\n  a\n  \"\"\"\nB = 1\n"] {
        if let Err(e) = super::parser::parse(code) { panic!("{code}\n{}", e.message) }
    }
}

#[test]
fn an_error_points_at_its_place() {
    let code = "fn main() do\n\tprint(\"👋\", )\n  x = = 2\nend\n";
    let e = parse(code).err().unwrap();
    assert_eq!(e.show("a.etn", code), "a.etn:3:7: unexpected `=`\n 3 |   x = = 2\n   |       ^");
}

fn deep(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(crate::STACK).spawn(f).unwrap().join().unwrap();
}

/// The programs in oracle.json and their trees come from PL Studio, where the
/// language was designed. ECITON_ORACLE names another file of that kind.
#[test]
fn makes_the_same_trees_as_pl_studio() {
    let file = std::env::var("ECITON_ORACLE").unwrap_or("tests/oracle.json".into());
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut wrong = vec![];
    for c in &cases {
        let field = |name: &str| c.get(name).or(c.get(name.to_lowercase())).unwrap_or(&Value::Null);
        let code = keep(field("Code").as_str().unwrap().into());
        let want = field("Error");
        let problem = match (parse(code), want.is_null()) {
            (Ok(_), false) => format!("accepted, but PL Studio says: {want}"),
            (Err(e), true) => format!("rejected: {e:?}"),
            (Err(e), false) => {
                let place = |name: &str| want.get(name).or(want.get(name.to_lowercase())).and_then(Value::as_u64);
                if place("Line") == Some(e.loc.line as u64) && place("Col") == Some(e.loc.col as u64) { continue }
                format!("another place: {e:?}, PL Studio: {want}")
            }
            (Ok(p), true) => match difference("", &json(&p), field("Tree")) {
                Some(d) => format!("another tree: {d}"),
                None => continue,
            },
        };
        wrong.push(format!("{}: {problem:.900}\n---\n{code:.400}\n", field("Name")));
    }
    assert!(wrong.is_empty(), "{} of {} differ\n{}", wrong.len(), cases.len(), wrong[..wrong.len().min(8)].join("\n"));
}

/// Where two trees part.
fn difference(at: &str, got: &Value, want: &Value) -> Option<String> {
    match (got, want) {
        (Value::Object(g), Value::Object(w)) => g.keys().chain(w.keys()).find_map(|k| {
            let (g, w) = (g.get(k).unwrap_or(&Value::Null), w.get(k).unwrap_or(&Value::Null));
            let number = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok());
            if k == "float" && number(g) == number(w) { return None }
            difference(&format!("{at}.{k}"), g, w)
        }),
        (Value::Array(g), Value::Array(w)) if g.len() == w.len() => g.iter().zip(w).enumerate().find_map(|(i, (g, w))| difference(&format!("{at}[{i}]"), g, w)),
        _ => (got != want).then(|| format!("{at}\n  got       {got}\n  PL Studio {want}")),
    }
}

/// Whatever the text is, there is a tree or an error, and soon.
#[test]
fn survives_nonsense() {
    deep(|| {
        let mut seed = 1u64;
        let mut random = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n.max(1) as u64) as usize
        };
        let bits = ["(", ")", "do", "end", "\"", "\"\"\"", "#{", "}", "\\", "\n", " ", "é", "👋", "=>", "|", "fn f(", "[", "..", "1e", "0x", "when ", "-> "];
        for (_, code) in examples() {
            for _ in 0..300 {
                let mut text: Vec<char> = code.chars().collect();
                for _ in 0..=random(3) {
                    let from = random(text.len());
                    let to = (from + random(12)).min(text.len());
                    text.splice(from..to, bits[random(bits.len())].chars());
                }
                if let Ok(p) = parse(keep(text.into_iter().collect())) {
                    json(&p);
                    outline(&p);
                }
            }
        }
    });
}

/// Formats, and gives up if the result says something else or is not final.
fn formatted(name: &str, code: Str) -> String {
    let new = format(code).unwrap_or_else(|e| panic!("{name}: {e:?}\n{code}"));
    let again = format(keep(new.clone())).unwrap();
    assert_eq!(new, again, "{name} changes again");
    let without = |code: Str| {
        // Imports move, and everything has another place.
        fn plain(v: Value) -> Value {
            match v {
                Value::Object(o) => o.into_iter().filter(|(k, _)| k != "loc").map(|(k, v)| (k, plain(v))).collect(),
                Value::Array(a) => a.into_iter().filter(|v| v["type"] != "Import").map(plain).collect(),
                v => v,
            }
        }
        plain(json(&parse(code).unwrap()))
    };
    if let Some(d) = difference("", &without(keep(new.clone())), &without(code)) { panic!("{name} says something else: {d}\n{code}\n---\n{new}") }
    new
}

#[test]
fn formats_without_changing_programs() {
    deep(|| {
        let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string("tests/oracle.json").unwrap()).unwrap();
        let mut all: Vec<(String, Str)> = examples();
        all.extend(cases.iter().map(|c| (c["name"].to_string(), keep(c["code"].as_str().unwrap().into()))).filter(|(_, code)| parse(code).is_ok()));
        assert!(all.len() > 200);
        for (name, code) in all {
            let new = formatted(&name, code);
            // It does not matter how far in the lines were, unless they belong to a text.
            if code.contains("\"\"\"") || code.contains('\t') { continue }
            let flat = keep(code.split('\n').map(|l| format!("{} ", l.trim())).collect::<Vec<_>>().join("\r\n"));
            assert_eq!(formatted(&name, flat), new, "{name}");
        }
    });
}

#[test]
fn has_one_style() {
    for (code, want) in [
        ("fn f( a:Int,b : Int )Int,do:a+b*-1", "fn f(a: Int, b: Int) Int, do: a + b * -1\n"),
        ("\n\n\nx=1\n\n\n\ny  =  2 # two \n\n", "x = 1\n\ny = 2 # two\n"),
        ("x = !a&&b||!(c == - 1)", "x = not a and b or not (c == -1)\n"),
        ("c!Add( 1 ) after 5\nx = c!?Get() within 10", "c ! Add(1) after 5\nx = c !? Get() within 10\n"),
        ("for i in 1 .. 3 do\nf ( i ) [ 0 ] . name ?\nend", "for i in 1..3 do\n  f(i)[0].name?\nend\n"),
        ("fn f(x: fn (Int)Int) (Int,Int) do\n(x(1)(2),[a|b])\nend", "fn f(x: fn(Int) Int) (Int, Int) do\n  (x(1)(2), [a | b])\nend\n"),
        ("fn f(P(x:,..)),do:x with(y:1)", "fn f(P(x:, ..)), do: x with (y: 1)\n"),
        ("import io\nimport b # why\nimport \"a\"\n\nimport a", "import \"a\"\nimport b # why\nimport io\n\nimport a\n"),
        ("fn a() do\n\n  # one\n\n\n  b()\n  # two\n\nend\nfn c(), do: 1", "fn a() do\n  # one\n\n  b()\n  # two\nend\n\nfn c(), do: 1\n"),
        ("x = if a do\n1\n# no\nelse\n\n2\nend", "x = if a do\n  1\n  # no\nelse\n  2\nend\n"),
        ("x =\nlist\n|> f(n -> do\nn\nend)\n|> g(\n1,\n# more\n2\n)\n+ 1", ""),
        ("x =\nlist\n|> f(n -> do\nn\nend)\n|> g(\n1,\n# more\n2\n)", "x =\n  list\n    |> f(n -> do\n      n\n    end)\n    |> g(\n      1,\n      # more\n      2\n    )\n"),
        ("x = f(a -> a\n|> b\n|> c, d and\ne and\ng)", "x = f(a -> a\n  |> b\n  |> c, d and\n  e and\n  g)\n"),
        ("fn f() do\nx = a\n|> b\n|> c(y -> y\n|> d)\nx\nend", "fn f() do\n  x = a\n    |> b\n    |> c(y -> y\n      |> d)\n  x\nend\n"),
        ("x = a and\nb and\nc", "x = a and\n  b and\n  c\n"),
        ("actor A do\non B(c: Int), do: room\n|> d\n|> e\nend", "actor A do\n  on B(c: Int), do: room\n    |> d\n    |> e\nend\n"),
        ("fn f(), do:\nmatch a do\n1 ->\nb\n|> c\n_ -> 2\nend", "fn f(), do:\n  match a do\n    1 ->\n      b\n        |> c\n    _ -> 2\n  end\n"),
        ("fn f() do\n      x = \"\"\"\n        a\n\n          b\n        \"\"\"\nend", "fn f() do\n  x = \"\"\"\n    a\n\n      b\n    \"\"\"\nend\n"),
        ("fn f() do\n      x = r\"\"\"\n        \\d\n        \"\"\"\nend", "fn f() do\n  x = r\"\"\"\n    \\d\n    \"\"\"\nend\n"),
        ("fn f() do\n      html\"\"\"\n        <p>#{ x }\n          <b>\n        \"\"\"\nend", "fn f() do\n  html\"\"\"\n    <p>#{ x }\n      <b>\n    \"\"\"\nend\n"),
        ("x=[html\"<a href='#{f(\"b\")}'>\",html]", "x = [html\"<a href='#{f(\"b\")}'>\", html]\n"),
        ("x=r\"\\d #{ \"+r", "x = r\"\\d #{ \" + r\n"),
        ("x = \"#{ a&&b }\"", "x = \"#{ a&&b }\"\n"),
        ("import b\nimport a\nfn f() do\n1\nend\nx = 1", "import a\nimport b\n\nfn f() do\n  1\nend\n\nx = 1\n"),
        ("fn f(l) do\nmatch l do\n[a]when a -> 1\nend\nend", "fn f(l) do\n  match l do\n    [a] when a -> 1\n  end\nend\n"),
        ("# only\n\n\n# comments", "# only\n\n# comments\n"),
        ("", ""),
    ] {
        match format(code) {
            Ok(new) => assert_eq!(new, want, "{code}"),
            Err(e) => assert!(want.is_empty(), "{code}: {e:?}"),
        }
    }
}

#[test]
fn reads_c_libraries() {
    let tree = parse("extern \"libx.so\" on one thread do\n pub type T\n fn f(x: Out[Option[T]]) I32 as \"F\"\n fn g()\nend\n").unwrap();
    let crate::syntax::Kind::C(c) = &tree.body[0].kind else { panic!("no library") };
    assert_eq!((c.library, matches!(c.runs, Runs::One), c.types.len()), ("libx.so", true, 1));
    let names: Vec<_> = c.functions.iter().map(|(f, symbol)| (f.name, *symbol)).collect();
    assert_eq!(names, [("f", Some("F")), ("g", None)]);
    // The words are only special there.
    parse("fn f(on_: Int, thread: Int, other: Int, one: Int, threads: Int), do: one + other + thread + threads\n").unwrap();
}

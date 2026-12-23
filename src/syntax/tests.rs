use super::*;
use serde_json::Value;

fn examples() -> Vec<(String, Str)> {
    let mut out = vec![];
    for dir in ["examples", "examples/project/src", "examples/project/tests", "programs"] {
        for f in std::fs::read_dir(dir).unwrap() {
            let path = f.unwrap().path();
            if path.extension().is_some_and(|e| e == "swr") { out.push((path.display().to_string(), keep(std::fs::read_to_string(&path).unwrap()))) }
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
fn explains_mistakes() {
    deep(|| {
        for (code, want) in [
            ("let x = 1", "1:5: `let` is not a word in swarm"),
            ("fn main() do\n  print(1", "expected `)`"),
            ("fn main() do\n  x = 1\n", "to close the block opened on line 1"),
            ("x = \"abc", "1:5: unterminated string"),
            ("x = map([1], n -> do n)", "1:23: unexpected `)`"),
            ("fn f(a: (Int String)), do: 1", "1:14: expected `)`"),
            ("fn f(x, x) do 1 end\nfn f(1, y), do: 2", "stands for two parts"),
            ("x = n => n", "1:5: functions without a name look like `n -> n * 2` in swarm"),
            ("x = @", "1:5: unexpected character"),
            ("match x do \"#{y}\" -> 1 end", "a text in a pattern holds no values"),
            ("type A = A(x: Int)", "write `struct A`"),
            (keep(format!("x = {}", "(".repeat(1_000_000))), "nested too deeply"),
        ] {
            let got = parse(code).err().map_or("no mistake".into(), |e| format!("{}:{}: {}", e.loc.line, e.loc.col, e.message));
            assert!(got.contains(want), "{code:.60}: {got}, wanted {want}");
        }
    });
}

#[test]
fn an_error_points_at_its_place() {
    let code = "fn main() do\n\tprint(\"👋\", )\n  x = = 2\nend\n";
    let e = parse(code).err().unwrap();
    assert_eq!(e.show("a.swr", code), "a.swr:3:7: unexpected `=`\n 3 |   x = = 2\n   |       ^");
}

fn deep(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(crate::STACK).spawn(f).unwrap().join().unwrap();
}

/// The programs in oracle.json and their trees come from PL Studio, where the
/// language was designed. SWARM_ORACLE names another file of that kind.
#[test]
fn makes_the_same_trees_as_pl_studio() {
    let file = std::env::var("SWARM_ORACLE").unwrap_or("tests/oracle.json".into());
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

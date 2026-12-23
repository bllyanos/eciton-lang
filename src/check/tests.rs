use super::*;

/// The code goes into main.
fn mistakes(name: &str, code: &str) -> Vec<Problem> {
    let root = std::env::temp_dir().join(format!("swarm-check-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.swr"), format!("fn main() do\n {code}\nend\n")).unwrap();
    let out = check(&Project { root: root.clone(), name: "a".into(), main: Some("a.swr".into()), ..Default::default() });
    std::fs::remove_dir_all(root).unwrap();
    out.err().unwrap_or_default()
}

#[test]
fn finds_mistakes() {
    let fine = "";
    let cases = [
        ("x = 1\n print(x + \"a\")", "cannot apply `+` to Int and String; convert with str(...)"),
        ("print(1 + 2.5, 1 < 2.5, 1 == 1.0)", fine),
        ("print(U8(1) + 1000)", "1000 does not fit in a U8, which goes from 0 to 255"),
        ("x = 1\n print(U8(1) + x)", "U8 and Int do not mix by themselves. Convert one of them, as in to_int(...)"),
        ("print(9223372036854775808)", "9223372036854775808 does not fit in an Int, which has 64 bits"),
        ("print(-9223372036854775808)", fine),
        ("x: List[Float] = [1, 2.5]\n print(x)", fine),
        ("print([1, \"a\"])", "a list holds values of one type, and this one has Int and String"),
        ("print(map([1, 2], x => x + \"a\"))", "cannot apply `+` to Int and String; convert with str(...)"),
        ("print([1, 2] |> map(x => str(x)) |> join(\", \"))", fine),
        ("f = x => x + 1\n print(f(2))", fine),
        ("total = 0\n for x in [1] do\n total = total + x\n end\n print(total)", "`total` has a value outside this block"),
        ("x = 1\n x = x + 1\n print(x)", fine),
        ("open(\"a\")", "this can fail, and nobody looks at the result"),
        ("_ = open(\"a\")", fine),
        ("match [1] do\n [] -> print(\"none\")\n [_] -> print(\"one\")\n end", "match is not exhaustive: `[_, _ | _]` not covered"),
        ("match Some(true) do\n Some(true) -> print(1)\n None -> print(2)\n end", "match is not exhaustive: `Some(false)` not covered"),
        ("match 1 do\n _ -> print(1)\n 1 -> print(2)\n end", "this never runs, because what stands above covers it already"),
        ("x = if true do\n 1\n else\n \"a\"\n end\n print(x)", "this value is Int or String, depending on the branch. It needs one type"),
        ("print(let_me)", "`let_me` is not defined"),
        ("print(\"abc\"[0])", "a String has no positions in swarm"),
        ("x = []\n print(length(append(x, 1)))", fine),
        ("print(sort_by([\"b\", \"a\"], length))", fine),
        ("print(sort_with([1], [2]))", "`sort_with` is not defined"),
        ("print(map([\"b\", \"a\"], upper).length())", fine),
        ("print(map([1, 2], str))", fine),
        ("print(sort([Some(1)]))", "`sort` needs values that can be compared, not Option[Int]"),
        ("print(parse_int(\"4\").unwrap_or(\"a\"))", "the other value in `unwrap_or` expects Int, got String"),
        ("x = open(\"a\")?\n close(x)", "`?` leaves `main` with the error, so `main` has to return a Result, not nothing"),
        ("a, b = (1, \"x\")\n print(a, b)", fine),
        ("print({\"a\": 1}[\"a\"], {\"a\": 1}.get(\"b\"))", fine),
        ("sleep(infinity)\n sleep(1.5)", "a time is a whole number of milliseconds, not Float"),
        ("return 1", "`main` gives nothing back, so `return` stands alone"),
        ("print(max(1, 2.5), min(\"a\", \"b\"), abs(-3), sum([1.5]), to_int(2.7), round(2.5))", fine),
        ("print(reduce([1, 2], 0, (a, b) => a + b))", fine),
        ("assert_equal(1, \"a\")", "`want` in `assert_equal` expects Int, got String"),
        ("x = map([1], n => do\n if n > 1 do\n return \"big\"\n end\n \"small\"\n end)\n print(x)", fine),
        ("for _ in 1..2 do\n defer break\n end", "`break` only works inside a loop"),
    ];
    for (i, (code, want)) in cases.iter().enumerate() {
        let found = mistakes(&i.to_string(), code);
        let good = if *want == fine { found.is_empty() } else { found.len() == 1 && found[0].error.message.starts_with(want) };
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

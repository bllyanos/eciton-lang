use super::*;
use crate::rt::json;

fn all(s: &str) -> Result<Vec<Node>, String> {
    parse(s).map_err(|e| e.shown(s))
}

/// Any data, from a row of random numbers.
fn random(seed: &mut u64, depth: usize) -> Node {
    let mut next = |n: u64| {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*seed >> 33) % n
    };
    const PARTS: [&str; 30] = [
        "a", "no", "12", ":", ": ", " #", "#", "- ", "-", "\n", " ", "\t", "\"", "'", "\\", "é", "😀", "{", "]", ",", "0x1", ".5", "e3", "null", "~", "\u{85}", "\u{0}", "|", "&", "\r",
    ];
    match next(if depth > 4 { 6 } else { 9 }) {
        0 => Data::Null,
        1 => Data::Bool(next(2) == 0),
        2 => Data::Int(next(1 << 31) as i64 - (1 << 30)),
        3 => Data::Float((next(1 << 20) as f64 - 5e5) / 64.0 * 10f64.powi(next(40) as i32 - 20)),
        4 | 5 => Data::Text((0..next(6)).map(|_| PARTS[next(30) as usize]).collect::<String>().into()),
        6 => {
            let n = next(4);
            Data::List((0..n).map(|_| random(seed, depth + 1)).collect())
        }
        _ => {
            let n = next(4);
            let mut all: Vec<(std::borrow::Cow<str>, Node)> = vec![];
            for _ in 0..n {
                let Data::Text(key) = random(seed, 9) else { continue };
                if all.iter().all(|x| x.0 != key) { all.push((key, random(seed, depth + 1))) }
            }
            Data::Map(all)
        }
    }
}

#[test]
fn what_is_written_is_read_again() {
    let mut seed = 7;
    for _ in 0..20_000 {
        let data = random(&mut seed, 0);
        for indent in [None, Some(0)] {
            let mut s = String::new();
            json::write(&data, indent, &mut s).unwrap();
            assert_eq!(json::parse(&s).as_ref(), Ok(&data), "{s}");
            // YAML knows JSON as well.
            assert_eq!(parse(&s).as_deref(), Ok(std::slice::from_ref(&data)), "{s}");
            assert!(serde_json::from_str::<serde_json::Value>(&s).is_ok(), "{s}");
        }
        let mut s = String::new();
        write(&data, 0, &mut s);
        assert_eq!(parse(&s).as_deref(), Ok(std::slice::from_ref(&data)), "{s}");
    }
}

/// Changes good texts at random. Nothing may crash, and what is JSON is so for serde_json too.
#[test]
fn nonsense() {
    let mut seed = 99;
    let mut next = |n: usize| {
        seed = u64::wrapping_mul(seed, 6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let texts = [
        r#"{"a": [1, -2.5e+3, true, null], "b\u00e9\ud83d\ude00": {"c": "x\ny"}, "d": [], "e": {}}"#,
        "# c\n--- &a\nx: &b [1, 'it''s', {k: v}]\ny: *b\nz:\n- |+2\n   t\n\n- >-\n  a\n  b\n- ? k\n  : \"q\\x41\\\n   r\"\n<<: {m: !!str 1}\n...\n%YAML 1.2\n---\nplain\n more\n",
    ];
    const NEW: &[u8] = b"{}[]:,-?&*!|>'\"%#\\ \n\t0159eE.+aun<~";
    for round in 0..60_000 {
        let mut s = texts[round % 2].as_bytes().to_vec();
        for _ in 0..1 + next(4) {
            let at = next(s.len());
            match next(3) {
                0 => { s.remove(at); }
                1 => s[at] = NEW[next(NEW.len())],
                _ => s.insert(at, NEW[next(NEW.len())]),
            }
        }
        let Ok(s) = String::from_utf8(s) else { continue };
        let _ = parse(&s);
        let ours = json::parse(&s);
        let theirs = serde_json::from_str::<serde_json::Value>(&s);
        if ours.as_ref().is_err_and(|e| e.message.contains("does not fit")) { continue }
        assert_eq!(ours.is_ok(), theirs.is_ok(), "{s}\n{ours:?}\n{theirs:?}");
        let Ok(data) = ours else { continue };
        let mut again = String::new();
        json::write(&data, None, &mut again).unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&again).unwrap(), theirs.unwrap(), "{s}");
    }
}

#[test]
fn limits() {
    let deep = |n: usize| "[".repeat(n) + &"]".repeat(n);
    assert!(json::parse(&deep(DEEPEST)).is_ok() && parse(&deep(DEEPEST - 1)).is_ok());
    assert!(json::parse(&deep(100_000)).is_err() && parse(&deep(100_000)).is_err() && parse(&"- ".repeat(100_000)).is_err());
    // Nine times nine times nine ...
    let mut laughs = "a0: &a0 [x, x, x, x, x, x, x, x, x]\n".to_string();
    for i in 1..20 { laughs += &format!("a{i}: &a{i} [{}]\n", vec![format!("*a{}", i - 1); 9].join(", ")) }
    assert!(all(&laughs).unwrap_err().contains("stand for too many values"));
}

#[test]
fn mistakes() {
    for (source, message) in [
        ("a: 1\nb: 2\na: 3", "line 3, column 1: the key `a` is there twice"),
        ("a: b: c", "line 1, column 4: a key cannot stand here. Put it on the next line, or the text in quotes"),
        ("a:\n\tb: 1", "line 2, column 1: a tab cannot stand in front of a key or an item. Use spaces"),
        ("a:\n  b: 1\n c: 2", "line 3, column 2: this stands further right than what it belongs to"),
        ("é: [1, 2", "line 1, column 9: a bracket is not closed"),
        ("a: 'x", "line 1, column 4: this text has no closing quote"),
        ("a: @x", "line 1, column 4: a string that starts with `@` needs quotes"),
        ("a: *b", "line 1, column 4: there is no anchor `&b` before this"),
        ("a: !Ref b", "line 1, column 4: the tag `!Ref` is not known. There is !!str, !!int, !!float, !!bool, !!null, !!seq and !!map"),
        ("a: 99999999999999999999", "line 1, column 4: 99999999999999999999 does not fit in an Int, which has 64 bits"),
    ] {
        assert_eq!(all(source).unwrap_err(), message);
    }
    for (source, message) in [
        ("{\"a\": 1,}", "line 1, column 9: there is a comma too many before this"),
        ("[1 2]", "line 1, column 4: expected `,` or `]`, got `2`"),
        ("{a: 1}", "line 1, column 2: expected a key in double quotes, got `a`"),
        ("[01]", "line 1, column 2: a number does not start with 0"),
        ("", "line 1, column 1: expected a value, but the text ends here"),
        ("[1]\nx", "line 2, column 1: nothing more can stand here"),
    ] {
        assert_eq!(json::parse(source).unwrap_err().shown(source), message);
    }
}

#[test]
fn merges() {
    let source = "base: &base {a: 1, b: 2}\nuse:\n  <<: *base\n  b: 3\n";
    let mut out = String::new();
    json::write(&all(source).unwrap()[0], None, &mut out).unwrap();
    assert_eq!(out, r#"{"base":{"a":1,"b":2},"use":{"b":3,"a":1}}"#);
}

/// Goes through the YAML test suite, if it is there: YAML_SUITE is a folder with its data.
#[test]
fn suite() {
    let Ok(dir) = std::env::var("YAML_SUITE") else { return };
    let (mut good, mut bad) = (0, vec![]);
    let mut left = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = left.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.path().is_dir() && !e.path().is_symlink() && !["name", "tags", ".git"].contains(&e.file_name().to_str().unwrap()) { left.push(e.path()) }
        }
        let Ok(source) = std::fs::read_to_string(d.join("in.yaml")) else { continue };
        let wanted = match std::fs::read_to_string(d.join("in.json")) {
            _ if d.join("error").exists() => None,
            Ok(s) => {
                let mut out = vec![];
                for v in serde_json::Deserializer::from_str(&s).into_iter::<serde_json::Value>() { out.push(v.unwrap()) }
                Some(Some(out))
            }
            Err(_) => Some(None),
        };
        let got = all(&source);
        let shown = got.as_ref().map(|v| v.iter().map(|d| {
            let mut s = String::new();
            json::write(d, None, &mut s).unwrap();
            serde_json::from_str::<serde_json::Value>(&s).unwrap()
        }).collect::<Vec<_>>());
        let fits = match (&wanted, &shown) {
            (None, Err(_)) | (Some(None), _) => true,
            _ if d.ends_with("P76L") => true, // gives `!!int` another meaning
            (_, Err(e)) if e.contains("is not known. There is") => true, // tags
            (Some(Some(w)), Ok(g)) => w == g,
            _ => false,
        };
        if fits { good += 1 } else { bad.push(format!("== {}\n{source}\nwanted {wanted:?}\ngot {shown:?}\n", d.display())) }
    }
    // What the suite wants of tags does not count, as they are mistakes here.
    assert!(bad.is_empty(), "{}\n{good} good, {} bad", bad.concat(), bad.len());
    println!("{good} good");
}

/// The quick way from text to values and back does the same as the one through `Data`, also with
/// texts that are wrong, and leaves nothing behind.
#[test]
fn quick_and_slow_agree() {
    use crate::rt::data::{build, fit, read, JSON};
    use crate::rt::heap::{with_heap, Heap};
    use crate::rt::values::{release, set_types, shown, Form, Shape};
    let shape = |name: &str, fields: &[(&str, usize)]| Shape::new(name, fields.iter().map(|f| (f.0.to_string(), f.1)).collect());
    let shapes = |name: &str, is_struct, shapes| Form::Shapes { name: name.into(), is_struct, shapes };
    const TREE: usize = 5;
    const ITEM: usize = 8;
    set_types(vec![
        Form::Int, Form::Float, Form::Text, Form::Bool, Form::List(2),
        shapes("Json", false, vec![shape("Null", &[]), shape("Flag", &[("value", 3)]), shape("Whole", &[("value", 0)]), shape("Number", &[("value", 1)]), shape("Text", &[("value", 2)]), shape("Array", &[("items", 6)]), shape("Object", &[("fields", 7)])]),
        Form::List(TREE), Form::Map(2, TREE),
        shapes("Item", true, vec![shape("Item", &[("id", 0), ("name", 2), ("price", 1), ("tags", 4), ("note", 9), ("more", 10), ("kind", 11), ("any", 12), ("size", 13), ("nick", 19), ("deep", 20)])]),
        shapes("Option", false, vec![shape("Some", &[("", 2)]), shape("None", &[])]),
        Form::List(ITEM),
        shapes("Kind", false, vec![shape("Small", &[]), shape("Large", &[("by", 0)])]),
        shapes("Option", false, vec![shape("Some", &[("", TREE)]), shape("None", &[])]),
        shapes("Option", false, vec![shape("Some", &[("", 14)]), shape("None", &[])]),
        Form::Sized { name: "U8".into(), bits: 8, signed: false },
        Form::Map(0, 15), shapes("", false, vec![shape("", &[("", 2), ("", 3)])]), Form::Map(0, 16), Form::Map(2, 1),
        shapes("Option", false, vec![shape("Some", &[("", 9)]), shape("None", &[])]),
        shapes("Option", false, vec![shape("Some", &[("", 19)]), shape("None", &[])]),
    ], &[]);
    crate::rt::text::set_type(2);
    let texts = [
        r#"{"id": 1, "name": "a\n\u00e9", "price": 2, "tags": ["x", ""], "note": null, "more": [{"id": -7, "name": "", "price": -0.5e2, "tags": [], "more": [], "kind": "Small", "note": "n", "x": {"y": [1]}}], "kind": {"type": "Large", "by": 3}, "any": [1, {"k": 1.5, "k": true}], "size": 200, "nick": null, "deep": "n"}"#,
        r#"{"price":1e3,"id":123456789012345678,"id":2,"kind":"Small","tags":["\\"],"more":[],"name":"é😀","nick":"n","deep" : null }"#,
        r#"{"a": -0, "b": -0.0, "c": 9007199254740993, "d": 1e300}"#,
        r#"[1, "a", false, null, [], {}, 1e5, 0.1]"#,
        r#"{"1": ["a", true], "2": ["b", false], "1": ["c", true]}"#,
    ];
    const NEW: &[u8] = b"{}[]:,-\"\\ \n0159eE.+tfn";
    let mut seed = 5u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    // One for each way, so it is clear whose memory does not come back.
    let mut heaps = [Heap::new(), Heap::new()];
    let [mine, other]: [*mut Heap; 2] = [&raw mut heaps[0], &raw mut heaps[1]];
    let (mut good, mut given_up, mut size) = (0, 0, [0; 2]);
    for round in 0..60_000 {
        let mut s = texts[round % texts.len()].as_bytes().to_vec();
        for _ in 0..next(3) {
            let at = next(s.len());
            match next(3) {
                0 => { s.remove(at); }
                1 => s[at] = NEW[next(NEW.len())],
                _ => s.insert(at, NEW[next(NEW.len())]),
            }
        }
        let Ok(s) = String::from_utf8(s) else { continue };
        for t in [ITEM, TREE, 18, 17, 6] {
            for keeps_digits in [true, false] {
                if !keeps_digits && t != TREE { continue }
                let slow = with_heap(other, || if keeps_digits { json::parse_exactly(&s).map_err(|e| e.message).and_then(|d| fit(&d, t, JSON)) } else { json::parse(&s).map_err(|e| e.message).and_then(|d| build(&d, t)) });
                let quick = with_heap(mine, || json::read_value(&s, t, keeps_digits));
                let Some(quick) = quick else {
                    // It may give up, as with a field that is there twice, and first with something wrong.
                    if let Ok(w) = slow {
                        given_up += 1;
                        with_heap(other, || release(w));
                    }
                    continue;
                };
                let slow = slow.unwrap_or_else(|e| panic!("{s}\nas {t}: {e}"));
                assert_eq!(shown(quick, t, true), shown(slow, t, true), "{s}\nas {t}");
                good += 1;
                let (mut one, mut two) = (String::new(), String::new());
                assert!(json::write_value(quick, t, &mut one));
                json::write(&read(slow, t, JSON).unwrap(), None, &mut two).unwrap();
                assert_eq!(one, two);
                // It is the same value again.
                let again = with_heap(mine, || json::read_value(&one, t, keeps_digits)).expect(&one);
                assert_eq!(shown(again, t, true), shown(quick, t, true), "{one}");
                with_heap(mine, || release(again));
                with_heap(mine, || release(quick));
                with_heap(other, || release(slow));
            }
        }
        if round == 10_000 { size = [&heaps[0], &heaps[1]].map(Heap::size) }
    }
    assert!(good > 20_000 && given_up < good / 500, "{good} good, {given_up} given up");
    let after = [&heaps[0], &heaps[1]].map(Heap::size);
    assert_eq!(after, size, "what is read has to go again");
}

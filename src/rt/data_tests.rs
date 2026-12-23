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
        ("a: @x", "line 1, column 4: a text that starts with `@` needs quotes"),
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

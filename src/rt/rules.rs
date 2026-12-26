//! The rules of `validations`: what a program notes about its types, looked at in a value.

use crate::rt::data::JSON;
use crate::rt::decimal::Decimal;
use crate::rt::heap::word;
use crate::rt::values::{base, shapes, tag, ty, Form, Shape};
use crate::rt::{actors::with_room, bytes, list, map, regex::Regex, text};
use std::cmp::Ordering;

#[derive(Clone)]
pub enum Rule {
    Min(Limit),
    Max(Limit),
    Email,
    Url,
    Pattern(Regex, String),
}

#[derive(Clone)]
pub enum Limit {
    Fixed(i64),
    Config(String),
}

/// What is wrong, and where.
pub type Problem = (String, String);

/// What the program has to do with a value.
pub enum Step {
    Broken(Problem),
    /// The value has rules of its own: where it is, its shape if fields of that have another name
    /// here, the constant with the function that lists them, and the value.
    Ask { path: String, renamed: Option<&'static Shape>, rules: usize, value: i64 },
}

/// The path to something in a value: its first name can be another one there.
pub fn placed(path: &str, at: &str, name: impl Fn(&str) -> Option<&'static str>) -> String {
    let (own, rest) = at.split_at(at.find(['.', '[']).unwrap_or(at.len()));
    let own = name(own).unwrap_or(own);
    let dot = if path.is_empty() || own.is_empty() { "" } else { "." };
    format!("{path}{dot}{own}{rest}")
}

/// The keys that rules of a type ask for, each one once.
pub fn keys(t: usize) -> Vec<&'static str> {
    let (mut out, mut seen) = (vec![], vec![]);
    keys_in(t, &mut out, &mut seen);
    out
}

fn keys_in(t: usize, out: &mut Vec<&'static str>, seen: &mut Vec<usize>) {
    if seen.contains(&t) { return }
    seen.push(t);
    let add = |rules: &'static [Rule], out: &mut Vec<&'static str>| for r in rules {
        if let Rule::Min(Limit::Config(key)) | Rule::Max(Limit::Config(key)) = r && !out.contains(&key.as_str()) { out.push(key) }
    };
    match &ty(t).form {
        Form::New(_, inner, rules) => {
            add(rules, out);
            keys_in(*inner, out, seen);
        }
        Form::List(item) => keys_in(*item, out, seen),
        Form::Map(key, value) => {
            keys_in(*key, out, seen);
            keys_in(*value, out, seen);
        }
        Form::Shapes { shapes, .. } => for s in shapes {
            for r in &s.rules { add(r, out) }
            for f in &s.fields { keys_in(f.1, out, seen) }
        },
        _ => {}
    }
}

/// Goes through a value and notes what breaks a rule, and who has rules of their own.
pub struct Look<'a> {
    pub limits: &'a dyn Fn(&str) -> Option<i64>,
    /// Paths have the names that fields have in JSON.
    pub is_json: bool,
    pub found: Vec<Step>,
}

impl Look<'_> {
    pub fn at(&mut self, w: i64, t: usize, path: &str) {
        let mut inner = |w, t, path: String| with_room(|| self.at(w, t, &path));
        match &ty(t).form {
            Form::New(_, of, rules) => {
                self.obey(rules, w, *of, path);
                self.at(w, *of, path);
            }
            Form::List(item) => for (i, x) in list::items(w).iter().enumerate() { inner(*x, *item, format!("{path}[{i}]")) },
            Form::Map(key, value) => for (k, v) in map::entries(w) {
                let name = format!("{path}[{}]", crate::rt::values::shown(k, *key, true));
                inner(k, *key, name.clone());
                inner(v, *value, name);
            },
            Form::Shapes { name, .. } => {
                let s = &shapes(t)[tag(w)];
                for (i, (own, f)) in s.fields.iter().enumerate() {
                    let v = word(w, i);
                    let at = match name.as_str() {
                        "Option" | "Result" => path.to_string(),
                        "" => format!("{path}[{i}]"),
                        _ => {
                            let own = if self.is_json { s.field_in(JSON, i) } else { own };
                            if path.is_empty() { own.to_string() } else { format!("{path}.{own}") }
                        }
                    };
                    if let Some(rules) = s.rules.get(i) { self.obey(rules, v, *f, &at) }
                    with_room(|| self.at(v, *f, &at));
                }
            }
            _ => {}
        }
        if let Some(rules) = ty(t).rules {
            // Only what has shapes has a tag. A number is no pointer to one.
            let shape = matches!(ty(t).form, Form::Shapes { .. }).then(|| &shapes(t)[tag(w)]);
            let renamed = shape.filter(|s| self.is_json && s.names[JSON].is_some());
            self.found.push(Step::Ask { path: path.into(), renamed, rules, value: w });
        }
    }

    fn obey(&mut self, rules: &[Rule], w: i64, t: usize, path: &str) {
        if rules.is_empty() { return }
        let t = base(t);
        if let Form::Shapes { name, .. } = &ty(t).form && name == "Option" {
            if tag(w) == 0 { self.obey(rules, word(w, 0), shapes(t)[0].fields[0].1, path) }
            return;
        }
        for r in rules {
            if let Some(message) = self.breaks(r, w, t) { self.found.push(Step::Broken((path.into(), message))) }
        }
    }

    fn breaks(&self, r: &Rule, w: i64, t: usize) -> Option<String> {
        let (limit, wrong, word) = match r {
            Rule::Email => return (!is_email(text::str(w))).then(|| "is no email address".into()),
            Rule::Url => return (!is_url(text::str(w))).then(|| "is no address that starts with http:// or https://".into()),
            Rule::Pattern(p, message) => return p.find(text::str(w), 0, true).is_none().then(|| message.clone()),
            Rule::Min(l) => (l, Ordering::Less, "least"),
            Rule::Max(l) => (l, Ordering::Greater, "most"),
        };
        let n = match limit {
            Limit::Fixed(n) => *n,
            Limit::Config(key) => match (self.limits)(key) {
                Some(n) => n,
                None => return Some(format!("cannot be checked, as there is no number for `{key}`")),
            },
        };
        let counted = |len: usize, one: &str, many: &str| {
            let is_wrong = (len as i128).cmp(&(n as i128)) == wrong;
            is_wrong.then(|| format!("needs at {word} {n} {}, and has {len}", if n == 1 { one } else { many }))
        };
        let order = match &ty(t).form {
            Form::Text => return counted(text::str(w).chars().count(), "character", "characters"),
            Form::Bytes => return counted(bytes::data(w).len(), "byte", "bytes"),
            Form::List(_) => return counted(list::items(w).len(), "item", "items"),
            Form::Map(..) => return counted(map::len(w) as usize, "entry", "entries"),
            Form::Sized { signed: false, .. } => Some((w as u64 as i128).cmp(&(n as i128))),
            Form::Float => f64::from_bits(w as u64).partial_cmp(&(n as f64)),
            Form::Decimal => Some(Decimal::read(w).cmp(&Decimal::parse(&n.to_string()).unwrap())),
            _ => Some(w.cmp(&n)),
        };
        // What is no number at all is neither more nor less.
        order.is_none_or(|o| o == wrong).then(|| format!("has to be at {word} {n}"))
    }
}

/// Close to what a browser takes: letters and digits around one `@`, and a domain with a dot.
fn is_email(s: &str) -> bool {
    let Some((name, domain)) = s.rsplit_once('@') else { return false };
    let is_name = !name.is_empty() && name.len() <= 64 && !name.starts_with('.') && !name.ends_with('.') && !name.contains("..")
        && name.chars().all(|c| c.is_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(c));
    is_name && s.len() <= 254 && domain.contains('.') && is_domain(domain)
}

fn is_domain(s: &str) -> bool {
    s.split('.').all(|part| !part.is_empty() && part.len() <= 63 && !part.starts_with('-') && !part.ends_with('-') && part.chars().all(|c| c.is_alphanumeric() || c == '-'))
}

fn is_url(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")) else { return false };
    if s.chars().any(|c| c.is_whitespace() || c.is_control()) { return false }
    let place = rest.split(['/', '?', '#']).next().unwrap();
    let place = place.rsplit_once('@').map_or(place, |p| p.1);
    if let Some(v6) = place.strip_prefix('[') {
        let Some((address, port)) = v6.split_once(']') else { return false };
        return address.parse::<std::net::Ipv6Addr>().is_ok() && (port.is_empty() || port.strip_prefix(':').is_some_and(is_port));
    }
    let (host, port) = place.split_once(':').map_or((place, None), |(h, p)| (h, Some(p)));
    is_domain(host) && port.is_none_or(is_port)
}

fn is_port(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u16>().is_ok()
}

#[test]
fn knows_addresses() {
    for s in ["a@b.co", "a.b+c@x-y.example.org", "é@b.co"] { assert!(is_email(s), "{s}") }
    for s in ["", "a", "@b.co", "a@", "a@b", "a@b.", "a@.co", "a b@c.co", "a@b@c.co", "a..b@c.co", ".a@b.co", "a@-b.co", "a@b.co\n"] { assert!(!is_email(s), "{s}") }
    for s in ["http://a", "https://a.b:80/c?d#e", "http://u:p@a.b/", "http://[::1]:80/", "http://127.0.0.1"] { assert!(is_url(s), "{s}") }
    for s in ["", "a.b", "ftp://a", "http://", "http:///x", "http://a b", "http://a:99999", "http://a:x", "http://[1]", "https://a..b"] { assert!(!is_url(s), "{s}") }
}

#[test]
fn places_problems() {
    let name = |s: &str| (s == "to").then_some("until");
    for (path, at, want) in [("", "", ""), ("a", "", "a"), ("", "to", "until"), ("a[1]", "to[2].x", "a[1].until[2].x"), ("a", "from", "a.from"), ("a", "[1]", "a[1]")] {
        assert_eq!(placed(path, at, name), want, "{path} {at}");
    }
}

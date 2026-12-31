//! What a type looks like in JSON, as a JSON Schema for the module `openapi`. All of it is known
//! before the program runs, so it is a text by then.

use crate::check::{self, Expr, Head, Kind, Ref, Ty, TypeDef};
use crate::syntax::Number;
use std::fmt::Write;

/// The declared types that have a name in schemas. Two with the same name get different ones.
#[derive(Clone, Default)]
pub struct Names(Vec<(String, Ref<TypeDef>, String)>);

/// The schemas that a type needs, by their names. None is there while it is being written.
type Parts = Vec<(String, Option<String>)>;

/// `{"schema": ..., "parts": {...}}`
pub fn of(t: Ty, names: &mut Names) -> String {
    let mut parts = vec![];
    let schema = write(t, names, &mut parts);
    let parts: Vec<_> = parts.into_iter().map(|(name, s)| (name, s.unwrap_or_default())).collect();
    object(&[("schema".into(), schema), ("parts".into(), object(&parts))])
}

fn quoted(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

/// In the order that is given, as people read it.
fn object(all: &[(String, String)]) -> String {
    let mut out = String::from("{");
    for (i, (name, value)) in all.iter().enumerate() { write!(out, "{}{}:{value}", if i > 0 { "," } else { "" }, quoted(name)).unwrap() }
    out + "}"
}

fn array(all: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", all.into_iter().collect::<Vec<_>>().join(","))
}

/// Adds something to a schema.
fn with(schema: String, more: &[(String, String)]) -> String {
    if more.is_empty() { return schema }
    let more = object(more);
    if schema == "{}" { more } else { format!("{},{}", &schema[..schema.len() - 1], &more[1..]) }
}

fn write(t: Ty, names: &mut Names, parts: &mut Parts) -> String {
    let t = t.now();
    let known = |s: &str| s.to_string();
    match t.head {
        Head::Int => known(r#"{"type":"integer","format":"int64"}"#),
        Head::Sized(size) => match size.to_string().as_str() {
            "I32" => known(r#"{"type":"integer","format":"int32"}"#),
            "I64" => known(r#"{"type":"integer","format":"int64"}"#),
            "U64" => known(r#"{"type":"integer","minimum":0}"#),
            name => {
                let bits: u32 = name[1..].parse().unwrap();
                let (least, most) = if name.starts_with('U') { (0, (1i64 << bits) - 1) } else { (-(1i64 << (bits - 1)), (1i64 << (bits - 1)) - 1) };
                format!(r#"{{"type":"integer","minimum":{least},"maximum":{most}}}"#)
            }
        },
        Head::Float | Head::Decimal => known(r#"{"type":"number"}"#),
        Head::Bool => known(r#"{"type":"boolean"}"#),
        Head::Text => known(r#"{"type":"string"}"#),
        Head::Bytes => known(r#"{"type":"string","contentEncoding":"base64"}"#),
        Head::Unit => known(r#"{"type":"null"}"#),
        Head::List => format!(r#"{{"type":"array","items":{}}}"#, write(t.args[0], names, parts)),
        Head::Map => format!(r#"{{"type":"object","additionalProperties":{}}}"#, write(t.args[1], names, parts)),
        // One in another is null as well.
        Head::Option if t.args[0].now().head == Head::Option => write(t.args[0], names, parts),
        Head::Option => or_null(write(t.args[0], names, parts)),
        Head::Tuple => {
            let items: Vec<_> = t.args.iter().map(|a| write(a, names, parts)).collect();
            format!(r#"{{"type":"array","prefixItems":{},"minItems":{n},"maxItems":{n}}}"#, array(items), n = t.args.len())
        }
        Head::Def(def) if def.module.is_library && def.module.name == "json" && def.name == "Json" => known("{}"),
        Head::Def(def) if def.is_new() => {
            let inner = def.shapes.all()[0].fields[0].ty.fill(&def.params, &t.args);
            let schema = write(inner, names, parts);
            let mut more = rules(&def.notes, inner);
            about(&def.module.comment(def.notes_begin), &mut more);
            with(schema, &more)
        }
        Head::Def(def) => {
            let name = name_of(def, t, names);
            if !parts.iter().any(|p| p.0 == name) {
                let at = parts.len();
                parts.push((name.clone(), None));
                let schema = declared(def, t, names, parts);
                parts[at].1 = Some(schema);
            }
            format!(r##"{{"$ref":{}}}"##, quoted(&format!("#/components/schemas/{name}")))
        }
        // The checker lets nothing else come here.
        _ => known("{}"),
    }
}

fn or_null(schema: String) -> String {
    format!(r#"{{"anyOf":[{schema},{{"type":"null"}}]}}"#)
}

/// `Page[User]` is `Page_User` there.
fn name_of(def: Ref<TypeDef>, t: Ty, names: &mut Names) -> String {
    let whole = t.to_string();
    if let Some(known) = names.0.iter().find(|n| n.1 == def && n.0 == whole) { return known.2.clone() }
    let plain: String = whole.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("_");
    // Other letters are not allowed there.
    let plain: String = plain.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect();
    let is_free = |name: &str| names.0.iter().all(|n| n.2 != name);
    let name = if is_free(&plain) { plain } else { (2..).map(|i| format!("{plain}_{i}")).find(|n| is_free(n)).unwrap() };
    names.0.push((whole, def, name.clone()));
    name
}

fn declared(def: Ref<TypeDef>, t: Ty, names: &mut Names, parts: &mut Parts) -> String {
    let own = |notes: &check::Later<Vec<check::Note>>, name: &str| check::name_in("json", notes).unwrap_or(name).to_string();
    let mut words = vec![];
    let mut shapes = vec![];
    for s in def.shapes.all() {
        let name = own(&s.notes, s.name);
        if !def.is_struct() && s.fields.is_empty() {
            words.push(quoted(&name));
            continue;
        }
        let (mut fields, mut needed) = (vec![], vec![]);
        if !def.is_struct() {
            fields.push(("type".to_string(), format!(r#"{{"const":{}}}"#, quoted(&name))));
            needed.push(quoted("type"));
        }
        for f in &s.fields {
            let (mut inner, name) = (f.ty.fill(&def.params, &t.args).now(), own(&f.notes, f.name));
            let is_option = inner.head == Head::Option;
            while inner.head == Head::Option { inner = inner.args[0].now() }
            // Rules are about what is in the Option.
            let mut schema = with(write(inner, names, parts), &rules(&f.notes, inner));
            if is_option { schema = or_null(schema) }
            let mut more = vec![];
            about(&def.module.own_comment(f.begins), &mut more);
            match f.default.get() {
                Some(d) => if let Some(d) = literal(d) { more.push(("default".into(), d)) },
                None if !is_option => needed.push(quoted(&name)),
                None => {}
            }
            fields.push((name, with(schema, &more)));
        }
        let mut schema = vec![("type".to_string(), quoted("object")), ("properties".into(), object(&fields))];
        if !needed.is_empty() { schema.push(("required".into(), array(needed))) }
        if !def.is_struct() { about(&def.module.own_comment(s.begins), &mut schema) }
        shapes.push(object(&schema));
    }
    if !words.is_empty() { shapes.insert(0, format!(r#"{{"type":"string","enum":{}}}"#, array(words))) }
    let schema = if shapes.len() == 1 { shapes.remove(0) } else { format!(r#"{{"oneOf":{}}}"#, array(shapes)) };
    let mut more = vec![];
    about(&def.module.comment(def.notes_begin), &mut more);
    with(schema, &more)
}

fn about(docs: &str, more: &mut Vec<(String, String)>) {
    if !docs.is_empty() { more.push(("description".into(), quoted(docs))) }
}

/// Only what is written out and short.
fn literal(e: &Expr) -> Option<String> {
    Some(match &e.kind {
        Kind::Number(Number::Whole(n)) => n.clone(),
        Kind::Number(Number::Float(n)) => n.to_string(),
        Kind::Widen(x) => literal(x)?,
        Kind::Unary("-", x) => format!("-{}", literal(x)?),
        Kind::Text(s) => quoted(s),
        Kind::Bool(b) => b.to_string(),
        _ => return None,
    })
}

fn rules(notes: &check::Later<Vec<check::Note>>, of: Ty) -> Vec<(String, String)> {
    let mut of = of.now();
    while let Some(def) = of.def().filter(|d| d.is_new()) { of = def.shapes.all()[0].fields[0].ty.fill(&def.params, &of.args).now() }
    let mut out = vec![];
    let mut limit = |names: [&str; 4], e: &Expr| {
        // The other kind asks the program when it runs.
        let Kind::Make(_, parts) = &e.kind else { return };
        let Some(n) = parts[0].1.as_ref().filter(|p| !matches!(p.kind, Kind::Text(_))).and_then(literal) else { return };
        let i = match of.head { Head::Text => 1, Head::List => 2, Head::Map => 3, Head::Bytes => return, _ => 0 };
        out.push((names[i].to_string(), n));
    };
    let Some(notes) = notes.get() else { return vec![] };
    let mut texts = vec![];
    for n in notes.iter().filter(|n| check::is_rule(n)) {
        match n.of.name {
            "Min" => limit(["minimum", "minLength", "minItems", "minProperties"], &n.args[0]),
            "Max" => limit(["maximum", "maxLength", "maxItems", "maxProperties"], &n.args[0]),
            "Email" => texts.push(("format".to_string(), quoted("email"))),
            "Url" => texts.push(("format".to_string(), quoted("uri"))),
            "Pattern" => if let Kind::Text(s) = n.args[0].kind { texts.push(("pattern".to_string(), quoted(&format!("^(?:{s})$")))) },
            _ => {}
        }
    }
    out.extend(texts);
    out
}

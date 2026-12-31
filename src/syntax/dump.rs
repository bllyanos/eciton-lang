use super::*;
use serde_json::{json, Map, Value};

/// The tree in the shape PL Studio has it, so the two can be compared. What is empty
/// or false is left out.
pub fn json(p: &Program) -> Value {
    object(vec![("type", "Program".into()), ("body", nodes(&p.body))])
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let is_empty = |v: &Value| v.is_null() || *v == false || v.as_array().is_some_and(Vec::is_empty);
    Value::Object(fields.into_iter().filter(|(_, v)| !is_empty(v)).map(|(k, v)| (k.into(), v)).collect::<Map<_, _>>())
}

fn at(loc: Loc) -> Value {
    format!("{}:{}", loc.line, loc.col).into()
}

fn all<T>(list: &[T], f: impl std::ops::Fn(&T) -> Value) -> Value {
    list.iter().map(f).collect()
}

fn nodes(list: &[N]) -> Value {
    all(list, |n| node(n))
}

fn maybe(n: &Option<N>) -> Value {
    n.map_or(Value::Null, node)
}

fn ty(t: &Type) -> Value {
    object(vec![("module", json!(t.module.map(|m| m.0))), ("name", t.name.into()), ("args", all(&t.args, ty))])
}

fn ann(t: &Option<Type>) -> Value {
    t.as_ref().map_or(Value::Null, ty)
}

fn vis(is_pub: bool) -> Value {
    if is_pub { "pub".into() } else { Value::Null }
}

fn type_params(list: &[TypeParam]) -> Value {
    all(list, |p| object(vec![("name", p.name.into()), ("bounds", json!(p.bounds.iter().map(|b| b.0).collect::<Vec<_>>()))]))
}

fn params(list: &[Param]) -> Value {
    all(list, |p| object(vec![("loc", p.loc.map_or(Value::Null, at)), ("name", p.name.into()), ("ann", ann(&p.ann))]))
}

fn function(kind: &str, f: &Fn) -> Vec<(&'static str, Value)> {
    vec![
        ("type", kind.into()), ("loc", at(f.loc)), ("name", f.name.into()), ("vis", vis(f.is_pub)), ("typeParams", type_params(&f.type_params)),
        ("params", params(&f.params)), ("ret", ann(&f.ret)), ("body", nodes(&f.body)),
    ]
}

fn notes(list: &[Note]) -> Value {
    if list.is_empty() { return Value::Null }
    all(list, |n| object(vec![("module", json!(n.module)), ("name", n.name.into()), ("args", nodes(&n.args))]))
}

fn fields(list: &[FieldDecl]) -> Value {
    all(list, |f| object(vec![("name", f.name.into()), ("ann", ann(&f.ann)), ("default", maybe(&f.default)), ("notes", notes(&f.notes))]))
}

fn args(list: &[Arg]) -> Value {
    all(list, |a| object(vec![("name", json!(a.name)), ("value", node(a.value))]))
}

fn arms(list: &[Arm]) -> Value {
    all(list, |a| object(vec![("pattern", pattern(&a.pattern)), ("when", maybe(&a.when)), ("body", nodes(&a.body))]))
}

fn number(n: &Number) -> Value {
    match n {
        Number::Whole(n) => json!({ "int": n }),
        Number::Float(x) => json!({ "float": x.to_string() }),
    }
}

fn unit(u: &Option<Unit>) -> Value {
    let (name, size, little) = match u {
        None => return Value::Null,
        Some(Unit::Number { name, little }) => (*name, Value::Null, *little),
        Some(Unit::Bits(n)) => ("Bits", json!({ "int": n.to_string() }), false),
        Some(Unit::Bytes(size)) => ("Bytes", maybe(size), false),
    };
    object(vec![("name", name.into()), ("size", size), ("little", little.into())])
}

fn patterns(list: &[Pattern]) -> Value {
    all(list, pattern)
}

fn pattern(p: &Pattern) -> Value {
    let (kind, mut fields) = match &p.kind {
        PatternKind::Any => ("PWild", vec![]),
        PatternKind::Bind(name) => ("PBind", vec![("name", json!(name))]),
        PatternKind::Number(n) => ("PLiteral", vec![("value", number(n))]),
        PatternKind::Bytes(b) => ("PLiteral", vec![("value", json!({ "bytes": b }))]),
        PatternKind::Text(s) => ("PLiteral", vec![("value", json!(s))]),
        PatternKind::Bool(b) => return json!({ "type": "PLiteral", "loc": at(p.loc), "value": b }),
        PatternKind::Shape { module, name, args, fields, open } => ("PCtor", vec![
            ("module", json!(module.map(|m| m.0))), ("name", json!(name)), ("args", patterns(args)), ("open", json!(open)),
            ("fields", all(fields, |(name, p, _)| json!({ "name": name, "pattern": pattern(p) }))),
        ]),
        PatternKind::List(items, rest) => ("PList", vec![("items", patterns(items)), ("rest", rest.as_ref().map_or(Value::Null, |p| pattern(p)))]),
        PatternKind::Tuple(items) => ("PTuple", vec![("items", patterns(items))]),
        PatternKind::Join { is_text, before, part, after } => {
            let known = |b: &Option<&[u8]>| b.map_or(Value::Null, |b| if *is_text { json!(std::str::from_utf8(b).unwrap()) } else { json!({ "bytes": b }) });
            ("PJoin", vec![("before", known(before)), ("after", known(after)), ("items", json!([pattern(part)]))])
        }
        PatternKind::Packed(parts, rest) => ("PBytes", vec![
            ("items", all(parts, |p| pattern(&p.0))), ("units", all(parts, |p| unit(&p.1))), ("rest", rest.as_ref().map_or(Value::Null, |p| pattern(p))),
        ]),
        PatternKind::Or(all) => ("POr", vec![("items", patterns(all))]),
        PatternKind::Whole(p, name, _) => ("PWhole", vec![("pattern", pattern(p)), ("name", json!(name))]),
    };
    fields.extend([("type", kind.into()), ("loc", at(p.loc))]);
    object(fields)
}

fn node(n: N) -> Value {
    let one = |name: &'static str, n: &N| vec![(name, node(n))];
    let (kind, mut fields) = match &n.kind {
        Kind::Import(from) => ("Import", vec![("ref", json!(from))]),
        Kind::Fn(f) => return object(function("Fn", f)),
        Kind::Extern(f) => return object(function("ExternDecl", f)),
        Kind::Type(t) => {
            let is_struct = t.form == TypeForm::Struct;
            let shapes = all(&t.shapes, |s| object(vec![("name", s.name.into()), ("fields", fields(&s.fields)), ("notes", notes(&s.notes))]));
            ("TypeDecl", vec![
                ("kind", if is_struct { "struct" } else { "adt" }.into()), ("distinct", json!(t.form == TypeForm::New)), ("name", t.name.into()),
                ("vis", vis(t.is_pub)), ("typeParams", type_params(&t.params)), ("notes", notes(&t.notes)),
                if is_struct { ("fields", fields(&t.shapes[0].fields)) } else { ("variants", shapes) },
            ])
        }
        Kind::Alias(a) => ("AliasDecl", vec![("name", a.name.into()), ("vis", vis(a.is_pub)), ("typeParams", type_params(&a.params)), ("to", ty(&a.to))]),
        Kind::Annotation(a) => ("AnnotationDecl", vec![("name", a.name.into()), ("vis", vis(a.is_pub)), ("params", params(&a.params))]),
        Kind::Registry(name, t, across) => ("RegistryDecl", vec![("across", json!(across)), ("name", json!(name)), ("ann", ann(t))]),
        Kind::Server(s) => ("ServerDecl", vec![
            ("name", s.name.into()), ("vis", vis(s.is_pub)), ("params", params(&s.params)),
            ("state", all(&s.state, |v| object(vec![("loc", at(v.loc)), ("name", v.name.into()), ("ann", ann(&v.ann)), ("value", node(v.value))]))),
            ("handlers", all(&s.handlers, |h| {
                let mut fields = function("Handler", &h.f);
                fields.push(("kind", "on".into()));
                if let Some((name, _)) = h.f.from { fields.push(("from", name.into())) }
                object(fields)
            })),
        ]),
        Kind::Protocol(p) => ("ProtocolDecl", vec![
            ("name", p.name.into()), ("vis", vis(p.is_pub)),
            ("messages", all(&p.messages, |h| {
                let kind = "on";
                object(vec![("kind", kind.into()), ("name", h.f.name.into()), ("params", params(&h.f.params)), ("ret", ann(&h.f.ret)), ("loc", at(h.f.loc))])
            })),
        ]),
        Kind::Trait(t) => ("TraitDecl", vec![("name", t.name.into()), ("vis", vis(t.is_pub)), ("methods", all(&t.functions, |f| object(function("Fn", f))))]),
        Kind::C(c) => ("ExternLibrary", vec![
            ("library", c.library.into()), ("runs", match c.runs { Runs::Here => "here", Runs::Others => "others", Runs::One => "one" }.into()),
            ("types", all(&c.types, |t| if let Kind::Type(d) = &t.kind { object(vec![("loc", at(t.loc)), ("name", d.name.into()), ("vis", vis(d.is_pub))]) } else { Value::Null })),
            ("functions", all(&c.functions, |(f, symbol)| {
                let mut fields = function("ExternDecl", f);
                fields.push(("symbol", json!(symbol)));
                object(fields)
            })),
        ]),
        Kind::Impl(i) => ("ImplDecl", vec![
            ("trait", i.of.into()), ("target", i.target.into()), ("typeParams", type_params(&i.params)), ("methods", all(&i.functions, |f| object(function("Fn", f)))),
        ]),
        Kind::Supervisor(s) => ("SupervisorDecl", vec![
            ("name", s.name.into()), ("vis", vis(s.is_pub)), ("params", params(&s.params)), ("strategy", s.strategy.into()),
            ("limit", s.limit.map_or(Value::Null, |(count, per)| json!({ "count": count, "per": per }))),
            ("children", all(&s.children, |c| {
                let restart = match c.restart { Restart::Always => "permanent", Restart::OnCrash => "transient", Restart::Never => "temporary" };
                object(vec![("type", "Child".into()), ("loc", at(c.loc)), ("value", node(c.value)), ("address", maybe(&c.address)), ("restart", restart.into())])
            })),
        ]),
        Kind::Test(name, body) => ("Test", vec![("name", json!(name)), ("body", nodes(body))]),
        Kind::Let(l) => ("Let", vec![
            ("names", json!(l.names)), ("implicit", json!(l.implicit)), ("ann", ann(&l.ann)),
            ("pattern", l.pattern.as_ref().map_or(Value::Null, pattern)), ("value", node(l.value)),
        ]),
        Kind::Assign(a, b) => ("Assign", vec![("target", node(a)), ("value", node(b))]),
        Kind::Return(value) => ("Return", vec![("value", maybe(value))]),
        Kind::Defer(value) => ("Defer", one("value", value)),
        Kind::Delegate(value, changes) => ("Finish", vec![("value", node(value)), ("changes", args(changes)), ("delegated", true.into())]),
        Kind::Reply(value, changes) => ("Finish", vec![("value", maybe(value)), ("changes", args(changes))]),
        Kind::Stop => ("Stop", vec![]),
        Kind::Monitor(value) => ("Monitor", one("value", value)),
        Kind::Link(value) => ("Link", one("value", value)),
        Kind::Tell { target, message, delay, .. } => ("Tell", vec![("target", node(target)), ("message", node(message)), ("delay", maybe(delay))]),
        Kind::Break => ("Break", vec![]),
        Kind::Continue => ("Continue", vec![]),
        Kind::While(cond, body) => ("While", vec![("cond", node(cond)), ("body", nodes(body))]),
        Kind::For { index, name, over, body } => ("ForIn", vec![("index", json!(index)), ("name", json!(name)), ("iter", node(over)), ("body", nodes(body))]),
        Kind::Name(name) => ("Ident", vec![("name", json!(name))]),
        Kind::Number(n) => ("Num", vec![("value", number(n))]),
        Kind::Bytes(b) => ("Bytes", vec![("value", json!(b))]),
        Kind::Text(s) => ("Str", vec![("value", json!(s))]),
        Kind::Template(parts) => ("Template", vec![("parts", nodes(parts))]),
        Kind::Html(parts) => ("Html", vec![("parts", parts.iter().map(|p| match p { HtmlPart::Plain(s) => json!(s), HtmlPart::Value(n) => node(n) }).collect())]),
        Kind::Bool(b) => ("Bool", vec![("value", json!(b))]),
        Kind::None => ("Null", vec![]),
        Kind::List(items, rest) => ("List", vec![("items", nodes(items)), ("rest", maybe(rest))]),
        Kind::Map(entries) => ("Map", vec![("entries", all(entries, |(k, v)| json!({ "key": node(k), "value": node(v) })))]),
        Kind::Packed(parts, rest) => ("Packed", vec![("items", all(parts, |p| node(p.0))), ("units", all(parts, |p| unit(&p.1))), ("rest", maybe(rest))]),
        Kind::Tuple(items) => ("Tuple", vec![("items", nodes(items))]),
        Kind::If(cond, then, other) => ("If", vec![("cond", node(cond)), ("then", nodes(then)), ("else", other.as_ref().map_or(Value::Null, |b| nodes(b)))]),
        Kind::Match(subject, list) => ("Match", vec![("subject", node(subject)), ("arms", arms(list))]),
        Kind::Receive(list, after) => ("Receive", vec![
            ("arms", arms(list)),
            ("after", after.as_ref().map_or(Value::Null, |(ms, body)| object(vec![("ms", node(ms)), ("body", nodes(body))]))),
        ]),
        Kind::Lambda(names, body) => ("Lambda", vec![("params", json!(names)), ("body", node(body))]),
        Kind::Block(body) => ("Block", vec![("body", nodes(body))]),
        Kind::Binary(op, a, b) => ("Binary", vec![("op", json!(op)), ("left", node(a)), ("right", node(b))]),
        Kind::Unary(op, value) => ("Unary", vec![("op", json!(op)), ("value", node(value))]),
        Kind::Range(a, b) => ("Range", vec![("from", node(a)), ("to", node(b))]),
        Kind::Pipe(a, b) => ("Pipe", vec![("left", node(a)), ("right", node(b))]),
        Kind::Ask { target, message, limit } => ("Ask", vec![("target", node(target)), ("message", node(message)), ("limit", maybe(limit))]),
        Kind::Spawn { value, address, under, unless_taken } => ("Spawn", vec![("unlessTaken", json!(unless_taken)), ("value", node(value)), ("address", maybe(address)), ("under", maybe(under))]),
        Kind::Call(callee, list) => ("Call", vec![("callee", node(callee)), ("args", nodes(list))]),
        Kind::Construct(name, list) => ("Construct", vec![("name", json!(name)), ("args", args(list))]),
        Kind::MethodCall(object, name, list) => ("MethodCall", vec![("object", node(object)), ("name", json!(name)), ("args", nodes(list))]),
        Kind::NamedCall(object, name, list) => ("NamedCall", vec![("object", node(object)), ("name", json!(name)), ("args", args(list))]),
        Kind::Field(object, name) => ("Field", vec![("object", node(object)), ("name", json!(name))]),
        Kind::Index(object, index) => ("Index", vec![("object", node(object)), ("index", node(index))]),
        Kind::Try(value) => ("Propagate", one("value", value)),
        Kind::With(object, changes) => ("Update", vec![("object", node(object)), ("changes", args(changes))]),
        Kind::Versions(name, list) => ("Versions", vec![
            ("name", json!(name)),
            ("arms", all(list, |v| object(vec![("loc", at(v.loc)), ("patterns", patterns(&v.patterns)), ("when", maybe(&v.when)), ("body", nodes(&v.body))]))),
        ]),
    };
    fields.extend([("type", kind.into()), ("loc", at(n.loc))]);
    object(fields)
}

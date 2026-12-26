use super::*;
use std::fmt;

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let all = |types: &[Type]| types.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ");
        match (self.name, self.args.split_last()) {
            ("Tuple", _) => write!(f, "({})", all(&self.args)),
            ("Function", Some((ret, args))) if ret.name == "Void" => write!(f, "fn({})", all(args)),
            ("Function", Some((ret, args))) => write!(f, "fn({}) {ret}", all(args)),
            (name, None) => write!(f, "{name}"),
            (name, _) => write!(f, "{name}[{}]", all(&self.args)),
        }
    }
}

fn typed(name: &str, ann: &Option<Type>) -> String {
    ann.as_ref().map_or(name.into(), |t| format!("{name}: {t}"))
}

fn signature(name: &str, params: &[Param], ret: &Option<Type>) -> String {
    let params: Vec<String> = params.iter().map(|p| typed(p.name, &p.ann)).collect();
    format!("{name}({}){}", params.join(", "), ret.as_ref().map_or(String::new(), |t| format!(" {t}")))
}

fn whole(f: &Fn) -> String {
    let versions = match f.body.first().map(|n| &n.kind) {
        Some(Kind::Versions(_, arms)) => format!("  ({} versions)", arms.len()),
        _ => String::new(),
    };
    let from = f.from.map_or(String::new(), |f| format!(" from {}", f.0));
    signature(f.name, &f.params, &f.ret) + &from + &versions
}

/// One line for everything a file declares.
pub fn outline(p: &Program) -> Vec<String> {
    let mut out = vec![];
    let mut add = |at: Loc, line: String| out.push(format!("{:4}  {line}", at.line));
    for n in &p.body {
        let fields = |s: &Shape| s.fields.iter().map(|f| typed(f.name, &f.ann)).collect::<Vec<_>>().join(", ");
        add(n.loc, match &n.kind {
            Kind::Import(from) => format!("import {from}"),
            Kind::Fn(f) => format!("fn {}", whole(f)),
            Kind::Extern(f) => format!("extern fn {}", whole(f)),
            Kind::Type(t) => match t.form {
                TypeForm::New => format!("newtype {} = {}", t.name, t.shapes[0].fields[0].ann.as_ref().unwrap()),
                TypeForm::Struct => format!("struct {} ({})", t.name, fields(&t.shapes[0])),
                TypeForm::C => format!("type {}", t.name),
                TypeForm::Shapes => format!("type {} = {}", t.name, t.shapes.iter().map(|s| s.name).collect::<Vec<_>>().join(" | ")),
            },
            Kind::Alias(a) => format!("alias {} = {}", a.name, a.to),
            Kind::Annotation(a) => format!("annotation {}", signature(a.name, &a.params, &None)),
            Kind::Registry(name, ann, across) => format!("registry {}{}", typed(name, ann), if *across { " across nodes" } else { "" }),
            Kind::Server(s) => {
                add(n.loc, format!("server {}", signature(s.name, &s.params, &None)));
                for v in &s.state { add(v.loc, format!("  state {}", typed(v.name, &v.ann))) }
                for h in &s.handlers { add(h.f.loc, format!("  on {}", whole(&h.f))) }
                continue;
            }
            Kind::Protocol(p) => {
                add(n.loc, format!("protocol {}", p.name));
                for h in &p.messages { add(h.f.loc, format!("  on {}", whole(&h.f))) }
                continue;
            }
            Kind::Trait(t) => {
                add(n.loc, format!("trait {}", t.name));
                for f in &t.functions { add(f.loc, format!("  fn {}", whole(f))) }
                continue;
            }
            Kind::C(c) => {
                add(n.loc, format!("extern {:?}", c.library));
                for t in &c.types { if let Kind::Type(d) = &t.kind { add(t.loc, format!("  type {}", d.name)) } }
                for (f, _) in &c.functions { add(f.loc, format!("  fn {}", whole(f))) }
                continue;
            }
            Kind::Impl(i) => {
                add(n.loc, format!("impl {} for {}", i.of, i.target));
                for f in &i.functions { add(f.loc, format!("  fn {}", whole(f))) }
                continue;
            }
            Kind::Supervisor(s) => {
                add(n.loc, format!("supervisor {}, restart {}", signature(s.name, &s.params, &None), s.strategy));
                for c in &s.children {
                    let Kind::Call(Node { kind: Kind::Name(name), .. }, _) = c.value.kind else { continue };
                    let restart = match c.restart { Restart::Always => "always", Restart::OnCrash => "on_crash", Restart::Never => "never" };
                    add(c.loc, format!("  child {name}, {restart}"));
                }
                continue;
            }
            Kind::Test(name, _) => format!("test {name:?}"),
            Kind::Let(l) => format!("{} = ...", l.names.join(", ")),
            _ => "statement".into(),
        });
    }
    out
}

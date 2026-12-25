//! Patterns, and whether the branches of a match cover every value.

use super::*;
use crate::syntax::{Number, PatternKind};

impl Checker {
    /// Checks a pattern against the type of the value, and introduces its names.
    pub fn pattern(&mut self, p: &syntax::Pattern, t: Ty) -> Pattern {
        let loc = p.loc;
        let never = |c: &mut Self, what: &str| c.report(loc, format!("this is {t}, which is never {what}")).ty;
        match &p.kind {
            PatternKind::Any => Pattern::Any,
            PatternKind::Bind(name) => Pattern::Bind(self.introduce(name, t.now(), loc)),
            PatternKind::Number(_) | PatternKind::Text(_) | PatternKind::Bytes(_) | PatternKind::Bool(_) => {
                let (q, own) = self.literal(&p.kind, loc);
                if fits(t, own) { return q }
                never(self, &own.to_string());
                Pattern::Any
            }
            PatternKind::Whole(p, name, loc) => {
                let inner = self.pattern(p, t);
                Pattern::Whole(Box::new(inner), self.introduce(name, t.now(), *loc))
            }
            PatternKind::Tuple(items) => {
                let types: Vec<Ty> = items.iter().map(|_| self.fresh()).collect();
                let mut whole = t.now();
                if t.is(Head::Tuple) && whole.args.len() != types.len() {
                    whole = self.report(loc, format!("this holds {} values, not {}", whole.args.len(), types.len())).ty;
                } else if !fits(t, of(Head::Tuple, types.clone())) {
                    whole = never(self, "a tuple");
                }
                Pattern::Tuple(whole.now(), items.iter().zip(types).map(|(p, t)| self.pattern(p, t)).collect())
            }
            PatternKind::List(items, rest) => {
                let (mut item, mut whole) = (self.fresh(), t);
                if !fits(t, list_of(item)) {
                    whole = never(self, "a list");
                    item = whole;
                }
                let items = items.iter().map(|p| self.pattern(p, item)).collect();
                let rest = rest.as_ref().map(|p| Box::new(self.pattern(p, whole)));
                Pattern::List(items, rest)
            }
            PatternKind::Shape { name, args, fields, open } => match *name {
                "Some" | "None" | "Ok" | "Err" | "Down" => self.built_in_shape(p, t, name, args, !fields.is_empty() || *open),
                _ => self.shape(p, t, name),
            },
        }
    }

    fn built_in_shape(&mut self, p: &syntax::Pattern, t: Ty, name: Str, args: &[syntax::Pattern], by_name: bool) -> Pattern {
        let loc = p.loc;
        let whole = match name {
            "Down" => basic(Head::Down),
            "Some" | "None" => of(Head::Option, vec![self.fresh()]),
            _ => of(Head::Result, vec![self.fresh(), self.fresh()]),
        };
        let mut types = parts_of(name, whole);
        if !fits(t, whole) {
            self.report(loc, format!("this is {t}, which is never {name}"));
            types.fill(invalid());
        }
        if by_name {
            self.report(loc, format!("`{name}` is taken apart in order"));
            return Pattern::Any;
        }
        if name == "Ok" && args.is_empty() {
            if !fits(types[0], basic(Head::Unit)) { self.report(loc, format!("this Ok carries {}: write `Ok(_)` if it does not matter", types[0])); }
            return Pattern::Shape(ShapePattern { name, shape: None, ty: whole, parts: vec![Pattern::Any] });
        }
        if args.len() != types.len() && (name != "Down" || !args.is_empty()) {
            self.report(loc, format!("{name} carries {}, not {}", counted(types.len(), "value"), args.len()));
            return Pattern::Any;
        }
        let parts = args.iter().zip(types).map(|(p, t)| self.pattern(p, t)).collect();
        Pattern::Shape(ShapePattern { name, shape: None, ty: whole, parts })
    }

    fn shape(&mut self, p: &syntax::Pattern, t: Ty, name: Str) -> Pattern {
        let PatternKind::Shape { args, fields, open, .. } = &p.kind else { unreachable!() };
        let loc = p.loc;
        let found = self.find_shape(name, loc);
        let Ok(Some(shape)) = found else {
            if is_here(name) { self.offer_shapes(t) }
            if found.is_ok() {
                self.report(loc, match t.def() {
                    Some(def) => format!("{} has no variant `{name}`", def.name),
                    None => format!("`{name}` is not a declared type"),
                });
            }
            p.each_name(&mut |name, loc| self.introduce(name, invalid(), loc).used.set(true));
            return Pattern::Any;
        };
        self.mark(loc, name, Thing::Shape(shape));
        let def = shape.def;
        let types: Vec<Ty> = def.params.iter().map(|_| self.fresh()).collect();
        let mut ty = of(Head::Def(def), types.clone());
        if !fits(t, ty) {
            ty = match t.def() {
                Some(d) if !d.is_struct() && !def.is_struct() => self.report(loc, format!("{name} belongs to {}, not to {}", def.name, d.name)),
                _ => self.report(loc, format!("this is {t}, which is never {name}")),
            }.ty;
        }
        let part = |i: usize| if ty.is(Head::Invalid) { ty } else { shape.fields[i].ty.fill(&def.params, &types) };
        let made = |parts| Pattern::Shape(ShapePattern { name, shape: Some(shape), ty, parts });
        if def.is_new() {
            if !fields.is_empty() || *open || args.len() != 1 {
                self.report(loc, format!("`{name}` wraps one value and is taken apart like `{name}(_)`"));
                return Pattern::Any;
            }
            return made(vec![self.pattern(&args[0], part(0))]);
        }
        if !args.is_empty() && fields.is_empty() && !open && shape.goes_in_order() {
            if args.len() != shape.fields.len() {
                self.report(loc, format!("`{name}` has {} field{}, got {}. Write `_` for one that does not matter, or `{name}(..)` for all of them", shape.fields.len(), if shape.fields.len() == 1 { "" } else { "s" }, args.len()));
                p.each_name(&mut |name, loc| self.introduce(name, invalid(), loc).used.set(true));
                return Pattern::Any;
            }
            return made(args.iter().enumerate().map(|(i, p)| self.pattern(p, part(i))).collect());
        }
        if !args.is_empty() {
            self.report(loc, format!("`{name}` is taken apart by name, like `{}`", like(shape, "_")));
            return Pattern::Any;
        }
        if fields.is_empty() && !open && !shape.fields.is_empty() {
            self.report(loc, format!("`{name}` has fields: write `{name}(..)` if they do not matter"));
            return Pattern::Any;
        }
        let mut parts = vec![None; shape.fields.len()];
        for (field, p) in fields {
            match shape.field(field) {
                None => { self.report(loc, format!("{name} has no field `{field}`")); }
                Some(i) if parts[i].is_some() => { self.report(loc, format!("this pattern has two fields called `{field}`")); }
                Some(i) => parts[i] = Some(self.pattern(p, part(i))),
            }
        }
        let left: Vec<String> = shape.fields.iter().zip(&parts).filter(|(_, p)| p.is_none()).map(|(f, _)| quoted(f.name)).collect();
        if !left.is_empty() && !open { self.report(loc, format!("this leaves out {}: end with `..` if that is meant", left.join(", "))); }
        made(parts.into_iter().map(|p| p.unwrap_or(Pattern::Any)).collect())
    }

    /// Reports branches that can never run, and gives examples of what no branch covers.
    pub fn left_out(&mut self, arms: &[Arm], types: &[Ty]) -> Vec<Row> {
        let mut rows: Vec<Row> = vec![];
        for a in arms {
            if !a.patterns.is_empty() && !is_reachable(&rows, &a.patterns, types) {
                self.report(a.loc, "this never runs, because what stands above covers it already");
            }
            if a.when.is_none() { rows.push(a.patterns.clone()) }
        }
        uncovered(&rows, types, 4)
    }
}

/// The types of what stands in a shape of the language itself.
fn parts_of(name: &str, whole: Ty) -> Vec<Ty> {
    match name {
        "Down" => vec![basic(Head::Address(None)), basic(Head::Text)],
        "None" => vec![],
        "Err" => vec![whole.args[1]],
        _ => vec![whole.args[0]],
    }
}

/// How a value is made, with dots for what goes in.
pub fn like(s: Ref<Shape>, part: &str) -> String {
    if s.def.is_new() { return format!("{}({part})", s.name) }
    let parts: Vec<String> = s.fields.iter().take(3).map(|f| format!("{}: {part}", f.name)).collect();
    format!("{}({})", s.name, parts.join(", "))
}

// ---- coverage

type Row = Vec<Pattern>;

/// What the outside of a pattern asks for, and the patterns inside.
struct Outside {
    key: String,
    parts: Vec<Pattern>,
}

/// A form that a value can have, and what is in it.
struct Form {
    key: String,
    types: Vec<Ty>,
    shape: Option<Ref<Shape>>,
}

fn outside(p: &Pattern) -> Option<Outside> {
    let (key, parts) = match p {
        Pattern::Any | Pattern::Bind(_) => return None,
        Pattern::Whole(p, _) => return outside(p),
        Pattern::Number(Number::Whole(n), _) => (n.clone(), vec![]),
        Pattern::Number(Number::Float(x), _) => (if x.fract() == 0.0 { format!("{:.0}", x + 0.0) } else { x.to_string() }, vec![]),
        Pattern::Bytes(b) => (format!("b\"{}\"", b.escape_ascii()), vec![]),
        Pattern::Text(s) => (format!("{s:?}"), vec![]),
        Pattern::Bool(b) => (b.to_string(), vec![]),
        Pattern::Shape(s) => (s.name.to_string(), s.parts.clone()),
        Pattern::Tuple(_, parts) => ("tuple".into(), parts.clone()),
        Pattern::List(items, rest) => match (items.split_first(), rest) {
            (Some((first, more)), _) => ("item".into(), vec![first.clone(), Pattern::List(more.to_vec(), rest.clone())]),
            (None, Some(rest)) => return outside(rest),
            (None, None) => ("empty".into(), vec![]),
        },
    };
    Some(Outside { key, parts })
}

/// Puts a pattern for one form together again.
fn inside(f: &Form, mut parts: Vec<Pattern>) -> Pattern {
    let ty = invalid();
    match f.key.as_str() {
        "true" | "false" => Pattern::Bool(f.key == "true"),
        "empty" => Pattern::List(vec![], None),
        "tuple" => Pattern::Tuple(ty, parts),
        "item" => match parts.pop().unwrap() {
            Pattern::List(more, rest) => {
                parts.extend(more);
                Pattern::List(parts, rest)
            }
            rest => Pattern::List(parts, Some(Box::new(rest))),
        },
        key => Pattern::Shape(ShapePattern { name: crate::syntax::keep(key.into()), shape: f.shape, ty, parts }),
    }
}

/// What is left of a row if the first value has this form.
fn narrowed(row: &[Pattern], key: &str, parts: usize) -> Option<Row> {
    let own = outside(&row[0]);
    if own.as_ref().is_some_and(|o| o.key != key) { return None }
    let mut out = own.map_or(vec![], |o| o.parts);
    out.resize(parts, Pattern::Any);
    out.extend_from_slice(&row[1..]);
    Some(out)
}

fn narrow(rows: &[Row], key: &str, parts: usize) -> Vec<Row> {
    rows.iter().filter_map(|r| narrowed(r, key, parts)).collect()
}

fn open_rows(rows: &[Row]) -> Vec<Row> {
    rows.iter().filter(|r| outside(&r[0]).is_none()).map(|r| r[1..].to_vec()).collect()
}

/// Everything a value can look like, or nothing if there is no end to it.
fn forms(t: Ty) -> Option<Vec<Form>> {
    let t = t.now();
    let form = |key: &str, types: Vec<Ty>| Form { key: key.into(), types, shape: None };
    Some(match t.head {
        Head::Bool => vec![form("true", vec![]), form("false", vec![])],
        Head::Option => vec![form("Some", t.args.clone()), form("None", vec![])],
        Head::Result => vec![form("Ok", parts_of("Ok", t)), form("Err", parts_of("Err", t))],
        Head::Down => vec![form("Down", parts_of("Down", t))],
        Head::List => vec![form("empty", vec![]), form("item", vec![t.args[0], t])],
        Head::Tuple => vec![form("tuple", t.args.clone())],
        Head::Def(def) => def.shapes.all().iter().map(|s| {
            let types = s.fields.iter().map(|f| f.ty.fill(&def.params, &t.args)).collect();
            Form { key: s.name.into(), types, shape: Some(*s) }
        }).collect(),
        _ => return None,
    })
}

/// Examples of values that no row matches.
fn uncovered(rows: &[Row], types: &[Ty], limit: usize) -> Vec<Row> {
    let Some((first, more)) = types.split_first() else {
        return if rows.is_empty() { vec![vec![]] } else { vec![] };
    };
    let asked = rows.iter().any(|r| outside(&r[0]).is_some());
    let Some(all) = forms(first).filter(|_| asked) else {
        return uncovered(&open_rows(rows), more, limit).into_iter().map(|left| [vec![Pattern::Any], left].concat()).collect();
    };
    let mut out = vec![];
    for f in all {
        if out.len() >= limit { break }
        let n = f.types.len();
        let inner = [&f.types[..], more].concat();
        for mut left in uncovered(&narrow(rows, &f.key, n), &inner, limit - out.len()) {
            let rest = left.split_off(n);
            out.push([vec![inside(&f, left)], rest].concat());
        }
    }
    out
}

/// Whether anything is left for a row after all the rows above it.
fn is_reachable(rows: &[Row], row: &[Pattern], types: &[Ty]) -> bool {
    let Some((first, more)) = types.split_first() else { return rows.is_empty() };
    let into = |key: &str, types: &[Ty]| {
        is_reachable(&narrow(rows, key, types.len()), &narrowed(row, key, types.len()).unwrap(), &[types, more].concat())
    };
    let own = outside(&row[0]);
    let asked = own.is_some() || rows.iter().any(|r| outside(&r[0]).is_some());
    let all = forms(first).filter(|_| asked);
    if let Some(own) = own {
        let form = all.into_iter().flatten().find(|f| f.key == own.key);
        return into(&own.key, &form.map_or_else(|| vec![invalid(); own.parts.len()], |f| f.types));
    }
    match all {
        Some(all) => all.iter().any(|f| into(&f.key, &f.types)),
        None => is_reachable(&open_rows(rows), &row[1..], more),
    }
}

pub fn shown_all(list: &[Pattern]) -> String {
    list.iter().map(shown).collect::<Vec<_>>().join(", ")
}

/// Writes a pattern the way a program would.
pub fn shown(p: &Pattern) -> String {
    match p {
        Pattern::Any => "_".into(),
        Pattern::Bind(v) => v.name.into(),
        Pattern::Whole(p, _) => shown(p),
        Pattern::Tuple(_, parts) => format!("({})", shown_all(parts)),
        Pattern::List(items, None) => format!("[{}]", shown_all(items)),
        Pattern::List(items, Some(rest)) => format!("[{} | {}]", shown_all(items), shown(rest)),
        Pattern::Shape(s) if s.parts.is_empty() => s.name.into(),
        Pattern::Shape(s) => match s.shape.filter(|shape| !shape.def.is_new()) {
            None => format!("{}({})", s.name, shown_all(&s.parts)),
            Some(shape) => {
                let mut parts: Vec<String> = shape.fields.iter().zip(&s.parts).filter(|(_, p)| !matches!(p, Pattern::Any))
                    .map(|(f, p)| format!("{}: {}", f.name, shown(p))).collect();
                if parts.len() < s.parts.len() { parts.push("..".into()) }
                format!("{}({})", s.name, parts.join(", "))
            }
        },
        _ => outside(p).unwrap().key,
    }
}

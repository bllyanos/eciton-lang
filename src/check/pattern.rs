//! Patterns, and whether the branches of a match cover every value.

use super::*;
use crate::syntax::{Number, PatternKind, Unit};

impl Checker<'_> {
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
                let elsewhere = self.b.same.get(name).map(|v| v.shape.get());
                let v = self.introduce(name, t.now(), *loc);
                // On another side of an `or`, it may be another variant.
                let shape = if let Pattern::Shape(s) = &inner { s.shape } else { None };
                v.shape.set(shape.filter(|_| elsewhere.is_none_or(|e| e == shape)));
                Pattern::Whole(Box::new(inner), v)
            }
            PatternKind::Or(all) => {
                let first = self.pattern(&all[0], t);
                let around = self.b.same.clone();
                first.each_name(&mut |v| { self.b.same.insert(v.name, v); });
                let mut out = vec![first];
                out.extend(all[1..].iter().map(|p| self.pattern(p, t)));
                self.b.same = around;
                Pattern::Or(out)
            }
            PatternKind::Join { is_text, before, part, after } => {
                let own = basic(if *is_text { Head::Text } else { Head::Bytes });
                if !fits(t, own) { never(self, &own.to_string()); }
                let part = Box::new(self.pattern(part, own));
                Pattern::Join { is_text: *is_text, before: before.unwrap_or(b""), part, after: after.unwrap_or(b"") }
            }
            PatternKind::Packed(parts, rest) => {
                let own = basic(Head::Bytes);
                if !fits(t, own) { never(self, "Bytes"); }
                let mut names = vec![];
                let parts = parts.iter().map(|(p, unit)| {
                    let (part, stored) = match unit {
                        None => (self.pattern(p, own), Stored::Bytes(None)),
                        Some(Unit::Bytes(size)) => {
                            let length = self.length(size.unwrap(), &names);
                            (self.pattern(p, own), Stored::Bytes(Some(length)))
                        }
                        Some(unit) => {
                            let (t, stored) = number_in(unit);
                            if let (PatternKind::Number(n), Stored::Bits(bits)) = (&p.kind, &stored) { self.fits_bits(n, *bits, p.loc) }
                            (self.pattern(p, t), stored)
                        }
                    };
                    names.push(if let PatternKind::Bind(name) = p.kind { name } else { "" });
                    (part, stored)
                }).collect();
                Pattern::Packed(parts, rest.as_ref().map(|p| Box::new(self.pattern(p, own))))
            }
            PatternKind::Tuple(items) => {
                let types: Vec<Ty> = items.iter().map(|_| self.part_of(t)).collect();
                let mut whole = t.now();
                if t.is(Head::Tuple) && whole.args.len() != types.len() {
                    whole = self.report(loc, format!("this holds {} values, not {}", whole.args.len(), types.len())).ty;
                } else if !fits(t, of(Head::Tuple, types.clone())) {
                    whole = never(self, "a tuple");
                }
                Pattern::Tuple(whole.now(), items.iter().zip(types).map(|(p, t)| self.pattern(p, t)).collect())
            }
            PatternKind::List(items, rest) => {
                let (mut item, mut whole) = (self.part_of(t), t);
                if !fits(t, list_of(item)) {
                    whole = never(self, "a list");
                    item = whole;
                }
                let items = items.iter().map(|p| self.pattern(p, item)).collect();
                let rest = rest.as_ref().map(|p| Box::new(self.pattern(p, whole)));
                Pattern::List(items, rest)
            }
            PatternKind::Shape { module, name, args, fields, open } => match *name {
                "Some" | "None" | "Ok" | "Err" | "Down" if module.is_none() => self.built_in_shape(p, t, name, args, !fields.is_empty() || *open),
                _ => self.shape(p, t, name),
            },
        }
    }

    /// The type of something in a value of the type t, which is not known yet.
    fn part_of(&mut self, t: Ty) -> Ty {
        if t.is_silent() { invalid() } else { self.fresh() }
    }

    /// The size of a part, which can use the names of the parts before it.
    fn length(&mut self, n: syntax::N, names: &[Str]) -> Length {
        match &n.kind {
            Syntax::Name(name) => {
                let t = self.expr(n, None).ty;
                if !t.is_silent() && !t.is_whole() { self.report(n.loc, format!("a size is an integer, and `{name}` is {t}")); }
                names.iter().position(|x| x == name).map_or(Length::Known(-1), Length::Part)
            }
            // No bytes are longer than what fits here.
            Syntax::Number(n) => Length::Known(n.whole().map_or(i64::MAX, |n| n.min(i64::MAX as i128) as i64)),
            Syntax::Binary(op, a, b) => Length::Of(op.chars().next().unwrap(), Box::new(self.length(a, names)), Box::new(self.length(b, names))),
            _ => unreachable!("the parser knows what a size can be"),
        }
    }

    fn fits_bits(&mut self, n: &Number, bits: u32, loc: Loc) {
        if !n.whole().is_some_and(|n| n >= 0 && n >> bits == 0) {
            let Number::Whole(n) = n else { return };
            self.report(loc, format!("{n} does not fit in {}", counted(bits as usize, "bit")));
        }
    }

    /// `<<1: U8, data: Bytes>>` as a value.
    pub fn packed(&mut self, parts: &[(syntax::N, Option<Unit>)], rest: Option<syntax::N>, loc: Loc) -> Expr {
        let own = basic(Head::Bytes);
        let mut stored = vec![];
        let mut items: Vec<Expr> = parts.iter().map(|(n, unit)| {
            let (Some(unit @ (Unit::Number { .. } | Unit::Bits(_))), at) = (unit, n.loc) else {
                stored.push(Stored::Bytes(None));
                return self.wanted_as(n, own, "this part");
            };
            let (t, how) = number_in(unit);
            stored.push(how.clone());
            let e = self.value(n, Some(t));
            if matches!(how, Stored::Float { .. }) { return self.fit(e, t, "this part") }
            if let Syntax::Number(number) = &n.kind {
                if let Stored::Bits(bits) = how { self.fits_bits(number, bits, at) }
                fits(t, e.ty);
            }
            let got = e.ty;
            self.later(move |c| if !got.is_silent() && !got.is_whole() { c.report(at, format!("this part is an integer, and not {got}")); });
            e
        }).collect();
        if let Some(rest) = rest {
            stored.push(Stored::Bytes(None));
            items.push(self.wanted_as(rest, own, "the rest"));
        }
        let tuple = Expr { loc, ty: of(Head::Tuple, items.iter().map(|e| e.ty).collect()), kind: Kind::Tuple(items) };
        Expr { loc, ty: own, kind: Kind::Packed(Box::new(tuple), stored) }
    }

    fn wanted_as(&mut self, n: syntax::N, want: Ty, what: &str) -> Expr {
        let e = self.value(n, Some(want));
        if !fits(want, e.ty) { self.report(n.loc, format!("{what} has to be {want}, got {}", e.ty)); }
        e
    }

    fn built_in_shape(&mut self, p: &syntax::Pattern, t: Ty, name: Str, args: &[syntax::Pattern], by_name: bool) -> Pattern {
        let loc = p.loc;
        let whole = match name {
            "Down" => basic(Head::Down),
            "Some" | "None" => of(Head::Option, vec![self.part_of(t)]),
            _ => of(Head::Result, vec![self.part_of(t), self.part_of(t)]),
        };
        let mut types = parts_of(name, whole);
        if !fits(t, whole) {
            self.report(loc, format!("this is {t}, which is never {name}"));
            types.fill(invalid());
        }
        if by_name {
            self.report(loc, format!("`{name}` is destructured in order"));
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

    /// The value says what is meant, so shapes of other types can have the same name.
    fn shape_for(&self, t: Ty, name: Str) -> Option<Ref<Shape>> {
        let def = t.def().filter(|d| d.module == self.m || d.is_pub && self.imports(d.module))?;
        let shape = def.module.shapes.borrow().get(name).copied();
        shape.filter(|s| s.def == def)
    }

    /// `sessions.Failed` in a pattern.
    fn shape_of(&mut self, module: Str, at: Loc, name: Str, loc: Loc) -> Result<Ref<Shape>, Expr> {
        let m = self.module_called(module, at)?;
        if is_here(name) { self.offer_module(m, true) }
        match self.shape_in(Some(m), name, loc)? {
            Some(shape) => Ok(shape),
            None => Err(self.missing(m, name, loc)),
        }
    }

    fn shape(&mut self, p: &syntax::Pattern, t: Ty, name: Str) -> Pattern {
        let PatternKind::Shape { module, args, fields, open, .. } = &p.kind else { unreachable!() };
        let loc = p.loc;
        let found = match module {
            Some((m, at)) => self.shape_of(m, *at, name, loc).map(Some),
            None => match self.shape_for(t, name) {
                Some(shape) => Ok(Some(shape)),
                None => self.find_shape(name, loc),
            },
        };
        let Ok(Some(shape)) = found else {
            if module.is_none() && is_here(name) { self.offer_shapes(t) }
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
        let types: Vec<Ty> = def.params.iter().map(|_| self.part_of(t)).collect();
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
                self.report(loc, format!("`{name}` wraps one value and is destructured like `{name}(_)`"));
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
            self.report(loc, format!("`{name}` is destructured by name, like `{}`", like(shape, "_")));
            return Pattern::Any;
        }
        if fields.is_empty() && !open && !shape.fields.is_empty() {
            self.report(loc, format!("`{name}` has fields: write `{name}(..)` if they do not matter"));
            return Pattern::Any;
        }
        let mut parts = vec![None; shape.fields.len()];
        for (field, p, at) in fields {
            match shape.field(field) {
                None => { self.no_field(loc, name, field, shape.fields.iter().map(|f| f.name).collect()); }
                Some(i) if parts[i].is_some() => { self.report(loc, format!("this pattern has two fields called `{field}`")); }
                Some(i) => {
                    self.mark(*at, field, Thing::Field(shape.fields[i], shape, part(i)));
                    parts[i] = Some(self.pattern(p, part(i)));
                }
            }
        }
        let left: Vec<String> = shape.fields.iter().zip(&parts).filter(|(_, p)| p.is_none()).map(|(f, _)| quoted(f.name)).collect();
        if !left.is_empty() && !open { self.report(loc, format!("this leaves out {}: end with `..` if that is meant", left.join(", "))); }
        made(parts.into_iter().map(|p| p.unwrap_or(Pattern::Any)).collect())
    }

    /// Reports branches that can never run, and gives examples of what no branch covers.
    pub fn left_out(&mut self, arms: &[Arm], types: &[Ty]) -> Vec<Row> {
        // Nobody knows what such a value could be.
        if types.iter().any(|t| t.is_silent()) || arms.iter().any(|a| a.is_wrong) { return vec![] }
        let mut rows: Vec<Row> = vec![];
        for a in arms {
            let Some(own) = each_way(&a.patterns) else {
                self.report(a.loc, format!("with every `or` in it, this stands for more than {MOST_WAYS} patterns. Take it apart into several branches"));
                return vec![];
            };
            let (before, several) = (rows.len(), own.len() > 1);
            let mut runs = 0;
            for way in &own {
                let is_new = way.is_empty() || is_reachable(&rows, way, types);
                runs += is_new as usize;
                // With a condition, a second way is looked at if it fails for the first.
                if several && is_new { rows.push(way.clone()) }
            }
            if runs == 0 {
                self.report(a.loc, "this never runs, because what stands above covers it already");
            } else if runs < own.len() {
                self.report(a.loc, "a part of this never fits, because what stands before it covers it already");
            }
            rows.truncate(before);
            if a.when.is_none() { rows.extend(own) }
        }
        uncovered(&rows, types, 4)
    }
}

/// The type of a number in some bytes, and how it is stored.
fn number_in(unit: &Unit) -> (Ty, Stored) {
    match unit {
        Unit::Number { name: "F32", little } => (basic(Head::Float), Stored::Float { bits: 32, little: *little }),
        Unit::Number { name: "F64", little } => (basic(Head::Float), Stored::Float { bits: 64, little: *little }),
        Unit::Number { name, little } => {
            let size = Size::named(name).expect("the parser knows them");
            (basic(Head::Sized(size)), Stored::Number { bits: size.bits, signed: size.signed, little: *little })
        }
        Unit::Bits(bits) => (basic(Head::Int), Stored::Bits(*bits)),
        Unit::Bytes(_) => unreachable!("no number"),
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

/// So many rows can one branch have. Each `or` in a tuple multiplies them.
const MOST_WAYS: usize = 1000;

/// The same patterns without any `or`: every way in which a value can fit, in their order.
pub fn each_way(row: &[Pattern]) -> Option<Vec<Row>> {
    let mut out: Vec<Row> = vec![vec![]];
    for p in row {
        let ways = ways_of(p)?;
        if out.len() * ways.len() > MOST_WAYS { return None }
        out = out.iter().flat_map(|row| ways.iter().map(move |p| [&row[..], std::slice::from_ref(p)].concat())).collect();
    }
    Some(out)
}

fn ways_of(p: &Pattern) -> Option<Vec<Pattern>> {
    let all = |parts: &[Pattern], make: &dyn Fn(Row) -> Pattern| Some(each_way(parts)?.into_iter().map(make).collect());
    match p {
        Pattern::Or(ways) => {
            let mut out = vec![];
            for p in ways { out.extend(ways_of(p)?) }
            (out.len() <= MOST_WAYS).then_some(out)
        }
        Pattern::Whole(p, v) => Some(ways_of(p)?.into_iter().map(|p| Pattern::Whole(Box::new(p), *v)).collect()),
        Pattern::Shape(s) => all(&s.parts, &|parts| Pattern::Shape(ShapePattern { parts, ..s.clone() })),
        Pattern::Tuple(t, parts) => all(parts, &|parts| Pattern::Tuple(*t, parts)),
        Pattern::List(items, rest) => {
            let parts: Row = items.iter().chain(rest.as_deref()).cloned().collect();
            all(&parts, &|mut parts| {
                let rest = rest.as_ref().map(|_| Box::new(parts.pop().unwrap()));
                Pattern::List(parts, rest)
            })
        }
        // Only names and numbers stand in those.
        p => Some(vec![p.clone()]),
    }
}

fn outside(p: &Pattern) -> Option<Outside> {
    let (key, parts) = match p {
        Pattern::Or(_) => unreachable!("taken apart before"),
        Pattern::Any | Pattern::Bind(_) => return None,
        Pattern::Whole(p, _) => return outside(p),
        Pattern::Join { .. } | Pattern::Packed(..) => (shown(p), vec![]),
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

/// Whether known text or bytes around an open part take everything that another pattern takes.
fn covers(p: &Pattern, other: &Pattern) -> bool {
    let (p, other) = (without_name(p), without_name(other));
    let Pattern::Join { before, after, .. } = p else { return false };
    match other {
        Pattern::Join { before: b, after: a, .. } => b.starts_with(before) && a.ends_with(after),
        Pattern::Text(_) | Pattern::Bytes(_) => {
            let all = if let Pattern::Text(s) = other { s.as_bytes() } else if let Pattern::Bytes(b) = other { *b } else { b"" };
            all.len() >= before.len() + after.len() && all.starts_with(before) && all.ends_with(after)
        }
        _ => false,
    }
}

fn without_name(p: &Pattern) -> &Pattern {
    if let Pattern::Whole(p, _) = p { without_name(p) } else { p }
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

/// What is left of a row if the first value has this form, or fits the pattern `like`.
fn narrowed(row: &[Pattern], key: &str, parts: usize, like: Option<&Pattern>) -> Option<Row> {
    let own = outside(&row[0]);
    if own.as_ref().is_some_and(|o| o.key != key) { return like.filter(|like| covers(&row[0], like)).map(|_| row[1..].to_vec()) }
    let mut out = own.map_or(vec![], |o| o.parts);
    out.resize(parts, Pattern::Any);
    out.extend_from_slice(&row[1..]);
    Some(out)
}

fn narrow(rows: &[Row], key: &str, parts: usize, like: Option<&Pattern>) -> Vec<Row> {
    rows.iter().filter_map(|r| narrowed(r, key, parts, like)).collect()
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

/// Whether one of the rows takes everything. To see that at once saves most of the work, which
/// can double with every value otherwise.
fn takes_all(rows: &[Row]) -> bool {
    rows.iter().any(|r| r.iter().all(|p| outside(p).is_none()))
}

/// Examples of values that no row matches.
fn uncovered(rows: &[Row], types: &[Ty], limit: usize) -> Vec<Row> {
    if takes_all(rows) { return vec![] }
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
        for mut left in uncovered(&narrow(rows, &f.key, n, None), &inner, limit - out.len()) {
            let rest = left.split_off(n);
            out.push([vec![inside(&f, left)], rest].concat());
        }
    }
    out
}

/// Whether anything is left for a row after all the rows above it.
fn is_reachable(rows: &[Row], row: &[Pattern], types: &[Ty]) -> bool {
    if rows.is_empty() { return true }
    if takes_all(rows) { return false }
    let Some((first, more)) = types.split_first() else { return false };
    let into = |key: &str, types: &[Ty]| {
        is_reachable(&narrow(rows, key, types.len(), Some(&row[0])), &narrowed(row, key, types.len(), None).unwrap(), &[types, more].concat())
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
        Pattern::Join { is_text, before, after, .. } => {
            let known = |b: &[u8]| if *is_text { format!("{:?}", String::from_utf8_lossy(b)) } else { format!("b\"{}\"", b.escape_ascii()) };
            let known = |b: &[u8]| if b.is_empty() { None } else { Some(known(b)) };
            [known(before), Some("_".into()), known(after)].into_iter().flatten().collect::<Vec<_>>().join(" + ")
        }
        Pattern::Packed(parts, rest) => {
            let parts: Vec<String> = parts.iter().map(|(p, how)| format!("{}: {how:?}", if let Pattern::Bind(_) = p { "_".into() } else { shown(p) })).collect();
            format!("<<{}{}>>", parts.join(", "), if rest.is_some() { " | _" } else { "" })
        }
        Pattern::Or(all) => all.iter().map(shown).collect::<Vec<_>>().join(" or "),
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

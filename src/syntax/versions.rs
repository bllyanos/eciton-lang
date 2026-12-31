use super::parser::{fail, Res};
use super::*;
use std::collections::HashSet;

impl Fn {
    /// How many values it takes, without self.
    fn takes(&self) -> usize {
        self.params.iter().filter(|p| p.name != "self").count()
    }

    fn is_version_of(&self, other: &Fn) -> bool {
        self.name == other.name && self.params.len() == other.params.len() && self.takes() == other.takes()
    }
}

/// Makes one function of neighbours with the same name and number of parameters. A
/// line without a body comes first and holds the types. If counts is false, the
/// number of parameters does not tell functions apart.
pub fn join_versions<T>(list: Vec<T>, get: impl std::ops::Fn(&T) -> Option<&Fn>, make: impl std::ops::Fn(&T, Fn) -> T, counts: bool) -> Res<Vec<T>> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    let mut names = HashSet::new();
    let mut list = list.into_iter().peekable();
    while let Some(first) = list.next() {
        let Some(f) = get(&first) else {
            out.push(first);
            continue;
        };
        if !seen.insert((f.name, f.params.len(), f.takes())) {
            return fail(f.loc, format!("the clauses of `{}` have to stand together", f.name));
        }
        if !names.insert(f.name) && !counts {
            return fail(f.loc, format!("every clause of `{}` takes the same number of values", f.name));
        }
        let mut group = vec![f.clone()];
        while let Some(next) = list.next_if(|n| get(n).is_some_and(|g| g.is_version_of(f))) { group.push(get(&next).unwrap().clone()) }
        out.push(match join(group)? {
            Some(joined) => make(&first, joined),
            None => first,
        });
    }
    Ok(out)
}

/// The whole function, or nothing if it is a plain one already.
fn join(mut group: Vec<Fn>) -> Res<Option<Fn>> {
    let first = group[0].clone();
    let name = first.name;
    if first.no_body {
        group.remove(0);
        if group.is_empty() {
            return fail(first.loc, format!("`{name}` only has a line with its types. Give it a body, or put its clauses below"));
        }
    } else if group.len() == 1 && first.when.is_none() && first.params.iter().all(|p| p.pattern.is_none()) {
        return Ok(None);
    }
    for v in &group {
        if v.no_body { return fail(v.loc, format!("the line with the types of `{name}` goes above its first clause")) }
        let typed = v.ret.is_some() || !v.type_params.is_empty() || v.params.iter().any(|p| p.ann.is_some());
        if typed {
            return fail(v.loc, if first.no_body {
                format!("`{name}` has its types in the line above, so its clauses only have patterns")
            } else if group.len() > 1 {
                format!("`{name}` has several clauses, so its types go in a line of their own above")
            } else {
                format!("`{name}` has a pattern, so its types go in a line of their own above")
            });
        }
        if v.from.is_some() && (first.no_body || v.loc != first.loc) {
            return fail(v.loc, format!("`from` stands once, in the line with the types of `{name}` above its clauses"));
        }
        if v.is_pub != first.is_pub && !(first.no_body && !v.is_pub) {
            return fail(v.loc, format!("every clause of `{name}` has to start the same way"));
        }
    }
    let params = if first.no_body { first.params.clone() } else { common_names(&group) };
    let arms = group.into_iter().map(|v| {
        let patterns: Vec<Pattern> = v.params.into_iter().filter(|p| p.name != "self").map(|p| {
            p.pattern.unwrap_or(Pattern {
                loc: p.loc.unwrap_or(v.loc),
                kind: if p.name == "_" { PatternKind::Any } else { PatternKind::Bind(p.name) },
            })
        }).collect();
        named_once(&patterns)?;
        Ok(Version { loc: v.loc, patterns, when: v.when, body: v.body })
    }).collect::<Res<_>>()?;
    let body = vec![parser::node(first.loc, Kind::Versions(name, arms))];
    Ok(Some(Fn { params, when: None, body, no_body: false, ..first }))
}

/// Names the parameters of a function that has no line with types. A name that all
/// versions agree on is kept. Nobody can write the others, so they only show up in
/// messages.
fn common_names(versions: &[Fn]) -> Vec<Param> {
    let mut n = 0;
    (0..versions[0].params.len()).map(|i| {
        let mut name = "self";
        if versions[0].params[i].name != "self" {
            n += 1;
            let names: HashSet<Str> = versions.iter().map(|v| v.params[i].name).filter(|n| !n.is_empty() && *n != "_").collect();
            name = if names.len() == 1 { names.into_iter().next().unwrap() } else { keep(format!("argument {n}")) };
        }
        Param { loc: None, name, ann: None, pattern: None }
    }).collect()
}

/// Fails if a name stands for two parts. `(x, x)` looks like a test for equal parts,
/// and would not be one.
pub fn named_once<'a>(patterns: impl IntoIterator<Item = &'a Pattern>) -> Res<()> {
    let mut seen = HashSet::new();
    let mut twice = None;
    for p in patterns {
        p.each_name(&mut |name, loc| if !seen.insert(name) && twice.is_none() { twice = Some((name, loc)) });
    }
    match twice {
        Some((name, loc)) => fail(loc, format!("`{name}` stands for two parts of this pattern. Give them different names, and compare those")),
        None => Ok(()),
    }
}

/// Fails if a name stands on one side of an `or` only, as nobody knew its value then.
pub fn same_names(all: &[Pattern]) -> Res<()> {
    let names = |p: &Pattern| {
        let mut out = vec![];
        p.each_name(&mut |name, loc| out.push((name, loc)));
        out
    };
    let first = names(&all[0]);
    for p in all {
        named_once([p])?;
        let own = names(p);
        let lone = own.iter().find(|n| !first.iter().any(|f| f.0 == n.0)).or(first.iter().find(|f| !own.iter().any(|n| n.0 == f.0)));
        if let Some((name, loc)) = lone { return fail(*loc, format!("`{name}` stands on one side of `or` only, so it would not always have a value. Write `_`, or a branch for each")) }
    }
    Ok(())
}

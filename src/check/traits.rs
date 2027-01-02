//! Traits, and what types do for them.

use super::*;

impl Checker<'_> {
    /// A trait that can be used here goes by its own name, like a type.
    pub fn trait_here(&self, name: &str) -> Option<Ref<Trait>> {
        let own = self.m.traits.borrow().get(name).copied();
        own.or_else(|| self.m.imports.borrow().values().find_map(|m| m.traits.borrow().get(name).copied().filter(|t| t.is_pub)))
    }

    pub fn find_trait(&mut self, name: Str, loc: Loc) -> Result<Option<Ref<Trait>>, Expr> {
        self.reach(name, |m| m.traits.borrow().get(name).map(|t| (*t, t.is_pub)), loc)
    }

    /// Reports that a module or a trait does not have this.
    pub fn missing(&mut self, m: Ref<Module>, name: Str, loc: Loc) -> Expr {
        let message = if m.is_trait {
            format!("trait `{}` has no `{name}`. It lists {}", m.name, listed(m.all_funcs.borrow().iter().map(|f| f.name)))
        } else if let Some(t) = m.traits.borrow().get(name).filter(|t| t.is_pub) {
            format!("a trait goes by its own name, as in `{name}.{}`", t.node.functions[0].name)
        } else {
            let known: Vec<Str> = m.funcs.borrow().iter().filter(|(_, all)| all[0].is_pub).map(|(n, _)| *n)
                .chain(m.globals.borrow().iter().filter(|(_, g)| g.is_pub).map(|(n, _)| *n)).collect();
            let near = builtins::did_you_mean(name, &format!("{}.", m.name), known.into_iter());
            let near = if near.is_empty() && m.is_library { self.elsewhere_in_library(name) } else { near };
            format!("module `{}` has no `{name}`{near}", m.name)
        };
        self.report(loc, message)
    }

    /// The trait that lists a function of this name, if it can be used here.
    pub fn trait_with(&self, name: &str) -> Option<Ref<Trait>> {
        let modules: Vec<_> = self.m.imports.borrow().values().copied().chain([self.m]).collect();
        let lists = |t: &&Ref<Trait>| (t.is_pub || t.module == self.m) && t.node.functions.iter().any(|f| f.name == name);
        modules.iter().find_map(|m| m.traits.borrow().values().find(lists).copied())
    }

    /// What to say about a name that means nothing, but has to do with a trait.
    pub fn about_traits(&self, name: &str) -> Option<String> {
        if let Some(t) = self.trait_here(name) {
            return Some(format!("`{name}` is a trait. Use one of its functions, like `{name}.{}`", t.node.functions[0].name));
        }
        if let Some((m, t)) = self.modules.iter().find_map(|m| m.traits.borrow().get(name).map(|t| (*m, *t))) {
            return Some(if t.is_pub { format!("`{name}` belongs to module `{}` and is not imported here", m.name) } else { format!("`{name}` is private to module `{}`", m.name) });
        }
        let home = self.trait_with(name)?;
        Some(format!("`{name}` belongs to the trait `{0}`: write `{0}.{name}`", home.name))
    }

    pub fn declare_trait(&mut self, n: N) {
        let Syntax::Trait(node) = &n.kind else { return };
        let (m, name) = (self.m, node.name);
        if Ability::named(name).is_some() {
            self.report(n.loc, format!("`{name}` is built into eciton"));
            return;
        }
        if self.is_taken(name, n.loc) { return }
        let space = Ref::new(module::of_trait(name, m));
        let t = Ref::new(Trait { name, module: m, is_pub: node.is_pub, loc: n.loc, node, own: Later::new(), space, impls: Default::default() });
        t.own.set(Ref::new(TypeParam { name: "Self", bounds: vec![Ability::Has(t)] }));
        self.mark(n.loc, name, Thing::Trait(t));
        m.traits.borrow_mut().insert(name, t);
    }

    /// The functions of a trait.
    pub fn declare_listed(&mut self, n: N) {
        let Syntax::Trait(node) = &n.kind else { return };
        let Some(t) = self.m.traits.borrow().get(node.name).copied().filter(|t| t.loc == n.loc) else { return };
        let own = *t.own.get().unwrap();
        for f in &node.functions {
            let what = format!("`{}.{}`", t.name, f.name);
            if t.space.funcs.borrow().contains_key(f.name) { self.report(f.loc, format!("`{}` lists `{}` twice", t.name, f.name)); }
            if !f.type_params.is_empty() { self.report(f.loc, format!("{what} has no type parameters: `Self` is the only open type in a trait")); }
            let names: Vec<Ref<TypeParam>> = self.type_params(&f.type_params, f.loc).into_iter().chain([own]).collect();
            let params = if f.params.iter().any(|p| p.name == "self") {
                self.report(f.loc, "values have no methods in Eciton. Give this parameter a name, and the type `Self`");
                vec![]
            } else {
                let params = self.params(f.name, f.loc, &f.params, &names, false);
                if !params.iter().any(|p| p.ty.is(Head::Param(own)) || p.ty.is(Head::Invalid)) {
                    self.report(f.loc, format!("{what} needs a parameter of type `Self`: that is what decides which impl runs"));
                }
                params
            };
            let ret = f.ret.as_ref().map_or(basic(Head::Unit), |r| self.type_of(r, &names, f.loc));
            let index = t.space.all_funcs.borrow().len();
            let func = Ref::new(Func { type_params: vec![own], params, ret, is_pub: true, node: Some(f), of: Some((t, index)), ..new_func(f.name, self.m, f.loc) });
            self.mark_versions(f, Thing::Func(func));
            t.space.funcs.borrow_mut().entry(f.name).or_insert_with(|| vec![func]);
            t.space.all_funcs.borrow_mut().push(func);
        }
    }

    pub fn declare_impl(&mut self, n: N) {
        let Syntax::Impl(node) = &n.kind else { return };
        let (m, loc, name) = (self.m, n.loc, node.target);
        let t = match self.find_trait(node.of, loc) {
            Ok(Some(t)) => t,
            Ok(None) => {
                self.report(loc, format!("there is no trait called `{}`", node.of));
                return;
            }
            Err(_) => return,
        };
        self.mark(loc, t.name, Thing::Trait(t));
        let params = self.type_params(&node.params, loc);
        let Some((target, home)) = self.target(name, &params, loc) else { return };
        if t.module != m && home != Some(m) {
            let or = home.map_or(String::new(), |h| format!(" or `{}`", h.name));
            self.report(loc, format!("an impl stands with its trait or with its type: in module `{}`{or}", t.module.name));
            return;
        }
        if m.is_talk() { t.impls.borrow_mut().retain(|i| i.target.head() != target.head()) }
        if t.impl_for(target).is_some() {
            self.report(loc, format!("`{name}` has two impls of `{}`", t.name));
            return;
        }
        let made = Ref::new(Impl { loc, node, params, target, funcs: Later::new() });
        // It counts even if it has mistakes, so nobody hears that there is none.
        t.impls.borrow_mut().push(made);
        let funcs = self.funcs_of(made, t);
        if funcs.len() == t.node.functions.len() {
            made.funcs.set(funcs);
            m.impls.borrow_mut().push(made);
        }
    }

    /// The type an impl is for, and its module if the program declares it.
    fn target(&mut self, name: Str, params: &[Ref<TypeParam>], loc: Loc) -> Option<(Ty, Option<Ref<Module>>)> {
        let find = |m: Ref<Module>| {
            let alias = m.aliases.borrow().get(name).map(|a| (None, a.node.is_pub));
            alias.or_else(|| m.types.borrow().get(name).map(|d| (Some(*d), d.is_pub)))
        };
        let (head, takes, home) = match built_in(name) {
            Some((Head::Unit | Head::Address(_), _)) => {
                self.report(loc, format!("`{name}` cannot have a trait: only types of data can"));
                return None;
            }
            Some((head, takes)) => (head, takes, None),
            None => match self.reach(name, find, loc) {
                Err(_) => return None,
                Ok(Some(Some(def))) => {
                    self.mark(loc, name, Thing::Type(def));
                    (Head::Def(def), def.params.len(), Some(def.module))
                }
                Ok(Some(None)) => {
                    self.report(loc, format!("`{name}` is another name for a type. Write the impl for the type itself"));
                    return None;
                }
                Ok(None) => {
                    let is_other = self.m.actors.borrow().contains_key(name) || self.m.traits.borrow().contains_key(name);
                    self.report(loc, if is_other { format!("`{name}` cannot have a trait: only types of data can") } else { format!("there is no type called `{name}`") });
                    return None;
                }
            },
        };
        if takes != params.len() {
            let hint = match takes {
                0 => "",
                1 => ". An impl is for all of them, so give it a name, like `T`",
                _ => ". An impl is for all of them, so give them names, like `T`",
            };
            let count = if takes == 0 { "no types".into() } else { counted(takes, "type") };
            self.report(loc, format!("`{name}` takes {count}, not {}{hint}", params.len()));
            return None;
        }
        if let Some(p) = params.iter().find(|p| has_built_in(p.name) || p.name == "Self" || self.m.types.borrow().contains_key(p.name) || self.m.aliases.borrow().contains_key(p.name)) {
            self.report(loc, format!("an impl is for every `{name}`, so what it holds has a name of its own, like `T`. `{}` is a type", p.name));
            return None;
        }
        Some((of(head, params.iter().map(|p| basic(Head::Param(*p))).collect()), home))
    }

    /// The functions of an impl, in the order of its trait. It can leave their types out.
    fn funcs_of(&mut self, made: Ref<Impl>, t: Ref<Trait>) -> Vec<Ref<Func>> {
        let (name, all) = (made.node.target, t.funcs());
        for f in made.node.functions.iter().filter(|f| all.iter().all(|g| g.name != f.name)) {
            self.report(f.loc, format!("`{}` has no `{}`. It lists {}", t.name, f.name, listed(all.iter().map(|g| g.name))));
        }
        let missing: Vec<Str> = all.iter().map(|g| g.name).filter(|g| made.node.functions.iter().all(|f| f.name != *g)).collect();
        if !missing.is_empty() { self.report(made.loc, format!("`{name}` is no `{}` yet: it has no {}", t.name, listed(missing))); }
        let own = *t.own.get().unwrap();
        let names: Vec<Ref<TypeParam>> = made.params.iter().copied().chain([own]).collect();
        all.iter().filter_map(|asked| {
            let f = made.node.functions.iter().find(|f| f.name == asked.name)?;
            if !f.type_params.is_empty() { self.report(f.loc, format!("`{}` has no type parameters in `{}`", f.name, t.name)); }
            if f.params.len() != asked.params.len() {
                self.report(f.loc, format!("`{}` takes {} in `{}`, and {} in `{name}`", f.name, counted(asked.params.len(), "argument"), t.name, f.params.len()));
                return None;
            }
            let here = |ty: Ty| ty.fill(&[own], &[made.target]);
            // Gives the type that the body goes by, so one mistake is reported once.
            let same = |c: &mut Self, ann: &Option<syntax::Type>, want: Ty, what: String, loc: Loc| -> Ty {
                let Some(ann) = ann else { return want };
                let got = here(c.type_of(ann, &names, loc));
                if !got.is_silent() && !want.is_silent() && !same_type(got, want) {
                    c.report(loc, format!("{what} is {want} in `{}`, not {got}. An impl can leave its types out", t.name));
                }
                got
            };
            let mut params: Vec<Ref<Var>> = vec![];
            for (p, g) in f.params.iter().zip(&asked.params) {
                let at = p.loc.unwrap_or(f.loc);
                let ty = same(self, &p.ann, here(g.ty), format!("`{}`", g.name), at);
                if p.name == "self" { self.report(at, "`self` is no parameter: functions stand on their own"); }
                if p.name != "_" && params.iter().any(|q| q.name == p.name) { self.report(at, format!("two parameters are called `{}`", p.name)); }
                let v = new_var(p.name, ty, at, true);
                self.mark(at, p.name, Thing::Var(v));
                params.push(v);
            }
            let ret = same(self, &f.ret, here(asked.ret), format!("what `{}` gives", f.name), f.loc);
            self.mark_versions(f, Thing::Func(*asked));
            Some(Ref::new(Func { type_params: made.params.clone(), params, ret, node: Some(f), ..new_func(f.name, self.m, f.loc) }))
        }).collect()
    }
}

pub fn listed(names: impl IntoIterator<Item = Str>) -> String {
    names.into_iter().map(quoted).collect::<Vec<_>>().join(", ")
}

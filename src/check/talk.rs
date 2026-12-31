//! What `eciton repl` reads, step by step. Everything goes into one module, which grows. A step is checked
//! once and keeps what its names stand for then: a function goes on with the ones it was written with, also
//! if somebody writes others with the same names later.

use super::*;

/// That module, which has no file.
pub const NAME: Str = "repl";

/// Some text, as far as it goes.
pub enum Heard {
    /// It can go on in the next line. With `true` it does so until an empty one, as nobody can see from
    /// one version of a function whether there are more.
    More(bool),
    Steps(Vec<Step>),
}

/// Declarations that can need each other, or one thing to do.
pub enum Step {
    Declares(Vec<N>),
    Does(N),
}

/// What a step gives: a name or only a value, its type and where it is kept.
pub struct Gift {
    pub name: Option<Str>,
    pub ty: Ty,
    pub at: Ref<Global>,
}

pub struct Talk {
    c: Checker<'static>,
    loader: Loader<'static>,
    m: Ref<Module>,
    text: String, // all of it so far
    lines: u32,
}

/// Everything that a step can change, in case it does not work out.
pub struct Before {
    funcs: HashMap<Str, Vec<Ref<Func>>>,
    all_funcs: Vec<Ref<Func>>,
    imports: HashMap<Str, Ref<Module>>,
    types: HashMap<Str, Ref<TypeDef>>,
    aliases: HashMap<Str, Ref<Alias>>,
    shapes: HashMap<Str, Ref<Shape>>,
    annotations: HashMap<Str, Ref<Annotation>>,
    actors: HashMap<Str, Ref<Actor>>,
    all_actors: Vec<Ref<Actor>>,
    globals: HashMap<Str, Ref<Global>>,
    traits: HashMap<Str, Ref<Trait>>,
    impls: Vec<Ref<Impl>>,
    of_traits: Vec<(Ref<Trait>, Vec<Ref<Impl>>)>,
    registries: usize,
    modules: Vec<Ref<Module>>,
    order: usize,
}

impl Module {
    /// Whether this is what somebody types.
    pub fn is_talk(&self) -> bool { self.file == NAME }
}

impl Checker<'_> {
    /// Whether this stands alone, outside of every function.
    pub fn is_line(&self) -> bool { self.line == Some(self.b.f) && self.b.lambda.is_none() }

    /// Something to do. Its names are only there for the next step, so it can use older ones like them.
    fn does(&mut self, n: N) -> Vec<Gift> {
        const VALUE: Str = "this value";
        let l = match &n.kind {
            Syntax::Let(l) => l,
            _ => Box::leak(Box::new(syntax::Let { is_pub: false.into(), names: vec![VALUE], implicit: true, ann: None, pattern: None, value: n })),
        };
        let uses = Ref::new(new_func("this line", self.m, n.loc));
        let around = self.enter(uses);
        self.line = Some(uses);
        let made = self.let_be(l, n.loc);
        let names: Vec<(Str, Ref<Var>)> = l.names.iter().filter_map(|name| Some((*name, *self.b.scopes[0].get(name)?))).collect();
        self.leave(around);
        self.line = None;
        let mut globals = vec![];
        let gifts = names.into_iter().map(|(name, v)| {
            let g = Ref::new(Global { name, is_pub: false, ty: Later::new(), loc: n.loc, order: Cell::new(self.before) });
            g.ty.set(v.ty);
            globals.push((g, v));
            Gift { name: (name != VALUE).then_some(name), ty: v.ty.now(), at: g }
        }).collect();
        self.constants.push(Constant { module: self.m, made, globals, uses });
        gifts
    }
}

impl Talk {
    /// With the library, which is all there is at first.
    pub fn new(project: &'static Project) -> (Talk, Program) {
        let library = module::library();
        module::read_whole(&library);
        let m = Ref::new(module::new(NAME, NAME, "", module::nothing(), false));
        let mut c = Checker::new(project, library.iter().copied().chain([m]).collect());
        // Nobody knows yet what will be asked for.
        let all = c.modules.clone();
        c.run(None, false, all);
        let mut talk = Talk { c, loader: Loader::new(project, library), m, text: String::new(), lines: 0 };
        let program = talk.program();
        (talk, program)
    }

    pub fn next_line(&self) -> u32 { self.lines + 1 }

    /// Takes a text apart. Nothing happens to one that is not complete, unless nothing more comes.
    pub fn read(&mut self, text: &str, is_over: bool) -> Result<Heard, Problem> {
        let kept: Str = syntax::keep(text.into());
        let read = syntax::parse_from(kept, self.lines + 1);
        let lines = text.trim_end().split('\n');
        let end = Loc { line: self.lines + lines.clone().count() as u32, col: lines.last().unwrap().encode_utf16().count() as u32 + 1 };
        if let Err(e) = &read && !is_over {
            if e.message.contains("only has a line with its types") { return Ok(Heard::More(true)) }
            if e.loc >= end || text.matches("\"\"\"").count() % 2 == 1 { return Ok(Heard::More(false)) }
        }
        self.text += text;
        self.lines += text.matches('\n').count() as u32;
        if !text.ends_with('\n') {
            self.text.push('\n');
            self.lines += 1;
        }
        let mut steps: Vec<Step> = vec![];
        for n in read.map_err(|error| Problem { file: NAME, error })?.body {
            let is_declared = matches!(n.kind, Syntax::Import(_) | Syntax::Fn(_) | Syntax::Extern(_) | Syntax::C(_) | Syntax::Test(..) | Syntax::Type(_) | Syntax::Alias(_) | Syntax::Annotation(_)
                | Syntax::Server(_) | Syntax::Supervisor(_) | Syntax::Protocol(_) | Syntax::Trait(_) | Syntax::Impl(_) | Syntax::Registry(..));
            match steps.last_mut() {
                Some(Step::Declares(all)) if is_declared => all.push(n),
                _ => steps.push(if is_declared { Step::Declares(vec![n]) } else { Step::Does(n) }),
            }
        }
        Ok(Heard::Steps(steps))
    }

    /// Checks a step. If something is wrong with it, everything is as before.
    pub fn check(&mut self, step: Step) -> Result<(Program, Vec<Gift>, Before), Vec<Problem>> {
        let before = self.now();
        let done = match step {
            Step::Declares(nodes) => self.declare(nodes).map(|()| vec![]).map_err(|p| vec![p]),
            Step::Does(n) => {
                self.c.m = self.m;
                Ok(self.c.does(n))
            }
        };
        let mut errors = std::mem::take(&mut self.c.errors);
        match done {
            Ok(gifts) if errors.is_empty() => Ok((self.program(), gifts, before)),
            done => {
                errors.extend(done.err().into_iter().flatten());
                errors.sort_by(|a, b| (a.file, a.error.loc).cmp(&(b.file, b.error.loc)));
                errors.dedup();
                errors.truncate(MOST_ERRORS);
                self.program();
                self.back_to(before);
                Err(errors)
            }
        }
    }

    fn declare(&mut self, nodes: Vec<N>) -> Result<(), Problem> {
        let old = self.loader.order.len();
        for n in &nodes {
            let Syntax::Import(name) = n.kind else { continue };
            let other = self.loader.imported(name, NAME, NAME, n.loc)?;
            self.m.imports.borrow_mut().insert(other.name, other);
        }
        let new = &self.loader.order[old..];
        self.c.modules.extend(new);
        self.c.work = new.iter().map(|m| (*m, &m.get().program.get().body[..])).collect();
        nodes.iter().for_each(|n| self.forget(n));
        self.c.work.push((self.m, nodes.leak()));
        let all = self.c.modules.clone();
        self.c.run(None, false, all);
        Ok(())
    }

    /// Whatever has a name that is declared again.
    fn forget(&self, n: N) {
        let m = self.m;
        let functions = |f: &syntax::Fn| {
            m.globals.borrow_mut().remove(f.name);
            if let Some(all) = m.funcs.borrow_mut().get_mut(f.name) { all.retain(|o| o.params.len() != f.params.len()) }
            m.funcs.borrow_mut().retain(|_, all| !all.is_empty());
        };
        let name = match &n.kind {
            Syntax::Fn(f) => return functions(f),
            Syntax::C(c) => {
                c.functions.iter().for_each(|f| functions(&f.0));
                return c.types.iter().for_each(|t| self.forget(t));
            }
            Syntax::Type(t) => {
                for s in &t.shapes { m.shapes.borrow_mut().remove(s.name); }
                t.name
            }
            Syntax::Annotation(a) => {
                m.annotations.borrow_mut().remove(a.name);
                return;
            }
            Syntax::Alias(a) => a.name,
            Syntax::Server(s) => s.name,
            Syntax::Supervisor(s) => s.name,
            Syntax::Protocol(p) => p.name,
            Syntax::Trait(t) => t.name,
            _ => return,
        };
        if let Some(old) = m.types.borrow_mut().remove(name) { m.shapes.borrow_mut().retain(|_, s| s.def != old) }
        m.aliases.borrow_mut().remove(name);
        m.actors.borrow_mut().remove(name);
        m.traits.borrow_mut().remove(name);
    }

    /// What has been found out since the last time.
    fn program(&mut self) -> Program {
        let c = &mut self.c;
        c.unused.clear();
        c.missing.take(); // the library is there without an import
        c.marks.borrow_mut().clear();
        c.before += c.constants.len();
        Program {
            shown: c.modules.iter().filter(|m| m.file.starts_with("packages/")).map(|m| (m.file, c.project.shown(m.file))).collect(), assets: Assets::new(),
            modules: c.modules.clone(), main: None, tests: vec![], constants: std::mem::take(&mut c.constants), registries: c.registries.clone(), warnings: std::mem::take(&mut c.warnings), points: vec![],
        }
    }

    /// The values of these names are there now.
    pub fn keep(&mut self, gifts: Vec<Gift>) {
        for (name, g) in gifts.into_iter().filter_map(|g| Some((g.name?, g.at))) {
            self.m.funcs.borrow_mut().remove(name);
            self.m.globals.borrow_mut().insert(name, g);
        }
    }

    fn now(&self) -> Before {
        let m = self.m;
        let traits = self.c.modules.iter().flat_map(|m| m.traits.borrow().values().copied().collect::<Vec<_>>());
        Before {
            funcs: m.funcs.borrow().clone(), all_funcs: m.all_funcs.borrow().clone(), imports: m.imports.borrow().clone(), types: m.types.borrow().clone(), aliases: m.aliases.borrow().clone(),
            shapes: m.shapes.borrow().clone(), annotations: m.annotations.borrow().clone(), actors: m.actors.borrow().clone(), all_actors: m.all_actors.borrow().clone(),
            globals: m.globals.borrow().clone(), traits: m.traits.borrow().clone(), impls: m.impls.borrow().clone(), of_traits: traits.map(|t| (t, t.impls.borrow().clone())).collect(),
            registries: self.c.registries.len(), modules: self.c.modules.clone(), order: self.loader.order.len(),
        }
    }

    /// The last step did not work out.
    pub fn back_to(&mut self, b: Before) {
        let m = self.m;
        m.funcs.replace(b.funcs);
        m.all_funcs.replace(b.all_funcs);
        m.imports.replace(b.imports);
        m.types.replace(b.types);
        m.aliases.replace(b.aliases);
        m.shapes.replace(b.shapes);
        m.annotations.replace(b.annotations);
        m.actors.replace(b.actors);
        m.all_actors.replace(b.all_actors);
        m.globals.replace(b.globals);
        m.traits.replace(b.traits);
        m.impls.replace(b.impls);
        for (t, impls) in b.of_traits { t.impls.replace(impls); }
        self.c.registries.truncate(b.registries);
        self.c.modules = b.modules;
        self.loader.back_to(b.order);
    }

    /// A mistake with the line it is about.
    pub fn shown(&self, p: &Problem) -> String {
        if p.file == NAME { return p.error.show(NAME, &self.text) }
        p.error.show(&self.c.project.shown(p.file), &std::fs::read_to_string(self.c.project.place(p.file)).unwrap_or_default())
    }
}

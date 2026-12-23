//! The functions of the language.

use super::body::widen;
use super::call::Arg;
use super::expr::NO_POSITIONS;
use super::*;

/// As the spec lists them. Where a type is wider than it looks, `builtin` says what
/// fits. Those that the prelude has a function for are written in swarm.
const SIGNATURES: &str = "
extern fn str[A](value: A) String
extern fn assert(ok: Bool)
extern fn assert_equal[A](got: A, want: A)
extern fn panic[A](message: A)
extern fn to_float[A](number: A) Float
extern fn to_int[A](number: A) Int
extern fn round[A](number: A) Int
extern fn sqrt(number: Float) Float
extern fn parse_int(text: String) Option[Int]
extern fn abs[A](number: A) A
extern fn min[A](a: A, b: A) A
extern fn max[A](a: A, b: A) A
extern fn length[A](list: A) Int
extern fn is_empty[A](list: A) Bool
extern fn enumerate[A](list: List[A]) List[(Int, A)]
extern fn map[A, B](list: List[A], f: fn(A) B) List[B]
extern fn filter[A](list: List[A], f: fn(A) Bool) List[A]
extern fn reduce[A, B](list: List[A], first: B, f: fn(B, A) B) B
extern fn for_each[A](list: List[A], f: fn(A))
extern fn sum[A](list: List[A]) A
extern fn sort[A](list: List[A]) List[A]
extern fn sort_by[A, B](list: List[A], f: fn(A) B) List[A]
extern fn sort_with[A, B](list: List[A], keys: List[B]) List[A]
extern fn reverse[A](list: List[A]) List[A]
extern fn append[A](list: List[A], item: A) List[A]
extern fn contains[A, B](list: A, item: B) Bool
extern fn dict[K, V](pairs: List[(K, V)]) Map[K, V]
extern fn get[A, K, V](map: A, key: K) Option[V]
extern fn put[K, V](map: Map[K, V], key: K, value: V) Map[K, V]
extern fn remove[K, V](map: Map[K, V], key: K) Map[K, V]
extern fn has_key[K, V](map: Map[K, V], key: K) Bool
extern fn keys[K, V](map: Map[K, V]) List[K]
extern fn values[K, V](map: Map[K, V]) List[V]
extern fn join[A](list: List[A], separator: String) String
extern fn split(text: String, separator: String) List[String]
extern fn trim(text: String) String
extern fn replace(text: String, old: String, new_text: String) String
extern fn starts_with(text: String, start: String) Bool
extern fn upper(text: String) String
extern fn lower(text: String) String
extern fn chars(text: String) List[String]
extern fn bytes(text: String) List[U8]
extern fn from_bytes(bytes: List[U8]) String
extern fn is_some[A](option: Option[A]) Bool
extern fn is_none[A](option: Option[A]) Bool
extern fn is_ok[A, B](result: Result[A, B]) Bool
extern fn is_err[A, B](result: Result[A, B]) Bool
extern fn unwrap[A, B](option: A) B
extern fn unwrap_or[A, B](option: A, other: B) B
extern fn unwrap_err[A, B](result: Result[A, B]) B
extern fn map_err[A, B, V](result: Result[A, B], f: fn(B) V) Result[A, V]
extern fn ok_or[A, B](option: Option[A], error: B) Result[A, B]
extern fn sleep[A](ms: A)
extern fn alive[A](actor: A) Bool
extern fn registered[A](names: A) Bool
extern fn http_get(url: String) Response
extern fn open(path: String) Result[File, String]
extern fn read_all(file: File) String
extern fn read_line(file: File) Option[String]
extern fn write_line(file: File, line: String)
extern fn close(file: File)
extern fn Decimal[A](number: A) Decimal
extern fn U8[A](number: A) U8
extern fn U16[A](number: A) U16
extern fn U32[A](number: A) U32
extern fn U64[A](number: A) U64
extern fn I8[A](number: A) I8
extern fn I16[A](number: A) I16
extern fn I32[A](number: A) I32
extern fn I64[A](number: A) I64
extern fn Some[A](value: A) Option[A]
extern fn Ok[A, B](value: A) Result[A, B]
extern fn Err[A, B](error: B) Result[A, B]
";

/// How one of them is used.
pub fn shown(name: &str) -> String {
    if name == "print" { return "fn print(values, ...)".into() }
    let own = |l: &&str| l.strip_prefix("extern fn ").and_then(|l| l.strip_prefix(name)).is_some_and(|l| l.starts_with(['(', '[']));
    SIGNATURES.lines().find(own).map_or(name.into(), |l| l["extern ".len()..].into())
}

#[derive(Clone)]
pub struct Builtin {
    types: Vec<Ref<TypeParam>>,
    pub params: Vec<(Str, Ty)>,
    ret: Ty,
}

impl Checker {
    pub fn read_builtins(&mut self) -> HashMap<Str, Builtin> {
        let program: &'static syntax::Program = Box::leak(Box::new(syntax::parse(SIGNATURES).expect("the signatures")));
        program.body.iter().map(|n| {
            let Syntax::Extern(f) = &n.kind else { unreachable!() };
            let f = self.signature(f);
            (f.name, Builtin { types: f.type_params, params: f.params.iter().map(|p| (p.name, p.ty)).collect(), ret: f.ret })
        }).collect()
    }

    /// Whether this is a function of the language, print included.
    pub fn is_builtin(&self, name: &str) -> bool {
        name == "print" || self.builtins.contains_key(name) && (name != "sort_with" || self.m == self.prelude)
    }

    pub fn builtin(&mut self, name: Str, mut args: Vec<Arg>, loc: Loc, want: Option<Ty>) -> Expr {
        self.mark(loc, name, Thing::Builtin(name));
        if name == "print" {
            let args = args.into_iter().map(|a| self.arg(a, None)).collect();
            return Expr { loc, ty: basic(Head::Unit), kind: Kind::Builtin(name, args) };
        }
        if let (1, Some(Arg::Node(n))) = (args.len(), args.first()) {
            if name == "registered" {
                let registry = match &n.kind { Syntax::Name(name) => self.registry(name), _ => None };
                let Some(r) = registry else { return self.report(loc, "`registered` needs a registry") };
                return Expr { loc, ty: list_of(basic(Head::Address(r.holds))), kind: Kind::Registered(r) };
            }
            if name == "alive" {
                let who = self.address(n, "`alive` works on");
                return Expr { loc, ty: basic(Head::Bool), kind: Kind::Builtin(name, vec![who]) };
            }
        }
        let b = self.builtins[name].clone();
        let types: Vec<Ty> = b.types.iter().map(|_| self.fresh()).collect();
        // Some(1) is an Option[Float] where that is wanted.
        let part = match (name, want.filter(|w| !w.has_open()).map(|w| w.now())) {
            ("Some", Some(w)) if w.head == Head::Option => Some(w.args[0]),
            ("Ok", Some(w)) if w.head == Head::Result => Some(w.args[0]),
            ("Err", Some(w)) if w.head == Head::Result => Some(w.args[1]),
            _ => None,
        };
        if let (Some(part), [Arg::Node(n)]) = (part, &args[..]) {
            let mut e = self.value(n, Some(part));
            widen(&mut e, part);
            args = vec![Arg::Done(e)];
        }
        let names: Vec<Str> = b.params.iter().map(|p| p.0).collect();
        let wants: Vec<Ty> = b.params.iter().map(|p| p.1.fill(&b.types, &types)).collect();
        let Some(mut args) = self.args(name, &names, &wants, args, loc) else { return self.nothing(loc) };
        if args.iter().any(|a| a.ty.is(Head::Invalid)) { return self.nothing(loc) }
        let mut ty = b.ret.fill(&b.types, &types);
        if let Err(e) = self.look_closer(name, &mut args, &mut ty, &types, loc) { return e }
        let first = args[0].ty.now();
        let kind = match name {
            "unwrap" | "unwrap_or" => {
                let written = match (name, first.head) {
                    ("unwrap", Head::Option) => "unwrap_option",
                    ("unwrap", _) => "unwrap_result",
                    (_, Head::Option) => "unwrap_or_option",
                    _ => "unwrap_or_result",
                };
                Kind::Call(self.in_prelude(written).unwrap(), first.args.clone(), args)
            }
            _ => match self.in_prelude(name) {
                Some(f) => Kind::Call(f, types, args),
                None => Kind::Builtin(name, args),
            },
        };
        Expr { loc, ty, kind }
    }

    fn in_prelude(&self, name: &str) -> Option<Ref<Func>> {
        self.prelude.funcs.borrow().get(name).map(|all| all[0])
    }

    /// Checks what a signature cannot say.
    fn look_closer(&mut self, name: Str, args: &mut [Expr], ty: &mut Ty, types: &[Ty], loc: Loc) -> Result<(), Expr> {
        let first = args[0].ty.now();
        macro_rules! refuse { ($($t:tt)*) => { return Err(self.report(loc, format!($($t)*))) } }
        if matches!(name, "length" | "is_empty" | "contains" | "get" | "unwrap" | "unwrap_or") && self.is_a_riddle(&args[0]) {
            return Err(self.nothing(loc));
        }
        let mut fit = |c: &mut Self, i: usize, want: Ty, what: &str| {
            let e = std::mem::replace(&mut args[i], c.nothing(loc));
            args[i] = c.fit(e, want, what);
        };
        match (name, first.head) {
            ("panic", _) => *ty = basic(Head::Never),
            ("assert_equal", _) => self.needs_equality(loc, first, "what `assert_equal` looks at"),
            ("to_float" | "to_int" | "round", head) => {
                if !first.is_number() || name == "round" && matches!(head, Head::Sized(_)) { refuse!("`{name}` works on numbers, got {first}") }
                if name != "to_float" { first.fix(); }
            }
            ("abs", _) => self.needs(name, first, Ability::Num, loc),
            ("min" | "max", _) => {
                let [a, b] = args else { unreachable!() };
                if !self.alike(a, b, loc) { refuse!("cannot compare {first} with {}", b.ty) }
                *ty = a.ty;
                self.needs(name, a.ty, Ability::Ord, loc);
            }
            ("sum", _) => {
                if ty.is_unknown() { fits(ty, self.fresh_number()); }
                self.needs(name, ty, Ability::Num, loc);
            }
            ("sort", _) => self.needs(name, first.args[0], Ability::Ord, loc),
            ("sort_by", _) => self.needs(name, types[1], Ability::Ord, loc),
            ("length" | "is_empty", Head::List | Head::Map | Head::Text) => {}
            ("length" | "is_empty", _) => refuse!("{first} has no length"),
            ("contains", Head::List) => {
                fit(self, 1, first.args[0], "`contains`");
                self.needs_equality(loc, first.args[0], "what `contains` looks for");
            }
            ("contains", Head::Text) => fit(self, 1, first, "`contains`"),
            ("contains", _) => refuse!("cannot search in {first}"),
            ("get", Head::List) => {
                fit(self, 1, basic(Head::Int), "`get`");
                *ty = of(Head::Option, vec![first.args[0]]);
            }
            ("get", Head::Map) => {
                fit(self, 1, first.args[0], "`get`");
                *ty = of(Head::Option, vec![first.args[1]]);
            }
            ("get", Head::Text) => refuse!("{NO_POSITIONS}"),
            ("get", _) => refuse!("cannot index {first}"),
            ("dict" | "put", _) => self.needs_equality(loc, types[0], "a key"),
            ("unwrap" | "unwrap_or", Head::Option | Head::Result) => {
                *ty = first.args[0];
                if name == "unwrap_or" { fit(self, 1, first.args[0], "the other value in `unwrap_or`") }
            }
            ("unwrap" | "unwrap_or", _) => refuse!("cannot unwrap {first}"),
            ("sleep", head) if head != Head::Infinity && !fits(basic(Head::Int), first) => {
                refuse!("a time is a whole number of milliseconds, not {first}")
            }
            ("Decimal", head) if head != Head::Text && !first.is_whole() => refuse!("Decimal takes a text or a whole number, not {first}"),
            _ if Size::named(name).is_some() && !first.is_whole() => refuse!("{name} takes a whole number, not {first}"),
            _ => {}
        }
        Ok(())
    }

    /// Reports a value whose type nothing says.
    fn is_a_riddle(&mut self, e: &Expr) -> bool {
        if let Some(message) = riddle(e) { self.report(e.loc, message); }
        e.ty.is_unknown()
    }

    fn needs(&mut self, name: Str, t: Ty, ability: Ability, loc: Loc) {
        self.later(move |c| {
            if t.can(ability) { return }
            c.report(loc, match t.head() {
                Head::Param(p) => format!("`{0}` can be any type, so `{name}` may not work on it. Ask for it in the signature: {0}: {ability}", p.name),
                _ => format!("`{name}` needs values that can {}, not {t}", ability.does()),
            });
        });
    }
}

/// What to say about a name whose type nothing says.
pub fn riddle(e: &Expr) -> Option<String> {
    let Kind::Var(v) = e.kind else { return None };
    e.ty.is_unknown().then(|| format!("the type of `{}` is not known here. Write the function where it is used, or give the value a type", v.name))
}

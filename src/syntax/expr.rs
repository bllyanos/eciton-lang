use super::lexer::{layout, tokenize, Kind as Tok, Part, Token};
use super::parser::{fail, node, take_apart, Item, Names, Parser, Res};
use super::*;

/// The signs between two values, loosest first.
const LEVELS: &[&[&str]] = &[
    &["??"], &["||", "or"], &["&&", "and"], &["==", "!="], &["<", ">", "<=", ">="], &["..", "..<"], &["+", "-"], &["*", "/", "%"],
];

/// The level of `+`.
pub const SUM: usize = 6;

/// What is known of a call to an actor, while the rest of it is read.
struct Asking {
    loc: Loc,
    target: Option<N>,
    message: Option<N>,
}

impl Asking {
    /// The call, once its last part is there: the message, the address, or the time.
    fn with(self, last: N) -> N {
        let (target, message, limit) = match (self.target, self.message) {
            (Some(target), Some(message)) => (target, message, Some(last)),
            (Some(target), None) => (target, last, None),
            (_, message) => (last, message.unwrap(), None),
        };
        node(self.loc, Kind::Ask { target, message, limit })
    }
}

impl Parser {
    pub fn expression(&mut self) -> Res<N> {
        if let Some(n) = self.lambda()? { return Ok(n) }
        let mut left = self.binary(0)?;
        let t = self.tok();
        if self.eat("!?") {
            // A `?` right after the message is about the reply, as with a step of `|>`.
            let mut ask = Some(Asking { loc: t.loc, target: Some(left), message: None });
            let is_plain = !self.at_one(&["-", "!", "not"]) && !self.at_word("spawn");
            if is_plain {
                let n = self.primary()?;
                self.first = Some(self.postfix(n, &mut ask)?);
            }
            let whole = self.binary(0)?;
            left = match ask {
                None => whole,
                Some(_) => {
                    let limit = if self.eat_word("within") { Some(self.binary(0)?) } else { None };
                    node(t.loc, Kind::Ask { target: left, message: whole, limit })
                }
            };
        }
        while self.at("|>") {
            let t = self.next();
            left = if self.says("cast") || self.says("call") { self.step(left)? } else { node(t.loc, Kind::Pipe(left, self.binary(0)?)) };
            if self.at("->") { return self.fail("`|>` gives a value to a function that has a name: `list |> lists.map(n -> n * 2)`") }
        }
        Ok(left)
    }

    /// `x -> value`, `(a, b) -> do ... end` or `(a, (b, c)) -> value`
    fn lambda(&mut self) -> Res<Option<N>> {
        let t = self.tok();
        let mut params = vec![];
        if t.is_name() {
            if !self.peek(1).is_one(&["=>", "->"]) { return Ok(None) }
            params.push(Names::One(t.value));
            self.next();
        } else if self.at("(") {
            let found = self.attempt(|p| {
                p.next();
                let mut names = vec![];
                while p.tok().is_name() || p.at("(") {
                    names.push(p.names("a name")?);
                    if !p.eat(",") { break }
                }
                Ok((p.eat(")") && p.at_one(&["=>", "->"])).then_some(names))
            });
            let Some(names) = found else { return Ok(None) };
            params = names;
        } else {
            return Ok(None);
        }
        if !self.eat("->") { return self.fail_at(t, "functions without a name look like `n -> n * 2` in Eciton") }
        // `(a, (b, c)) -> ...` takes two values, and begins with `b, c = second`.
        let mut first = vec![];
        let params = params.into_iter().enumerate().map(|(i, part)| take_apart(part, keep(format!("({i})")), &mut first)).collect::<Res<_>>()?;
        self.nested(|p| {
            let body = if p.at_word("do") { Kind::Block([first, p.block()?].concat()) } else {
                let value = p.told()?;
                if first.is_empty() { return Ok(Some(node(t.loc, Kind::Lambda(params, value)))) }
                first.push(value);
                Kind::Block(first)
            };
            let body = node(t.loc, body);
            Ok(Some(node(t.loc, Kind::Lambda(params, body))))
        })
    }

    /// What a function without a name does behind its arrow: a value, or a message that it sends, as in
    /// `() -> cast Add(1) on counter`.
    fn told(&mut self) -> Res<N> {
        let loc = self.tok().loc;
        let (target, message) = if self.says("cast") {
            let message = self.said()?;
            (self.address()?, message)
        } else {
            let target = self.expression()?;
            if !self.eat("!") { return Ok(target) }
            (target, self.expression()?)
        };
        let tell = Kind::Tell { target, message, delay: self.delay()?, gives: false };
        Ok(node(loc, Kind::Block(vec![node(loc, tell)])))
    }

    pub fn binary(&mut self, level: usize) -> Res<N> {
        let Some(signs) = LEVELS.get(level) else { return self.unary() };
        let mut left = self.binary(level + 1)?;
        while self.at_one(signs) {
            let t = self.next();
            let op = match t.value {
                "??" if !self.starts_value() && !self.at_one(&["(", "[", "{"]) => return self.fail_at(t, "`?` takes one thing out at a time: write `(x?)?`, or give the first one a name"),
                "??" => return self.fail_at(t, "Eciton has no `??`: write `options.unwrap_or(value, other)`"),
                "..<" => return self.fail_at(t, "ranges in Eciton look like `1..3`"),
                "or" => "||",
                "and" => "&&",
                op => op,
            };
            let right = self.binary(level + 1)?;
            left = node(t.loc, if op == ".." { Kind::Range(left, right) } else { Kind::Binary(op, left, right) });
        }
        Ok(left)
    }

    pub fn unary(&mut self) -> Res<N> {
        if let Some(n) = self.first.take() { return Ok(n) }
        self.nested(|p| {
            let t = p.tok();
            if p.at_one(&["-", "!", "not"]) {
                p.next();
                let value = p.unary()?;
                return Ok(node(t.loc, Kind::Unary(if t.value == "-" { "-" } else { "!" }, value)));
            }
            if p.says("call") { return p.asked() }
            if p.eat_word("spawn") {
                let value = p.unary()?;
                let address = if p.eat("as") { Some(p.binary(0)?) } else { None };
                let unless_taken = p.at("unless");
                if unless_taken {
                    if address.is_none() { return p.fail("`unless taken` is about a name, as in: spawn Room() as rooms(\"lobby\") unless taken") }
                    p.next();
                    if !p.eat("taken") { return p.expected("`taken`, as in: spawn Room() as rooms(\"lobby\") unless taken") }
                }
                let under = if p.eat("under") { Some(p.unary()?) } else { None };
                if under.is_some() && p.at_one(&["as", "unless"]) { return p.fail("the name comes before the supervisor: `spawn Room() as rooms(\"lobby\") under pool`") }
                return Ok(node(t.loc, Kind::Spawn { value, address, under, unless_taken }));
            }
            if p.at("&") { return p.fail("Eciton has no `&`: values never change, so they are simply passed on") }
            let n = p.primary()?;
            p.postfix(n, &mut None)
        })
    }

    /// Whether a message comes, as in `call Total() on counter`, or `cast Add(1) on counter`.
    pub fn says(&self, word: &str) -> bool {
        self.at_word(word) && self.peek(1).is_upper()
    }

    /// The message, up to the word before the address.
    pub fn said(&mut self) -> Res<N> {
        let word = self.next().value;
        let n = self.primary()?;
        let message = self.postfix(n, &mut None)?;
        if self.eat_word("on") { return Ok(message) }
        let name = match &message.kind {
            Kind::Name(name) | Kind::Construct(name, _) | Kind::Call(Node { kind: Kind::Name(name), .. }, _) => name,
            _ => "Message",
        };
        self.fail(format!("expected `on` and an address, as in `{word} {name} on actor`"))
    }

    /// An address after `on`.
    pub fn address(&mut self) -> Res<N> {
        let n = self.primary()?;
        self.postfix(n, &mut None)
    }

    /// A `?` after the address or the time is about the reply, and so is what follows it.
    fn asked(&mut self) -> Res<N> {
        let loc = self.tok().loc;
        let message = Some(self.said()?);
        let mut ask = Some(Asking { loc, target: None, message });
        let n = self.primary()?;
        let target = self.postfix(n, &mut ask)?;
        let Some(ask) = ask else { return Ok(target) };
        self.limited(ask, target)
    }

    /// A step of `|>` that sends a message to what came before: `|> cast Add(1) after 500`,
    /// which gives the address back, or `|> call Total() within 500`.
    fn step(&mut self, target: N) -> Res<N> {
        let t = self.next();
        let n = self.primary()?;
        let is_call = t.is("call");
        let mut ask = is_call.then_some(Asking { loc: t.loc, target: Some(target), message: None });
        let message = self.postfix(n, &mut ask)?;
        if self.at_word("on") { return self.fail("the address comes from `|>`, so there is no `on` here") }
        if !is_call {
            let delay = self.delay()?;
            return Ok(node(t.loc, Kind::Tell { target, message, delay, gives: true }));
        }
        match ask {
            Some(ask) => self.limited(ask, message),
            None => Ok(message),
        }
    }

    /// When a message is sent.
    pub fn delay(&mut self) -> Res<Option<N>> {
        if self.at_word("within") { return self.fail("nobody waits for a cast. `after 100` sends it 100 milliseconds later") }
        if self.eat_word("after") { Ok(Some(self.binary(0)?)) } else { Ok(None) }
    }

    /// The end of a call, after its message and its address. last is what was read of them just now.
    fn limited(&mut self, ask: Asking, last: N) -> Res<N> {
        if self.at_word("after") { return self.fail("a call is sent at once. `within 100` waits for at most 100 milliseconds") }
        if !self.eat_word("within") { return Ok(ask.with(last)) }
        let (target, message) = if ask.target.is_some() { (ask.target, Some(last)) } else { (Some(last), ask.message) };
        let mut ask = Some(Asking { loc: ask.loc, target, message });
        let n = self.primary()?;
        let limit = self.postfix(n, &mut ask)?;
        Ok(match ask {
            Some(ask) => ask.with(limit),
            None => limit,
        })
    }

    /// What stands after a value. With `ask`, that is the last part of a call, and the first `?` is about its reply.
    fn postfix(&mut self, mut n: N, ask: &mut Option<Asking>) -> Res<N> {
        loop {
            let t = self.tok();
            if self.at_one(&["?", "?."]) && let Some(ask) = ask.take() {
                n = ask.with(n);
            }
            // A parenthesis after `end` starts the next statement.
            if !matches!(n.kind, Kind::If(..) | Kind::Match(..)) && self.eat("(") {
                let args = self.args()?;
                n = if args.iter().all(|a| a.name.is_none()) {
                    node(n.loc, Kind::Call(n, values(&args)))
                } else if let Kind::Name(name) = n.kind {
                    node(n.loc, Kind::Construct(name, args))
                } else {
                    return self.fail_at(t, "named arguments only work when building a value");
                };
            } else if self.eat("[") {
                let index = self.expression()?;
                if self.at(":") { return self.fail("a part of a list is `lists.slice(list, from, to)`") }
                self.expect("]", "to close the index")?;
                n = node(t.loc, Kind::Index(n, index));
            } else if self.at_one(&[".", "?."]) {
                self.next();
                if t.value == "?." { n = node(t.loc, Kind::Try(n)) } // `find(id)?.name`
                if !self.tok().is_name() && self.tok().kind != Tok::Keyword { return self.expected("a member name") }
                let name = self.next().value;
                n = node(t.loc, if self.eat("(") {
                    let args = self.args()?;
                    if args.iter().any(|a| a.name.is_some()) { Kind::NamedCall(n, name, args) } else { Kind::MethodCall(n, name, values(&args)) }
                } else {
                    Kind::Field(n, name)
                });
            } else if self.eat("?") {
                n = node(t.loc, Kind::Try(n));
            } else if !self.at_end_of_reply() && self.eat_word("with") {
                let changes = self.named_changes(t, "the fields that change, like price: 5")?;
                n = node(t.loc, Kind::With(n, changes));
            } else {
                return Ok(n);
            }
        }
    }

    /// What stands after `with`.
    pub fn named_changes(&mut self, with: Token, what: &str) -> Res<Vec<Arg>> {
        self.expect("(", "after `with`")?;
        let changes = self.args()?;
        if changes.is_empty() || changes.iter().any(|c| c.name.is_none()) { return self.fail_at(with, format!("name {what}")) }
        Ok(changes)
    }

    fn args(&mut self) -> Res<Vec<Arg>> {
        self.list(")", "to close the arguments", |p| {
            let t = p.tok();
            if p.at("..") {
                return p.fail_at(p.prev().unwrap(), "`..` does not copy fields in Eciton: write `value with (field: ...)`");
            }
            let name = (t.is_name() && p.peek(1).is(":")).then_some(t.value);
            if name.is_some() { p.skip(2) }
            let short = name.is_some() && p.at_one(&[",", ")"]);
            Ok(Arg { loc: t.loc, name, value: if short { node(t.loc, Kind::Name(t.value)) } else { p.expression()? } })
        })
    }

    fn primary(&mut self) -> Res<N> {
        let t = self.tok();
        let made = |kind| Ok(node(t.loc, kind));
        if self.at_packed() {
            let look = |n: &N| if let Kind::Bytes(_) = n.kind { Item::Bytes } else { Item::Other };
            let (parts, rest) = self.packed(|p| p.binary(SUM), look, false)?;
            return made(Kind::Packed(parts, rest));
        }
        match (t.kind, t.value) {
            (Tok::Keyword, "if") => return self.if_else(),
            (Tok::Keyword, "match") => return self.match_on(),
            (Tok::Keyword, "receive") => return self.receive(),
            (Tok::Number, _) => {
                self.next();
                made(Kind::Number(t.number()))
            }
            (Tok::Bytes, _) => {
                self.next();
                made(Kind::Bytes(t.bytes()?))
            }
            (Tok::Text, _) => {
                self.next();
                self.text(t)
            }
            (Tok::Html, _) => {
                self.next();
                self.html(t)
            }
            (Tok::Name | Tok::Type, name) | (Tok::Keyword, name @ "self") => {
                self.next();
                made(Kind::Name(name))
            }
            (Tok::Keyword, "true" | "false") => {
                self.next();
                made(Kind::Bool(t.value == "true"))
            }
            (Tok::Keyword, "None") => {
                self.next();
                made(Kind::None)
            }
            (_, "{") => {
                self.next();
                self.entries(t)
            }
            (_, "[") => {
                self.next();
                let (items, rest) = self.items(Self::expression)?;
                if self.at(":") && items.len() == 1 && rest.is_none() { return self.fail("maps in Eciton look like `{\"tea\": 3}`") }
                if self.at_word("for") { return self.fail("a list is made from another by a function: `lists.map(1..3, n -> n * 2)`") }
                self.expect("]", "to close the list")?;
                made(Kind::List(items, rest))
            }
            (_, "(") => {
                self.next();
                let mut items = vec![self.expression()?];
                while self.eat(",") { items.push(self.expression()?) }
                self.expect(")", "to close the parenthesis")?;
                if items.len() == 1 { Ok(items[0]) } else { made(Kind::Tuple(items)) }
            }
            _ => self.unexpected(),
        }
    }

    fn entries(&mut self, t: Token) -> Res<N> {
        let mut entries = vec![];
        self.skip_lines();
        while !self.at("}") {
            let key = self.expression()?;
            if self.at_one(&[",", "}"]) { return self.fail("a map has a value for every key, as in `{\"tea\": 3}`. A tuple looks like `(1, 2)`, and a list like `[1, 2]`") }
            self.expect(":", "between a key and its value")?;
            entries.push((key, self.expression()?));
            let more = self.eat(",");
            self.skip_lines();
            if !more { break }
        }
        self.expect("}", "to close the map")?;
        Ok(node(t.loc, Kind::Map(entries)))
    }

    /// Reads the values that are written inside a text.
    fn text(&mut self, t: Token) -> Res<N> {
        let parts = t.parts()?;
        if parts.is_empty() { return Ok(node(t.loc, Kind::Text(t.string()))) }
        let parts = parts.into_iter().map(|part| match part {
            Part::Plain(s) => Ok(node(t.loc, Kind::Text(s))),
            Part::Code(code, at) => self.inserted(t, code, at),
        }).collect::<Res<_>>()?;
        Ok(node(t.loc, Kind::Template(parts)))
    }

    fn html(&mut self, t: Token) -> Res<N> {
        let mut parts = t.parts()?;
        if parts.is_empty() { parts.push(Part::Plain(t.string())) }
        let parts = parts.into_iter().map(|part| Ok(match part {
            Part::Plain(s) => HtmlPart::Plain(s),
            Part::Code(code, at) => HtmlPart::Value(self.inserted(t, code, at)?),
        })).collect::<Res<_>>()?;
        Ok(node(t.loc, Kind::Html(parts)))
    }

    /// The value of a `#{...}` in t.
    fn inserted(&self, t: Token, code: Str, at: Loc) -> Res<N> {
        let tokens = tokenize(code, at)?;
        if tokens.is_empty() { return fail(t.loc, "nothing to insert here: write a value, or put a backslash before the brace") }
        let mut inner = Parser::new(layout(&tokens), self.nesting + 1);
        let n = inner.expression()?;
        inner.skip_lines();
        if inner.tok().kind == Tok::End { Ok(n) } else { inner.unexpected() }
    }
}

fn values(args: &[Arg]) -> Vec<N> {
    args.iter().map(|a| a.value).collect()
}

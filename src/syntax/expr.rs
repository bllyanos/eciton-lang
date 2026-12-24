use super::lexer::{layout, tokenize, Kind as Tok, Part, Token};
use super::parser::{fail, node, Parser, Res};
use super::*;

/// The signs between two values, loosest first.
const LEVELS: &[&[&str]] = &[
    &["??"], &["||", "or"], &["&&", "and"], &["==", "!="], &["<", ">", "<=", ">="], &["..", "..<"], &["+", "-"], &["*", "/", "%"],
];

impl Parser {
    pub fn expression(&mut self) -> Res<N> {
        if let Some(n) = self.lambda()? { return Ok(n) }
        let mut left = self.binary(0)?;
        let t = self.tok();
        if self.eat("!?") {
            // A `?` right after the message is about the reply, as with a step of `|>`.
            let mut ask = Some((t.loc, left));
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
            left = node(t.loc, Kind::Pipe(left, self.binary(0)?));
        }
        Ok(left)
    }

    /// `x -> value` or `(a, b) -> do ... end`
    fn lambda(&mut self) -> Res<Option<N>> {
        let t = self.tok();
        let mut params = vec![];
        if t.is_name() {
            if !self.peek(1).is_one(&["=>", "->"]) { return Ok(None) }
            params.push(t.value);
            self.next();
        } else if self.at("(") {
            let found = self.attempt(|p| {
                p.next();
                let mut names = vec![];
                while p.tok().is_name() {
                    names.push(p.next().value);
                    if !p.eat(",") { break }
                }
                Ok((p.eat(")") && p.at_one(&["=>", "->"])).then_some(names))
            });
            let Some(names) = found else { return Ok(None) };
            params = names;
        } else {
            return Ok(None);
        }
        if !self.eat("->") { return self.fail_at(t, "functions without a name look like `n -> n * 2` in swarm") }
        self.nested(|p| {
            let body = if p.at_word("do") { node(t.loc, Kind::Block(p.block()?)) } else { p.expression()? };
            Ok(Some(node(t.loc, Kind::Lambda(params, body))))
        })
    }

    pub fn binary(&mut self, level: usize) -> Res<N> {
        let Some(signs) = LEVELS.get(level) else { return self.unary() };
        let mut left = self.binary(level + 1)?;
        while self.at_one(signs) {
            let t = self.next();
            let op = match t.value {
                "??" => return self.fail_at(t, "swarm has no `??`: write `unwrap_or(value, other)`"),
                "..<" => return self.fail_at(t, "ranges in swarm look like `1..3`"),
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
            if p.eat_word("spawn") {
                let value = p.unary()?;
                let address = if p.eat("as") { Some(p.binary(0)?) } else { None };
                let under = if p.eat("under") { Some(p.unary()?) } else { None };
                return Ok(node(t.loc, Kind::Spawn { value, address, under }));
            }
            if p.at("&") { return p.fail("swarm has no `&`: values never change, so they are simply passed on") }
            let n = p.primary()?;
            p.postfix(n, &mut None)
        })
    }

    /// What stands after a value. With `ask`, that is a message, and the first `?` sends it.
    fn postfix(&mut self, mut n: N, ask: &mut Option<(Loc, N)>) -> Res<N> {
        loop {
            let t = self.tok();
            if self.at_one(&["?", "?."]) && let Some((loc, target)) = ask.take() {
                n = node(loc, Kind::Ask { target, message: n, limit: None });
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
                return p.fail_at(p.prev().unwrap(), "`..` does not copy fields in swarm: write `value with (field: ...)`");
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
                if self.at(":") && items.len() == 1 && rest.is_none() { return self.fail("maps in swarm look like `{\"tea\": 3}`") }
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
        let parts = parts.into_iter().map(|part| {
            let (code, at) = match part {
                Part::Plain(s) => return Ok(node(t.loc, Kind::Text(s))),
                Part::Code(code, at) => (code, at),
            };
            let tokens = tokenize(code, at)?;
            if tokens.is_empty() { return fail(t.loc, "nothing to insert here: write a value, or put a backslash before the brace") }
            let mut inner = Parser::new(layout(&tokens), self.nesting + 1);
            let n = inner.expression()?;
            inner.skip_lines();
            if inner.tok().kind == Tok::End { Ok(n) } else { inner.unexpected() }
        }).collect::<Res<_>>()?;
        Ok(node(t.loc, Kind::Template(parts)))
    }
}

fn values(args: &[Arg]) -> Vec<N> {
    args.iter().map(|a| a.value).collect()
}

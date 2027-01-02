use super::expr::SUM;
use super::lexer::{is_upper, layout, tokenize, Kind as Tok, Token};
use super::versions::{join_versions, named_once, same_names};
use super::*;

pub type Res<T> = Result<T, Error>;

pub fn fail<T>(loc: Loc, message: impl Into<String>) -> Res<T> {
    Err(Error { loc, message: message.into() })
}

pub fn node(loc: Loc, kind: Kind) -> N {
    Box::leak(Box::new(Node { loc, kind }))
}

/// Turns the text of one file into its tree.
pub fn parse(code: Str) -> Res<Program> {
    parse_from(code.strip_prefix('\u{feff}').unwrap_or(code), 1)
}

/// The same for what begins at a later line.
pub fn parse_from(code: Str, line: u32) -> Res<Program> {
    let mut p = Parser::new(layout(&tokenize(code, Loc { line, col: 1 })?), 0);
    let body = p.statements()?;
    if p.tok().kind != Tok::End { return p.unexpected() }
    Ok(Program { body })
}

/// Only says whether lines of a file can be read. Clauses of a function can be missing.
pub fn parse_piece(code: Str, line: u32) -> Res<()> {
    let mut p = Parser::new(layout(&tokenize(code, Loc { line, col: 1 })?), 0);
    p.is_piece = true;
    p.statements()?;
    if p.tok().kind != Tok::End { return p.unexpected() }
    Ok(())
}

/// What begins a line that stands on its own, so reading can go on there after a mistake.
const BEGINNINGS: &[&str] = &["fn ", "pub ", "actor ", "struct ", "type ", "newtype ", "protocol ", "trait ", "impl ", "supervisor ", "registry ", "test ", "extern ", "annotation "];

/// Every mistake in the syntax of a file, and not only the first: one for each declaration at most.
pub fn mistakes(code: Str) -> Vec<Error> {
    let Err(first) = parse(code) else { return vec![] };
    let code = code.strip_prefix('\u{feff}').unwrap_or(code);
    let mut starts = vec![0];
    starts.extend(code.match_indices('\n').map(|(i, _)| i + 1));
    let mut all = vec![first];
    // Lines are counted from 1, so this looks below the mistake.
    while let Some(line) = (all.last().unwrap().loc.line as usize..starts.len()).find(|l| BEGINNINGS.iter().any(|b| code[starts[*l]..].starts_with(b))) {
        match parse_piece(&code[starts[line]..], line as u32 + 1) {
            Err(e) if e.loc.line as usize > line && all.len() < 20 => all.push(e),
            _ => break,
        }
    }
    all
}

/// Keeps absurd input from using up the stack.
const MOST_NESTING: usize = 2000;

/// What stands where a value gets a name: `pair`, or `(key, (first, second))`.
pub enum Names {
    One(Str),
    Parts(Loc, Vec<Names>),
}

/// The name for a value. If it is a tuple that is taken apart, this is one that no program can write, and
/// `first` gets the lines that give its parts their names.
pub fn take_apart(names: Names, whole: Str, first: &mut Body) -> Res<Str> {
    let (loc, parts) = match names { Names::One(name) => return Ok(name), Names::Parts(loc, parts) => (loc, parts) };
    if parts.len() < 2 { return fail(loc, "a tuple has at least two parts, as in `(a, b)`") }
    let mut inner = vec![];
    let names = parts.into_iter().enumerate().map(|(i, part)| take_apart(part, keep(format!("{whole}[{i}]")), &mut inner)).collect::<Res<_>>()?;
    first.push(node(loc, Kind::Let(Let { is_pub: false.into(), names, implicit: false, ann: None, pattern: None, value: node(loc, Kind::Name(whole)) })));
    first.extend(inner);
    Ok(whole)
}

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    pub nesting: usize,
    is_piece: bool,
    /// Where the last declaration stands that ends with its line instead of `end`.
    unclosed: Option<Loc>,
    /// Where the value after `reply` starts. A `with` that stands in no bracket after it belongs to `reply`.
    reply: Option<usize>,
    /// The first part of a message after `!?`, until the rest of the expression is read.
    pub first: Option<N>,
}

impl Token {
    pub fn is(&self, value: &str) -> bool {
        self.kind != Tok::Text && !value.is_empty() && self.value == value
    }

    pub fn is_one(&self, values: &[&str]) -> bool {
        self.kind != Tok::Text && !self.value.is_empty() && values.contains(&self.value)
    }

    fn is_word(&self, word: &str) -> bool {
        self.kind == Tok::Keyword && self.value == word
    }

    pub fn is_name(&self) -> bool {
        matches!(self.kind, Tok::Name | Tok::Type)
    }

    pub fn is_upper(&self) -> bool {
        self.is_name() && is_upper(self.value)
    }

    pub fn describe(&self) -> String {
        match self.kind {
            Tok::End => "end of file".into(),
            Tok::NewLine => "end of line".into(),
            _ => format!("`{}`", self.value),
        }
    }
}

const ASSIGNS: &[&str] = &["=", ":=", "<-"];

impl Parser {
    pub fn new(toks: Vec<Token>, nesting: usize) -> Self {
        Parser { toks, pos: 0, nesting, is_piece: false, unclosed: None, reply: None, first: None }
    }

    // ---- tokens

    pub fn tok(&self) -> Token {
        self.toks[self.pos]
    }

    pub fn prev(&self) -> Option<Token> {
        self.pos.checked_sub(1).map(|i| self.toks[i])
    }

    pub fn peek(&self, n: usize) -> Token {
        self.toks[(self.pos + n).min(self.toks.len() - 1)]
    }

    pub fn next(&mut self) -> Token {
        self.pos += 1;
        self.toks[self.pos - 1]
    }

    pub fn skip(&mut self, n: usize) {
        self.pos += n;
    }

    pub fn at(&self, value: &str) -> bool {
        self.tok().is(value)
    }

    pub fn at_one(&self, values: &[&str]) -> bool {
        self.tok().is_one(values)
    }

    pub fn at_word(&self, word: &str) -> bool {
        self.tok().is_word(word)
    }

    pub fn eat(&mut self, value: &str) -> bool {
        let is = self.at(value);
        self.pos += is as usize;
        is
    }

    pub fn eat_word(&mut self, word: &str) -> bool {
        let is = self.at_word(word);
        self.pos += is as usize;
        is
    }

    pub fn skip_lines(&mut self) {
        while self.tok().kind == Tok::NewLine { self.pos += 1 }
    }

    /// Explains a word from another language if one stands here.
    pub fn fail_at<T>(&self, t: Token, message: impl Into<String>) -> Res<T> {
        for near in self.prev().into_iter().chain([t]) {
            if let Some(hint) = foreign_hint(near.value).filter(|_| near.is_name()) {
                return fail(t.loc, format!("`{}` is not a word in Eciton: {hint}", near.value));
            }
        }
        fail(t.loc, message)
    }

    pub fn fail<T>(&self, message: impl Into<String>) -> Res<T> {
        self.fail_at(self.tok(), message)
    }

    /// What to say about signs that other languages have. The first of two may be read already.
    fn foreign_sign(&self) -> Option<String> {
        let t = self.tok();
        let before = self.prev().filter(|b| b.loc.line == t.loc.line);
        let touch = |a: &Token, b: &Token| a.loc.after(a.value) == b.loc;
        for at in self.pos.saturating_sub(1)..=self.pos {
            let (Some(a), Some(b)) = (self.toks.get(at), self.toks.get(at + 1)) else { continue };
            if !touch(a, b) { continue }
            let is = |x: &str, y: &str| a.is(x) && b.is(y);
            if is("+", "+") || is("-", "-") { return Some(format!("Eciton has no `{0}{0}`: `{0} 1` gives a new number, and `+` joins strings and lists", a.value)) }
            if b.is("=") && a.is_one(&["+", "-", "*", "/", "%"]) { return Some(format!("Eciton has no `{0}=`: values never change, so it is `x = x {0} 1`. A loop that adds up is a function of `lists`, like `lists.sum`", a.value)) }
            if b.is("=") && a.is_one(&["==", "!="]) { return Some(format!("Eciton has no `{0}=`: `{0}` already compares whole values, and only of one type", a.value)) }
            if is("<", ">") { return Some("Eciton has no `<>`: `+` joins strings, and `!=` compares".into()) }
            if is("*", "*") { return Some("Eciton has no `**`: write `n * n`".into()) }
            if a.is("/") && b.is_one(&["/", "*"]) { return Some("comments begin with `#` in Eciton".into()) }
            if a.is_one(&["f", "r"]) && b.kind == Tok::Text { return Some("every string takes values, so it needs no letter before it: `\"hi #{name}\"`".into()) }
            if is("%", "{") { return Some("maps look like `{\"tea\": 3}` in Eciton, without a `%`".into()) }
            if a.is("..") && b.is(".") { return Some("ranges look like `1..3` in Eciton, and the last number belongs to them".into()) }
            if a.is(":") && b.is_name() { return Some(format!("Eciton has no `:{}`: write `Ok(...)`, `Err(...)` or a variant of a type of your own", b.value)) }
            if a.is(".") && b.kind == Tok::Number && at > 0 && touch(&self.toks[at - 1], a) && (self.toks[at - 1].is_name() || self.toks[at - 1].is_one(&[")", "]"])) {
                return Some(format!("the parts of a tuple are counted from 0: write `[{}]`", b.value));
            }
            if a.is(".") && b.kind == Tok::Number { return Some(format!("a number begins with a digit: write `0.{}`", b.value)) }
        }
        if t.is("fn") { return Some("functions without a name look like `n -> n * 2` in Eciton".into()) }
        let before = before?;
        if before.is("?") && self.starts_value() { return Some("Eciton has no `a ? b : c`: write `if a do b else c end`".into()) }
        if t.is_one(&["&", "^"]) || before.is("<") && t.is("<") || before.is(">") && t.is(">") { return Some("Eciton has no signs for single bits. `<<a: 4, b: 4>>` puts parts of bytes together, and takes them apart in a pattern".into()) }
        if t.is("as") { return Some("`as` does not convert in Eciton: write `math.to_float(n)`, `math.to_int(n)` or `strings.from(value)`".into()) }
        if t.is("do") && before.is("cond") { return Some("`cond` is not a word in Eciton: write `if` and `elsif`".into()) }
        if t.is("{") && before.is_upper() { return Some(format!("a struct is built with parentheses: `{}(field: value)`", before.value)) }
        None
    }

    pub fn starts_value(&self) -> bool {
        self.tok().is_name() || matches!(self.tok().kind, Tok::Number | Tok::Text)
    }

    pub fn unexpected<T>(&self) -> Res<T> {
        if let Some(message) = self.foreign_sign().or_else(|| self.keyword_as_name()) { return self.fail(message) }
        if let Some(problem) = self.about_ends() { return problem }
        let t = self.tok();
        if let Some(name) = self.prev().filter(|b| b.kind == Tok::Name && b.loc.line == t.loc.line && self.starts_value()) {
            if name.value == "go" { return self.fail("Eciton has no `go`: `spawn work()` starts a function of its own, or an actor") }
            return self.fail(format!("unexpected {}. A function is called with parentheses, like `{}(...)`", t.describe(), name.value));
        }
        if t.is("=") && !self.prev().is_some_and(|b| b.is("=")) { return self.fail("only one name can stand before a `=`, and what is given to it has no `=` in it") }
        if t.is_one(&["+", "*", "/", "%", "==", "!=", "<=", ">=", "and", "or", "&&", "||", "with"]) && self.prev().is_some_and(|b| b.kind == Tok::NewLine) {
            return self.fail(format!("a line cannot begin with {0}. Write it at the end of the line before, which then goes on here", t.describe()));
        }
        self.fail(format!("unexpected {}", t.describe()))
    }

    pub fn expected<T>(&self, what: &str) -> Res<T> {
        if let Some(message) = self.foreign_sign().or_else(|| self.keyword_as_name()) { return self.fail(message) }
        self.fail(format!("expected {what}, found {}", self.tok().describe()))
    }

    pub fn expect(&mut self, value: &str, why: &str) -> Res<Token> {
        if !self.at(value) { return self.expected(format!("`{value}` {why}").trim_end()) }
        Ok(self.next())
    }

    fn name(&mut self, what: &str) -> Res<Token> {
        if !self.tok().is_name() { return self.expected(what) }
        Ok(self.next())
    }

    /// Goes back if what is read does not fit.
    pub fn attempt<T>(&mut self, read: impl FnOnce(&mut Self) -> Res<Option<T>>) -> Option<T> {
        let (pos, nesting) = (self.pos, self.nesting);
        let out = read(self).ok().flatten();
        if out.is_none() { (self.pos, self.nesting) = (pos, nesting) }
        out
    }

    /// Whether a `with` that comes here is the one of `reply`, and does not change what stands before it.
    pub fn at_end_of_reply(&self) -> bool {
        let Some(start) = self.reply.filter(|_| self.at_word("with")) else { return false };
        let depth = |t: &Token| t.is_one(&["(", "[", "{"]) as i32 - t.is_one(&[")", "]", "}"]) as i32;
        self.toks[start..self.pos].iter().map(depth).sum::<i32>() == 0
    }

    /// `with (count: 1)`, where every part has a name.
    fn changes(&mut self, after: &str) -> Res<Vec<Arg>> {
        let t = self.tok();
        if !self.eat_word("with") { return self.fail(format!("expected `with` after `{after}`, as in `{after} with (count: 1)`")) }
        self.named_changes(t, "the parts of the state that change, like count: 1")
    }

    pub fn nested<T>(&mut self, read: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        self.nesting += 1;
        if self.nesting > MOST_NESTING { return fail(self.tok().loc, "this program is nested too deeply") }
        let out = read(self);
        self.nesting -= 1;
        out
    }

    /// Reads things with commas between them, up to and including what closes them.
    pub fn list<T>(&mut self, close: &str, why: &str, mut read: impl FnMut(&mut Self) -> Res<T>) -> Res<Vec<T>> {
        let mut out = vec![];
        while !self.at(close) {
            out.push(read(self)?);
            if !self.eat(",") { break }
        }
        self.expect(close, why)?;
        Ok(out)
    }

    // ---- blocks

    fn at_block_end(&self) -> bool {
        let t = self.toks[self.pos..].iter().find(|t| t.kind != Tok::NewLine).unwrap();
        t.kind == Tok::End || t.is("}") || t.kind == Tok::Keyword && t.is_one(&["end", "else", "elsif"])
    }

    fn statements(&mut self) -> Res<Body> {
        let mut body = vec![];
        self.skip_lines();
        while !self.at_block_end() {
            let n = self.statement()?;
            // After an `end` another statement can follow at once.
            let has_end = matches!(n.kind, Kind::Fn(_) | Kind::Type(_) | Kind::Server(_) | Kind::Supervisor(_) | Kind::Protocol(_) | Kind::Trait(_) | Kind::Impl(_) | Kind::C(_) | Kind::If(..) | Kind::Match(..)
                | Kind::For { .. } | Kind::While(..) | Kind::Receive(..) | Kind::Test(..));
            self.terminate(has_end && self.unclosed != Some(n.loc))?;
            body.push(n);
        }
        self.skip_lines();
        if self.is_piece && self.nesting == 0 { return Ok(body) }
        join_versions(body, |n| match &n.kind { Kind::Fn(f) => Some(f), _ => None }, |_, f| node(f.loc, Kind::Fn(f)), true)
    }

    fn terminate(&mut self, has_end: bool) -> Res<()> {
        if !self.eat(";") && !has_end && self.tok().kind != Tok::NewLine {
            return if self.at_block_end() { Ok(()) } else { self.unexpected() };
        }
        self.skip_lines();
        Ok(())
    }

    fn open(&mut self) -> Res<Token> {
        if self.at("{") { return self.fail("a block begins with `do` and ends with `end` in Eciton, without braces") }
        if self.at("in") { return self.fail("`in` belongs to `for`. `lists.contains(list, value)` says whether something is in a list, and `maps.has_key(map, key)` in a map") }
        if self.tok().is_name() && self.tok().value == "is" { return self.fail("`is` is not a word in Eciton: `==` compares values") }
        if self.at("->") { return self.fail("the type of the result stands right after the parameters: `fn double(n: Int) Int do`") }
        if self.at("=") { return self.fail("`==` compares two values. A single `=` gives a value its name, on a line of its own") }
        if self.at(":") || self.tok().value == "then" { return self.fail("a block begins with `do` and ends with `end`") }
        self.expect("do", "to open a block")
    }

    fn close(&mut self, opener: Token) -> Res<()> {
        if !self.at("end") && let Some((t, why)) = self.without_end() { return fail(t.loc, no_end(&t, &why)) }
        self.expect("end", &format!("to close the block opened on line {}", opener.loc.line))?;
        Ok(())
    }

    /// If an `end` is missing somewhere, mostly only how far in the lines are says where. This finds the first block
    /// without one before this place, by the token its line begins with, and what shows that.
    fn without_end(&self) -> Option<(Token, String)> {
        let is_end = |t: &Token| t.kind == Tok::Keyword && t.value == "end";
        // Blocks and brackets that are open, each with the first token of its line, and the one to show.
        let (mut open, mut first): (Vec<(bool, Token, Token)>, Option<Token>) = (vec![], None);
        for (i, t) in self.toks.iter().enumerate().take(self.pos + 1) {
            if t.kind == Tok::NewLine { continue }
            let begins = first.is_none_or(|f| f.loc.line != t.loc.line);
            if begins { first = Some(*t) }
            if begins && let Some((_, o, shown)) = open.last().filter(|o| o.0) {
                // Between declarations, the next one is enough.
                let declares = t.loc.col == 1 && t.is_one(&["fn", "pub", "type", "struct", "actor", "supervisor", "impl", "trait", "import"])
                    || t.kind == Tok::Keyword && t.is("on") && o.is("on") && t.loc.col <= o.loc.col;
                if declares { return Some((*shown, format!("as `{}` on line {} begins something new", t.value, t.loc.line))) }
                if t.loc.col < o.loc.col && !self.has_own_end(i, o) { return Some((*shown, "as the lines after it stand further left".into())) }
            }
            if is_end(t) {
                while open.pop().is_some_and(|o| !o.0) {}
            } else if t.is_one(&["(", "[", "{"]) {
                open.push((false, first.unwrap(), *t));
            } else if t.is_one(&[")", "]", "}"]) {
                if let Some((true, _, shown)) = open.last() && open.iter().any(|o| !o.0) { return Some((*shown, format!("as the `{}` on line {} comes before it", t.value, t.loc.line))) }
                if open.last().is_some_and(|o| !o.0) { open.pop(); }
            } else if self.opens_block(i) {
                // In a call the line can begin with much else, so that shows the `do`.
                open.push((true, first.unwrap(), if open.last().is_some_and(|o| !o.0) { *t } else { first.unwrap() }));
            }
        }
        None
    }

    /// Whether a `do` has an `end` of its own. That of an `elsif` belongs to its `if`.
    fn opens_block(&self, i: usize) -> bool {
        let is_keyword = |t: &Token, word: &str| t.kind == Tok::Keyword && t.value == word;
        let head = self.toks[..i].iter().rev().take_while(|t| t.kind != Tok::NewLine && !is_keyword(t, "do") && !is_keyword(t, "end"));
        is_keyword(&self.toks[i], "do") && !self.toks.get(i + 1).is_some_and(|n| n.is(":")) && !head.into_iter().any(|t| is_keyword(t, "elsif"))
    }

    /// Whether an `end` stands right below the beginning of a block after all, so only the lines in it are oddly placed.
    fn has_own_end(&self, from: usize, o: &Token) -> bool {
        let begins = |i: usize| i == 0 || self.toks[i - 1].kind == Tok::NewLine;
        // Another one that begins there has its own.
        let mut there = (from..self.toks.len()).filter(|i| begins(*i)).map(|i| self.toks[i]).filter(|t| t.loc.col == o.loc.col && t.kind != Tok::NewLine);
        there.find(|t| !t.is_one(&["else", "elsif"])).is_some_and(|t| t.kind == Tok::Keyword && t.value == "end")
    }

    /// An `end` that is further in than the block it closes, so another one is left at last.
    fn end_too_many(&self) -> Option<Token> {
        let (mut open, mut first): (Vec<Token>, Option<Token>) = (vec![], None);
        for (i, t) in self.toks.iter().enumerate().take(self.pos + 1).filter(|(_, t)| t.kind != Tok::NewLine) {
            let begins = first.is_none_or(|f| f.loc.line != t.loc.line);
            if begins { first = Some(*t) }
            if t.kind != Tok::Keyword { continue }
            if t.value == "end" && open.pop().is_some_and(|o| begins && t.loc.col > o.loc.col) { return Some(*t) }
            if self.opens_block(i) { open.push(first.unwrap()) }
        }
        None
    }

    /// What an `end` that is missing or too many has to do with a token that cannot stand here.
    fn about_ends<T>(&self) -> Option<Res<T>> {
        let t = self.tok();
        let is_on = t.kind == Tok::Keyword && t.is("on");
        if is_on || t.is_one(&[")", "]", "}"]) {
            if let Some((o, why)) = self.without_end() { return Some(fail(o.loc, no_end(&o, &why))) }
        }
        if (is_on || t.kind == Tok::Keyword && t.is("end")) && let Some(end) = self.end_too_many() {
            return Some(fail(end.loc, "this `end` seems to be one too many, as no block begins above it in this column"));
        }
        None
    }

    /// Whether a keyword stands where only a name makes sense.
    fn keyword_as_name(&self) -> Option<String> {
        let t = self.tok();
        let is_named = t.kind == Tok::Keyword && self.peek(1).is_one(&[":", ",", ")", "=", "->"]) && !t.is_one(&["end", "do", "else", "self", "None", "true", "false"]);
        is_named.then(|| format!("`{}` is a keyword in Eciton, so nothing can have it as its name", t.value))
    }

    pub fn block(&mut self) -> Res<Body> {
        let opener = self.open()?;
        let body = self.statements()?;
        self.close(opener)?;
        Ok(body)
    }

    // ---- statements

    fn statement(&mut self) -> Res<N> {
        let around = self.reply.take();
        let n = self.nested(Self::read_statement);
        self.reply = around;
        n
    }

    fn read_statement(&mut self) -> Res<N> {
        let t = self.tok();
        let made = |kind| Ok(node(t.loc, kind));
        if t.is_name() && self.peek(1).is(":") && self.peek(2).kind == Tok::Keyword && self.peek(2).is_one(&["for", "while", "loop"]) {
            return self.fail("loops in Eciton have no labels");
        }
        if t.is("@") { return self.declaration() }
        if t.kind == Tok::Keyword {
            match t.value {
                "fn" if self.peek(1).is_name() => {
                    let f = self.function(false, t, false)?;
                    return made(Kind::Fn(f));
                }
                "pub" | "extern" | "struct" | "type" | "alias" | "newtype" | "annotation" | "actor" | "supervisor" | "protocol" | "trait" | "impl" => return self.declaration(),
                "return" => {
                    self.next();
                    if self.tok().kind == Tok::NewLine || self.at(";") || self.at_block_end() { return made(Kind::Return(None)) }
                    let mut items = vec![self.expression()?];
                    while self.eat(",") { items.push(self.expression()?) }
                    let value = if items.len() == 1 { items[0] } else { node(t.loc, Kind::Tuple(items)) };
                    return made(Kind::Return(Some(value)));
                }
                "break" | "continue" => {
                    self.next();
                    if self.tok().is_name() && self.tok().loc.line == t.loc.line { return self.fail("loops in Eciton have no labels") }
                    return made(if t.value == "break" { Kind::Break } else { Kind::Continue });
                }
                "loop" => {
                    self.next();
                    let body = self.block()?;
                    return made(Kind::While(node(t.loc, Kind::Bool(true)), body));
                }
                "while" => {
                    self.next();
                    let cond = self.expression()?;
                    let body = self.block()?;
                    return made(Kind::While(cond, body));
                }
                "for" => return self.for_in(),
                "next" => {
                    self.next();
                    if self.tok().is_name() && self.peek(1).is("=") {
                        return self.fail(format!("the next state is said at the end of a handler: write `next with ({}: ...)`, or `reply ... with ({0}: ...)` in a call", self.tok().value));
                    }
                    // Without changes it only says that the reply comes later.
                    let is_all = matches!(self.tok().kind, Tok::NewLine | Tok::End) || self.at(";") || self.at_word("end") || self.at_word("else") || self.at_word("elsif");
                    let changes = if is_all { vec![] } else { self.changes("next")? };
                    return made(Kind::Reply(None, changes));
                }
                "reply" => {
                    self.next();
                    if self.at_word("with") { return self.fail("`reply` needs a value before `with`. Where nobody waits for one, write `next with (...)`") }
                    self.reply = Some(self.pos);
                    let value = self.expression()?;
                    self.reply = None;
                    if !self.at_word("with") {
                        return self.fail_at(t, "`reply` also says how the state changes: `reply value with (count: ...)`. If it stays the same, write the value alone, or `return value`");
                    }
                    let changes = self.changes("reply")?;
                    return made(Kind::Reply(Some(value), changes));
                }
                "delegate" => {
                    self.next();
                    self.reply = Some(self.pos);
                    let value = self.expression()?;
                    self.reply = None;
                    let changes = if self.at_word("with") { self.changes("delegate value")? } else { vec![] };
                    return made(Kind::Delegate(value, changes));
                }
                "defer" => {
                    self.next();
                    let value = self.statement()?;
                    return made(Kind::Defer(value));
                }
                "stop" => {
                    self.next();
                    return made(Kind::Stop);
                }
                "monitor" | "link" => {
                    self.next();
                    let who = self.expression()?;
                    return made(if t.value == "link" { Kind::Link(who) } else { Kind::Monitor(who) });
                }
                "registry" => {
                    self.next();
                    let (name, ann) = self.annotated("a registry name")?;
                    let across = self.at("across");
                    if across {
                        self.next();
                        if !self.eat("nodes") { return self.expected("`nodes`: a registry is for this program, or `across nodes`") }
                    }
                    return made(Kind::Registry(name.value, ann, across));
                }
                "import" => {
                    self.next();
                    let from = self.source()?;
                    return made(Kind::Import(from));
                }
                "test" => {
                    self.next();
                    if self.tok().kind != Tok::Text { return self.fail("a test needs a description in quotes") }
                    let name = self.next().string();
                    let body = self.block()?;
                    return made(Kind::Test(name, body));
                }
                _ => {}
            }
        }
        if self.says("cast") {
            let message = self.said()?;
            let target = self.address()?;
            let delay = self.delay()?;
            return made(Kind::Tell { target, message, delay, gives: false });
        }
        if let Some(n) = self.taken_apart()? { return Ok(n) }
        if let Some(n) = self.typed_let()? { return Ok(n) }
        let target = self.expression()?;
        if self.at_one(ASSIGNS) {
            if !self.at("=") { return self.fail(format!("Eciton assigns with `=`, not `{}`", self.tok().value)) }
            return match target.kind {
                Kind::Name(name) => {
                    self.next();
                    let value = self.expression()?;
                    made(Kind::Let(Let { is_pub: false.into(), names: vec![name], implicit: true, ann: None, pattern: None, value }))
                }
                Kind::Field(..) | Kind::Index(..) => {
                    self.next();
                    let value = self.expression()?;
                    made(Kind::Assign(target, value))
                }
                Kind::Tuple(_) => self.fail_at(t, "a tuple is taken apart without parentheses: `a, b = pair`"),
                Kind::List(..) => self.fail_at(t, "a list can be shorter or longer than this, so `match` takes it apart: `[a, b] -> ...`, and `_ -> ...` for all others"),
                _ => self.fail_at(t, "only names, fields and elements can be assigned to"),
            };
        }
        if self.eat("!") {
            let message = self.expression()?;
            let delay = self.delay()?;
            return made(Kind::Tell { target, message, delay, gives: false });
        }
        Ok(target)
    }

    /// A quoted path, or names with dots.
    fn source(&mut self) -> Res<Str> {
        if self.tok().kind == Tok::Text { return Ok(self.next().string()) }
        let mut from = self.name("a module name or a quoted path")?.value.to_string();
        while self.eat(".") { from = from + "." + self.name("a module name")?.value }
        Ok(keep(from))
    }

    /// `Point(x:, y:) = p`, or `Point(x:, y:) as start = p`
    fn taken_apart(&mut self) -> Res<Option<N>> {
        let t = self.tok();
        let start = if self.at_module() { 2 } else { 0 };
        if !self.peek(start).is_upper() || !self.peek(start + 1).is_one(&["(", "{"]) { return Ok(None) }
        let mut depth = 0;
        let end = self.toks[self.pos + start + 1..].iter().position(|t| {
            if t.is_one(&["(", "[", "{"]) { depth += 1 }
            if t.is_one(&[")", "]", "}"]) { depth -= 1 }
            depth == 0
        });
        let has_value = |n: usize| self.peek(n).is("=") || self.peek(n).is("as") && self.peek(n + 2).is("=");
        // `Ok(n) or Err(n) = result`
        let is_split = |n: usize| self.peek(n).is_one(&["or", "||"]) && {
            let mut depth = 0;
            self.toks[self.pos + n..].iter().take_while(|t| t.kind != Tok::NewLine && t.kind != Tok::End).any(|t| {
                depth += t.is_one(&["(", "[", "{"]) as i32 - t.is_one(&[")", "]", "}"]) as i32;
                depth == 0 && t.is("=")
            })
        };
        if !end.is_some_and(|n| has_value(start + n + 2) || is_split(start + n + 2)) { return Ok(None) }
        let pattern = self.pattern()?;
        named_once([&pattern])?;
        self.expect("=", "after the pattern")?;
        let mut names = vec![];
        pattern.each_name(&mut |name, _| names.push(name));
        let value = self.expression()?;
        Ok(Some(node(t.loc, Kind::Let(Let { is_pub: false.into(), names, implicit: false, ann: None, pattern: Some(pattern), value }))))
    }

    /// `x: Int = 1` or `a, b = f()`
    fn typed_let(&mut self) -> Res<Option<N>> {
        let t = self.tok();
        if !t.is_name() || !self.peek(1).is_one(&[":", ","]) { return Ok(None) }
        let found = self.attempt(|p| {
            let (name, ann) = p.annotated("a name")?;
            let mut names = vec![name.value];
            while p.eat(",") { names.push(p.name("a name")?.value) }
            Ok(p.eat("=").then_some((names, ann)))
        });
        let Some((names, ann)) = found else {
            // A type of another language says best what is wrong here.
            let start = self.pos;
            if self.peek(1).is(":") && let Err(e) = self.annotated("a name") && !e.message.starts_with("expected") { return Err(e) }
            self.pos = start;
            return Ok(None);
        };
        let value = self.expression()?;
        Ok(Some(node(t.loc, Kind::Let(Let { is_pub: false.into(), names, implicit: false, ann, pattern: None, value }))))
    }

    fn for_in(&mut self) -> Res<N> {
        let loc = self.next().loc;
        if self.at("(") && self.peek(2).is("=") { return self.fail("a loop takes one value after the other: `for i in 0..9 do`") }
        if self.at("(") && self.peek(2).is("in") { return self.fail("a loop has no parentheses: `for item in list do`") }
        let (mut item, mut index) = (self.names("a loop variable")?, None);
        if self.eat(",") {
            let Names::One(first) = item else { return self.fail("only the last loop variable is destructured: for i, (a, b) in ...") };
            index = Some(first);
            item = self.names("a second loop variable")?;
            if self.at(",") { return self.fail("a loop has at most two variables, the index and the item. An item that is a tuple is destructured in parentheses: `for (a, b, c) in list do`") }
        }
        if self.at("=") { return self.fail("a loop takes one value after the other: `for i in 0..9 do`") }
        self.expect("in", "after the loop variable")?;
        let over = self.expression()?;
        // `for (a, b) in pairs` is a loop that begins with `a, b = pair`.
        let mut body = vec![];
        let name = take_apart(item, "(item)", &mut body)?;
        body.extend(self.block()?);
        Ok(node(loc, Kind::For { index, name, over, body }))
    }

    /// One name, or several in parentheses for the parts of a tuple.
    pub fn names(&mut self, what: &str) -> Res<Names> {
        let loc = self.tok().loc;
        if !self.eat("(") { return Ok(Names::One(self.name(what)?.value)) }
        self.nested(|p| {
            let mut parts = vec![p.names("a name")?];
            while p.eat(",") { parts.push(p.names("a name")?) }
            p.expect(")", "after the names for a tuple")?;
            Ok(Names::Parts(loc, parts))
        })
    }

    pub fn if_else(&mut self) -> Res<N> {
        self.nested(|p| {
            let loc = p.next().loc;
            let cond = p.expression()?;
            let opener = p.open()?;
            let then = p.statements()?;
            if p.at_word("elsif") {
                let other = p.if_else()?; // which also has the `end`
                return Ok(node(loc, Kind::If(cond, then, Some(vec![other]))));
            }
            let mut other = None;
            if p.eat_word("else") {
                if p.at_word("if") && p.prev().is_some_and(|e| e.loc.line == p.tok().loc.line) {
                    return p.fail("Eciton writes `elsif` instead of `else if`");
                }
                other = Some(p.statements()?);
            }
            p.close(opener)?;
            Ok(node(loc, Kind::If(cond, then, other)))
        })
    }

    pub fn match_on(&mut self) -> Res<N> {
        let loc = self.next().loc;
        let subject = self.expression()?;
        if self.at(",") { return self.fail("`match` looks at one value. Parentheses make one of several: `match (a, b) do`, with branches like `(1, _) -> ...`") }
        let opener = self.open()?;
        let (arms, _) = self.arms(false)?;
        self.close(opener)?;
        if arms.is_empty() { return fail(loc, "`match` needs at least one branch") }
        Ok(node(loc, Kind::Match(subject, arms)))
    }

    pub fn receive(&mut self) -> Res<N> {
        let loc = self.next().loc;
        let opener = self.open()?;
        let (arms, after) = self.arms(true)?;
        self.close(opener)?;
        Ok(node(loc, Kind::Receive(arms, after)))
    }

    fn arms(&mut self, receives: bool) -> Res<(Vec<Arm>, Option<(N, Body)>)> {
        let (mut arms, mut after, mut goes_on) = (vec![], None, None);
        self.skip_lines();
        while !self.at_block_end() {
            let loc = self.tok().loc;
            let limit = if receives && self.eat_word("after") { Some(self.binary(0)?) } else { None };
            let from = self.pos;
            let head = if limit.is_none() { self.head_of_arm().map(Some) } else { self.expect("->", "after the pattern").map(|_| None) };
            let head = match head {
                // A second line of the branch above, where one is all that fits without a `do`.
                Err(_) if goes_on.is_some_and(|col| loc.col > col) && !self.has_arrow(from) => return fail(loc, "a branch with several lines needs a block: `... -> do`, and `end` below its last line"),
                head => head?,
            };
            let is_block = self.at_word("do");
            goes_on = (!is_block).then_some(loc.col);
            let body = if is_block { self.block()? } else { vec![self.statement()?] };
            if let Some((pattern, when)) = head {
                named_once([&pattern])?;
                arms.push(Arm { pattern, when, body });
            } else if after.is_some() {
                return fail(loc, "there is an `after` already");
            } else {
                after = Some((limit.unwrap(), body));
            }
            let separated = self.eat(",") || self.eat(";") || self.tok().kind == Tok::NewLine;
            self.skip_lines();
            if !separated && !is_block && !self.at_block_end() { return self.fail("expected `,` or a new line before the next arm") }
        }
        Ok((arms, after))
    }

    /// What stands in front of the value of a branch.
    fn head_of_arm(&mut self) -> Res<(Pattern, Option<N>)> {
        let head = (self.pattern()?, self.guard()?);
        if self.at("=>") { return self.fail("a branch has `->` between its pattern and its value, and not `=>`") }
        self.no_bar()?;
        self.expect("->", "after the pattern")?;
        Ok(head)
    }

    fn no_bar(&self) -> Res<()> {
        if self.at("|") { self.fail("`or` stands between two patterns: `1 or 2 -> ...`") } else { Ok(()) }
    }

    /// Whether a `->` stands on this line, outside of brackets.
    fn has_arrow(&self, from: usize) -> bool {
        let mut depth = 0;
        self.toks[from..].iter().take_while(|t| t.kind != Tok::NewLine && t.kind != Tok::End).any(|t| {
            depth += t.is_one(&["(", "[", "{"]) as i32 - t.is_one(&[")", "]", "}"]) as i32;
            depth == 0 && t.is("->")
        })
    }

    /// `when n > 0` after a pattern
    fn guard(&mut self) -> Res<Option<N>> {
        if self.at_word("if") { return self.fail("conditions on a pattern start with `when` in Eciton") }
        if !self.eat("when") { return Ok(None) }
        Ok(Some(self.binary(0)?))
    }

    // ---- patterns

    fn pattern(&mut self) -> Res<Pattern> {
        let mut p = self.one_pattern()?;
        if self.at_one(&["or", "||"]) {
            let mut all = vec![p];
            while self.eat("or") || self.eat("||") { all.push(self.one_pattern()?) }
            same_names(&all)?;
            p = Pattern { loc: all[0].loc, kind: PatternKind::Or(all) };
        }
        if !self.eat("as") { return Ok(p) }
        if matches!(p.kind, PatternKind::Any | PatternKind::Bind(_)) {
            return fail(p.loc, "this stands for the whole value already, so one name is enough");
        }
        let t = self.tok();
        if !t.is_name() || t.is_upper() || t.value == "_" { return self.expected("a name for the whole value") }
        self.next();
        Ok(Pattern { loc: p.loc, kind: PatternKind::Whole(Box::new(p), t.value, t.loc) })
    }

    fn one_pattern(&mut self) -> Res<Pattern> {
        let p = self.nested(Self::read_pattern)?;
        if self.at("+") { self.joined(p) } else { Ok(p) }
    }

    /// `"GET " + path`: known text or bytes around one part that is open.
    fn joined(&mut self, first: Pattern) -> Res<Pattern> {
        let (loc, sign) = (first.loc, self.tok().loc);
        let mut parts = vec![first];
        while self.eat("+") { parts.push(self.nested(Self::read_pattern)?) }
        let is_open = |p: &&Pattern| matches!(p.kind, PatternKind::Any | PatternKind::Bind(_));
        let known = |p: &Pattern| match p.kind {
            PatternKind::Text(s) => Some((true, s.as_bytes())),
            PatternKind::Bytes(b) => Some((false, b)),
            _ => None,
        };
        if let Some(odd) = parts.iter().find(|p| !is_open(p) && known(p).is_none()) { return fail(odd.loc, "a pattern joins strings or bytes with one name, like `\"GET \" + path`") }
        let place = parts.iter().position(|p| is_open(&p));
        let Some(place) = place else { return fail(sign, "everything here is known, so write it as one") };
        if let Some(second) = parts.iter().filter(is_open).nth(1) { return fail(second.loc, "only one part can be open, or nobody could say where it ends") }
        let kinds: Vec<bool> = parts.iter().filter_map(known).map(|k| k.0).collect();
        if kinds.iter().any(|k| *k != kinds[0]) { return fail(sign, "this joins a string and bytes, which no value is") }
        let all = |list: &[Pattern]| -> Option<&'static [u8]> { (!list.is_empty()).then(|| list.iter().filter_map(known).flat_map(|k| k.1).copied().collect::<Vec<u8>>().leak() as &[u8]) };
        let (before, after) = (all(&parts[..place]), all(&parts[place + 1..]));
        if before.or(after).is_none() || before.unwrap_or(b"").is_empty() && after.unwrap_or(b"").is_empty() { return fail(sign, "nothing is known here, so the name is enough") }
        Ok(Pattern { loc, kind: PatternKind::Join { is_text: kinds[0], before, part: Box::new(parts.swap_remove(place)), after } })
    }

    /// Whether `<<` stands here.
    pub fn at_packed(&self) -> bool {
        let (a, b) = (self.tok(), self.peek(1));
        a.is("<") && b.is("<") && b.loc == a.loc.after("<")
    }

    /// `<<size: U16, data: Bytes(size) | rest>>`: how bytes are taken apart, and how they are made.
    /// `look` tells a name, `None`, from bytes as they are, `Some`.
    pub fn packed<T>(&mut self, read: fn(&mut Self) -> Res<T>, look: fn(&T) -> Item, taking: bool) -> Res<(Vec<(T, Option<Unit>)>, Option<T>)> {
        let opener = self.tok();
        self.skip(2);
        let (mut parts, mut names, mut bits, mut rest) = (vec![], vec![], 0, None);
        let whole = |bits: u32, loc: Loc| if bits % 8 == 0 { Ok(()) } else { fail(loc, format!("the bits before this make {bits}, and a byte has 8")) };
        self.skip_lines();
        while !self.at(">") {
            if self.at("..") { return self.fail("a list with a rest looks like `[first | rest]` in Eciton") }
            let t = self.tok();
            let item = read(self)?;
            let kind = look(&item);
            let unit = if matches!(kind, Item::Bytes) && !self.at(":") { None } else { Some(self.unit(taking, &names)?) };
            if let Some(Unit::Bits(n)) = unit { bits += n } else { whole(bits, t.loc)? }
            if taking && !match kind {
                Item::Name(_) => true,
                Item::Bytes => unit.is_none(),
                // Rounded as they are, floats are seldom equal to a number that somebody writes.
                Item::Whole if matches!(unit, Some(Unit::Number { name: "F32" | "F64", .. })) => return fail(t.loc, "a float is taken out with a name, and compared after that"),
                Item::Whole => !matches!(unit, Some(Unit::Bytes(_))),
                Item::Other => false,
            } { return fail(t.loc, "a part of bytes is a name, `_`, an integer, or bytes as they are") }
            if let Item::Name(name) = kind { names.push(name) }
            parts.push((item, unit));
            self.skip_lines();
            if self.eat("|") {
                rest = Some(read(self)?);
                self.skip_lines();
                break;
            }
            if !self.eat(",") { break }
            self.skip_lines();
        }
        whole(bits, self.tok().loc)?;
        if !self.at(">") || !self.peek(1).is(">") { return self.expected(&format!("`>>` to close the bytes opened on line {}", opener.loc.line)) }
        self.skip(2);
        if parts.is_empty() { return fail(opener.loc, if rest.is_some() { "nothing is taken off here, so the name is enough" } else { "no bytes at all are `b\"\"`" }) }
        if taking && rest.as_ref().is_some_and(|r| !matches!(look(r), Item::Name(_))) { return fail(opener.loc, "the rest is a name or `_`") }
        Ok((parts, rest))
    }

    /// `: U16`, `: Little(U16)`, `: Bits(4)` or `: Bytes(size)`: how a part is stored.
    fn unit(&mut self, taking: bool, names: &[Str]) -> Res<Unit> {
        self.expect(":", "and how this is stored, like `: U8`")?;
        let t = self.name("how this is stored")?;
        let number = |t: Token| match t.value {
            "U8" | "U16" | "U32" | "U64" | "I8" | "I16" | "I32" | "I64" | "F32" | "F64" => Ok(t.value),
            other => fail(t.loc, format!("`{other}` does not say how many bytes this takes. There are U8 to U64, I8 to I64, F32, F64, Little(U16), Bits(4) and Bytes(4)")),
        };
        let open = |p: &mut Self| p.expect("(", &format!("after `{}`", t.value));
        let close = |p: &mut Self| p.expect(")", &format!("to close `{}`", t.value));
        match t.value {
            "Little" => {
                open(self)?;
                let inner = self.name("a type")?;
                let name = number(inner)?;
                close(self)?;
                if name.ends_with('8') { return fail(t.loc, "a single byte has no order") }
                Ok(Unit::Number { name, little: true })
            }
            "Bits" => {
                open(self)?;
                let n = self.tok();
                let size = if n.kind == Tok::Number { self.next().number().whole() } else { None };
                let Some(size @ 1..=63) = size else { return fail(n.loc, "Bits takes a number from 1 to 63") };
                close(self)?;
                Ok(Unit::Bits(size as u32))
            }
            "Bytes" if !taking => if self.at("(") { self.fail("all of these bytes go in, so `Bytes` is enough") } else { Ok(Unit::Bytes(None)) },
            "Bytes" => {
                if !self.at("(") { return self.fail("say how many, like `Bytes(4)`, or take the rest with `| rest`") }
                self.next();
                let size = self.binary(SUM)?;
                close(self)?;
                is_size(size, names)?;
                Ok(Unit::Bytes(Some(size)))
            }
            _ => Ok(Unit::Number { name: number(t)?, little: false }),
        }
    }

    fn read_pattern(&mut self) -> Res<Pattern> {
        let t = self.tok();
        let made = |kind| Ok(Pattern { loc: t.loc, kind });
        if self.at_packed() {
            let look = |p: &Pattern| match &p.kind {
                PatternKind::Any => Item::Name("_"),
                PatternKind::Bind(name) => Item::Name(name),
                PatternKind::Bytes(_) => Item::Bytes,
                PatternKind::Number(Number::Whole(_)) => Item::Whole,
                _ => Item::Other,
            };
            let (parts, rest) = self.packed(|p| p.nested(Self::read_pattern), look, true)?;
            return made(PatternKind::Packed(parts, rest.map(Box::new)));
        }
        if self.eat("[") {
            let (items, rest) = self.items(Self::pattern)?;
            self.expect("]", "to close the list")?;
            return made(PatternKind::List(items, rest.map(Box::new)));
        }
        if self.eat("(") {
            let mut items = vec![self.pattern()?];
            while self.eat(",") { items.push(self.pattern()?) }
            self.no_bar()?;
            self.expect(")", "to close the pattern")?;
            return if items.len() == 1 { Ok(items.remove(0)) } else { made(PatternKind::Tuple(items)) };
        }
        if t.kind == Tok::Number || self.at("-") && self.peek(1).kind == Tok::Number {
            let negative = self.eat("-");
            let n = self.next().number();
            return made(PatternKind::Number(if negative { n.negative() } else { n }));
        }
        if t.kind == Tok::Html { return self.fail("a page cannot be a pattern. `page.value == \"...\"` compares its text") }
        if t.kind == Tok::Bytes { return made(PatternKind::Bytes(self.next().bytes()?)) }
        if t.kind == Tok::Text {
            self.next();
            if !t.parts()?.is_empty() { return fail(t.loc, "a string in a pattern holds no values. Compare it with `when`") }
            return made(PatternKind::Text(t.string()));
        }
        if self.at_one(&["true", "false"]) { return made(PatternKind::Bool(self.next().value == "true")) }
        let shape = |name| PatternKind::Shape { module: None, name, args: vec![], fields: vec![], open: false };
        if self.eat("None") { return made(shape("None")) }
        if self.eat_word("else") { return made(PatternKind::Any) }
        if !t.is_name() { return self.expected("a pattern") }
        self.next();
        if t.value == "_" { return made(PatternKind::Any) }
        if !t.is_upper() && self.at(".") && self.peek(1).is_name() {
            self.next();
            let shape = self.next();
            if !shape.is_upper() { return fail(shape.loc, "a pattern has the name of a variant after the module") }
            let module = Some((t.value, t.loc));
            if self.eat("(") { return self.shape_pattern(shape, module) }
            return Ok(Pattern { loc: shape.loc, kind: PatternKind::Shape { module, name: shape.value, args: vec![], fields: vec![], open: false } });
        }
        if self.eat("(") { return self.shape_pattern(t, None) }
        made(if t.is_upper() { shape(t.value) } else { PatternKind::Bind(t.value) })
    }

    /// What stands in a list, with `| rest`.
    pub fn items<T>(&mut self, read: fn(&mut Self) -> Res<T>) -> Res<(Vec<T>, Option<T>)> {
        let mut items = vec![];
        while !self.at("]") {
            if self.at("..") { return self.fail("a list with a rest looks like `[first | rest]` in Eciton") }
            items.push(read(self)?);
            if self.eat("|") { return Ok((items, Some(read(self)?))) }
            if !self.eat(",") { break }
        }
        Ok((items, None))
    }

    /// `(first, second)`, `(x: a, y:)` or `(x:, ..)`
    fn shape_pattern(&mut self, name: Token, module: Option<(Str, Loc)>) -> Res<Pattern> {
        let (mut args, mut fields, mut open) = (vec![], vec![], false);
        while !self.at(")") {
            if self.eat("..") {
                open = true;
                break;
            }
            let t = self.tok();
            if t.is_name() && self.peek(1).is(":") {
                self.skip(2);
                let short = self.at_one(&[",", ")"]);
                fields.push((t.value, if short { Pattern { loc: t.loc, kind: PatternKind::Bind(t.value) } } else { self.pattern()? }, t.loc));
            } else {
                args.push(self.pattern()?);
            }
            if !self.eat(",") { break }
        }
        self.no_bar()?;
        self.expect(")", "to close the pattern")?;
        if !args.is_empty() && (open || !fields.is_empty()) { return self.fail(if open { "a pattern with `..` names its parts: write `User(name:, ..)`, or `_` for each part that is left out" } else { "either all parts of a pattern have a name or none" }) }
        Ok(Pattern { loc: name.loc, kind: PatternKind::Shape { module, name: name.value, args, fields, open } })
    }

    // ---- declarations

    fn declaration(&mut self) -> Res<N> {
        let first = self.tok();
        let notes = self.notes()?;
        let t = self.tok();
        let is_pub = self.eat_word("pub");
        if !notes.is_empty() && !self.tok().is_one(&["struct", "type", "newtype"]) {
            return fail(first.loc, "an annotation stands before a type, a variant or a field");
        }
        if self.at_word("fn") && self.peek(1).is_name() {
            let f = self.function(is_pub, t, false)?;
            return Ok(node(t.loc, Kind::Fn(f)));
        }
        if self.eat_word("extern") {
            if self.tok().kind == Tok::Text { return self.c(t, is_pub) }
            if !self.at_word("fn") || !self.peek(1).is_name() { return self.fail("`extern` names a C library and its functions: extern \"libz.so.1\" do ... end") }
            let f = self.function(is_pub, self.tok(), true)?;
            return Ok(node(f.loc, Kind::Extern(f)));
        }
        if is_pub && self.tok().is_name() && self.peek(1).is_one(&["=", ":", ","]) {
            let n = self.statement()?;
            if let Kind::Let(l) = &n.kind { l.is_pub.set(true) }
            return Ok(n);
        }
        let word = self.tok();
        if word.kind != Tok::Keyword || !word.is_one(&["struct", "type", "alias", "newtype", "annotation", "actor", "supervisor", "protocol", "trait", "impl"]) {
            return self.expected("a declaration");
        }
        self.next();
        let name = self.name("a name")?.value;
        match word.value {
            "actor" => return self.actor(t, name, is_pub),
            "supervisor" => return self.supervisor(t, name, is_pub),
            "protocol" => return self.protocol(t, name, is_pub),
            "trait" => return self.trait_of(t, name, is_pub),
            "impl" => return self.impl_of(t, name, is_pub),
            "annotation" => {
                self.unclosed = Some(t.loc);
                let params = if self.at("(") { self.params(false)? } else { vec![] };
                return Ok(node(t.loc, Kind::Annotation(Annotation { name, is_pub, params })));
            }
            _ => {}
        }
        let params = self.type_params()?;
        if word.value != "struct" { self.unclosed = Some(t.loc) }
        let (form, shapes) = match word.value {
            "alias" => {
                self.expect("=", "after the new name")?;
                let to = self.type_expr()?;
                return Ok(node(t.loc, Kind::Alias(Alias { name, is_pub, params, to })));
            }
            "newtype" => {
                self.expect("=", "after the new name")?;
                let ann = Some(self.type_expr()?);
                (TypeForm::New, vec![Shape { loc: t.loc, name, fields: vec![FieldDecl { loc: t.loc, name: "value", ann, default: None, notes: vec![] }], notes: vec![] }])
            }
            "type" => {
                self.expect("=", "after the type name")?;
                self.eat("|");
                let mut shapes = vec![];
                loop {
                    let loc = self.tok().loc;
                    let notes = self.notes()?;
                    let name = self.name("a variant name")?.value;
                    let fields = if self.eat("(") { self.list(")", "to close the fields", Self::field)? } else { vec![] };
                    shapes.push(Shape { loc, name, fields, notes });
                    if !self.eat("|") { break }
                }
                if shapes.len() == 1 && shapes[0].name == name {
                    return fail(t.loc, format!("`{name}` has only one variant: write `struct {name}`"));
                }
                self.unclosed = Some(t.loc); // a default value may have had a block
                (TypeForm::Shapes, shapes)
            }
            _ => {
                let opener = self.open()?;
                let mut fields = vec![];
                self.skip_lines();
                while !self.at_block_end() {
                    if self.at_word("fn") { return self.fail("a struct holds data only. A function that takes it stands on its own") }
                    fields.push(self.field()?);
                    if !self.eat(",") && !self.eat(";") && self.tok().kind != Tok::NewLine && !self.at_block_end() { return self.unexpected() }
                    self.skip_lines();
                }
                self.close(opener)?;
                (TypeForm::Struct, vec![Shape { loc: t.loc, name, fields, notes: vec![] }])
            }
        };
        Ok(node(t.loc, Kind::Type(TypeDecl { form, name, is_pub, params, shapes, notes })))
    }

    /// Behind `extern`: the name of a library, how it is called, and what is used of it.
    fn c(&mut self, t: Token, is_pub: bool) -> Res<N> {
        if is_pub { return fail(t.loc, "the functions of a C library stay in this file. A `pub fn` that calls them can be for others") }
        let library = self.next().string();
        let runs = if self.eat("on") {
            let is_one = self.word_of("which threads call it", &[("one", "one"), ("other", "other")])? == "one";
            self.expect(if is_one { "thread" } else { "threads" }, "as in `on one thread` or `on other threads`")?;
            if is_one { Runs::One } else { Runs::Others }
        } else {
            Runs::Here
        };
        let opener = self.open()?;
        self.skip_lines();
        let (mut types, mut functions) = (vec![], vec![]);
        while !self.at_block_end() {
            let at = self.tok();
            let is_pub = self.eat_word("pub");
            if self.eat_word("type") {
                let name = self.name("a type name")?.value;
                if self.at("=") || self.at("[") { return self.fail("only C knows what is in this type, so it is only a name") }
                types.push(node(at.loc, Kind::Type(TypeDecl { form: TypeForm::C, name, is_pub, params: vec![], shapes: vec![], notes: vec![] })));
            } else if self.at_word("fn") {
                if is_pub { return self.fail_at(at, "the functions of a C library stay in this file. A `pub fn` that calls them can be for others") }
                let mut f = self.function(false, at, true)?;
                f.no_body = true;
                let symbol = if self.eat_word("as") {
                    if self.tok().kind != Tok::Text { return self.fail("the name that a function has in C is a string: `as \"compressBound\"`") }
                    Some(self.next().string())
                } else {
                    None
                };
                if self.at_word("do") || self.at(",") { return self.fail("a function of C has its body in the library") }
                functions.push((f, symbol));
            } else {
                return self.fail(format!("a C library has `fn` and `type`, found {}", at.describe()));
            }
            self.terminate(false)?;
        }
        self.close(opener)?;
        if functions.is_empty() { return fail(t.loc, format!("nothing of `{library}` is used here: this lists no functions")) }
        Ok(node(t.loc, Kind::C(C { library, runs, types, functions })))
    }

    /// `@json.Name("userName")`, as many as there are.
    fn notes(&mut self) -> Res<Vec<Note>> {
        let mut out = vec![];
        while self.at("@") {
            let loc = self.next().loc;
            let mut name = self.name("the name of an annotation")?;
            let mut module = None;
            if self.eat(".") {
                module = Some(name.value);
                name = self.name("the name of an annotation")?;
            }
            let args = if self.eat("(") { self.list(")", "to close the annotation", Self::expression)? } else { vec![] };
            out.push(Note { loc, module, name: name.value, args });
            self.skip_lines();
        }
        Ok(out)
    }

    /// `x: Int = 0`
    fn field(&mut self) -> Res<FieldDecl> {
        let loc = self.tok().loc;
        let notes = self.notes()?;
        let t = self.tok();
        if self.eat_word("pub") { return self.fail_at(t, "fields in Eciton have no visibility of their own") }
        let (name, ann) = self.annotated("a field name")?;
        let mut default = None;
        if self.at_one(ASSIGNS) {
            self.expect("=", "before the default value")?;
            default = Some(self.expression()?);
        }
        Ok(FieldDecl { loc, name: name.value, ann, default, notes })
    }

    fn actor(&mut self, t: Token, name: Str, is_pub: bool) -> Res<N> {
        let params = if self.at("(") { self.params(false)? } else { vec![] };
        let opener = self.open()?;
        self.skip_lines();
        let (mut state, mut handlers) = (vec![], vec![]);
        while !self.at_block_end() {
            let at = self.tok();
            if at.kind != Tok::Keyword || !at.is_one(&["state", "on"]) {
                self.not_said()?;
                return self.fail(format!("an actor holds `state` and `on` handlers, found {}", at.describe()));
            }
            self.next();
            if at.value == "state" {
                let (name, ann) = self.annotated("a state name")?;
                self.expect("=", "after the state name")?;
                let value = self.expression()?;
                state.push(StateVar { loc: at.loc, name: name.value, ann, value });
                self.terminate(false)?;
                continue;
            }
            let message = self.name("a message name")?;
            if !message.is_upper() { return self.fail_at(message, "message names start with a capital letter") }
            let type_params = self.type_params()?;
            let params = if self.at("(") { self.params(true)? } else { vec![] };
            let ret = self.return_type()?;
            let from = self.from()?;
            let f = Fn { loc: at.loc, name: message.value, is_pub: false, type_params, params, ret, from, when: None, body: vec![], no_body: false };
            let f = self.body(f)?;
            self.terminate(self.unclosed != Some(at.loc))?;
            handlers.push(Handler { f });
        }
        self.close(opener)?;
        let handlers = join_versions(handlers, |h| Some(&h.f), |_, f| Handler { f }, true)?;
        Ok(node(t.loc, Kind::Server(Server { name, is_pub, params, state, handlers })))
    }

    /// Stops where a message is declared with a word of those who send it.
    fn not_said(&self) -> Res<()> {
        if !self.says("call") && !self.says("cast") { return Ok(()) }
        self.fail(format!("a message is declared with `on {}`. Whoever sends it picks `call`, to wait for the reply, or `cast`", self.peek(1).value))
    }

    fn protocol(&mut self, t: Token, name: Str, is_pub: bool) -> Res<N> {
        let opener = self.open()?;
        self.skip_lines();
        let mut messages = vec![];
        while !self.at_block_end() {
            let at = self.tok();
            if at.kind != Tok::Keyword || !at.is("on") {
                self.not_said()?;
                return self.fail(format!("a protocol lists messages with `on`, found {}", at.describe()));
            }
            self.next();
            let message = self.name("a message name")?;
            if !message.is_upper() { return self.fail_at(message, "message names start with a capital letter") }
            let type_params = self.type_params()?;
            let params = if self.at("(") { self.params(false)? } else { vec![] };
            let ret = self.return_type()?;
            if self.at_from() { return self.fail("a protocol only names its messages. Who answers later says so in the actor") }
            if self.at_word("do") || self.at(",") { return self.fail("a protocol only names its messages. What happens stands in the actor") }
            let f = Fn { loc: at.loc, name: message.value, is_pub: false, type_params, params, ret, from: None, when: None, body: vec![], no_body: true };
            self.terminate(false)?;
            messages.push(Handler { f });
        }
        self.close(opener)?;
        Ok(node(t.loc, Kind::Protocol(Protocol { name, is_pub, messages })))
    }

    fn trait_of(&mut self, t: Token, name: Str, is_pub: bool) -> Res<N> {
        if self.at("[") { return self.fail("a trait has no type parameters: `Self` is the only open type in it") }
        let opener = self.open()?;
        self.skip_lines();
        let mut functions = vec![];
        while !self.at_block_end() {
            let at = self.tok();
            if !self.at_word("fn") { return self.fail(format!("a trait lists functions without their bodies, found {}", at.describe())) }
            let mut f = self.function(false, at, true)?;
            if self.at_word("do") || self.at(",") { return self.fail("a trait only lists its functions. What they do stands in an impl") }
            f.no_body = true;
            self.terminate(false)?;
            functions.push(f);
        }
        self.close(opener)?;
        if functions.is_empty() { return fail(t.loc, format!("`{name}` lists no functions")) }
        Ok(node(t.loc, Kind::Trait(Trait { name, is_pub, functions })))
    }

    fn impl_of(&mut self, t: Token, of: Str, is_pub: bool) -> Res<N> {
        if is_pub { return fail(t.loc, "an impl can be used wherever its trait and its type can, so it does not say who sees it") }
        if !self.eat_word("for") {
            return self.fail(format!("a function of one type stands on its own in Eciton. An impl belongs to a trait: `impl Trait for {of}`"));
        }
        let target = self.name("a type name")?.value;
        let params = self.type_params()?;
        let opener = self.open()?;
        self.skip_lines();
        let mut functions = vec![];
        while !self.at_block_end() {
            let at = self.tok();
            if !self.at_word("fn") { return self.fail(format!("an impl only has the functions of its trait, found {}", at.describe())) }
            let f = self.function(false, at, false)?;
            self.terminate(self.unclosed != Some(f.loc))?;
            functions.push(f);
        }
        self.close(opener)?;
        let functions = join_versions(functions, |f| Some(f), |_, f| f, false)?;
        Ok(node(t.loc, Kind::Impl(Impl { of, target, params, functions })))
    }

    fn supervisor(&mut self, t: Token, name: Str, is_pub: bool) -> Res<N> {
        let params = if self.at("(") { self.params(false)? } else { vec![] };
        let mut n = Supervisor { name, is_pub, params, strategy: "one", limit: None, children: vec![] };
        let opener = self.open()?;
        self.skip_lines();
        while !self.at_block_end() {
            let at = self.tok();
            if !at.is_one(&["child", "restart", "limit"]) {
                return self.fail(format!("a supervisor holds `restart`, `limit` and `child`, found {}", at.describe()));
            }
            self.next();
            match at.value {
                "restart" => n.strategy = self.word_of("a strategy", &[("one", "one"), ("all", "all"), ("rest", "rest")])?,
                "limit" => {
                    let count = self.whole_number()?;
                    self.expect("per", "between the number of restarts and the milliseconds")?;
                    n.limit = Some((count, self.whole_number()?));
                }
                _ => n.children.push(self.child(at)?),
            }
            self.terminate(false)?;
        }
        self.close(opener)?;
        Ok(node(t.loc, Kind::Supervisor(n)))
    }

    fn child(&mut self, at: Token) -> Res<Child> {
        let value = self.unary()?;
        // One of another module has that in front.
        let is_call = match &value.kind { Kind::Call(..) => true, Kind::MethodCall(_, name, _) => is_upper(name), _ => false };
        if !is_call { return self.fail_at(at, "`child` needs a call, like child Worker()") }
        let address = if self.eat("as") { Some(self.binary(0)?) } else { None };
        let mut restart = Restart::Always;
        if self.tok().is_name() && self.tok().loc.line == at.loc.line {
            let words = [("always", Restart::Always), ("on_crash", Restart::OnCrash), ("never", Restart::Never)];
            restart = self.word_of("when to restart", &words)?;
        }
        Ok(Child { loc: at.loc, value, address, restart })
    }

    /// One word out of a few.
    fn word_of<T: Copy>(&mut self, what: &str, options: &[(&str, T)]) -> Res<T> {
        let plain = |s: &str| s.replace('_', "").to_lowercase();
        let own = plain(self.tok().value);
        if let Some((_, means)) = options.iter().find(|o| plain(o.0) == own) {
            self.next();
            return Ok(*means);
        }
        self.expected(&format!("{what} ({})", options.iter().map(|o| o.0).collect::<Vec<_>>().join(", ")))
    }

    fn whole_number(&mut self) -> Res<i64> {
        if self.tok().kind == Tok::Number {
            if let Some(n) = self.tok().number().whole().and_then(|n| i64::try_from(n).ok()) {
                self.next();
                return Ok(n);
            }
        }
        self.expected("an integer")
    }

    fn function(&mut self, is_pub: bool, at: Token, signature: bool) -> Res<Fn> {
        self.expect("fn", "")?;
        let name = self.name("a function name")?.value;
        let type_params = self.type_params()?;
        let params = self.params(!signature)?;
        let ret = self.return_type()?;
        let f = Fn { loc: at.loc, name, is_pub, type_params, params, ret, from: None, when: None, body: vec![], no_body: false };
        if signature { Ok(f) } else { self.body(f) }
    }

    /// Reads the condition of a version, and then a block, `, do: value` or nothing at
    /// all for a line that only holds types.
    fn body(&mut self, mut f: Fn) -> Res<Fn> {
        f.when = self.guard()?;
        if self.at(",") && self.peek(1).is("do") {
            self.skip(2);
            self.expect(":", "after `do`")?;
            self.skip_lines();
            f.body = vec![self.statement()?];
            self.unclosed = Some(f.loc);
        } else if self.at("=>") || self.at_one(ASSIGNS) {
            return self.fail("functions in Eciton fit on one line as `fn double(n), do: n * 2`");
        } else if matches!(self.tok().kind, Tok::NewLine | Tok::End) || self.at(";") {
            f.no_body = true;
            self.unclosed = Some(f.loc);
        } else {
            f.body = self.block()?;
        }
        Ok(f)
    }

    fn params(&mut self, patterns: bool) -> Res<Vec<Param>> {
        self.expect("(", "before the parameters")?;
        self.list(")", "to close the parameters", |p| {
            let t = p.tok();
            if p.at("..") { return p.fail("`...` stands for any number of values, and Eciton cannot hand those to C: they can go another way than others. Take a function without it, or write a small one in C around it") }
            if p.eat_word("self") { return Ok(Param { loc: None, name: "self", ann: None, pattern: None }) }
            if patterns && (!t.is_name() || t.is_upper() || p.peek(1).is_one(&["+", "or", "||", "as"])) {
                let pattern = Some(p.pattern()?);
                if p.at(":") { return p.fail("types go in a line of their own above the clauses, with a name for every parameter") }
                return Ok(Param { loc: Some(t.loc), name: "", ann: None, pattern });
            }
            let (name, ann) = p.annotated("a parameter name")?;
            if p.at_one(ASSIGNS) { return p.fail("parameters in Eciton have no default values") }
            Ok(Param { loc: Some(t.loc), name: name.value, ann, pattern: None })
        })
    }

    // ---- types

    /// A name with an optional type.
    fn annotated(&mut self, what: &str) -> Res<(Token, Option<Type>)> {
        let name = self.name(what)?;
        let ann = if self.eat(":") { Some(self.type_expr()?) } else { None };
        Ok((name, ann))
    }

    fn type_expr(&mut self) -> Res<Type> {
        self.nested(|p| {
            let loc = p.tok().loc;
            if p.eat_word("fn") {
                p.expect("(", "before the parameter types")?;
                let mut args = p.list(")", "to close the parameter types", Self::type_expr)?;
                args.push(p.return_type()?.unwrap_or(Type { loc, module: None, name: "Void", args: vec![] }));
                return Ok(Type { loc, module: None, name: "Function", args });
            }
            if p.eat("(") {
                let args = p.types(")", "")?;
                if p.at("->") { return p.fail("the type of a function is written as `fn(Int) String`") }
                return Ok(Type { loc, module: None, name: "Tuple", args });
            }
            let mut module = None;
            if p.at_module() {
                let t = p.next();
                p.next();
                module = Some((t.value, t.loc));
            }
            let loc = p.tok().loc;
            if !p.tok().is_upper() {
                if let Some(ours) = foreign_type(p.tok().value).filter(|_| p.tok().is_name()) { return p.fail(format!("types begin with a capital letter: write `{ours}`")) }
                if p.at("[") { return p.fail("a type of lists is written as `List[Int]`") }
                return p.fail(format!("expected a type, found {}", p.tok().describe()));
            }
            let name = p.next().value;
            if p.at("<") { return p.fail(format!("what a type holds stands in brackets: `{name}[...]`")) }
            if p.at("?") { return p.fail(format!("a value that can be missing is an `Option[{name}]`")) }
            if p.at("[") && p.peek(1).is("]") { return p.fail(format!("a list of these is a `List[{name}]`")) }
            let args = if p.eat("[") { p.types("]", "to close the type arguments")? } else { vec![] };
            Ok(Type { loc, module, name, args })
        })
    }

    fn types(&mut self, close: &str, why: &str) -> Res<Vec<Type>> {
        let mut types = vec![self.type_expr()?];
        while self.eat(",") { types.push(self.type_expr()?) }
        self.expect(close, why)?;
        Ok(types)
    }

    /// `[T, U: Ord + Num]` after a name that is being declared
    fn type_params(&mut self) -> Res<Vec<TypeParam>> {
        let mut params = vec![];
        if !self.eat("[") { return Ok(params) }
        loop {
            let name = self.name("a type parameter")?;
            if !name.is_upper() { return self.fail_at(name, "type parameters start with a capital letter") }
            let mut bounds = vec![];
            if self.eat(":") {
                loop {
                    let t = self.name("what the type has to do, like Ord")?;
                    bounds.push((t.value, t.loc));
                    if !self.eat("+") { break }
                }
            }
            params.push(TypeParam { name: name.value, bounds });
            if !self.eat(",") { break }
        }
        self.expect("]", "to close the type parameters")?;
        Ok(params)
    }

    /// Whether `users.` stands here, in front of a type.
    fn at_module(&self) -> bool {
        self.tok().is_name() && !self.tok().is_upper() && self.peek(1).is(".") && self.peek(2).is_name()
    }

    /// `from` is a word only here, so it stays free as a name.
    fn at_from(&self) -> bool {
        self.tok().is_name() && self.tok().is("from") && self.peek(1).kind != Tok::NewLine
    }

    /// `from caller`, after the reply of a message.
    fn from(&mut self) -> Res<Option<(Str, Loc)>> {
        if !self.at_from() { return Ok(None) }
        self.next();
        let name = self.tok();
        if !name.is_name() || name.is_upper() { return fail(name.loc, format!("`from` names whoever waits for the reply, as in `from caller`, found {}", name.describe())) }
        self.next();
        Ok(Some((name.value, name.loc)))
    }

    fn return_type(&mut self) -> Res<Option<Type>> {
        if self.tok().is_upper() || self.at_module() || self.at("(") || self.at_word("fn") { Ok(Some(self.type_expr()?)) } else { Ok(None) }
    }
}

/// What a part of some bytes is, as far as its place in there matters.
pub enum Item {
    Name(Str),
    Bytes,
    Whole,
    Other,
}

/// A size is worked out while a pattern is tried, so there is little that it can be.
fn is_size(n: N, names: &[Str]) -> Res<()> {
    match &n.kind {
        Kind::Number(Number::Whole(_)) => Ok(()),
        Kind::Name(name) if names.contains(name) => Ok(()),
        Kind::Name(name) => fail(n.loc, format!("`{name}` is no part that stands before this one")),
        Kind::Binary("+" | "-" | "*", a, b) => is_size(a, names).and_then(|_| is_size(b, names)),
        _ => fail(n.loc, "a size is made of integers and parts that stand before it, with `+`, `-` and `*`"),
    }
}

fn no_end(first: &Token, why: &str) -> String {
    let what = if first.kind == Tok::Keyword { format!("`{}`", first.value) } else { "block".into() };
    format!("this {what} seems to have no `end`, {why}")
}

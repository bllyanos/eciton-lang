//! Regular expressions. A pattern becomes a small program, and all ways through it are walked
//! at the same time, character by character (after Ken Thompson and Rob Pike). So a search takes
//! time in proportion to the text, whatever the pattern: nobody can stop a server with one.
//! What cannot be done that way, like `\1` and `(?=...)`, does not exist here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const MOST_STEPS: usize = 20_000;
const DEEPEST: usize = 100;
const MOST_TIMES: u32 = 1000;

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Range(char, char),
    Digit(bool), // or everything else
    Word(bool),
    Space(bool),
    Kind(char, bool), // of `\p`: L, U for Lu, l for Ll, N
}

#[derive(Clone, Debug)]
struct Class {
    items: Vec<Item>,
    is_not: bool,
    folds: bool,
}

#[derive(Clone, Debug)]
enum Node {
    Empty,
    One(char, bool), // the flag: capitals do not matter
    Any(bool),       // also the end of a line
    Of(Class),
    Look(Look),
    All(Vec<Node>),
    Either(Vec<Node>),
    Times(Box<Node>, u32, Option<u32>, bool), // as many as possible
    Group(usize, Box<Node>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Look { Start, End, LineStart, LineEnd, Edge, NoEdge }

#[derive(Clone)]
enum Step {
    One(char),
    Folded(char),
    Any(bool),
    Of(Class),
    Look(Look),
    Split(usize, usize), // the first is better
    Go(usize),
    Save(usize),
    Done,
}

#[derive(Clone)]
pub struct Regex {
    /// As it was written.
    pub source: String,
    steps: Vec<Step>,
    /// The groups, the whole first, with their names.
    pub groups: Vec<Option<String>>,
    start: String, // every match begins with it
}

/// What is wrong with a pattern, and at which character, from 1.
pub type Mistake = (usize, String);

fn fold(c: char) -> char {
    let mut all = c.to_lowercase();
    match (all.next(), all.next()) { (Some(l), None) => l, _ => c }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl Item {
    fn has(&self, c: char) -> bool {
        match *self {
            Item::Range(a, b) => (a..=b).contains(&c),
            Item::Digit(yes) => c.is_ascii_digit() == yes,
            Item::Word(yes) => is_word(c) == yes,
            Item::Space(yes) => c.is_whitespace() == yes,
            Item::Kind(kind, yes) => yes == match kind {
                'L' => c.is_alphabetic(),
                'U' => c.is_uppercase(),
                'l' => c.is_lowercase(),
                _ => c.is_numeric(),
            },
        }
    }
}

impl Class {
    fn has(&self, c: char) -> bool {
        let has = |c| self.items.iter().any(|i| i.has(c));
        let found = has(c) || self.folds && (has(fold(c)) || { let mut up = c.to_uppercase(); up.len() == 1 && has(up.next().unwrap()) });
        found != self.is_not
    }
}

struct Parser {
    all: Vec<char>,
    at: usize,
    groups: Vec<Option<String>>,
    folds: bool,
    lines: bool, // `^` and `$` mean those of a line
    dots: bool,  // `.` is also the end of a line
}

type Res<T> = Result<T, Mistake>;

impl Parser {
    fn peek(&self) -> Option<char> {
        self.all.get(self.at).copied()
    }

    fn take(&mut self, c: char) -> bool {
        let is_there = self.peek() == Some(c);
        self.at += is_there as usize;
        is_there
    }

    fn fail<T>(&self, at: usize, why: impl Into<String>) -> Res<T> {
        Err((at + 1, why.into()))
    }

    fn either(&mut self, depth: usize) -> Res<Node> {
        if depth > DEEPEST { return self.fail(self.at, "the groups are too deep") }
        let before = (self.folds, self.lines, self.dots);
        let mut all = vec![self.row(depth)?];
        while self.take('|') { all.push(self.row(depth)?) }
        (self.folds, self.lines, self.dots) = before;
        Ok(if all.len() == 1 { all.pop().unwrap() } else { Node::Either(all) })
    }

    fn row(&mut self, depth: usize) -> Res<Node> {
        let mut all = vec![];
        while let Some(c) = self.peek() {
            if matches!(c, '|' | ')') { break }
            let start = self.at;
            let one = self.one(depth)?;
            let (least, most) = match self.peek() {
                Some('*') => (0, None),
                Some('+') => (1, None),
                Some('?') => (0, Some(1)),
                Some('{') => match self.times()? {
                    Some(times) => times,
                    None => { all.push(one); continue }
                },
                _ => { all.push(one); continue }
            };
            self.at += 1;
            if matches!(one, Node::Empty | Node::Look(_)) { return self.fail(start, "there is nothing here to repeat") }
            let is_greedy = !self.take('?');
            if let Some(c @ ('*' | '+' | '?')) = self.peek() { return self.fail(self.at, format!("a second `{c}` makes no sense here")) }
            all.push(Node::Times(one.into(), least, most, is_greedy));
        }
        Ok(match all.len() { 0 => Node::Empty, 1 => all.pop().unwrap(), _ => Node::All(all) })
    }

    /// `{2}`, `{2,}` or `{2,5}`, up to its last character. None if it is only a bracket.
    fn times(&mut self) -> Res<Option<(u32, Option<u32>)>> {
        let start = self.at;
        let Some(end) = self.all[start..].iter().position(|c| *c == '}').map(|n| start + n) else { return Ok(None) };
        let inside: String = self.all[start + 1..end].iter().collect();
        let (least, most) = inside.split_once(',').unwrap_or((&inside, &inside));
        let is_number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !is_number(least) || !most.is_empty() && !is_number(most) { return Ok(None) }
        let number = |s: &str| s.parse::<u32>().ok().filter(|n| *n <= MOST_TIMES);
        let Some(low) = number(least) else { return self.fail(start, format!("at most {MOST_TIMES} times can be asked for")) };
        let high = if most.is_empty() { None } else { Some(match number(most) { Some(n) => n, None => return self.fail(start, format!("at most {MOST_TIMES} times can be asked for")) }) };
        if high.is_some_and(|h| h < low) { return self.fail(start, format!("there is no number from {low} to {}", high.unwrap())) }
        self.at = end;
        Ok(Some((low, high)))
    }

    fn one(&mut self, depth: usize) -> Res<Node> {
        let start = self.at;
        let c = self.peek().unwrap();
        self.at += 1;
        Ok(match c {
            '.' => Node::Any(self.dots),
            '^' => Node::Look(if self.lines { Look::LineStart } else { Look::Start }),
            '$' => Node::Look(if self.lines { Look::LineEnd } else { Look::End }),
            '[' => Node::Of(self.class(start)?),
            '(' => self.group(start, depth)?,
            '*' | '+' | '?' => return self.fail(start, "there is nothing here to repeat"),
            '\\' => match self.peek() {
                Some('b') => { self.at += 1; Node::Look(Look::Edge) }
                Some('B') => { self.at += 1; Node::Look(Look::NoEdge) }
                Some('A') => { self.at += 1; Node::Look(Look::Start) }
                Some('z') => { self.at += 1; Node::Look(Look::End) }
                Some('1'..='9') => return self.fail(start, "a pattern cannot look back at what a group found"),
                _ => match self.escaped(start)? {
                    Item::Range(c, _) => Node::One(c, self.folds),
                    item => Node::Of(Class { items: vec![item], is_not: false, folds: false }),
                },
            },
            c => Node::One(c, self.folds),
        })
    }

    fn group(&mut self, start: usize, depth: usize) -> Res<Node> {
        let before = (self.folds, self.lines, self.dots);
        let mut number = None;
        if self.take('?') {
            let is_p = self.take('P');
            if self.take('<') {
                if matches!(self.peek(), Some('=' | '!')) { return self.fail(start, "a pattern cannot look around, only at what it takes") }
                let from = self.at;
                while self.peek().is_some_and(is_word) { self.at += 1 }
                let name: String = self.all[from..self.at].iter().collect();
                if !self.take('>') || name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) { return self.fail(from, "a group is named like `(?<year>...)`") }
                if self.groups.iter().flatten().any(|n| *n == name) { return self.fail(from, format!("there are two groups with the name `{name}`")) }
                number = Some(self.groups.len());
                self.groups.push(Some(name));
            } else if is_p {
                return self.fail(start, "a group is named like `(?<year>...)`");
            } else if matches!(self.peek(), Some('=' | '!')) {
                return self.fail(start, "a pattern cannot look around, only at what it takes");
            } else {
                let mut is_on = true;
                loop {
                    let at = self.at;
                    let Some(c) = self.peek() else { return self.fail(start, "this group has no `)`") };
                    self.at += 1;
                    match c {
                        'i' => self.folds = is_on,
                        'm' => self.lines = is_on,
                        's' => self.dots = is_on,
                        '-' if is_on => is_on = false,
                        ':' => break,
                        // For the rest of the group around it.
                        ')' if at > start + 2 => return Ok(Node::Empty),
                        _ => return self.fail(at, "after `(?` there can be `:`, a name in `<>`, or the letters i, m and s"),
                    }
                }
            }
        } else {
            number = Some(self.groups.len());
            self.groups.push(None);
        }
        let inside = self.either(depth + 1)?;
        if !self.take(')') { return self.fail(start, "this group has no `)`") }
        (self.folds, self.lines, self.dots) = before;
        Ok(match number { Some(n) => Node::Group(n, inside.into()), None => inside })
    }

    /// What stands behind a `\`. A single character is a range of one.
    fn escaped(&mut self, start: usize) -> Res<Item> {
        let Some(c) = self.peek() else { return self.fail(start, "after a `\\` there has to be something. The character itself is `\\\\`") };
        self.at += 1;
        let one = |c| Ok(Item::Range(c, c));
        match c {
            'd' | 'D' => Ok(Item::Digit(c == 'd')),
            'w' | 'W' => Ok(Item::Word(c == 'w')),
            's' | 'S' => Ok(Item::Space(c == 's')),
            'n' => one('\n'),
            'r' => one('\r'),
            't' => one('\t'),
            '0' => one('\0'),
            'p' | 'P' => {
                let rest: String = self.all[self.at..].iter().take(4).collect();
                for (name, kind) in [("{L}", 'L'), ("{Lu}", 'U'), ("{Ll}", 'l'), ("{N}", 'N')] {
                    if rest.starts_with(name) {
                        self.at += name.len();
                        return Ok(Item::Kind(kind, c == 'p'));
                    }
                }
                self.fail(start, "there is \\p{L} for letters, \\p{Lu} for capitals, \\p{Ll} for small letters and \\p{N} for numbers")
            }
            'x' | 'u' => {
                let digits: String = if self.take('{') {
                    let digits = self.all[self.at..].iter().take_while(|c| **c != '}').collect::<String>();
                    self.at += digits.chars().count();
                    if self.take('}') { digits } else { String::new() }
                } else {
                    let n = if c == 'x' { 2 } else { 4 };
                    let digits = self.all[self.at..].iter().take(n).collect::<String>();
                    self.at += n;
                    if digits.chars().count() < n { String::new() } else { digits }
                };
                let found = Some(&digits).filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|d| u32::from_str_radix(d, 16).ok()).and_then(char::from_u32);
                match found { Some(c) => one(c), None => self.fail(start, format!("`\\{c}` needs the number of a character, like \\x41 or \\u{{1f600}}")) }
            }
            c if c.is_ascii_alphanumeric() => self.fail(start, format!("`\\{c}` means nothing")),
            c => one(c),
        }
    }

    /// What stands behind a `[`.
    fn class(&mut self, start: usize) -> Res<Class> {
        let is_not = self.take('^');
        let mut items = vec![];
        let first = self.at;
        loop {
            let at = self.at;
            let Some(c) = self.peek() else { return self.fail(start, "this `[` has no `]`") };
            self.at += 1;
            let item = match c {
                ']' if at > first => return Ok(Class { items, is_not, folds: self.folds }),
                '[' if self.peek() == Some(':') => return self.fail(at, "classes like `[:alpha:]` do not exist here. Letters are \\p{L}"),
                '\\' => self.escaped(at)?,
                c => Item::Range(c, c),
            };
            let Item::Range(from, _) = item else { items.push(item); continue };
            // A `-` at the end is only that.
            if self.peek() != Some('-') || self.all.get(self.at + 1).is_none_or(|c| *c == ']') { items.push(item); continue }
            self.at += 1;
            let at = self.at;
            let c = self.peek().unwrap();
            self.at += 1;
            let to = if c == '\\' { self.escaped(at)? } else { Item::Range(c, c) };
            let Item::Range(to, _) = to else { return self.fail(at, "a range goes from one character to another") };
            if to < from { return self.fail(at, format!("there is nothing from `{from}` to `{to}`")) }
            items.push(Item::Range(from, to));
        }
    }
}

struct Maker {
    steps: Vec<Step>,
    /// Also those parts that make no step, as they can be repeated too.
    parts: usize,
}

impl Maker {
    fn add(&mut self, node: &Node) -> Result<(), String> {
        self.parts += 1;
        if self.steps.len() > MOST_STEPS || self.parts > 10 * MOST_STEPS { return Err("this pattern is too large".into()) }
        match node {
            Node::Empty => {}
            Node::One(c, folds) => self.steps.push(if *folds { Step::Folded(fold(*c)) } else { Step::One(*c) }),
            Node::Any(all) => self.steps.push(Step::Any(*all)),
            Node::Of(class) => self.steps.push(Step::Of(class.clone())),
            Node::Look(look) => self.steps.push(Step::Look(*look)),
            Node::All(all) => for n in all { self.add(n)? },
            Node::Either(all) => {
                let mut ends = vec![];
                for (i, n) in all.iter().enumerate() {
                    if i + 1 == all.len() { self.add(n)?; break }
                    let split = self.steps.len();
                    self.steps.push(Step::Split(split + 1, 0));
                    self.add(n)?;
                    ends.push(self.steps.len());
                    self.steps.push(Step::Go(0));
                    self.steps[split] = Step::Split(split + 1, self.steps.len());
                }
                for e in ends { self.steps[e] = Step::Go(self.steps.len()) }
            }
            Node::Group(n, inside) => {
                self.steps.push(Step::Save(n * 2));
                self.add(inside)?;
                self.steps.push(Step::Save(n * 2 + 1));
            }
            Node::Times(inside, least, most, is_greedy) => {
                let split = |go: usize, on: usize| if *is_greedy { Step::Split(go, on) } else { Step::Split(on, go) };
                let Some(most) = most else {
                    // Asks after each time whether there is another one, so a time that takes nothing is the last.
                    for _ in 1..*least { self.add(inside)? }
                    let at = self.steps.len();
                    if *least == 0 { self.steps.push(Step::Go(0)) }
                    let again = self.steps.len();
                    self.add(inside)?;
                    self.steps.push(split(again, self.steps.len() + 1));
                    if *least == 0 { self.steps[at] = split(again, self.steps.len()) }
                    return Ok(());
                };
                for _ in 0..*least { self.add(inside)? }
                let mut ends = vec![];
                for _ in *least..*most {
                    ends.push(self.steps.len());
                    self.steps.push(Step::Go(0));
                    self.add(inside)?;
                }
                for e in ends { self.steps[e] = split(e + 1, self.steps.len()) }
            }
        }
        Ok(())
    }
}

/// The text that every match begins with, and whether it is the whole pattern.
fn start_of(node: &Node, out: &mut String) -> bool {
    match node {
        Node::Empty => true,
        Node::One(c, false) => { out.push(*c); true }
        Node::All(all) => all.iter().all(|n| start_of(n, out)),
        Node::Group(_, inside) => start_of(inside, out),
        Node::Times(inside, 1.., ..) => { start_of(inside, out); false }
        _ => false,
    }
}

/// The ways that are walked at the same time, best first, and where each began and ended its groups.
struct Ways {
    order: Vec<usize>,
    seen: Vec<u32>, // the round in which a step got into this list
    slots: Vec<usize>,
}

impl Ways {
    fn has(&mut self, step: usize, round: u32) -> bool {
        std::mem::replace(&mut self.seen[step], round) == round
    }
}

const NOWHERE: usize = usize::MAX;

enum Next { Step(usize), Slot(usize, usize) }

impl Regex {
    pub fn new(pattern: &str) -> Result<Regex, Mistake> {
        let mut p = Parser { all: pattern.chars().collect(), at: 0, groups: vec![None], folds: false, lines: false, dots: false };
        let node = p.either(0)?;
        if p.at < p.all.len() { return p.fail(p.at, "this `)` closes nothing. The character itself is `\\)`") }
        let mut maker = Maker { steps: vec![], parts: 0 };
        maker.add(&node).map_err(|why| (1, why))?;
        maker.steps.push(Step::Done);
        let mut start = String::new();
        start_of(&node, &mut start);
        Ok(Regex { source: pattern.into(), steps: maker.steps, groups: p.groups, start })
    }

    #[cfg(feature = "fuzz")]
    pub fn length(&self) -> usize { self.steps.len() }

    /// One that has to fit all of a text.
    pub fn whole(pattern: &str) -> Result<Regex, Mistake> {
        Regex::new(pattern)?;
        Regex::new(&format!("\\A(?:{pattern})\\z"))
    }

    fn look(&self, look: Look, text: &str, at: usize) -> bool {
        let (before, after) = (|| text[..at].chars().next_back(), || text[at..].chars().next());
        match look {
            Look::Start => at == 0,
            Look::End => at == text.len(),
            Look::LineStart => before().is_none_or(|c| c == '\n'),
            Look::LineEnd => after().is_none_or(|c| c == '\n'),
            Look::Edge | Look::NoEdge => (before().is_some_and(is_word) != after().is_some_and(is_word)) == (look == Look::Edge),
        }
    }

    /// Follows a way until it needs a character, and all that split off.
    fn walk(&self, ways: &mut Ways, stack: &mut Vec<Next>, from: usize, round: u32, text: &str, at: usize, slots: &mut [usize]) {
        stack.push(Next::Step(from));
        while let Some(next) = stack.pop() {
            let step = match next {
                Next::Slot(i, was) => { slots[i] = was; continue }
                Next::Step(step) => step,
            };
            if ways.has(step, round) { continue }
            match &self.steps[step] {
                Step::Go(to) => stack.push(Next::Step(*to)),
                Step::Split(a, b) => stack.extend([Next::Step(*b), Next::Step(*a)]),
                Step::Look(look) => if self.look(*look, text, at) { stack.push(Next::Step(step + 1)) },
                Step::Save(i) => {
                    if *i < slots.len() {
                        stack.push(Next::Slot(*i, slots[*i]));
                        slots[*i] = at;
                    }
                    stack.push(Next::Step(step + 1));
                }
                _ => {
                    ways.order.push(step);
                    let n = slots.len();
                    ways.slots[step * n..][..n].copy_from_slice(slots);
                }
            }
        }
    }

    /// The first match from there on: where each group begins and ends. With `least`, only
    /// whether there is one.
    pub fn find(&self, text: &str, from: usize, least: bool) -> Option<Vec<usize>> {
        let n = if least { 0 } else { self.groups.len() * 2 };
        let new = || Ways { order: vec![], seen: vec![0; self.steps.len()], slots: vec![NOWHERE; self.steps.len() * n] };
        let (mut now, mut then, mut stack) = (new(), new(), vec![]);
        let mut slots = vec![NOWHERE; n];
        let mut found: Option<Vec<usize>> = None;
        let (mut at, mut round) = (from, 0);
        loop {
            round += 1;
            if now.order.is_empty() {
                if found.is_some() { return found }
                if !self.start.is_empty() { at += text[at..].find(&self.start)? }
                else if matches!(self.steps[0], Step::Look(Look::Start)) && at > 0 { return None }
            }
            // Those that got here already come first. They are in the list of this round.
            for step in &now.order { now.seen[*step] = round }
            if found.is_none() {
                slots.fill(NOWHERE);
                if n > 0 { slots[0] = at }
                self.walk(&mut now, &mut stack, 0, round, text, at, &mut slots);
            }
            let c = text[at..].chars().next();
            let next = at + c.map_or(0, char::len_utf8);
            for i in 0..now.order.len() {
                let step = now.order[i];
                let fits = match &self.steps[step] {
                    Step::Done => {
                        if least { return Some(vec![]) }
                        let mut all = now.slots[step * n..][..n].to_vec();
                        all[1] = at;
                        found = Some(all);
                        break; // all others are worse
                    }
                    Step::One(o) => c == Some(*o),
                    Step::Folded(o) => c.is_some_and(|c| fold(c) == *o),
                    Step::Any(all) => c.is_some_and(|c| *all || c != '\n'),
                    Step::Of(class) => c.is_some_and(|c| class.has(c)),
                    _ => unreachable!(),
                };
                if fits {
                    slots.copy_from_slice(&now.slots[step * n..][..n]);
                    self.walk(&mut then, &mut stack, step + 1, round, text, next, &mut slots);
                }
            }
            if c.is_none() { return found }
            now.order.clear();
            std::mem::swap(&mut now, &mut then);
            // Whatever got into the list for the next character was marked in this round.
            at = next;
        }
    }

    /// All matches, one after the other. An empty one does not stand right behind another.
    pub fn all(&self, text: &str) -> Vec<Vec<usize>> {
        let (mut out, mut at, mut last) = (vec![], 0, NOWHERE);
        while at <= text.len() {
            let Some(found) = self.find(text, at, false) else { break };
            let (from, to) = (found[0], found[1]);
            if from == to {
                at = to + text[to..].chars().next().map_or(1, char::len_utf8);
                if to == last { continue }
            } else {
                at = to;
            }
            last = to;
            out.push(found);
        }
        out
    }

    /// Writes what stands instead of a match: `$1`, `${name}`, and `$$` for the sign itself.
    pub fn fill(&self, with: &str, text: &str, found: &[usize], out: &mut String) -> Result<(), String> {
        let mut rest = with;
        while let Some(i) = rest.find('$') {
            out.push_str(&rest[..i]);
            rest = &rest[i + 1..];
            if let Some(r) = rest.strip_prefix('$') { out.push('$'); rest = r; continue }
            let (name, after) = match rest.strip_prefix('{').and_then(|r| r.split_once('}')) {
                Some(both) => both,
                None => rest.split_at(rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())),
            };
            let group = name.parse().ok().filter(|n| *n < self.groups.len()).or_else(|| self.groups.iter().position(|g| g.as_deref() == Some(name)));
            let Some(g) = group else { return Err(if name.is_empty() { "a `$` stands for a group, like `$1`. The sign itself is `$$`".into() } else { format!("the pattern has no group `{name}`") }) };
            if found[g * 2] != NOWHERE { out.push_str(&text[found[g * 2]..found[g * 2 + 1]]) }
            rest = after;
        }
        out.push_str(rest);
        Ok(())
    }
}

/// Where a group is, if it took part.
pub fn part(found: &[usize], group: usize) -> Option<(usize, usize)> {
    (found[group * 2] != NOWHERE && found[group * 2 + 1] != NOWHERE).then(|| (found[group * 2], found[group * 2 + 1]))
}

/// The same pattern is used again and again, so every thread keeps it. With `whole` it has to fit all of
/// a text. Not inlined, for the reason that stands at `heap::heap`.
#[inline(never)]
pub fn kept(pattern: &str, whole: bool) -> Result<Rc<Regex>, String> {
    thread_local! { static KEPT: [RefCell<HashMap<String, Rc<Regex>>>; 2] = Default::default() }
    KEPT.with(|all| {
        let mut all = all[whole as usize].borrow_mut();
        if let Some(r) = all.get(pattern) { return Ok(r.clone()) }
        let made = Rc::new(if whole { Regex::whole(pattern) } else { Regex::new(pattern) }.map_err(|m| shown(pattern, m))?);
        // Programs have few of them, but some may be put together.
        if all.len() >= 200 { all.clear() }
        all.insert(pattern.into(), made.clone());
        Ok(made)
    })
}

/// A text that fits only itself, as a part of a pattern.
pub fn escaped(text: &str) -> String {
    text.chars().flat_map(|c| (c.is_ascii_punctuation() && c != '_').then_some('\\').into_iter().chain([c])).collect()
}

pub fn shown(pattern: &str, (at, why): Mistake) -> String {
    format!("`{pattern}` is no pattern, at character {at}: {why}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(pattern: &str, text: &str) -> Option<Vec<Option<String>>> {
        let r = Regex::new(pattern).unwrap_or_else(|e| panic!("{pattern}: {e:?}"));
        let found = r.find(text, 0, false);
        assert_eq!(found.is_some(), r.find(text, 0, true).is_some(), "{pattern} {text}");
        found.map(|f| (0..r.groups.len()).map(|g| part(&f, g).map(|(a, b)| text[a..b].into())).collect())
    }

    #[test]
    fn finds() {
        for (pattern, text, found) in [
            ("a", "bab", "a"), ("a|ab", "xab", "a"), ("ab|a", "xab", "ab"), ("a*", "baa", ""), ("a+", "baa", "aa"), ("a+?", "baa", "a"), ("a{2}", "aaa", "aa"), ("a{2,}", "aaaa", "aaaa"),
            ("a{1,2}?b", "aab", "aab"), ("a{,2}", "a{,2}", "a{,2}"), ("x{", "x{", "x{"), (".", "\né", "é"), ("(?s).", "\né", "\n"), ("[^a-c]+", "abcdé", "dé"), ("[]a]+", "a]", "a]"), ("[a-]+", "-a", "-a"),
            ("[\\d-]+", "a1-2", "1-2"), ("\\d+\\.\\d", "a 12.5", "12.5"), ("^b", "b", "b"), ("(?m)^b$", "a\nb\nc", "b"), ("\\bcat\\b", "concat cat", "cat"), ("(?i)HÉ", "xhé", "hé"), ("(?i)[a-c]+", "xABCd", "ABC"),
            ("(?i:a)b", "Ab AB", "Ab"), ("\\p{Lu}\\p{L}+", "der Äpfel", "Äpfel"), ("\\x41\\u{1f600}\\u00e9", "A😀é", "A😀é"), ("(a*)*", "aa", "aa"), ("(a|b)*c", "abac", "abac"), ("(|a)+", "aa", ""), ("a$", "aba", "a"),
            ("\\$\\{x\\}", "${x}", "${x}"), ("(?i)a|b", "B", "B"), ("(a(?i)b)c", "aBc", "aBc"), ("", "a", ""), ("\\W", "aé", "é"), ("[^\\W]", "é_", "_"), ("a.c", "abc", "abc"),
        ] { assert_eq!(first(pattern, text).and_then(|f| f[0].clone()).as_deref(), Some(found), "{pattern} in {text}") }
        for (pattern, text) in [("^b", "ab"), ("a$", "a\n"), ("ab{2}", "ab"), ("(?i:a)b", "AB"), ("\\Bcat", "a cat"), ("[^a]", "a"), ("x", "")] { assert_eq!(first(pattern, text), None, "{pattern} in {text}") }
        let some = |all: &[&str]| Some(all.iter().map(|s| (*s != "-").then(|| s.to_string())).collect::<Vec<_>>());
        assert_eq!(first("(?<y>\\d{4})-(\\d\\d)(x)?", "on 2026-12"), some(&["2026-12", "2026", "12", "-"]));
        assert_eq!(first("(a)|(b)", "b"), some(&["b", "-", "b"]));
        assert_eq!(first("(a|(b))+", "ba"), some(&["ba", "a", "b"]));
        assert_eq!(first("(.*?),(.*)", "a,b,c"), some(&["a,b,c", "a", "b,c"]));
    }

    #[test]
    fn finds_all_and_fills() {
        let all = |p: &str, t: &str| Regex::new(p).unwrap().all(t).iter().map(|f| t[f[0]..f[1]].to_string()).collect::<Vec<_>>();
        assert_eq!(all("\\d+", "1 22 é333"), ["1", "22", "333"]);
        assert_eq!(all("a*", "baac"), ["", "aa", ""]);
        assert_eq!(all("", "é1"), ["", "", ""]);
        let r = Regex::new("(?<a>\\w)(\\d)?").unwrap();
        let f = r.find("x1", 0, false).unwrap();
        let mut out = String::new();
        r.fill("$2${a}$$ $0", "x1", &f, &mut out).unwrap();
        assert_eq!(out, "1x$ x1");
        assert!(r.fill("$3", "x1", &f, &mut out).is_err() && r.fill("$", "x1", &f, &mut out).is_err() && r.fill("${b}", "x1", &f, &mut out).is_err());
    }

    #[test]
    fn fits_all_of_a_text() {
        let fits = |p: &str, t: &str| kept(p, true).unwrap().find(t, 0, true).is_some();
        assert!(fits("a|ab", "ab") && fits("a*?", "aaa") && !fits("a", "ab") && !fits("^a$", "a\n") && fits("(?i)a", "A"));
        assert_eq!(kept("(a", true).err().unwrap(), "`(a` is no pattern, at character 1: this group has no `)`");
        for text in ["a.b*c", "[x]{2}\\d", "é_-~# \n"] { assert!(fits(&escaped(text), text), "{text}") }
    }

    #[test]
    fn says_what_is_wrong() {
        for (pattern, at, why) in [
            ("a(b", 2, "has no `)`"), ("a)", 2, "closes nothing"), ("*a", 1, "nothing here to repeat"), ("a**", 3, "second"), ("[a", 1, "has no `]`"), ("[b-a]", 4, "nothing from"), ("a\\", 2, "after a `\\`"),
            ("\\q", 1, "means nothing"), ("(a)\\1", 4, "look back"), ("(?=a)", 1, "look around"), ("(?<!a)", 1, "look around"), ("a{3,2}", 2, "no number from 3 to 2"), ("a{2000}", 2, "at most 1000"),
            ("(?<1>a)", 4, "is named like"), ("(?<a>.)(?<a>.)", 11, "two groups"), ("[[:alpha:]]", 2, "do not exist"), ("(?q)", 3, "after `(?`"), ("^*", 1, "nothing here"), ("\\xg1", 1, "number of a character"), ("\\p{Greek}", 1, "there is"),
            ("((a{1000}){1000}){1000}", 1, "too large"), ("[a", 1, ""),
        ] {
            let (n, e) = Regex::new(pattern).err().unwrap_or_else(|| panic!("{pattern}"));
            assert!(n == at && e.contains(why), "{pattern}: {n} {e}");
        }
        assert!(Regex::new(&"(".repeat(100_000)).is_err());
    }

    /// Patterns for which others take longer than the universe is old.
    #[test]
    fn is_never_slow() {
        let start = std::time::Instant::now();
        let text = "a".repeat(20_000);
        for p in ["(a+)+$b", "(a|a)*b", "(a*)*b", "(.*)(.*)(.*)x"] { assert!(Regex::new(p).unwrap().find(&text, 0, false).is_none(), "{p}") }
        assert!(start.elapsed().as_secs() < 5);
    }

    /// A plain way to say what a pattern means, which tries one way after the other, for small texts.
    fn tries(node: &Node, text: &[char], at: usize, on: &mut dyn FnMut(usize) -> bool) -> bool {
        match node {
            Node::Empty => on(at),
            Node::One(c, folds) => text.get(at).is_some_and(|t| if *folds { fold(*t) == fold(*c) } else { t == c }) && on(at + 1),
            Node::Any(all) => text.get(at).is_some_and(|t| *all || *t != '\n') && on(at + 1),
            Node::Of(class) => text.get(at).is_some_and(|t| class.has(*t)) && on(at + 1),
            Node::Look(Look::Start) => at == 0 && on(at),
            Node::Look(Look::End) => at == text.len() && on(at),
            Node::Look(_) => unreachable!(),
            Node::Group(_, n) => tries(n, text, at, on),
            Node::Either(all) => all.iter().any(|n| tries(n, text, at, on)),
            Node::All(all) => match all.split_first() {
                None => on(at),
                Some((n, rest)) => tries(n, text, at, &mut |at| tries(&Node::All(rest.to_vec()), text, at, on)),
            },
            Node::Times(n, least, most, is_greedy) => {
                if *most == Some(0) { return on(at) }
                let less = Node::Times(n.clone(), least.saturating_sub(1), most.map(|m| m - 1), *is_greedy);
                if *least > 0 { return tries(n, text, at, &mut |to| tries(&less, text, to, on)) }
                // A round that takes nothing would go on for ever.
                if !*is_greedy && on(at) { return true }
                if tries(n, text, at, &mut |to| to > at && tries(&less, text, to, on)) { return true }
                *is_greedy && on(at)
            }
        }
    }

    #[test]
    fn agrees_with_the_plain_way() {
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        const PIECES: &[&str] = &["a", "b", "ab", ".", "[ab]", "[^a]", "(a)", "(a|b)", "(a|ab)", "(?:b|ba)", "^", "$", "a*", "b+", "a?", "a*?", "(ab)+", "(a|b)*?", "a{2}", "[ab]{1,2}", "|", "(?i)A"];
        let mut good = 0;
        for _ in 0..20_000 {
            let pattern: String = (0..1 + next(5)).map(|_| PIECES[next(PIECES.len())]).collect();
            let text: String = (0..next(7)).map(|_| ['a', 'b', 'c'][next(3)]).collect();
            let r = Regex::new(&pattern).unwrap();
            let node = Parser { all: pattern.chars().collect(), at: 0, groups: vec![None], folds: false, lines: false, dots: false }.either(0).unwrap();
            let chars: Vec<char> = text.chars().collect();
            let plain = (0..=chars.len()).find_map(|from| {
                let mut end = 0;
                tries(&node, &chars, from, &mut |to| { end = to; true }).then_some((from, end))
            });
            let ours = r.find(&text, 0, false).map(|f| (f[0], f[1]));
            assert_eq!(ours, plain, "`{pattern}` in `{text}`");
            good += ours.is_some() as usize;
        }
        assert!(good > 5_000, "{good}");
    }
}

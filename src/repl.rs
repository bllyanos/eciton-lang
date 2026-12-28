//! `amerta repl`: reads line by line, and runs each once. The lines become one program that grows: a name is a
//! constant, whose value is there for good. So nothing that ran before has to run again.

use crate::check::{Before, Gift, Head, Heard, Problem, Project, Step, Talk};
use crate::compile::{self, Compiler, Lowerer};
use crate::rt::actors::{self, Give, Line};
use crate::rt::world;
use std::collections::VecDeque;
use std::io::{IsTerminal, Read, Write};
use std::sync::mpsc::channel;

/// Checking and compiling needs a deep stack, and has a thread for itself. It ends with the program.
pub fn run(project: Project, threads: usize) -> i32 {
    let name = Project { name: project.name.clone(), ..Project::default() };
    let (ask, asked) = channel::<(bool, Give)>();
    let (is_ready, ready) = channel();
    let work = move || {
        let (mut repl, start) = Repl::new(Box::leak(Box::new(project)));
        is_ready.send(start.constants).unwrap();
        let mut first = Some(Line { run: start.constants, shows: vec![] });
        for (is_done, give) in asked { give(first.take().or_else(|| repl.next(is_done))) }
    };
    std::thread::Builder::new().stack_size(crate::STACK).spawn(work).expect("a thread");
    let Ok(constants) = ready.recv() else { return 101 };
    if std::io::stdin().is_terminal() { println!("{}. An empty line ends what goes over several, and Ctrl-D ends everything", crate::release::shown()) }
    let main = actors::talk(Box::new(move |is_done, give| ask.send((is_done, give)).unwrap_or(())));
    crate::start(&name, compile::Compiled { main: Some(main), tests: vec![], constants }, threads)
}

/// What runs, and what is to be done when it ended.
struct Running {
    gifts: Vec<Gift>,
    before: Option<Before>, // if it only declares something
    prepare: Option<usize>,
}

struct Repl {
    talk: Talk,
    lowerer: Lowerer,
    compiler: Compiler,
    steps: VecDeque<Step>,
    running: Option<Running>,
    input: Input,
}

impl Repl {
    fn new(project: &'static Project) -> (Repl, compile::Compiled) {
        let (talk, program) = Talk::new(project);
        let (mut lowerer, mut compiler) = (Lowerer::new(), Compiler::new(false, true));
        let start = lowerer.add(program).and_then(|p| compiler.add(p)).unwrap_or_else(|e| crate::fail(e));
        (Repl { talk, lowerer, compiler, steps: VecDeque::new(), running: None, input: Input::new() }, start)
    }

    /// Waits for something to do. Nothing means that no more comes.
    fn next(&mut self, is_done: bool) -> Option<Line> {
        match self.running.take() {
            Some(r) if is_done => self.talk.keep(r.gifts),
            Some(r) => {
                if let Some(b) = r.before { self.talk.back_to(b) }
                if let Some(f) = r.prepare { self.lowerer.prepare_again(f) }
                self.steps.clear();
            }
            None => {}
        }
        loop {
            while let Some(step) = self.steps.pop_front() {
                match self.make(step) {
                    Ok(line) => return Some(line),
                    Err(why) => {
                        eprintln!("{why}");
                        self.steps.clear();
                    }
                }
            }
            match self.read()? {
                Ok(steps) => self.steps = steps.into(),
                Err(p) => eprintln!("{}", self.talk.shown(&p)),
            }
        }
    }

    /// As many lines as belong together.
    fn read(&mut self) -> Option<Result<Vec<Step>, Problem>> {
        let (mut text, mut until_empty) = (String::new(), false);
        loop {
            let prompt = format!("{}> ", self.talk.next_line());
            let line = match self.input.line(&if text.is_empty() { prompt } else { " ".repeat(prompt.len() - 2) + "| " }) {
                Got::Line(line) => Some(line),
                Got::Stop => {
                    (text, until_empty) = (String::new(), false);
                    continue;
                }
                Got::End if text.is_empty() => return None,
                Got::End => None,
            };
            let is_empty = line.as_ref().is_none_or(|l| l.trim().is_empty());
            if text.is_empty() && is_empty { continue }
            let is_over = line.is_none() || until_empty && is_empty;
            if let Some(line) = line { text += &(line + "\n") }
            if until_empty && !is_over { continue }
            match self.talk.read(&text, is_over) {
                Ok(Heard::Steps(steps)) => return Some(Ok(steps)),
                Ok(Heard::More(has_versions)) => until_empty = has_versions,
                Err(p) => return Some(Err(p)),
            }
        }
    }

    fn make(&mut self, step: Step) -> Result<Line, String> {
        let is_declared = matches!(step, Step::Declares(_));
        let (program, gifts, before) = self.talk.check(step).map_err(|all| all.iter().map(|p| self.talk.shown(p)).collect::<Vec<_>>().join("\n"))?;
        for w in &program.warnings { eprintln!("warning: {}", self.talk.shown(w)) }
        let old = self.lowerer.clone();
        let mut prepare = None;
        let made = self.lowerer.add(program).and_then(|p| {
            prepare = p.prepare;
            self.compiler.add(p)
        });
        let made = match made {
            Ok(made) => made,
            Err(why) => {
                self.lowerer = old;
                self.talk.back_to(before);
                return Err(why);
            }
        };
        let shows = gifts.iter().filter(|g| g.name.is_some() || !g.ty.is(Head::Unit)).map(|g| {
            let (at, form) = self.lowerer.constant(g.at);
            let (before, behind) = g.name.map_or((String::new(), format!(" : {}", g.ty)), |n| (format!("{n}: {} = ", g.ty), String::new()));
            (before, at, form, behind)
        }).collect();
        self.running = Some(Running { gifts, before: is_declared.then_some(before), prepare });
        Ok(Line { run: made.constants, shows })
    }
}

// ---- what somebody types

enum Got {
    Line(String),
    /// Ctrl-C: they do not want what they have so far.
    Stop,
    End,
}

enum Input {
    /// A file or a pipe. It shares what came in with `io.read_line`.
    Plain,
    Terminal(Terminal),
}

/// A line that can be changed while it is typed. It takes one row and moves in there if it is longer.
struct Terminal {
    old: Vec<String>,
    came: VecDeque<u8>, // but is not looked at yet, as with lines that somebody pastes
}

impl Input {
    fn new() -> Input {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() { return Input::Plain }
        Input::Terminal(Terminal { old: vec![], came: VecDeque::new() })
    }

    fn line(&mut self, prompt: &str) -> Got {
        match self {
            Input::Plain => match world::read_input_line() {
                Ok(Some(line)) => Got::Line(line),
                _ => Got::End,
            },
            Input::Terminal(t) => {
                let _raw = Raw::new();
                t.line(prompt)
            }
        }
    }
}

/// How the terminal was before the first line.
static USUAL: std::sync::OnceLock<libc::termios> = std::sync::OnceLock::new();

/// Every key comes at once, until this is gone. While a program runs, the terminal is as usual.
struct Raw;

extern "C" fn as_usual() {
    if let Some(t) = USUAL.get() { unsafe { libc::tcsetattr(0, libc::TCSADRAIN, t); } }
}

impl Raw {
    fn new() -> Raw {
        let mut raw = *USUAL.get_or_init(|| unsafe {
            let mut t = std::mem::zeroed();
            libc::tcgetattr(0, &mut t);
            // Somebody else may end the program meanwhile.
            libc::atexit(as_usual);
            t
        });
        raw.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ISIG | libc::IEXTEN);
        raw.c_iflag &= !(libc::IXON | libc::ICRNL);
        unsafe { libc::tcsetattr(0, libc::TCSADRAIN, &raw) };
        Raw
    }
}

impl Drop for Raw {
    fn drop(&mut self) { as_usual() }
}

impl Terminal {
    fn byte(&mut self) -> Option<u8> {
        if self.came.is_empty() {
            let mut some = [0; 4096];
            let n = std::io::stdin().lock().read(&mut some).unwrap_or(0);
            self.came.extend(&some[..n]);
        }
        self.came.pop_front()
    }

    fn line(&mut self, prompt: &str) -> Got {
        let (mut text, mut at): (Vec<char>, usize) = (vec![], 0);
        let mut of = self.old.len(); // which old one this is, or a new one
        let mut kept = vec![]; // the new one, while they look at old ones
        loop {
            if self.came.is_empty() { draw(prompt, &text, at) }
            let Some(b) = self.byte() else { return Got::End };
            match b {
                b'\r' | b'\n' => {
                    draw(prompt, &text, text.len());
                    println!();
                    let line: String = text.into_iter().collect();
                    if !line.trim().is_empty() && self.old.last() != Some(&line) { self.old.push(line.clone()) }
                    return Got::Line(line);
                }
                3 => {
                    println!("^C");
                    return Got::Stop;
                }
                4 if text.is_empty() => {
                    println!();
                    return Got::End;
                }
                4 => if at < text.len() { text.remove(at); },
                1 => at = 0,
                5 => at = text.len(),
                2 => at = at.saturating_sub(1),
                6 => at = (at + 1).min(text.len()),
                8 | 127 => if at > 0 {
                    at -= 1;
                    text.remove(at);
                },
                11 => text.truncate(at),
                12 => print!("\x1b[H\x1b[2J"),
                21 => {
                    text.drain(..at);
                    at = 0;
                }
                23 => {
                    let mut from = at;
                    while from > 0 && text[from - 1] == ' ' { from -= 1 }
                    while from > 0 && text[from - 1] != ' ' { from -= 1 }
                    text.drain(from..at);
                    at = from;
                }
                14 | 16 => self.other(b == 16, &mut of, &mut text, &mut at, &mut kept),
                27 => match self.escape() {
                    b'A' => self.other(true, &mut of, &mut text, &mut at, &mut kept),
                    b'B' => self.other(false, &mut of, &mut text, &mut at, &mut kept),
                    b'C' => at = (at + 1).min(text.len()),
                    b'D' => at = at.saturating_sub(1),
                    b'H' => at = 0,
                    b'F' => at = text.len(),
                    b'~' => if at < text.len() { text.remove(at); },
                    _ => {}
                },
                b'\t' => for _ in 0..2 {
                    text.insert(at, ' ');
                    at += 1;
                },
                32.. => {
                    let mut bytes = vec![b];
                    let count = match b { 0xf0.. => 4, 0xe0.. => 3, 0xc0.. => 2, _ => 1 };
                    while bytes.len() < count { bytes.push(self.byte().unwrap_or(b'?')) }
                    for c in String::from_utf8_lossy(&bytes).chars() {
                        text.insert(at, c);
                        at += 1;
                    }
                }
                _ => {}
            }
        }
    }

    /// The last letter of a key that sends several. Home and End have two ways, and Delete ends with `~`.
    fn escape(&mut self) -> u8 {
        if !matches!(self.byte(), Some(b'[' | b'O')) { return 0 }
        let mut number = 0u32;
        loop {
            match (self.byte(), number) {
                (Some(d @ b'0'..=b'9'), _) => number = (number * 10 + (d - b'0') as u32) % 1000,
                (Some(b';'), _) => number = 0,
                (Some(b'~'), 1 | 7) => return b'H',
                (Some(b'~'), 4 | 8) => return b'F',
                (Some(b'~'), 3) => return b'~',
                (Some(b'~') | None, _) => return 0,
                (Some(b), _) => return b,
            }
        }
    }

    fn other(&self, is_older: bool, of: &mut usize, text: &mut Vec<char>, at: &mut usize, kept: &mut Vec<char>) {
        let to = if is_older { of.checked_sub(1) } else { Some(*of + 1).filter(|n| *n <= self.old.len()) };
        let Some(to) = to else { return };
        if *of == self.old.len() { *kept = text.clone() }
        *text = self.old.get(to).map_or_else(|| kept.clone(), |l| l.chars().collect());
        (*of, *at) = (to, text.len());
    }
}

/// Letters that take two columns only move the cursor to a wrong place, so nothing counts them.
fn draw(prompt: &str, text: &[char], at: usize) {
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut size) };
    let room = (if size.ws_col == 0 { 80 } else { size.ws_col as usize }).saturating_sub(prompt.len() + 1).max(1);
    let from = at.saturating_sub(room);
    let seen: String = text[from..].iter().take(room).collect();
    print!("\r{prompt}{seen}\x1b[K\r\x1b[{}C", prompt.len() + at - from);
    let _ = std::io::stdout().flush();
}

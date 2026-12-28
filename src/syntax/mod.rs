//! Turns Amerta source text into a syntax tree.
//!
//! Compiling happens once in a run of Amerta, and everything it finds out is needed
//! until the end. So names and trees are never given back, which lets them point at
//! each other freely.

mod dump;
mod expr;
mod format;
mod lexer;
mod outline;
mod parser;
#[cfg(test)]
mod tests;
mod tree;
mod versions;

pub use dump::json;
pub use format::format;
pub use lexer::{ignored_lines, is_upper, pieces, Kind as TokenKind, IGNORE, KEYWORDS};
pub use outline::outline;
pub use parser::{parse, parse_from};
pub use tree::*;

/// Text that stays until the end.
pub type Str = &'static str;

pub fn keep(s: String) -> Str {
    Box::leak(s.into_boxed_str())
}

/// A place in a file. Both count from 1. Columns count UTF-16 units, as editors do.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Loc {
    pub line: u32,
    pub col: u32,
}

impl Loc {
    /// The place behind some text that starts here.
    pub fn after(mut self, text: &str) -> Loc {
        for c in text.chars() {
            if c == '\n' {
                self = Loc { line: self.line + 1, col: 1 };
            } else {
                self.col += c.len_utf16() as u32;
            }
        }
        self
    }
}

/// A mistake in the source text.
#[derive(Clone, PartialEq, Debug)]
pub struct Error {
    pub loc: Loc,
    pub message: String,
}

impl Error {
    /// The error with the line it is about.
    pub fn show(&self, file: &str, code: &str) -> String {
        let Loc { line, col } = self.loc;
        let out = format!("{file}:{line}:{col}: {}", self.message);
        let Some(text) = (line as usize).checked_sub(1).and_then(|n| code.split('\n').nth(n)) else { return out };
        let text = text.trim_end_matches('\r');
        let mut at = 1;
        let gap: String = text.chars().take_while(|c| {
            at += c.len_utf16() as u32;
            at <= col
        }).map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
        let blank = " ".repeat(line.to_string().len());
        format!("{out}\n {line} | {text}\n {blank} | {gap}^")
    }
}

/// What Amerta has instead of a word of another language that people try.
pub fn foreign_hint(word: &str) -> Option<&'static str> {
    Some(match word {
        "let" | "var" | "val" | "const" => "a name is declared by its first value: `x = 1`",
        "mut" => "nothing can change",
        "func" | "function" | "def" | "defn" => "functions start with `fn`",
        "switch" | "case" => "write `match`",
        "elif" => "write `elsif`",
        "try" | "catch" | "except" | "rescue" => "errors are values: use Result and `?`",
        "throw" | "raise" => "errors are values: return `Err(...)`",
        "async" => "use actors",
        "await" => "use actors: `actor !? Message()` waits for an answer",
        "server" => "write `actor`",
        "class" => "write `struct`",
        "enum" => "write `type`",
        "trait" | "interface" | "implements" | "extends" => "a type holds only data",
        "impl" => "functions stand on their own",
        "new" => "write `Name(field: value)`",
        "public" => "write `pub`",
        "private" => "everything is private unless marked `pub`",
        "null" | "nil" => "write `None`",
        "from" => "write `import module`",
        "module" => "every file is a module",
        "guard" => "write a plain `if`",
        "unless" => "write `if not`",
        "using" => "write `defer`",
        "macro" | "comptime" => "code cannot write code",
        "range" => "ranges look like `1..3`",
        _ => return None,
    })
}

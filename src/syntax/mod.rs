//! Turns Eciton source text into a syntax tree.
//!
//! Compiling happens once in a run of Eciton, and everything it finds out is needed
//! until the end. So names and trees are never given back, which lets them point at
//! each other freely.

mod dump;
mod expr;
mod format;
mod lexer;
mod outline;
mod parser;
mod recover;
#[cfg(test)]
mod tests;
mod tree;
mod versions;

pub use dump::json;
pub use format::format;
pub use lexer::{ignored_lines, is_upper, pieces, Kind as TokenKind, IGNORE, KEYWORDS};
pub use outline::outline;
pub use parser::{mistakes, parse, parse_from};
pub use recover::{declarations, is_readable, recover};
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

/// What Eciton has instead of a word of another language that people try.
pub fn foreign_hint(word: &str) -> Option<&'static str> {
    Some(match word {
        "let" | "var" | "val" | "const" => "a name is declared by its first value: `x = 1`",
        "mut" => "nothing can change",
        "func" | "function" | "def" | "defp" | "defn" | "fun" => "functions start with `fn`",
        "switch" | "case" => "write `match`",
        "elif" => "write `elsif`",
        "try" | "catch" | "except" | "rescue" => "errors are values: use Result and `?`",
        "throw" | "raise" => "errors are values: return `Err(...)`",
        "async" => "use actors",
        "await" => "`call Message() on actor` waits for a reply, and `tasks.await(task)` for a task",
        "server" => "write `actor`",
        "class" => "write `struct`",
        "enum" => "write `type`",
        "trait" | "interface" | "implements" | "extends" => "a type holds only data",
        "impl" => "functions stand on their own",
        "new" => "write `Name(field: value)`",
        "public" => "write `pub`",
        "private" => "everything is private unless marked `pub`",
        "null" | "nil" => "write `None`",
        "foreach" => "write `for item in list do`",
        "defmodule" | "namespace" | "package" => "every file is a module",
        "typeof" | "instanceof" => "every type is known before a program runs. `match` says which variant a value is",
        "from" => "write `import module`",
        "module" => "every file is a module",
        "guard" => "write a plain `if`",
        "unless" => "write `if not`",
        "using" => "write `defer`",
        "macro" | "comptime" => "code cannot write code",
        "range" => "ranges look like `1..3`",
        "lambda" => "functions without a name look like `n -> n * 2`",
        _ => return None,
    })
}

/// The type that somebody means who writes it as in another language.
pub fn foreign_type(word: &str) -> Option<&'static str> {
    Some(match word.to_ascii_lowercase().as_str() {
        "int" | "integer" | "int64" | "long" | "number" => "Int",
        "float" | "float64" | "double" => "Float",
        "string" | "str" | "char" | "text" => "String",
        "bool" | "boolean" => "Bool",
        "list" | "array" | "vec" | "slice" => "List[...]",
        "map" | "dict" | "object" | "record" | "hashmap" => "Map[..., ...]",
        "option" | "optional" | "maybe" => "Option[...]",
        "result" | "either" => "Result[..., ...]",
        "bytes" | "buffer" | "binary" => "Bytes",
        "void" | "unit" => "Void",
        _ => return None,
    })
}

/// The same for words that could well be a name here, so it is only said where nothing has that name.
pub fn foreign_name(word: &str) -> Option<&'static str> {
    Some(match word {
        "undefined" | "none" => "write `None`",
        "some" => "write `Some(...)`",
        "ok" => "write `Ok(...)`",
        "err" | "error" => "write `Err(...)`",
        "True" | "False" => "write `true` or `false`",
        "div" => "`/` between two Int leaves out the rest",
        "rem" | "mod" => "write `a % b`",
        "is_nil" | "isset" => "write `value == None`",
        "this" => "an actor knows itself as `self`, and a function takes everything it needs",
        "console" | "fmt" | "IO" => "write `io.print(...)`",
        "Enum" => "the functions are in `lists`",
        "Math" => "the module is `math`",
        _ => return foreign_hint(word),
    })
}

//! Turns a checked program into machine code.

mod code;
mod lower;
mod tree;

pub use code::{compile, Compiled, Compiler};
pub use lower::{lower, Lowerer};

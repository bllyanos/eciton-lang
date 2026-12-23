//! Turns a checked program into machine code.

mod code;
mod lower;
mod tree;

pub use code::compile;
pub use lower::lower;

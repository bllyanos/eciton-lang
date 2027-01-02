//! Turns a checked program into machine code.

mod code;
mod lower;
mod schema;
mod tree;

pub use code::{build, compile, Compiler};
pub use crate::image::Compiled;
pub use lower::{lower, Lowerer};

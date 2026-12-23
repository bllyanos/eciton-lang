//! What a running program needs: memory, values, actors, and the standard library.
//! It all runs in one thread, so it keeps its state in plain statics.

pub mod actors;
pub mod decimal;
pub mod heap;
pub mod library;
pub mod list;
mod map;
mod stack;
pub mod text;
pub mod values;
mod world;

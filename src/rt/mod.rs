//! What a running program needs: memory, values, actors, and the standard library.
//! It all runs in one thread, so it keeps its state in plain statics.

pub mod actors;
pub mod archive;
pub mod bytes;
pub mod c;
pub mod data;
mod database;
#[cfg(feature = "fuzz")]
pub mod fuzz;
pub mod decimal;
mod dial;
mod folders;
pub mod heap;
mod client;
mod guests;
pub mod gzip;
pub mod crypto;
mod http;
mod http2;
mod html;
mod hpack;
mod json;
mod key;
pub mod log;
pub mod library;
pub mod list;
mod map;
pub mod metrics;
mod net;
mod nodes;
pub mod otlp;
pub mod regex;
pub mod rules;
mod sort;
mod stack;
pub mod system;
mod table;
mod terminal;
mod tls;
mod unicode;
mod unicode_data;
mod url;
pub mod text;
pub mod traces;
pub mod values;
mod watching;
mod wire;
mod websocket;
pub mod world;
pub mod yaml;
mod zone;

/// Only programs that never connect to anything get the small runtime.
const NO_TLS: &str = "this program has no TLS inside";

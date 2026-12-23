//! Runs a swarm program as machine code from Cranelift:
//! `swarm parse --json x.swr | swarm-cranelift [--time] [--ir]`

mod codegen;
mod runtime;

use std::io::Read;
use std::time::Instant;

fn main() {
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).expect("the tree comes on standard input");
    let tree = serde_json::from_str(&input).expect("this is no tree from `swarm parse --json`");
    let begin = Instant::now();
    let mut compiler = codegen::Compiler::new();
    compiler.dump = has("--ir");
    let program = compiler.compile(&tree).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    let compiled = begin.elapsed();
    let begin = Instant::now();
    let code = program.world.run(program.main);
    if has("--time") {
        eprintln!("compiled in {compiled:.2?}, ran in {:.2?}", begin.elapsed());
    }
    std::process::exit(code)
}

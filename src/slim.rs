//! `eciton-rt`: what a program from `eciton build` begins with. It has the runtime and no compiler, and runs the
//! machine code that stands behind it in the same file.

// The modules are the same as in `eciton`, where more of them is used.
#![allow(dead_code)]

mod chain;
mod image;
mod pack;
mod profile;
mod program;
mod rt;

/// Deep trees need a deep stack. Only what is used of it takes memory.
pub const STACK: usize = 512 << 20;

fn main() {
    let work = std::thread::Builder::new().stack_size(STACK).spawn(|| std::process::exit(run()));
    // It ends the program itself, so it only comes back if something is wrong in here.
    let _ = work.expect("a thread").join();
    std::process::exit(101)
}

pub fn fail(what: impl std::fmt::Display) -> ! {
    let _ = std::io::Write::write_all(&mut std::io::stderr(), format!("{what}\n").as_bytes());
    std::process::exit(1)
}

fn run() -> i32 {
    // Seen through, the compiler would leave out what Eciton looks for in here.
    let takes = std::hint::black_box(program::TAKES);
    let program = match program::Bundle::inside() {
        Ok(Some(program)) => program,
        Ok(None) => fail(format!("this is only the runtime of a program, and there is none behind it ({takes})")),
        Err(e) => fail(format!("this program cannot read its own file: {e}")),
    };
    program.run(std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect())
}

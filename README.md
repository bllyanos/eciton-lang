# swarm

A small language with actors built in. `swarm` compiles a program straight to machine
code with Cranelift and runs it. Everything is written in Rust.

```sh
cargo build --release
target/release/swarm run examples/crashes.swr
target/release/swarm run examples/project
target/release/swarm test examples/project
target/release/swarm check examples/values.swr
cargo test --release
```

`--time` shows how long it took and how much memory it used, `--ir` what Cranelift is
given, and `swarm parse --json` the tree of a file.

## Where things are

- `swarm-spec.md`: the language, exported from PL Studio
- `examples/`: sample programs, and `examples/project` is one with several files
- `programs/`: programs that try out the runtime
- `src/syntax/`: lexer and parser, compared with the parser of PL Studio in its tests
- `src/check/`: modules, types, and whether every case is covered. `prelude.swr` is the part of the library that is written in swarm
- `src/compile/`: one copy of a function for each set of types, last uses, machine code
- `src/rt/`: the runtime
- `src/lsp.rs`, `editors/`: help in editors, see `editors/README.md`
- `tests/`: whole programs and what they have to print
- `experiments/cranelift/`: the first try, kept for reference

## How it runs

- The scheduler is our own (`src/rt/actors.rs`). It shares the actors between all cores, or as many threads as `--threads=4` says. Every actor has its own stack and heap, and is interrupted after 20,000 calls and loop turns, so nobody can keep the others waiting. It may go on in another thread. `corosensei` only switches the stacks.
- Messages from one actor to another arrive in the order they were sent. Between different actors there is no order, unless one waits for the other.
- Values are counted, and freed or reused as soon as nobody needs them. There is no garbage collector. A message is copied to the heap of whoever gets it.

## What is missing

- A function of the library, like `sort` on a very long list, is not interrupted halfway, and keeps its thread for so long.
- `extern fn`: calling C.
- A program as a file of its own: it is compiled each time it runs.
- `http_get` uses the `curl` program and needs full addresses. Only the actor that asked waits for it.

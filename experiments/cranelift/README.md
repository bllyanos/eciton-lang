# Experiment: machine code with Cranelift

Compiles the tree of the swarm parser straight to machine code and runs it, with
a runtime in Rust that gives every actor a stack of its own.

```sh
cargo build --release
cd ../.. && cargo run --release -- parse --json examples/crashes.swr | experiments/cranelift/target/release/swarm-cranelift --time
```

`--ir` shows the code Cranelift gets. `programs/` has what was tried.

Works: Int, Bool, String; functions, tail calls, if, match on simple values, for over
ranges, while; servers with state, casts and calls, bounded mailboxes, `restart one`,
monitors, registries, deadlock reports. An actor can be interrupted in a loop, and one
that runs out of stack ends alone.

Missing: freeing memory, more than one thread, time limits (a call waits forever),
lists, maps, structs, variants, generics, functions without a name, links, the other
strategies, files, network, C, and a program as a file of its own.

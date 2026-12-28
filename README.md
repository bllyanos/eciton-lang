# swarm

A small, statically typed language with actors built in. `swarm` compiles a program straight to machine
code with Cranelift and runs it. Everything is written in Rust.

```sh
cargo build --release
target/release/swarm run programs/crashes.swr
target/release/swarm run examples/chat
target/release/swarm test examples/chat
target/release/swarm check examples/chat
target/release/swarm format examples/chat
target/release/swarm build examples/users_api   # an executable that runs without swarm
cargo test --release
```

`--time`, before the file, shows the running time and the memory usage, `--ir` the intermediate representation
(IR) for Cranelift, and `swarm parse --json` the syntax tree of a file.

## Documentation

```sh
swarm docs --serve      # http://localhost:4400
```

It has a guide, a language reference, and the API of the standard library. The sources are in
`docs/`, the doc comments of `src/library/`, and `swarm-spec.md`. All code in there is compiled and run by
the tests, so it stays correct.

- [Getting started](docs/guide/start.md), and [the rest of the book](docs/contents.md)
- [A ticket shop](docs/learn/index.md): a whole program in six parts, that goes wrong first
- [Servers and message passing](docs/guide/servers.md): what is special about swarm
- [Comments and documentation](docs/reference/comments.md): doc comments, and generated pages for your own project

## Where things are

- `swarm-spec.md`: the language, exported from PL Studio
- `examples/`: whole projects, each with tests
  - `users_api`: users in a database, over HTTP. The place to start
  - `reminders`: accounts, sessions and forms in a browser, and scheduled jobs that survive a restart
  - `links`: a URL shortener. A table for frequent lookups, and a server that saves clicks in batches
  - `chat`: rooms over WebSockets, with a server for each room and each guest, and the history in a database
  - `chat_cluster`: the same rooms on several machines, with Docker Compose
  - `uptime`: monitors web sites, with a supervisor for each, configuration in YAML, and a status page
  - `guessing`: the game of the second chapter of the book, in two small files
  - `log_report`: a command-line tool that summarizes logs, with a task for each file
- `programs/`: programs that try out the language and the runtime, and `programs/project` is one with packages
- `src/syntax/`: lexer and parser, compared with the parser of PL Studio in its tests
- `src/check/`: modules, type checking, and exhaustiveness checking
- `src/bundle.rs`: `swarm build`
- `src/library/`: the standard library, with a file for each module
- `src/compile/`: monomorphization, last-use analysis, code generation
- `src/rt/`: the runtime
- `src/docs/`: `swarm docs`
- `docs/`: the book and the reference
- `src/lsp.rs`, `editors/`: the language server and editor support, see `editors/README.md`
- `tests/`: whole programs and their expected output

## What is missing

[Runtime](docs/reference/runtime.md) is about memory management and scheduling, and
[Running in production](docs/guide/production.md) about what to know before others depend on it.
[Backups and troubleshooting](docs/guide/trouble.md) covers backups, rolling back and alerting.

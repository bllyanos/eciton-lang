# swarm

A small language with actors built in. `swarm` compiles a program straight to machine
code with Cranelift and runs it. Everything is written in Rust.

```sh
cargo build --release
target/release/swarm run programs/crashes.swr
target/release/swarm run examples/chat
target/release/swarm test examples/chat
target/release/swarm check examples/chat
target/release/swarm format examples/chat
target/release/swarm build examples/users_api   # a file that runs without swarm
cargo test --release
```

`--time`, before the file, shows how long it took and how much memory it used, `--ir` what Cranelift is
given, and `swarm parse --json` the tree of a file.

## Documentation

```sh
swarm docs --serve      # http://localhost:4400
```

It has a guide, a reference of the language, and every function of the library. The sources are in
`docs/`, the comments of `src/library/`, and `swarm-spec.md`. All code in there is checked and run by
the tests, so it stays right.

- [Getting started](docs/guide/start.md), and [the rest of the book](docs/contents.md)
- [A ticket shop](docs/learn/index.md): a whole program in six parts, that goes wrong first
- [Servers and messages](docs/guide/servers.md): what is special about swarm
- [Comments and documentation](docs/reference/comments.md): pages for a project of your own

## Where things are

- `swarm-spec.md`: the language, exported from PL Studio
- `examples/`: whole projects, each with tests
  - `users_api`: users in a database, over HTTP. The place to start
  - `reminders`: accounts, sessions and forms in a browser, and jobs that send something at its time, also after a restart
  - `links`: short links. A table for what is looked up all the time, and a server that saves clicks together
  - `chat`: rooms over WebSockets, with a server for each room and each guest, and what was said in a database
  - `chat_cluster`: the same rooms on several machines, with Docker Compose
  - `uptime`: looks at web sites, with a supervisor for each, settings in YAML, and a status page
  - `guessing`: the game of the second chapter of the book, in two small files
  - `log_report`: a tool for the command line that sums up logs, with a task for each file
- `programs/`: programs that try out the language and the runtime, and `programs/project` is one with packages
- `src/syntax/`: lexer and parser, compared with the parser of PL Studio in its tests
- `src/check/`: modules, types, and whether every case is covered.
- `src/bundle.rs`: `swarm build`
- `src/library/`: the library, with a file for each module
- `src/compile/`: one copy of a function for each set of types, last uses, machine code
- `src/rt/`: the runtime
- `src/docs/`: `swarm docs`
- `docs/`: the book and the reference
- `src/lsp.rs`, `editors/`: help in editors, see `editors/README.md`
- `tests/`: whole programs and what they have to print

## What is missing

[How it runs](docs/reference/runtime.md) tells about memory and threads, and
[Running it for real](docs/guide/production.md) what to know before others depend on it. [When something goes
wrong](docs/guide/trouble.md) is about copies of the data, the way back and alarms.

# Tetramorium

A small, statically typed programming language with actors built in: the concurrency model of Erlang, with typed
messages, and compiled to machine code.

*Tetramorium* is a genus of small ants, among them the pavement ant. Every ant is small and can be lost, and the colony
carries on. Actors are like that too. The command is `terium`.

```terium
actor Counter do
  state count: Int = 0

  on Add(n: Int), do: next with (count: count + n)
  on Total Int, do: count
end

fn main() do
  counter = spawn Counter()
  cast Add(2) on counter
  cast Add(3) on counter
  io.print(call Total on counter)      # => 5
end
```

- **Static, strong typing with inference.** Sum types, exhaustive pattern matching, generics, traits, no `null`.
- **Typed actors.** The compiler checks that an actor accepts a message, and that a reply has the type that the caller expects.
- **Fault tolerance.** Supervisors, links, monitors and registries. A crash ends one actor, and not the program.
- **Preemptive scheduling** on all cores. An idle actor takes 0.7 KB.
- **No garbage collector.** Values are immutable and reference counted, and mutated in place when that cannot be observed.
- **One program** has the compiler, formatter, test runner, language server, REPL, package manager, and a library with HTTP, WebSockets, TLS, SQLite,
  JSON, clustering, metrics and tracing.

> **This is an experiment.** The language changes with every version, nobody has audited it, and it runs on Linux only. Try it, but do
> not build your company on it yet.

**[Read the book](https://terium.editiano.com)**, which starts with the installation and a first program.

## Installing it

Every [release](https://github.com/bllyanos/tetramorium-lang/releases) has a program for Linux on x86-64. Unpack it, and put `terium` somewhere on your
`PATH`. Or build it, with [Rust](https://rustup.rs):

```sh
cargo build --release
ln -s "$PWD/target/release/terium" ~/.local/bin/terium
```

Then try it:

```sh
terium run programs/crashes.terium      # a single file
terium run examples/chat                 # a project
terium test examples/chat
terium build examples/users_api          # an executable that runs without terium
```

## Documentation

```sh
terium docs --serve      # http://localhost:4400
```

It has a guide, a language reference, and the API of the standard library. The sources are in
`docs/`, the doc comments of `src/library/`, and `tetramorium-spec.md`. All code in there is compiled and run by
the tests, so it stays correct.

- [Getting started](docs/guide/start.md), and [the rest of the book](docs/contents.md)
- [A ticket shop](docs/learn/index.md): a whole program in six parts, that goes wrong first
- [Actors and message passing](docs/guide/actors.md): what is special about Tetramorium
- [Comments and documentation](docs/reference/comments.md): doc comments, and generated pages for your own project

## Where things are

- `tetramorium-spec.md`: the language, exported from PL Studio
- `examples/`: whole projects, each with tests
  - `users_api`: users in a database, over HTTP. The place to start
  - `reminders`: accounts, sessions and forms in a browser, and scheduled jobs that survive a restart
  - `links`: a URL shortener. A table for frequent lookups, and an actor that saves clicks in batches
  - `chat`: rooms over WebSockets, with an actor for each room and each guest, and the history in a database
  - `chat_cluster`: the same rooms on several machines, with Docker Compose
  - `uptime`: monitors web sites, with a supervisor for each, configuration in YAML, and a status page
  - `deploy`: the state machine of the second chapter of the book, a deploy pipeline in two small files
  - `log_report`: a command-line tool that summarizes logs, with a task for each file
- `programs/`: programs that try out the language and the runtime, and `programs/project` is one with packages
- `src/syntax/`: lexer and parser, compared with the parser of PL Studio in its tests
- `src/check/`: modules, type checking, and exhaustiveness checking
- `src/bundle.rs`: `terium build`
- `src/library/`: the standard library, with a file for each module
- `src/compile/`: monomorphization, last-use analysis, code generation
- `src/rt/`: the runtime
- `src/docs/`: `terium docs`
- `docs/`: the book and the reference
- `src/lsp.rs`, `editors/`: the language server and editor support, see `editors/README.md`
- `tests/`: whole programs and their expected output

## What is missing

[Runtime](docs/reference/runtime.md) is about memory management and scheduling, and
[Running in production](docs/guide/production.md) about what to know before others depend on it.
[Backups and troubleshooting](docs/guide/trouble.md) covers backups, rolling back and alerting.

## Related projects

- [tetramorium-pg](https://github.com/bllyanos/tetramorium-pg): a client for PostgreSQL
- [tetramorium-orm](https://github.com/bllyanos/tetramorium-orm): an experimental ORM for SQLite and PostgreSQL
- [tetramorium-dashboard](https://github.com/bllyanos/tetramorium-dashboard): monitors a cluster in the browser
- [PL Studio](https://github.com/bllyanos/plstudio): the wizard and simulator in which the language is designed

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) says how to build, test and propose a change, and [SECURITY.md](SECURITY.md) how to report a vulnerability.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) has the licenses of the crates that are compiled into Tetramorium, and so into every program
made with `terium build`.

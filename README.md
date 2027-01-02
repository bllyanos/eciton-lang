<img src="logo/eciton.svg" width="96" alt="The head of an ant, the logo of Eciton">

# Eciton

**A programming language for servers that stay up.** Statically typed, compiled to machine code, with actors, supervisors and
clustering built in. When a part of your program crashes, that part is restarted, and everything else keeps running.

[Website and book](https://eciton.editiano.com) · [Getting started](https://eciton.editiano.com/guide/start.html) · [Standard library](https://eciton.editiano.com/library/index.html) · [Releases](https://github.com/bllyanos/eciton-lang/releases) · [Changelog](CHANGELOG.md)

```eciton
import io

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

An *actor* is a small process with memory of its own. Others can only send it messages, so there are no locks and no data races.
That is the concurrency model of Erlang, here with messages that the compiler checks.

> [!WARNING]
> **This is an experiment.** The language changes with every version, nobody has audited it, and it runs on Linux only. Try it, but do
> not build your company on it yet.

## What it has

- **Static typing with inference.** Sum types, exhaustive pattern matching, generics, traits, and no `null`.
- **Typed actors.** The compiler checks that an actor accepts a message, and that a reply has the type that the caller expects.
- **Fault tolerance.** Supervisors, links, monitors and registries. A crash ends one actor, and not the program.
- **Clusters.** Nodes find each other, and a registry finds an actor by its name on any of them.
- **Preemptive scheduling** on all cores. An idle actor takes 0.7 KB.
- **No garbage collector.** Values are immutable and reference counted, and mutated in place when that cannot be observed.
- **A library for servers.** HTTP, WebSockets, TLS, SQLite, JSON, background jobs, sessions, metrics, tracing, translations.
- **One program for everything.** Compiler, formatter, test runner, language server, REPL, profiler and package manager.

## Installation

On Linux with x86-64:

```sh
curl -fsSL https://eciton.editiano.com/install.sh | sh
```

[The script](install.sh) downloads the newest [release](https://github.com/bllyanos/eciton-lang/releases) from GitHub, compares its checksum, and puts `eciton` into
`~/.local/bin`. It needs no root, and the same line updates it later.

Or build it from source, with [Rust](https://rustup.rs). The first time takes some minutes:

```sh
git clone https://github.com/bllyanos/eciton-lang
cd eciton-lang
cargo build --release
ln -s "$PWD/target/release/eciton" ~/.local/bin/eciton
```

## First steps

```sh
eciton new hello              # a small project, with a test
eciton run hello
eciton new shop --web         # one with an HTTP server
eciton build hello server     # an executable that runs without eciton
eciton docs --serve           # the whole documentation at http://localhost:4400
```

There is support for [Neovim and VS Code](editors/README.md), and for any other editor that speaks the Language Server Protocol.

## Learning it

- [The book](https://eciton.editiano.com/guide/index.html), from the first program to a cluster in production
- [A ticket shop](https://eciton.editiano.com/learn/index.html): a whole program in six parts, that goes wrong first
- [Actors and message passing](https://eciton.editiano.com/guide/actors.html): what is special about Eciton
- [Running in production](https://eciton.editiano.com/guide/production.html): what to know before others depend on it

These are whole projects, each with tests:

| Example | What it is |
| --- | --- |
| [`users_api`](examples/users_api) | Users in a database, over HTTP. The place to start |
| [`reminders`](examples/reminders) | Accounts, sessions and forms in a browser, and scheduled jobs that survive a restart |
| [`links`](examples/links) | A URL shortener. A table for frequent lookups, and an actor that saves clicks in batches |
| [`chat`](examples/chat) | Rooms over WebSockets, with an actor for each room and each guest, and the history in a database |
| [`chat_cluster`](examples/chat_cluster) | The same rooms on several machines, with Docker Compose |
| [`uptime`](examples/uptime) | Monitors web sites, with a supervisor for each, configuration in YAML, and a status page |
| [`deploy`](examples/deploy) | The state machine of the second chapter of the book, a deploy pipeline in two small files |
| [`log_report`](examples/log_report) | A command-line tool that summarizes logs, with a task for each file |

## Related projects

- [eciton-pg](https://github.com/bllyanos/eciton-pg): a client for PostgreSQL
- [eciton-orm](https://github.com/bllyanos/eciton-orm): an experimental ORM for SQLite and PostgreSQL, with [its own documentation](https://eciton.editiano.com/orm/)
- [eciton-oauth](https://github.com/bllyanos/eciton-oauth): login with Google, GitHub and others
- [eciton-s3](https://github.com/bllyanos/eciton-s3): files in Amazon S3 and other object storage
- [eciton-markdown](https://github.com/bllyanos/eciton-markdown), [eciton-xlsx](https://github.com/bllyanos/eciton-xlsx) and [eciton-pdf](https://github.com/bllyanos/eciton-pdf): Markdown to safe HTML, spreadsheets, and the text of PDF files
- [PL Studio](https://github.com/bllyanos/plstudio): the wizard and simulator in which the language is designed

## The name

**Eciton** /ˈɛsɪtɒn/, say *ESS-ih-ton*. It is a genus of army ants. They build no nest out of anything else: the ants hold on to
each other, and are the nest. Where a gap is in the way, some of them become a bridge. No ant is in command, and the colony
carries on when some are lost. Actors are like that too. The command is `eciton`, and files end in `.etn`.

## Inside this repository

- `eciton-spec.md`: the language, exported from PL Studio
- `programs/`: programs that try out the language and the runtime, and `programs/project` is one with packages
- `src/syntax/`: lexer and parser, compared with the parser of PL Studio in its tests
- `src/check/`: modules, type checking, and exhaustiveness checking
- `src/slim.rs`, `src/image.rs`, `src/bundle.rs`: `eciton build`, with the small runtime that programs begin with
- `src/library/`: the standard library, with a file for each module
- `src/compile/`: monomorphization, last-use analysis, code generation
- `src/rt/`: the runtime
- `logo/`: the logo, in a color for light and one for dark places
- `src/docs/`: `eciton docs`
- `docs/`: the book and the reference
- `src/lsp.rs`, `editors/`: the language server and editor support, see `editors/README.md`
- `tests/`: whole programs and their expected output

All code in the documentation is compiled and run by the tests, so it stays correct.

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) says how to build, test and propose a change, and [SECURITY.md](SECURITY.md) how to report a vulnerability.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) has the licenses of the crates that are compiled into Eciton, and so into every program
made with `eciton build`.

# Progress

Last updated: 2027-01-02

## Now

The basics of the language work from source to machine code. Nothing is half done.
It uses all cores.

## Done

- [x] Language design in PL Studio, exported to `eciton-spec.md` and `eciton-blueprint.json`
- [x] Lexer and parser, compared with those of PL Studio
- [x] Type checker: generics, exhaustive matches, typed messages and registries, modules
- [x] Machine code with Cranelift, compiled in memory
- [x] Memory: counted values, reuse in place, a heap for each actor
- [x] Actors: preemptive scheduler, actors with state, supervisors, registries, links, monitors, timers, bounded mailboxes, deadlock reports
- [x] Library: numbers, Decimal, text, lists, maps, bytes, files
- [x] `json` and `yaml`: one type for both, reading, looking inside, and writing any value. The YAML test suite passes, except for the cases about unknown tags, which are mistakes here
- [x] `eciton run`, `test`, `check`, `parse`
- [x] Completion that knows the types around the cursor (`src/suggest.rs`): a name that no program has is written there, and the checker says what it knew. A file with a syntax error is read without that function (`src/syntax/recover.rs`), only for editors
- [x] Language server: mistakes, hover, definitions, completion, outline. Tried in Neovim; the VS Code extension was only loaded, not used
- [x] Every function of the library stands in a module (`io.print`). Only `panic` and what makes a value are without one
- [x] The spec says so too: PL Studio has the choice "Where its functions stand", and the files here were exported with it
- [x] `io.inspect`: writes a value with the names of its fields, on several lines if it is wide, and gives it back
- [x] `actors.cast` and `actors.call`, beside `!` and `!?`, so messages stand in a chain of `|>`
- [x] `trait` and `impl`: functions that many types have, called as `Shape.area(x)`, in PL Studio, the spec and here
- [x] `protocol`: one address type for every actor that accepts the same messages, in PL Studio, the spec and here
- [x] `tcp`: `Listener`, `Socket` and `tcp.connect`, with epoll. 2,000 connections at once and 3,000 short ones leave nothing behind
- [x] The library has to be imported, in PL Studio, the spec and here. Editors add what is missing: a code action, all at once, or with a completion
- [x] `actors.as(who, Guest)`: an `Option` of the address with its kind
- [x] `files.read` and `files.lines`, which take a path
- [x] Tasks: `tasks.async`, `await` and `map`, after those of Elixir. 300,000 of them take 0.7 s
- [x] WebSocket: `http.websocket(start)` as the answer to a request. `WebSocket` is an actor like `Socket`, and `rt/websocket.rs` knows the protocol. Tried with the client of Node. About 70,000 echoes per second on one core, shared with that client
- [x] Formatter: `eciton format`, `--check`, `-` for stdin, and in the language server. It works on tokens and keeps line breaks, like gofmt, so long lines stay long. It compares the tokens before and after, and refuses if they differ
- [x] `files.open(path, access)`: an open file as an actor, which is read and written by messages
- [x] Language server: only what fits is offered in annotations, types and patterns, and first elsewhere. Definitions lead into the library: its files in this repo, or a copy in the cache
- [x] Language server: what a call takes while its arguments are typed, and a comment for every name of the library. Completion of `module.` works in files that are broken elsewhere
- [x] HTTP server: `http.serve(port, route)` and `HttpServer`, one function from `Request` to `Response`. HTTP/1.1 with open connections, chunks, limits and timeouts. About 32,000 requests per second on one core, shared with the program that asked
- [x] `Bytes`: data that is no text, as `b"..."`, with a module of its own. Files, `tcp` and the bodies of HTTP use it
- [x] A name for the whole value next to its pattern: `Request(path:, ..) as request`
- [x] `or` between patterns. The parser wants the same names on every side, the checker gives them one variable, and `check/pattern.rs` (`each_way`) writes out every combination, for what is covered as well as for the machine code: several ways, each with its own test of the condition, lead to one body
- [x] A loop that always ends in its first round is an error, `main` may return `Result[Void, E]`, and a name after `as` knows its variant (`Var.shape`)
- [x] HTTP follows RFC 9110 and RFC 9112 for what it does
- [x] `bench/http/run.py` compares the HTTP server with `net/http` of Go, `axum` of Rust and `Plug` on `Bandit` of Elixir, and `bench/report.py` makes `report.html` of the results and of this file
- [x] Actors that are gone leave nothing behind. A web server lost 48 bytes with every request
- [x] Connections without a thread of their own: a request takes two calls to the system. New connections take half the time of before, and requests over 1,000 connections a fifth to a third less
- [x] What is printed is there within 0.2 ms, also while the program computes. With one thread it came only when nobody had work
- [x] `json.read` and `yaml.read`: data right into a type, with `@json.Name` for other names
- [x] Annotations: `annotation Column(name: String)` and `@Column("name")`, checked, on types, shapes and fields
- [x] A name can hide one from outside its block, as in Rust and Elixir. A name of the state cannot get a value with `=`: that would change nothing
- [x] Memory goes back to the system when it gets quiet: a second with little to do, after a rush. After 1,000 connections a web server goes from 16 to 11 MB
- [x] The compiler to Go removed (`19734e9`). What is left in Go is in `bench`
- [x] Several threads: actors move freely between cores, `--threads=N`
- [x] `bench/languages/run.py`, with 2 cores and 1 GB each: as fast as Go at WebSockets, 1.2 to 1.4 times at HTTP and 2.7 times at a JSON echo. 2.9 to 3.5 times as fast as Elixir with Bandit at HTTP, and 2.1 to 2.6 times at WebSockets. axum does 1.3 times as many JSON echoes, 1.4 to 1.5 times as much other HTTP, and with small buffers 1.2 to 1.3 times as many WebSocket echoes. WebSockets held: axum with small buffers 120,000, Eciton 100,000, Bandit 30,000 to 50,000, Go 40,000, axum as it comes less than 10,000
- [x] A program that is asked to end (SIGTERM, Ctrl-C) finishes first: actors with `on Shutdown` hear it, the last that started first. `HttpServer` answers what it has begun, `jobs.Worker` finishes its jobs. Under load no request got lost
- [x] Limits for each actor: `actors.limit_memory`, by default a quarter of what the program may have, and `actors.limit_time`, by default 60 s for a request. Before, one request could take the whole server along
- [x] JSON goes right from text to values and back (`read_value` and `write_value` in `rt/json.rs`), 2 to 6 times as fast. A request no longer asks the system who sent it, and writes the date once a second
- [x] Starts, ends, monitors, tasks and connections no longer stop the other threads: with 4 threads 2.7 million starts and ends a second and not 0.5 (`bench/starts.etn`). The table of actors no longer grows with all that ever were
- [x] A queue for each thread, which others help with, and a lock for each actor, instead of one for all. `bench/cores/run.py` compares versions, and `tests/stress.py` looks for mistakes that are rare
- [x] Stacks no longer take 2 MB each (huge pages are off for them)
- [x] Small actors: idle actors have no stack, heaps start empty, stacks start small and grow
- [x] Module `args`: a struct from the command line, written in Eciton on top of `reflection`. Kept small on purpose
- [x] Module `reflection`: fields, shapes, annotations, comments and defaults of a type, and `build`. A type goes in as `Type[A]`
- [x] Module `validations`: rules as annotations (`Min`, `Max`, `Email`, `Url`), with numbers from a function, and every mistake at once
- [x] `delegate work(n)`: another process works out the reply, and the actor goes on
- [x] Messages with open types: `on First[A](of: List[A]) A`. Every use gets a handler of its own, also behind a protocol
- [x] A message with another number of values is another message, as with functions: `Query(sql)` and `Query(sql, values)`
- [x] SQLite in the module `sqlite`, with the crate `rusqlite`: values in places, rows right into types, transactions as functions
- [x] A database is an actor: every statement is delegated to a process of its own, with one connection that writes and up to four that read. What one actor sends stays in order (`src/rt/database.rs`)
- [x] Tables in the module `tables`: values that many actors look up without a message (`src/rt/table.rs`)
- [x] What a program needs around it: `system` (arguments, environment, `exit`), clocks and dates in `time`, `random`, input in `io`, writing and folders in `files`
- [x] Recursion that builds a list or a text takes no stack
- [x] `for (a, b) in pairs`, tuples with an order, `Void` instead of `Unit` with `Ok()`, and `pub` constants. A constant without `pub` is private now
- [x] An HTTP client of our own: `http.get`, `http.post_json` and `http.send`, which give a `Result`, with TLS from the crate `rustls`. No `curl` any more (`src/rt/client.rs`)
- [x] Module `log`: messages with values, as text or JSON, and to a collector of OpenTelemetry (OTLP over HTTP, as JSON) from a thread of its own (`src/rt/log.rs`)
- [x] Module `crypto`, with the crate `ring`: hashes, HMAC, passwords (Argon2id, with the crate `argon2`), signatures (Ed25519), tokens, and `seal` with `open` (`src/rt/crypto.rs`)
- [x] Module `kv`: typed values under ordered keys, on top of `sqlite`. Written in Eciton, only the keys as bytes are in `src/rt/key.rs`
- [x] Module `jobs`: work that does not get lost, with retries and jobs that repeat. Written in Eciton on top of `sqlite`
- [x] Module `clib`: programs for the command line with several commands, on top of `args`
- [x] `eciton build`: a program as a file of its own. In front is a runtime without the compiler (`src/slim.rs`, the program `eciton-rt`), and behind it the machine code with all that the runtime has to know (`src/image.rs`, written by `src/pack.rs`, put together in `src/program.rs` and `src/bundle.rs`). `eciton run` loads the same `Image` at once. The code never changes: whatever only a running program knows, like the address of a function of the runtime or a constant, stands in a slot behind it. There is no crate for loading it, as `link` in `src/compile/code.rs` needs few kinds of relocations. Released ones have two runtimes inside, and the smaller one has no SQLite and no TLS (feature `small`, `is_in_small` in `src/rt/library.rs`). `tests/as_built.py` runs all tests of whole programs through it
- [x] The old `File` value is gone, with `files.open(path)`, `read_all`, `read_line`, `write_line` and `close`, which crashed when something went wrong. An open file is always an actor, and PL Studio has the choice "An open file"
- [x] Forms and cookies: `validations.form`, `http.cookies`, `http.with_cookie`, `urls.encode`, and `kv.update_for` for limits. `examples/reminders` needed them
- [x] A pattern looks for a shape in the type of its value, so modules can have shapes with the same name. `Err(users.NotFound)` says it outright, and making a value takes the module where the name alone is not clear
- [x] `lists.first`, `last`, `find`, `any`, `all`, `take` and `drop`
- [x] A type can have its module in front: `row: users.Row`, `Address[users.Store]`. Types with the same name are shown that way in mistakes
- [x] Language server: every use of a name, and another name for it, in all files of the project (`src/names.rs`). The project is checked again afterwards, and nothing changes if a place would mean something else. Tried with every name of the examples
- [x] `bench/websocket/run.py`: 110,000 WebSockets at once with one core and 1 GB, 8.6 KB for each. Half of that is Linux, and the rest two actors: the `WebSocket` and the server of the program. Memory is what ends it. `--latency` measures a text and back: with 80,000 connections, where a tenth sends every second, 4 ms at the median and 7 ms at p99. Silent connections cost next to nothing. `--server plug` is the same with Bandit on Erlang/OTP 27: about 50,000 connections in 1 GB, and 80,000 if every process gives back its memory after 0.5 s, with about twice the CPU for each text and a similar latency
- [x] WebSocket client: `http.connect(url, start)`, also over TLS (`tls` of a `Connection` in `src/rt/actors.rs`). It begins on a thread, and then is one more connection among the others
- [x] `eciton docs`: a guide, a reference and the library as pages, with search, made from `docs/` and the `##` comments, also for any project. Code in there is checked, and run where it says what comes out. `--serve` shows it on this computer only, and `site/` is a program that serves it for others. The first check found that the README had TCP wrong
- [x] Texts and bytes taken apart in patterns: `"GET " + path`, `<<size: U16, data: Bytes(size) | rest>>`, and the same form makes bytes. The same trees as PL Studio for 340 small programs, right and wrong ones
- [x] The HTTP client keeps connections for the next request to the same place, for 30 s (`IDLE` in `src/rt/client.rs`): 3,000 requests to the same computer take 0.49 s and not 1.34 s, on one thread and without TLS, where it saves more

- [x] HTTP bodies in pieces: `http.stream` and `http.events` for answers, `http.save_body` and `http.fold_body` for requests, `http.download` and `http.fold_answer` for answers of others. 500 MB each way with 18 MB of memory

- [x] `r"..."` for texts without escapes, and an unknown escape like `"\d"` is a mistake
- [x] `regex`: patterns that take time in proportion to the text, looked at by the compiler if they are written out, and `@validations.Pattern`
- [x] Time zones: `time.zone("Asia/Jakarta")`, from the files of the system

- [x] Packages from Git: `eciton add`, `remove`, `update` and `fetch`, with `eciton.lock`. The first one is `orm`, an ORM in a repository of its own (`~/projects/eciton-orm`). The repositories of packages are called `tm-` and the name of the package, like `eciton-pg`, and the language itself is always Eciton in full
- [x] Versions: `CHANGELOG.md`, `eciton = "0.1"` in `eciton.toml`, and `ci/release.py`
- [x] `eciton help`: every command in `src/help.rs`, which fits into 80 columns. A new option belongs there as well
- [x] For coding agents: `eciton help <name or words>` (`src/docs/lookup.rs`, made from the same Markdown as the pages), `docs/reference/language.md` is inside of the binary, `llms.txt` from `docs/llms.md` and the menu, `--json` of `check` and `test`, `AGENTS.md` by `eciton new`. Left of issue 85: a bench with hidden tests
- [x] If a file cannot be read, `unreadable` in `src/check/mod.rs` collects the syntax errors of all files. `syntax::mistakes` goes on at the next line that begins a declaration
- [x] `ci/run.py`: every check in one command. Only by hand: `ci/github.yml` is the same for GitHub, and turned off

- [x] `tcp.open`: a connection that is read by asking (`pull` in `src/rt/actors.rs`), and TLS for it. The client for Postgres stands on it, `bllyanos/eciton-pg`, which is written in Eciton alone
- [x] `on Take Item from caller`: an actor keeps who waits and replies later with `actors.reply`. A `Caller` is an object that leads outside of the heap, like a table (`Door` in `src/rt/table.rs`): when the last one goes, whoever waits hears it in the next round of the thread (`FORSAKEN` in `src/rt/actors.rs`). Every `call` takes only the first answer
- [x] `eciton top`, `metrics` and `traces`. OTLP for all three signals (`rt/otlp.rs`), and Prometheus. Always counting costs 5% of a small HTTP answer, about 1 µs, spread over many places. Every request traced costs 25%, one of a hundred 10%

199 tests pass. About 5,000 programs with random mistakes did not crash the compiler.
- [x] Rules of a program's own for `validations`, and between fields: `impl Rules for SignUp`
- [x] Functions of C libraries: `extern "libz.so.1" do ... end`, and `calls_c` in `eciton.toml` for packages that do that
- [x] The HTTP client sends bodies in pieces: `http.upload` and `http.with_pieces`. 1 GB takes 20 MB of memory
- [x] Looking up a name is part of every timeout, and the addresses of a host are tried 0.25 s apart (`src/rt/dial.rs`)
- [x] TLS for `HttpServer` and `Listener` as `HttpsServer` and `TlsListener`, with certificates that change while the program runs
- [x] HTTP/2 (RFC 9113) in the server, without a new crate: h2spec passes 147 of 147 over TLS, and 146 on a plain port, which also has to take HTTP/1.1
- [x] Actors that sleep in the middle of a function only keep what is used of their stack: 2.8 KB instead of 5.5 KB, as much as in Erlang
- [x] Packages from a folder, for everybody or only here (`folders` and `places` in `src/packages.rs`, `Project::place`)
- [x] `assets` (`src/check/assets.rs`): files that are a part of the program, as constants
- [x] `eciton build --for`, and `ci/dist.py`, which makes Eciton for `x86_64-linux` and `aarch64-linux` on an old glibc (2.25)
- [x] The simulator and the spec of PL Studio have the whole library, from its own sources
- [x] `on Start` (`News::Start` in `serve`, `src/rt/actors.rs`), names that take tuples apart in lambdas and loops, and what was missing in `strings`, `lists`, `maps`, `options` and `results`
- [x] Fields as values (`field_itself` in `src/check/expr.rs`), `kv.watch`, `jobs` on Postgres, and structs in tuples from one row
- [x] `--watch` (`src/watch.rs`), `eciton new` (`src/new/`), `eciton repl` (`src/repl.rs`, `src/check/talk.rs`), `--coverage` (`src/coverage.rs`) and `--profile` (`src/profile.rs`)
- [x] For web applications: gzip of our own (`src/rt/gzip.rs`), files, ranges and ETag, `sessions`, limits, CORS and CSRF, `html"..."` (`src/check/html.rs` finds where each value stands, `src/rt/html.rs` escapes it), `mail`, and `openapi` (`src/compile/schema.rs`)
- Cluster: nodes meet over TLS 1.3 with a key made of the secret (`src/rt/nodes.rs`), values go over by their type
  (`src/rt/wire.rs`), and the rest is in `src/rt/actors/far.rs`. `tests/cluster.rs` runs several processes and cuts the
  net between them, and `tests/cluster_stress.py` kills, freezes and splits five nodes under load.
- `topics`: publish and subscribe with types, on one node or all of them (`src/library/topics.etn`, `src/rt/actors/topics.rs`)
- `tests/leaks/run.py` lets actors end in the middle of everything and looks what stays behind, by where it was made. It is a part of `ci/run.py`
- [x] What strangers send: a review of everything that reads it, with 13 mistakes that are fixed, `tests/hostile/run.py`, which does all of it again, and `tests/fuzz.py`, which throws broken input at 12 parts of Eciton and learns from where it comes by. Both belong to `ci/run.py`
- [x] Limits for connections, at all and from one address
- [x] A guide for trouble: every command in it was tried, with SQLite and PostgreSQL 17, and the rules with `promtool`
- [x] `eciton do` and `[build] scripts` (`src/scripts.rs`): programs in `scripts/`, also inside of what `eciton build` makes. Each is compiled with a `main` of its own, and the executable has an image for each
- [x] `observer` and `cluster.watch_reports`: the numbers of `eciton top` for other nodes, over a topic of all nodes (`Reporter` in `src/library/cluster.etn`, `report` in `src/rt/metrics.rs`)
- [x] A crash says which actor, in which handler, and who called whom (`src/chain.rs`), as text and as attributes of logs
- [x] Why actors crashed, by place (`note_crash` in `src/rt/metrics.rs`), for reports and `eciton top --json`
- [x] Modules `sets`, `queues`, `ids`, all in Eciton. `lists.put` changes a list in place if nobody else has it, and the heap of `queues` rests on that
- [x] Module `terminal` (`src/library/terminal.etn` takes the keys apart, `src/rt/terminal.rs` has the terminal and gives it back however the program ends)
- [x] `files.watch` with inotify (`src/rt/watching.rs`), Linux only
- [x] `xml`, `toml`, `jwt` and `totp`, all in Eciton. Compared with expat, `toml-test`, OpenSSL and the examples of the standards. `toml` refuses `inf` and `nan`, as JSON has none
- [x] `crypto`: RSA (PKCS #1 with SHA-256) and ECDSA (P-256), with keys in the PEM format, taken apart in Eciton
- [x] `time.parse` and `time.format` with patterns, `tasks.retry`, `random.seed`, `strings.width` and `strings.normalize` (tables from `ci/unicode.py`)
- [x] A program only reads the bodies of functions in modules that it can come to (`within_reach` in `src/check/module.rs`), so a new module costs the others nothing. A test compares that with what the checker really uses
- [x] Module `csv`: the parser is Eciton, and cells become structs in `fit_cells` in `src/rt/data.rs`, with CSV as a fourth format of names
- [x] Module `urls`: one parser for programs and the HTTP client (`src/rt/url.rs`), with the fuzz target `address`
- [x] What the system has: `paths`, more of `files` (`src/rt/folders.rs`), `processes` (`src/rt/actors/processes.rs`), `udp`, `dns` and Unix sockets (`src/rt/actors/sockets.rs`), `archives` (`src/rt/archive.rs`, with the fuzz target `archive`) and `cron`
  - `locales`: everything is written in Eciton, and the data at the end of the file comes from `ci/locales.py`, out of the CLDR. English and Southeast Asia on purpose, as the user wants it lean. With the CLDR 48 that Node.js 24 has, 20,000 results were the same, but for `-0`, which is `0` here.
  - `texts` (`src/check/texts.rs`): the compiler writes a module out of `locales/*.yaml`. Its functions stand in the lines of the first file, so definitions, mistakes and crashes lead there. Only these functions take arguments by name (`Arg::Named`), as every language has another order. `{count}` is always an `Int`, so nothing changes in the code when a language with a plural comes
  - An actor of the library watches its owner with `watch(owner)` and not with `monitor`, as the owner can be gone already. `http.etn` still uses `monitor` for that
  - Other programs are signalled and asked for their end only with the lock of `CHILDREN`, so a number is never used after another process has it
  - The `Drop` of what an actor holds must not wait, as somebody may have the whole world for itself: use `aside`
- [x] For `eciton-graphics`: `F32` and `F64` in binary patterns, C libraries that belong to a package (`extern "native/x.so"`, embedded by `eciton build` and opened from memory), `SendBytes` on a WebSocket, and keys that go up and all mouse buttons in `terminal`
- [x] Defaults of fields are checked after all constants, so they can use them. `TypeDef.defaults` is a function that stands for what they call and read: a value that is built without some fields calls it, and so `order_of_constants` sees through it. What is read from data is checked after that (`Checker.unread`)

## Next

To choose from:

- [ ] Less work for each request in general: axum shows what is possible, with half the time of Eciton. Looked at on 2026-12-28: one `recv` and one `send` for each, half of the time is in the system, no function has more than 3 %, and allocating 10 to 15 %. A read buffer that is used again brought nothing. What is left are fewer allocations
- [ ] Less work for each request with very many connections: from 200 to 1,000 it goes from 20 to 28 µs, and Go stays at 24. Probably memory that is not in the cache, but nobody has looked yet
- [ ] More for `tcp`: whole lines instead of pieces, listening at one address only

- [ ] A name for several bounds at once. `[T: Num + Ord]` works, but has to be written in every signature

## Later

- [ ] Packages from a folder beside the project, to work on both at once

## Known limits

- Packages: only versions that are tags, no branches or commits. No versions like `1.0.0-beta`. A package cannot say that it does not work with a newer version of another.

- One actor that very many others ask at once is its own limit: 32 actors that do nothing else ask it 2.0 million times a second with 1 thread, 3.6 million with 4 and 1.8 million with 8, where the threads mostly wait for its mailbox. If each does 1 µs of its own work between, more threads help up to 8.
- A start with a name or under a supervisor, a link and a crash still need the world for themselves for a moment. A program that mostly does those gains little from more cores.
- A function of the library, like `strings.replace` on a very long text, is not interrupted halfway.
- What different actors print at the same time can come in any order. `--threads=1` always gives the same.
- One expression with 100,000 terms takes about 5 s and 1.1 GB to compile.
- The script that made `tests/oracle.json` is not in this repository, so the file cannot be made again without writing it anew.
- A name whose search hangs leaves a thread behind until the system gives up, at most 256 of them.
- A server that does not know `expect: 100-continue` costs a second for each large body.
- One certificate for each server, and none asked of clients. No priorities of HTTP/2. The client only speaks HTTP/1.1.
- ARM is only tested in emulation, which does not show mistakes in the order of memory. `tests/stress.py` with a scatter build belongs on a real one first.
- A static build with musl works, but starts of actors are five times slower, so there is none. Programs do not run on Alpine.
- The call chain of a crash has no functions that ended with a tail call, and stops counting at 1000.
- `--profile` cannot see functions that ended with a tail call, helper threads and waiting, and `eciton top` cannot start it.
- Values in `eciton repl` stay in memory until it ends.
- Packing costs: an answer of 8 KB goes from about 13,000 to 5,400 requests per second on one core. Below 1 KB nothing is packed.
- `mail` makes a connection for each mail, and addresses only have English letters.
- `openapi.check` cannot find routes that nobody described.
- A cluster is a full mesh, for dozens of nodes. `link` and `under` do not reach other nodes, and a supervisor that is the
  same on all nodes cannot have a child with a name `across nodes`.
- A trace does not go on in those who listen to a topic
- A topic across nodes loses values when a connection breaks, and nobody is told

## Decisions

- **Cranelift, not Go.** The spec was exported while Go was the target and still says so. It should be changed in PL Studio and exported again.
- **Own scheduler**, preemptive, so one busy actor cannot stop the others.
- **Whoever has nothing to do waits for news about connections**, instead of a thread that only does that and hands everything on. The system tells each change once (`EPOLLET`), so what is known about a connection is forgotten before somebody tries to read or write, and never after.
- **What is begun gets done first.** News about connections waits until no actor is ready, at most 0.2 ms, so an actor with 1,000 connections works on few at a time, whose memory is still in the cache.
- **`on Shutdown` is only a message with a name that Eciton knows**, like `Down`. No new keyword, nobody has to register, and a test can send it. The order is that of the numbers of actors, backwards, which is that of a supervisor.
- **The call chain of a crash is found when it crashes, and nothing is noted before.** The unwinder of GCC gets one rule for all compiled code (`__register_frame`: the frame pointer says everything), so it goes through the runtime and from one stack to another as well. Lines come from the source locations of Cranelift, only for calls. A return address without a known call is left out.
- **Keys of registries stand in the log, values of messages never do.** The key is the name that `address.name` shows anyway, and without it nobody knows which of a thousand rooms it was. The docs say so.
- **Too much memory is noticed by the heap, and the crash comes at the next step** (`look_soon` takes the fuel away). In the middle of the runtime an actor may hold a lock. So a single function of the library can go beyond the limit.
- **An actor sets its own limits**, as with `process_flag` in Erlang. A route runs in the actor of its request, so it needs no settings of the server for that. `main` has none, as a program can be only that.
- **Two ways through JSON.** The quick one knows only what is right and gives up at anything else. Then the slow one, through a tree of `Data`, finds the mistake and says it well. A test gives both the same broken texts and compares. YAML, databases and forms only have the slow one.
- **No LTO.** It made nothing measurably faster, and a build takes 5 minutes instead of one.
- **Two ways to the world: `shared` and `locked`.** What happens all the time is done by all threads at once, with a small lock for each actor and each connection (`grip`). That includes most starts and ends. What concerns several actors at once, like names, supervisors, links and crashes, has the world for itself, and that code stayed as simple as it was with one lock. `locked` waits until nobody is in `shared`.
- **What goes away stays in memory until nobody can be looking at it** (`Graves`). Whoever is in `shared` may have found an actor just before it went. Every thread counts how often it goes in and out of there, so once all of them were outside, the memory goes back. Nobody has to count who looks at what.
- **Few arenas of `malloc`** (`share_arenas`): one per thread that runs actors, and one more. glibc would give up to eight for each core to threads that help, and what is free in one of them nobody else uses. A soak of 48 hours grew slowly from that, with nothing lost.
- **An actor is ready where the one runs that woke it**, as the message is in that cache. Others take half of a queue only if more than 20 µs of work waits there (`WORTH`), or its thread is busy with one turn for 50 µs (`LONG`). Time that went into waiting for a lock does not count as work, or helpers would call for more helpers. Before, a limit on how many actors run at once did that (`LOCKING`), and is gone.
- **Ends that take others along wait until nobody runs**, so an actor is never stopped in the middle of something. That is at most one turn away.
- **A small stack first, a large one when it is full.** A stack cannot move, as machine code holds pointers into it. So the function that has no more room runs on a second one (`grow`), and comes back.
- **`1 + itself(...)` is not made into a loop**, as adding in another order could overflow where the program did not.
- **Modules of the library are imported** like any other, `import io` too, so the first lines of a file say what it touches, and types like `Request` or `Text` are only there for who wants them. A missing import is one mistake for each module, and editors can add it. A file of the program cannot have the name of one. Plural names (`lists`, `files`) leave the singular to variables. Names in PascalCase, like `Lists.map`, were thought about and left out: they read oddly.
- **Tables are parts with a lock and a heap each**, outside of all actors. What goes in or out is copied, so no count is ever touched by two threads. An actor never pauses or crashes with such a lock. A heap goes without looking at what is in it, so it has a list of what leads to tables from there. A table that holds itself, through one in its values, never goes.
- **`Table` and `View` are two types**, not one with a rule: who may write is seen in a signature. A `View` may show its values as something wider (`Address[Protocol]`), a `Table` may not, as somebody could put another actor in.
- **Values have no methods, and `|>` is the main style.** `value.name()` was a second way to say the same, so it is gone. `?` after a step counts for the whole step: `x |> f(y)?` is `f(x, y)?`. Both are choices or rules in PL Studio, and the design `eciton` saved there has them.
- **Messages are no values**: `actors.call(to, Total())` looks like a function, but the message is written there, so everything about it is checked. A type for messages would only be needed to store them or to hand them on.
- **A handler says its next state at its end**, together with the reply: `reply left with (count: left)`, or `next with (...)` without one. `next count = ...` in the middle looked like an assignment, and needed rules for loops and for two of them. It is what `{:reply, left, left}` is in Elixir, with names. All of it is worked out first, so a `?` in there changes nothing.
- **A name nobody uses is a mistake**, and `# --ignore` at the end of its line allows it. Not `_name`: that would be a second way, and the name has to change once it is used.
- **What follows the file on the command line is for the program**, as with Node and Python, so what is for `eciton run` stands before it.
- **A database has a thread of its own**, which does one thing after the other. Whoever is in a transaction holds it, and everybody else waits in line. It is a value and no server, as messages have no types to fill in and a row can become any type.
- **A statement never leaves a transaction open.** `begin` by hand is a mistake, so a crash can always undo it.
- **A struct is made by name, and a shape of a type also in order**, like a message. So a struct is easy to tell from a shape, and `Config("port")` stays short.
- **Messages are said with words**: `call Total() on counter within 500` and `cast Add(1) on counter after 500`. `!` and `!?` stay as short forms, and in a chain the address comes from `|>`: `counter |> cast Add(1) |> call Total()`. `on` is only a keyword after a message. One that carries nothing is only its name, also where it is declared: `on Total Int, do: count`.
- **An actor only says `on Total Int`**, and whoever sends the message picks `call` or `cast`. A reply to a cast is dropped, and a call without a reply waits until the message was handled.
- **`?` right after a message is about its reply**: `log !? Size()?` is `(log !? Size())?`, as with a step of `|>`. A message is never a Result, so nothing else could be meant.
- **Rules of a program's own are a trait, and not an annotation with a function.** Annotations stay data that is written out. `validations` looks for an `impl Rules` of every type in a value, and all rules are asked each time. What a database knows is no rule: whoever saves finds out, and gives a `Problem` too.
- **`json.read` only looks at types, and never at rules.** It is the low level, and `validations.json` stands on top of it. The same goes for `yaml.read`.
- **A moment is an Int**, milliseconds since 1970, and `Date` is only for its parts. Everything is in UTC. All chance comes from the system, so there is no weak one to take by mistake.
- **Traits are said, not guessed**: a type has one through an `impl`, in the file of the trait or of the type. Their functions are called by the name of the trait, so nobody has to guess where `area` comes from. There is no `module` keyword: a file is a module, which already gives the struct + module of Elixir.
- **Protocols go by shape**, so an actor does not name them. What leads to an actor stays `Address[X]`, for actors and protocols alike.
- **Comments in `##` describe what follows**, as the spec says. Editors show those and no others.
- **JSON and YAML give the same type, `Json`**, and have parsers of our own. What would lose something silently is a mistake: too big whole numbers, unknown tags, a key that is there twice in YAML.
- **Tasks belong to who started them.** Unlike in Elixir a crash does not take that actor along: `tasks.await` gives a `Result`. The module is `tasks`, so a variable can be called `task`.
- **A request goes over a connection from before only if that is safe.** Servers close who is silent, maybe at the same moment. `GET` and the like are asked again on a new connection. `POST` is never sent twice, so it only takes a connection that was used in the last 4 s.
- **Patterns cannot go wild.** All ways are followed at the same time (`src/rt/regex.rs`), so there is no pattern that takes forever for some text. That rules out `\1` and looking around. It is our own, to keep the dependencies few.
- **A pattern is a text, and not a type of its own.** One that is written out is checked by the compiler, and every thread keeps the last 200, so nobody has to prepare one. One from outside goes through `regex.check`.
- **A moment has no zone.** Only what shows or reads a date takes one, so nobody can compare two moments wrongly. Zones come from `/usr/share/zoneinfo`, as they change several times a year and a program would keep old ones.
- **A body is `Here` or `Coming`**, and not always bytes, so nobody can take a large one that did not come yet for an empty one. The functions of `http` take both, and most routes only use `http.body_text`.
- **A body is pulled, and not pushed.** The connection reads only when the route asks for the next piece, so whoever sends faster than it is used has to wait, by the means of TCP. `Pull` carries the number of the request, so nobody can read the body of the next one.
- **An answer in pieces has an actor for the connection (`Stream`) and one for what makes it.** So an actor like a chat can send to a `Stream` too, and a stray `Send` after the end reaches nobody. The connection goes on with a new `HttpConnection`. `cut` in `src/rt/actors.rs` ends the maker when the other side is gone.
- **No port for looking in.** `eciton top` asks with SIGUSR1, and the answer is a file of mode 0700. It first looks for the thread `eciton-signals`, as that signal ends other programs. A port would be one more thing to protect.
- **A `call` has its step at the one who asks, and a `cast` at the one who does it.** So waiting in the mailbox is in the time of a call, and there is one step for each message. Actors of the library, but `Database` and `OpenFile`, have none (`Spec::is_quiet`).
- **Packages are read out of Git and never checked out.** `git cat-file` gives the files, so no hook, filter or link of a stranger does anything. Git does the net and the keys, and so there is no new dependency.
- **Two versions of a package can live in one project** if they do not fit together. The second one stands in the `packages/` of whoever needs it, and an import looks outwards from its own package.
- **Until 1.0, the second number of Eciton is the one that breaks things.** A project says `eciton = "0.1"`, and an installed version that fits takes over by itself.
- **The HTTP server stops at the protocol.** Reading requests safely belongs into the library, as everybody gets it wrong in another way. Routes are patterns of a function. Sessions, templates and the like are for packages.
- **What comes from outside is `Bytes`**: the body of a request or response and what a TCP connection receives. `strings.from_bytes` makes a text of it and gives a `Result`, so nothing that is no text gets lost silently. Bytes are a view, like lists: a piece costs nothing, and a text shares its memory with its bytes.
- **HTTP is read strictly**, so what could be read in two ways is refused. It follows RFC 9110 and RFC 9112. Still missing: TLS and HTTP/2 (RFC 9113), in this order. A request runs in a server and not in a function, as a function that crashes ends the program.
- **The color of Eciton is sage green** (`#64906c`, on dark `#a3c4a4`). In charts Go has its own light blue, Elixir purple and Rust orange. The website is neutral, near black on white or the other way round, with yellow only as an accent, and headings in Archivo. A whole page of yellow hurt the eyes.
- **The front page is water written in letters, in calm rain, like in the music player Ecitone** (`docs/home.js`). The word, the number, the tree and the cluster are written in the same letters, and a ring brings what changes in them. It was made of ants and then of solid yellow shapes before. A 2D canvas and no WebGL: only letters that change are drawn, about 4,000 a second, so it works without a GPU, and there is one way to draw and not two. It stays away from the text, draws 30 pictures a second at most, and none while nobody sees it. With `prefers-reduced-motion` it stands still, and without JavaScript `docs/home.md` has a picture of it in letters.
- **`examples/` holds whole projects only**, each like a real program and with tests. What shows or tries out one thing goes to `programs/`. A test runs those of every example.
- **A book, a reference and a library.** The book (`docs/guide`, `docs/learn`) is written like The Rust Programming Language: chapters with numbers that build on each other, prose that begins with a problem or a first try that fails, listings with the name of a file, a summary at the end, and two projects. `docs/reference` has the rules, and library pages are like those of Elixir: a summary, then each function with its signature and a way to its code. The shell of the pages moves like that of Svelte's documentation. Stories about real programs only say what really happened.
- **Documentation has one source for every fact.** Signatures come from the checker, descriptions from comments, choices and grammar from the spec of PL Studio, and only the book and the reference are written by hand. Crate `pulldown-cmark` reads the Markdown.
- **One Rust program.** No JSON between the stages, and no second process.
- **Constants cannot be declared twice** at the top level, though the PL Studio simulator allows it. Inside a function a name can get a new value anywhere, also in an inner block.
- **C stands in a block with the name of its library, and nothing of it is `pub`.** So whoever looks for what can break a program only looks into files with an `extern`, and a project has to trust each package that does it. Functions with `...` are refused where we know them, as they are called in another way on some computers.
- **A body that goes out is made like one of `http.stream`.** `Stream` is a protocol, with one actor for responses and one for requests. The function can run twice, as a redirect may need the body again.
- **An actor takes all of its mailbox at once.** It needs the lock for that, and all who send want the same one. So up to 16 more can be on their way than `MAILBOX` says. A `call` finds room up to 1,024, as whoever calls waits anyway. Tried and given up: actors that stay at one thread (no difference), and threads that leave each other alone while many wait for a lock (good if actors only ask, but it halved those that also work).
- **The system looks up names, in a thread that can be left behind.** A resolver of our own would not know `nsswitch.conf`.
- **Only who sleeps for long gives its stack back.** `Sweep` goes through all actors, a page of them each millisecond, and packs those that slept since it came by the last time. It comes less often while it finds nothing, down to every 32 seconds, and not at all while nothing happens. What was on the stack goes back to the same addresses, so pointers in there stay right. With `--features scatter` every pause does it.
- **A package from a folder is no link in `packages/`.** Only what opens a file or shows its name knows about it, so editors go to the real one. `eciton.local.toml` never changes `eciton.lock`, so nobody commits what only works on one computer.
- **Files of a program are named by a literal path**, and not in `eciton.toml`, so the compiler checks them and there is no second list to forget.
- **`on Start` is a handler and no message.** Nobody can send it, unlike `Shutdown`, so it is sure to run once and first. `spawn` does not wait for it.
- **Taking tuples apart in a lambda or a loop is done by the parser** (`names` and `take_apart` in `src/syntax/parser.rs`), which puts `a, b = whole` at the start of the body. Only `(a, b) -> ...` where one value is wanted needs the types, so the checker does that.
- **`options` and `results` have the same names for the same thing**: `map`, `then`, `all`, `unwrap`, `unwrap_or`.
- **`maps.update` puts the first value in the place of the old one while the function runs**, so what is inside can change in place.
- **`Type.field` is a value of its own type `FieldOf`**, lowered as `reflection_field`. It keeps the layout of `Field`. An `Option` around its type is taken off, as one compares with what is inside.
- **`kv.watch` uses temporary tables and triggers** on the connection that writes. `src/rt/database.rs` looks for news after each commit, and only once somebody watches.
- **A missing `end` is found by columns** (`without_end`, `end_too_many` in `src/syntax/parser.rs`), and only after the parser cannot go on. So a program that is right never depends on how it is indented.
- **`?` in a test is a `match` that panics** (`or_fail` in `src/check/expr.rs`), as nobody is there to get the error. Inside of a function without a name it returns as always.
- **`eciton check` looks at all of `src/`** (`Project.own`), and says which files nobody imports. Those with a `main` and those of packages are left out of that.
- **`jobs` knows databases only through its protocol `Statements`**, and asks `select version()` which one it is. It looks for work every 250 ms, as `NOTIFY` takes a lock of the whole database at every commit. A topic of the program wakes it sooner. With a paused clock and SQLite it sleeps until the next `starts` instead, at most an hour.
- **No tokens against CSRF in forms**: browsers say where a request comes from, and `http.same_origin` looks at that.
- **`http.html` takes only `Html`**, and `html.Html(text)` is the one way to vouch for a text.
- **`openapi` takes examples and no types**, as `List[User]` is no value, and an example shows more.
- A cluster is a module and not a primitive, as few programs need it. Only `across nodes` and `unless taken` are syntax.
- An actor of another node has a number here too, with the place of its node in the upper 20 bits. Whoever only looks
  among the actors here does not find it, so code that does not know about clusters stays right.
- Every node keeps all who claim a name, and the oldest counts. With only one of them kept, nodes disagreed after the
  net was torn apart: the stress test found that.
- Casts to another node have a window of 256 for each actor, and its node gives room back as they are handled. So
  mailboxes stay small on both sides, and nobody asks for each message.
- **Topics are a module and no syntax**, like `cluster`: few programs need them, and a type for the topic is all that the checker has to know. `watch` takes a function and no address, so each actor gets a message of the kind that it likes, and there is no message that all have to share.
- **Whoever publishes never waits.** With the mailboxes of actors one page that hangs would hold back all others. So each listener has a row of its own, and loses the oldest when it is full: the newest says more about how things are.
- **An address in a private network has no limit of its own unless the program says so.** It is often a proxy, and a limit would hit everybody behind it.
- **Slow work has two pools of threads**: 512 for what mostly waits, and one for each core for hashes of passwords. The first is large, as readers and writers of pipes can wait for each other. A hash that waited for a second is left out if the client of its request has closed the connection (`has_left`), and the request ends with 499. Only the actor of a request knows its connection, so this does not hold for an actor that hashes for others.
- **The hash of map keys has a secret that is made anew at each start.** `judge_of` in `far.rs` uses `mix`, which stays the same everywhere, as nodes have to agree.
- **A node that observes is one bit in the greeting** (`observes` in `src/rt/actors/far.rs`). It has links like any other, but nobody counts it, and it never decides who gets a name, as it comes and goes. It is as trusted as others, since it has the secret.
- **Compiled code takes from the heap of its actor by itself** (`make` and `give_back` in `src/compile/code.rs`), so the fields `free` and `classes` of `Heap` and the place of `Mine.heap` belong to what both sides know. It only works as compiled code never runs while another heap is in use.
- **The tests let Cranelift check its input** with `ECITON_VERIFY=1`. Programs do without, as it takes a fifth of the time to compile.
- **A value alone on a line is a mistake only if the line surely does nothing** (`only_has_a_value` in `src/check/body.rs`): operators, literals, constructors, and functions of the modules in `ONLY_VALUES` whose arguments do nothing either. `results.unwrap` can crash, and functions of a project can do anything, so those are fine. Examples in the documentation have `Project.shows`, and may show a value.
- **There are no variadic functions.** `io.print` is the only exception, in `call_odd`. A function of a program takes a list or a tuple.
- **Nobody looks into a module of the library that the program cannot come to** (`within_reach` in `src/check/module.rs`). It goes by the words in the code, so a module too many is possible and one too few is not. The test `the_whole_library_is_right` looks into all of them. What the checker makes is never given back, so `docs --check`, with its thousand programs in one process, needs memory for each.
- **Reports are a topic**, so nobody has to know who looks, and they cost nothing without a listener. They only have sums since the start, as a topic can lose a value.
- **Texts use the established terms** (variant, clause, guard, integer, string), in the documentation, the library and the messages. The sources still say `shape` and `versions` inside.
- **MIT or Apache-2.0**, like Rust, for all repositories of Eciton. Dependencies have to be permissive: `ci/licenses.py --check` is a part of `ci/run.py`, and fails for a license that is new.

## Numbers

One core, `--time`, 2026-12-23:

| Program | Time | Memory |
| --- | --- | --- |
| `programs/fib.etn` | 0.26 s | 7 MB |
| `programs/messages.etn` (3M casts, 1M calls) | 0.55 s | 7 MB |
| `programs/memory.etn` | 0.55 s | 68 MB |
| `programs/parallel.etn` | 0.84 s | 8 MB |

With `--threads=4` on that one core the times are within 5 %, but `programs/chaos.etn` goes from 26 to 39 ms.

Memory for each actor, measured with 100,000 of them, page tables included:

| | Eciton | Erlang |
| --- | --- | --- |
| Actor that waits for work, state of one Int | 0.7 KB | 3.0 KB (`gen_server`) |
| Actor after some messages, with a struct and a list | about 2 KB | not measured |
| Function that waits in the middle | 5.5 KB, and 2.8 KB after a second or two | 2.8 KB |

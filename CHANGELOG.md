# What is new

What programs notice. Until 1.0, a new second number means that something works differently, and what
to do about it stands under **Changed**.

## Unreleased

## 0.13.1 - 2027-01-02

### New

- `eciton build` writes machine code. An executable has neither the compiler nor the sources in it any more: it is about 7 MB and not 20, or 3.5 MB if the program uses neither SQLite nor the network nor `log`. It starts in a few milliseconds, as nothing is compiled then, and needs less memory: `examples/users_api` 9 MB and not 39 after its start. It is as fast as before.

### Changed

- An executable no longer contains the sources of the program. Names of functions, files and types are still in it, for the messages of crashes.
- An executable that uses neither the network nor `log` has no TLS inside. If `OTEL_EXPORTER_OTLP_ENDPOINT` is set for it, that has to begin with `http://`.
- `eciton build --for` compiles on your computer. It needs the Eciton of the other system in this version, as before.

## 0.13.0 - 2027-01-02

### New

- `eciton help` looks things up without a network, for the installed version: `eciton help lists`, `eciton help lists.map`, or words like `eciton help "random number"`. In a project, it also knows the packages. `eciton help language` prints the whole language on one page.
- `eciton check --json` and `eciton test --json` print what they find as JSON.
- `eciton new` writes an `AGENTS.md` for coding agents.
- `eciton docs` makes an `llms.txt` with a link to every page as Markdown. `docs/llms.md` replaces what stands at its top.
- The docs have [the whole language on one page](docs/reference/language.md), [Coming from another language](docs/guide/coming-from.md) and [With an AI agent](docs/guide/ai-agents.md), with a prompt to copy.
- `csv.read_each` decodes every row on its own, with the number of its line. A broken row does not stop the others.
- `io.print_error` writes to standard error.
- `http.header(response, "etag")` returns one header of a response, whatever the case of its name.
- A package can work with several versions of Eciton: `eciton = ["0.12", "0.13"]` in its `eciton.toml`. Eciton 0.12 and older cannot read such a list.
- `eciton docs` of a project also has the modules of its packages, in the versions that the project uses. With a `docs/contents.md` of its own, it has what that asks for, as before.

### Changed

- `eciton add` and `eciton update` prefer the newest version of a package that is for this Eciton over a newer one that is not.
- The help of `args` shows the name of the program: `Usage: report [options] <file>`. `args.or_exit` and `clib.run` write errors to standard error.
- Commands that compile refuse to run in a package that a project has fetched, like `eciton docs packages/game`. They fetched its dependencies a second time, and then the project did not compile any more.

### Fixed

- The book told web pages to send changes of a topic straight to their WebSocket. A change could overtake the older snapshot, and the page stayed wrong until the next one. [Everybody watches](docs/learn/watching.md) shows the right way.
- Examples link `main` to the topmost supervisor. Without that, a server whose port is taken gave up, and the program went on without it.
- Hashes of passwords were still computed for clients that had gone away. After a flood of log-ins, the log-ins of others waited for all of them. Now such a request ends before its hash, if it waited for longer than a second. In the metrics it has the status 499.
- A program that waits for many things at once, like responses of other servers, held on to more and more free memory. Its threads now share what is free. The variable `MALLOC_ARENA_MAX` can change into how many parts it is divided.

### Better messages

- All syntax errors are shown at once, in all files that the command looks at, and not only the first one.
- A loop like `while i < 10` in which nothing can change `i` is an error, as it would never end.
- If a name is in another module, the message says where: `strings.join` leads to `lists.join`, and `read_text` to `read`.
- A variable that hides a module is named as the reason: `lists = [1, 2]` and then `lists.length(...)`.
- A value inside of an `Option` or a `Result`, where the value itself is wanted, comes with the ways to take it out.
- "expects Item, got Item" says in which two files the types are declared.
- A field that does not exist shows those that do.
- `await`, `lambda`, `f"..."`, `x ?? y`, `f(a)??`, `fn f() -> Int`, `for (i = 0; ...)`, `for a, b, c in` and a line that begins with `with` lead to how Eciton writes it.
- `eciton add` shows the line for `calls_c` if a package needs it.

## 0.12.0 - 2027-01-02

### New

- Binary patterns have floats: `<<x: F32, y: Little(F64)>>`, to construct and to destructure.
- A project or package can bring its C library along: `extern "native/libx.so"` is a path from the folder of its `eciton.toml`. `eciton build` embeds the library.
- `cast SendBytes(data) on socket` sends a binary message over a WebSocket.
- `terminal.Settings(releases: true)` tells an app with `Released(key)` when a key goes up, in terminals with the keyboard protocol of kitty. `mouse_moves: true` also sends the moves of the mouse.

### Changed

- `terminal` also reports the right and the middle mouse button, and `Mouse` has a field `button`. Check it for `LeftButton` if an app should only react to that one.
- Pages of `eciton docs` have a new look: black on marigold yellow, and headings in Archivo.
- An exhaustive `match` on a `Key` or a `MouseKind` of `terminal` needs a case for `Released` and `Move`, or `_`.

### Fixed

- The default of a field can use a constant: `timeout: Int = LIMIT`. The compiler said that it "gets its value further down", wherever it stood.
- A constant that needs the default of a field before its value is there is an error. It silently got a 0, or crashed for other types than numbers.
- `+` and other operators can follow the closing `"""` of a text.
- A timer that an actor starts for itself, with `cast Tick on self after 1_000`, ends when the actor crashes. It went on in the restarted one, so an actor that starts a timer in `on Start` had one more after each crash. The same applies to messages without `after` that it has sent to itself. Those of other actors still stay in its mailbox.

### Better messages

- If a project has the same name as one of its packages, an import that fails because of that says so.

## 0.11.0 - 2027-01-01

### New

- `?` works in a test: an `Err` or a `None` fails it with the error and its line, and the test needs no `Ok()` at its end.
- `assert.eventually_equal` waits until a function returns the expected value. If it fails, it shows both values, like `assert.equal`.
- Structs and actors of an imported module need no module in front, as the book always said: `User(name: "Ada")` and `spawn Room()`. If two imported modules have the name, the compiler asks which one is meant.
- `eciton check` also checks files in `src/` that nobody imports, and warns about them.
- `eciton test` prints the name of a test that runs for more than three seconds.
- `eciton help` lists all commands in groups, and `eciton help <command>` or `eciton <command> --help` shows the options of one. A wrong option shows only the help of its command.

### Changed

- `eciton check` can fail for a mistake in a file of `src/` that nobody imports. `run`, `build` and `test` still ignore it.
- If two imported modules of the library have a type with the same name, like `Settings` in `cluster` and `terminal`, the compiler asks for the module. Before, it silently took the first one.
- If a project asks for another installed version of Eciton, a line on standard error says which one runs.
- `eciton -v` prints the version, like `-V` and `--version`.

### Faster

- A job that the program itself adds starts at once, and no longer up to 250 ms later.
- In a test with `time.pause`, a worker of `jobs` on SQLite sleeps until the next job. A week takes less than a second, instead of about two minutes.

### Better messages

- For a missing `end` of a handler or of a function without a name, and for an `end` too many. A block that has its `end` in its own column is no longer blamed.
- For a keyword as a name, like a field `type:`, for `_ as name`, and for `|` inside of a pattern.

## 0.10.1 - 2026-12-31

### Fixed

- A constant can use every function of the library. `cron.parse`, `time.parse`, `locales.get` and `toml.parse` were refused there with "this needs `MONTHS`, which gets its value later".
- One wrong pattern no longer makes the compiler say of the branches below it that they never run.
- Messages from `cast ... after` arrive in the order in which they are due, also if more than 16 of them are due at once. Later ones could overtake them.
- When `terminal.run` returns, the usual screen is there again. Sometimes it came a moment later, and what the program printed first was gone with the screen of the app. If the app crashed right at its start, `terminal.run` could crash too, instead of returning an `Err`.
- If a registry has the name of a function or a constant in another file, the message says where both are. It named the wrong file.

## 0.10.0 - 2026-12-31

### New

- `or` between patterns: `"apple" or "pear" -> ...`, also inside of others, as in `Some(1 or 2)`. Names stand on every side: `Held(name) or Sold(name)`.
- `main` can return a `Result[Void, String]`, so `?` works there. An `Err` is printed to standard error, and the program ends with the exit code 1.
- After `Online(..) as here`, the compiler knows that `here` is an `Online`: `here.sent` and `here with (sent: 1)` work.
- `eciton test` takes files too, like `eciton test tests/users_test.etn`, and `--only="a guest"` only runs the tests with this text in their name.
- Functions that recognize an error of the library, so no program has to search in its text: `files.is_missing` and `files.is_denied`, `sqlite.is_conflict` and `sqlite.is_busy`, `http.is_timeout` and `http.is_unreachable`.
- `time.pause` pauses the clock of a test: it jumps to the next timer as soon as all actors wait, so a test of something that takes an hour takes no time.
- `assert.eventually` waits until something is true, for what another actor does at some time, and fails after five seconds or another limit.
- A crash says which actor it was, in which handler, and which functions called each other: `[Room rooms("attic") crashed in Look: ...]`, and below it `at first_tag room.etn:8` and `by render room.etn:14`. This costs nothing while the program runs. Keys of registries are in the log now, but never the values of a message.
- With `LOG_FORMAT=json` and in a collector, a crash has the attributes `actor`, `name`, `handler`, `place` and `chain`.
- `eciton top` shows the five actors with the longest mailboxes by their name.

### Changed

- A loop that always ends in its first round does not compile. `next` in every branch of a loop looked as if it changed the state in every round, and only did so once.
- For a field that is an `Option[Option[A]]`, `null` in JSON and YAML is `Some(None)` now, and only a missing field is `None`. Writing follows the same rule: `None` leaves the field out. So a `PATCH` can tell "remove it" from "leave it as it is". Before, both were `None`. A field that is an `Option[A]` works as always.
- Some errors have another text. A request that finds no server begins with `cannot connect to` and no longer with `cannot fetch`. A WebSocket that a server does not accept begins with `cannot open a WebSocket at`. If another program has locked an SQLite database, the error begins with `database is locked: `.
- A `call` that takes too long says which message it was: `Pool did not answer Take within 5000 ms`. Where a program or an alert looks for the old text of this or of a crash, it needs the new one.

### Better messages

- If an `end` is missing, the message says which block has none, and no longer stands at the end of the file.
- For an `if` without `else` whose value is used, a branch with several lines and no `do`, a field without a name like `Num(Float)`, `|` between patterns, and a name after `under`.

## 0.9.0 - 2026-12-31

### New

- The module `terminal`, for apps that react to every key: keys, the mouse, pasted text and the size of the window arrive as messages, and the terminal is as before however the program ends. `terminal.read_secret` asks for a password without showing it.
- The modules `xml` and `toml`, to read both formats, and to write XML.
- The module `jwt`, to sign and verify JSON Web Tokens with HS256, RS256 and ES256, and to read the public keys of a provider.
- The module `totp`, for codes from an app as the second step of a log-in.
- `crypto.sign_rsa` and `crypto.sign_ecdsa` sign with keys in the PEM format, as Google, Apple and GitHub ask for it. `crypto.sha1` and `crypto.hmac_sha1` are for old protocols.
- `time.parse` and `time.format` take a pattern, like `dd/MM/yyyy`. `locales.short_months` returns the short names of the months.
- `strings.width` and `strings.take_width` count columns in a terminal, where 茶 takes two. `strings.normalize` makes an é the same as an e with an accent.
- `tasks.retry` calls a function again until it succeeds, and waits longer each time.
- `files.watch` tells which files in a folder change.
- `random.seed` and the functions that begin with `next_` give values that can be repeated.
- A function without a name can send a message: `() -> cast Add(1) on counter`.

### Changed

- `terminal`, `xml`, `toml`, `jwt` and `totp` are names of the library now, so a file of a project or a package needs another one: `src/xml.etn` can become `src/feeds.etn`. The compiler says so where the file is imported.

### Faster

- Programs start sooner, as Eciton only reads the modules of the library in full that a program can come to. A small one is compiled in 16 ms instead of 19.

## 0.8.1 - 2026-12-30

### Fixed

- The language server answered with the error -32601 whenever the cursor stood where no name is, like on an empty line, and Neovim showed it.

## 0.8.0 - 2026-12-30

### New

- `bytes.inflate` and `bytes.deflate` read and write DEFLATE data without the head of gzip, as it is inside of zlib, PNG and PDF.
- What `eciton lsp` completes depends on the types around the cursor, and the best comes first:
  - Values of the type that is wanted stand on top: `lists.take(names, ` offers your numbers, and `lists.map(users, ` offers `user -> `.
  - After `|>` come functions that take the value on its left. After `name.` come the fields, and functions like `strings.upper`, which turn it into `strings.upper(name)`.
  - `uppe` finds `strings.upper`, and adds the import.
  - A `match` offers the variants that are missing, one by one or all at once. Below the clauses of a function stand the clauses that are missing.
  - `call ` and `cast ` offer messages together with an address that accepts them, like `Dim(by) on lamp`.
  - `User(` offers the fields that are not there yet, and `import ` the modules of the project, its packages and the library.
  - Types stand where a type belongs, declarations at the left edge, and nothing in comments and texts.
- `eciton lsp` has quick fixes for names with a typo, and for branches and clauses that are missing. It highlights the other places of a name, and dims what is never used.

### Changed

- **Tetramorium is now Eciton**, and its command is `eciton`. *Eciton*, say *ESS-ih-ton*, is a genus of army ants. For a program:
  - files end in `.etn` instead of `.terium`, and the project has an `eciton.toml` with `eciton = "0.8"`, and an `eciton.lock`
  - environment variables begin with `ECITON_`, like `ECITON_THREADS`
  - metrics begin with `eciton.`, like `eciton.actors`, so dashboards and alarms need the new names
  - the packages are in `eciton-pg`, `eciton-orm` and so on. Their modules are still `pg` and `orm`
  - the old names are not understood any more. Below, in the versions before this one, they stand as they were
  - nodes of this version and of 0.7 do not make one cluster
  - `install.sh` leaves an old `terium` where it is. It can be deleted.
- The language server looks at all open files at the same time, and not one after the other. With many open files, mistakes show up several times sooner.
- A syntax error does not hide the other mistakes of a file in the editor any more. Only the function or handler around it is left out.

### Fixed

- `crypto.is_signed` returned `true` for forged signatures if the public key was one of the few of *small order*, which belong to no
  secret key. Only programs that take public keys from strangers could notice.
- Password hashes were still computed for requests that had ended, for example over their time limit. After a flood of log-ins, the
  next ones waited for all of that.
- `sessions.finish_all` ended no session at all if the data of a single one did not fit its type any more, as after an update of the
  program. Such sessions end too now.
- Strangers at the port of a cluster could keep nodes from joining, with 256 connections that say nothing. The oldest of them has to go
  now, and an IPv6 network of a home counts as one address.
- If the system had no thread left for a new connection between nodes, that address was locked out until a restart.
- A task crashed with "this program has no input that is open" if a program with an `input` ended before it got that. Its outcome was right all the same.
- A large upload over a kept connection that had just closed could end with the status 417 of a server that does not know `Expect: 100-continue`. It is sent without the question now, as over a new connection.
- A clause without a body, like `fn f(1) do end`, is a mistake if the function gives a value. Such a program was compiled, and crashed when it used the value.

## 0.7.0 - 2026-12-29

### New

- `curl -fsSL https://terium.editiano.com/install.sh | sh` installs the newest version on Linux with x86-64, and updates it.
- Tetramorium has a logo, the head of an ant. It is on the pages of `terium docs`, and on `.terium` files in VS Code.
- `terium docs` can describe packages: with `modules/pg.md` or `library/sqlite.md` in `docs/contents.md`, a site has the pages of a package, or only some modules of the library. The [documentation of the ORM](https://terium.editiano.com/orm/) is made that way.
- `terium do seed` runs `scripts/seed.terium` of a project, and `terium do` lists all [scripts](docs/guide/tools.md#scripts). A package can have some too: `terium do orm.check`.
- `terium build` puts the scripts [into the executable](docs/guide/production.md#scripts-in-the-executable) that `[build]` in `terium.toml` lists, like `scripts = ["migrate"]`. Then `./server do migrate` runs it.

### Changed

- `terium check` also looks at the files in `scripts/`.
- The section `[build]` in `terium.toml` belongs to Tetramorium now, and only takes `scripts`.

### Fixed

- `reflection.name` and `Field.kind` no longer change if another module has a type with the same name. Before, `Club` became `shop.Club`, and the ORM looked for another table.
- SQL with a `savepoint` or `begin` that fails in SQLite returns its own error, and no longer the one about transactions.
- `terium docs` no longer runs the examples of the library for other projects. One of them always failed there.

## 0.6.0 - 2026-12-29

### New

- **`locales`**: dates, numbers, percentages, money and distances like "2 days ago" as people of a country write them, for English and all countries of Southeast Asia. `locales.choose` finds the locale that a browser asks for. The [guide](docs/guide/locales.md) has more.
- **Translations**: `import texts` makes a function of every text in `locales/en.yaml`, `locales/id.yaml` and so on. The compiler finds texts that a language lacks, values that a translation forgot, and names that no text has. See the [guide](docs/guide/texts.md).

### Changed

- **Amerta is now Tetramorium**, and its command is `terium`. *Tetramorium* is a genus of small ants: every ant is small, and the colony carries on. For a program:
  - files end in `.terium` instead of `.amt`, and the project has a `terium.toml` with `terium = "0.6"`, and a `terium.lock`
  - environment variables begin with `TERIUM_`, like `TERIUM_THREADS`
  - metrics begin with `terium.`, like `terium.actors`, so dashboards and alarms need the new names
  - PostgreSQL is in `tm-pg`, and the ORM in `tm-orm`. Its module is still `orm`
  - the old names are not understood any more. Below, in the versions before this one, they stand as they were.
  - nodes of this version and of 0.5 do not make one cluster.

## 0.5.0 - 2026-12-29

### New

- `jobs.schedule`: recurring jobs at the times of a cron expression, which survive a restart. A table from before gets the column that it needs.
- `HttpServerAt`: an HTTP server that only listens at one address, like `127.0.0.1` behind a proxy.
- `U64(18446744073709551615)`: a number that stands in a conversion never has to fit in an `Int`.
- **Other programs**: `processes.output("git", ["log"])` runs one, with a list of arguments and never a shell, and `processes.start` sends its output to an actor. A program ends with its actor, and leaves nothing behind.
- **Zip and tar**: `archives.pack` and `archives.unpack` for folders, `archives.zip` and `archives.unzip` in memory. Nothing in an archive can lead out of its folder, and there are limits for its size.
- **Schedules**: the actor `Cron` runs a function at times like `0 3 * * *`, in any time zone.
- **Files**: `files.glob`, `walk`, `info`, `copy_all`, `rename`, `delete_all`, `write_atomic`, links, and temporary files that go with their actor. The module `paths` joins, splits and compares paths.
- **TCP**: `LineSocket` and `ReadLine` for whole lines, `ListenerAt` for one address only, `UnixListener` and `tcp.connect_unix` for Unix sockets.
- `udp` and `dns`: single packets, and the addresses, mail servers and TXT records of a name.
- `system.host_name`, `cores`, `process_id`, `current_folder` and `environment`.
- **`csv`**: `csv.read` turns rows into structs by the names in the header, `csv.write` does the reverse, and `csv.fold` goes row by row through large files.
- **`urls`**: `urls.parse`, `write`, `join`, and query parameters. It reads addresses exactly like the HTTP client.
- **`sets`**, **`queues`** for what has a priority, and **`ids`** for UUIDs of version 4 and 7.
- `math` has powers, logarithms, trigonometry, bits, rounding to decimals, other bases, and `math.format` for numbers like `1,234.50`.
- Many functions for `strings`, `lists` and `maps`, like `strings.words`, `strings.wrap`, `strings.distance`, `lists.put`, `lists.window`, `lists.binary_search`, and `maps.merge` with a function for keys that are in both.
- `bytes.to_base64_url`, `bytes.from_base64_url` and `bytes.find_last`.
- Amerta is licensed under MIT or Apache-2.0, whichever you prefer. `THIRD-PARTY-LICENSES.txt` has the licenses of what is in it.
- **[The book](docs/contents.md)**: the guide is now one book in 17 chapters, from the first line to several machines. It has two projects, a deploy pipeline and a ticket shop, and three pages about which actors a program should have.
- The documentation, the compiler and the editor use the established terms: a `type` has variants, a function has clauses, and messages say `an integer` and `a string`. Only the wording is different, also in what JSON, validations and forms say about wrong input.
- [The built-in types](docs/types/index.md): a page for each, with what it looks like in memory, how to write it and take it apart, what is cheap, and good habits.
- `amerta docs` has a new shape: parts with menus at the top, chapters with numbers at the left, what is on the page at the right, listings with the name of a file and a number, and going to another page keeps the menu where it is. On a phone the bar is at the bottom, and the menu comes up from there. Modules begin with a summary, and every name leads to its code. `### [Title](page.md)` in `docs/contents.md` makes a chapter, and [Comments and documentation](docs/reference/comments.md) says how the rest is written.
- **Topics**: `topics.watch(ORDERS, order -> page |> cast Changed(order))` listens, and `topics.publish(ORDERS, order)` tells everybody who does. `ORDERS: Topic[Order]` has one type, whoever ends is forgotten, and a slow listener holds back nobody. `topics.across_nodes` reaches the listeners of all nodes of a cluster. The [guide](docs/guide/tasks.md) has more.
- Metrics about topics: `amerta.topics.listeners`, `.published` and `.lost`.
- `http.limit_connections(all, from_one)` and `tcp.limit_connections` say how many connections may be open: at all, and from one address. Without them there are limits too, by files and memory. Whoever comes when it is full hears 503. `amerta.connections.refused` counts them, and the log says so once a minute.
- [When something goes wrong](docs/guide/trouble.md) in the guide: copies of the data and how they come back, the way back to the version before, rules for alarms, and what belongs to a program that is open to everybody.
- `cluster.Settings(..., observer: true)` lets a program look at a cluster without being a part of it, like a dashboard. The other nodes do not count it, and it needs none of their code.
- `cluster.watch_reports(report -> ...)` hears once a second what each node is at, with all that `amerta top` shows. Nodes do nothing for it while nobody listens. The [guide](docs/guide/cluster.md) has more.
- Reports of `cluster.watch_reports`, and `amerta top --json`, say why actors crashed: the reason, where in the source, and how often.

### Changed

- **A value that nobody uses does not compile**, like `lists.append(items, 1)` or `n == 1` alone on a line. Give it a name, or write `_ = ...`.
- **`monitor` on an actor that has ended already** sends a `Down` at once. It crashed before.
- Warnings for `x: Float = 1 / 2`, which divides integers, and for `io.print("%d", n)`.
- **Programs start sooner**: machine code is made on several cores.
- **Making and taking apart values is faster**: structs and variants are made without a call into the runtime, a pattern takes over the parts of a value that nobody else holds, `match a, b do` and `match (a, b) do` make no tuple, and a `match` with many branches finds its branch at once.
- Mistakes say more to people who come from another language: `x += 1`, `a ? b : c`, `List<Int>`, `list.length`, comments with `//` and many others get an answer with how it is written in Amerta, and a name that does not exist brings the one that was probably meant.
- The compiler only looks into the modules of the library that a program can come to. `amerta check` of a small program takes a third less time, and `amerta docs --check` needs 3 GB of memory for the documentation of Amerta instead of 13.
- `http.encode` and `http.decode` are `urls.encode` and `urls.decode`.
- `lists.sort` and `lists.sort_by` on long lists take a third to a half of the time, and let other actors run meanwhile. NaN comes last.
- A redirect to another host only takes along headers that describe the request, like `accept`, and none that could be a secret, like `x-api-key`.
- All connections together hold at most a quarter of the memory for what is not complete. `AMERTA_MEMORY` says how much memory there is, in bytes.
- The pages of `amerta docs` are in the blue of rain instead of sage green.
- **swarm is now Amerta.** The name was taken by others, and *amerta*, "what cannot die", says what supervisors are for. For a program:
  - files end in `.amt` instead of `.swr`, and the project has an `amerta.toml` with `amerta = "0.5"`, and an `amerta.lock`
  - the command is `amerta`, and environment variables begin with `AMERTA_`, like `AMERTA_THREADS`
  - metrics begin with `amerta.`, like `amerta.actors`, so dashboards and alarms need the new names
  - PostgreSQL is in `amerta-pg`, and the ORM in `amerta-orm`, with the module `orm` instead of `sworm`
  - the old names are not understood any more. Below, in the versions before this one, they stand as they were.
- **`server Counter do` is now `actor Counter do`.** A "server" is a machine, or what speaks HTTP, and everybody calls the other thing an actor. Replace the word where something is declared. Nothing else is different, and the compiler says so where the old word stands. `HttpServer` and `HttpsServer` keep their names. In the documentation, the chapter is now [Actors and message passing](docs/guide/actors.md).
- `reflection.shapes` is `reflection.variants`, and gives a `Variant` instead of a `Shape`. Only the names are different.
- Nodes of this version and of 0.4 do not make one cluster, and say so in the log.
- `\x{` and `\u{` without a `}` in a regular expression are mistakes. The end of the pattern counted as one before.

### Fixed

- Two nodes of a cluster could get the same name of a registry `across nodes` at the same moment, if one of them heard late about the other. It was rare and needed a busy computer. The older actor stayed, and the other one ended.
- `panic`, `return` and `break` can stand where a value is taken apart, looped over or matched. The compiler crashed, or spoke of a type Never.
- Whether all branches are there took twice as long with every further parameter, up to a minute for 24 of them.
- `[a]when a > 1` no longer keeps the formatter from reading a file.
- A connection whose actor ends at once no longer crashes with "nobody is registered as ...".
- An actor that crashed when it divided a `Decimal` by zero left memory behind.
- NaN in `lists.sort` could end the whole program.
- NaN and infinity in the values of a log message cut off the line. They are written as texts now.
- Many pings or other small things from one client held up all others, and a connection kept the memory of its largest message.
- An answer with the status 205 has no body, also in pieces. Trailers over HTTP/2 that come too late end only their own stream.
- A body in very many tiny chunks costs little: those that are there together go on as one piece of up to 64 KB. Before, each was a message of its own, and 12 MB of them could keep a core busy for 15 seconds.
- In the pages of `amerta docs`, a link to a part of a page went too far down, as the space for the bar was counted twice.
- The pages of `amerta docs` on a phone: the menu covers the page and shows where one is, what is found stays on the screen, texts are smaller, and an iPhone does not zoom in at the search. Browsers no longer show a new page with an old style.
- A request with chunks was refused if the line with a size had exactly 1,024 bytes and arrived without its last one.
- **Memory that stayed behind** when a connection ended in the middle of something: two pieces of every `http.stream` that the other side broke off, 32 bytes of each WebSocket that said goodbye, and about 100 of each connection to an HTTPS port that does not speak TLS. Also a message whose sender was stopped while it waited for room. And an actor that lives long and opens many connections with `http.connect` kept a note about each of those that were over.
- When `main` ended while its tasks still ran on other threads, one of them could be taken apart in the middle of its work, and the program ended with a panic of the runtime. Now they stop first.
- **What somebody could do to a server from outside**, found by going through everything that reads what others send:
  - `{&a` as YAML ended the whole program. A mistake of Amerta itself with such data now ends one actor.
  - Many log-ins at once started a thread for each, until the system had none left. Now there are as many hashes at the same time as cores, and the others wait.
  - Somebody who asked over HTTP/2 and never read an answer could fill the memory.
  - Keys of JSON that were made for it kept a core busy for seconds or minutes.
  - YAML with aliases of a long text, and JSON with millions of wrong items, needed gigabytes. `validations.read` tells the first 100 mistakes now.
  - 256 strangers who never finished their greeting kept nodes out of a cluster. All of it has 5 seconds now, and one address gets 32 at a time.
  - `(?:(?i){1000}){1000}` and more of that in a regular expression never came to an end, in `regex.check` too.
  - The message of a crash could look like other lines of the log.
  - In a body in chunks, a line could have an end that others see and Amerta did not. That is a 400 now, and so are headers after the body that are none.
  - Many empty lines and very small chunks in one packet took far more time than others.
  - `range: bytes=0-9223372036854775807` was a 500.
- Decimals with very many digits took minutes to round, and long to compare and add. Now a million of them take a moment. JSON, YAML and forms refuse more than 1,000 digits for a `Decimal`, as to multiply them takes the square of that.
- Every file that a program opened as an actor left about 200 bytes behind.
- A `location` of 200 KB from another server kept a thread busy.

## 0.4.0 - 2026-12-26

### New

- **Programs on several machines work as one**, like in Erlang: `cluster.join` finds the others on its own, `cast`, `call`
  and `monitor` reach actors wherever they run, and `registry rooms: Room across nodes` has the same names on all of
  them. The [guide](docs/guide/cluster.md) has all of it, and `examples/chat_cluster` is a chat on any number of nodes.
- `spawn Room(name) as rooms(name) unless taken` starts an actor if its name is free, and gives the address of whoever
  has it either way. It also works without a cluster.
- Metrics about a cluster: `swarm.cluster.nodes`, `.sent`, `.received` and `.unsent`.
- `swarm top` shows the other nodes of a cluster: how far they are, and what goes there, comes from there and waits. The metric `swarm.cluster.latency` has the first of these.
- `docs/home.md` is a front page for `swarm docs`, over the whole width, with `docs/home.css` and `docs/home.js` beside it. swarm has one now, and its introduction is the first page of the guide.

### Changed

- An actor that is gone is shown with its kind, `Room#7` instead of `an actor#7`, if its address knows it.
- Nodes with the same name have a piece of their id behind it in the metrics, so Prometheus takes them.
- The pages of `swarm docs` are easier to read and to find one's way in: the parts of the site stand at the top, the menu only has the current one in groups, a module begins with a table of all it has, and code has a button to copy it. `### Name` in `docs/contents.md` begins a group.

## 0.3.0 - 2026-12-26

### New

- `on Start` in a server runs once before its first message, and again after every restart.
- A function with several names takes a tuple apart, to any depth, and so do loops: `lists.map(pairs, (key, value) -> ...)`,
  `(sum, (key, value)) -> ...`, `for i, (name, (x, y)) in ...`.
- `strings`: `slice`, `find`, `ends_with`, `split_once`, `lines`, `trim_start`, `trim_end`, `pad_start`, `pad_end`,
  `repeat`, `parse_float` and `parse_decimal`.
- `lists`: `group_by`, `unique`, `partition`, `filter_map`, `flat_map`, `flatten`, `count`, `max`, `min`, `max_by`,
  `min_by`, `slice`, `chunk` and `zip`.
- `maps`: `update`, `entries`, `merge`, `map_values` and `filter`.
- `options.map`, `options.then`, `options.all`, `results.map`, `results.then` and `results.ok`.
- Editors offer `Start`, `Down` and `Shutdown` after `on`.
- `User.age` is a value, a `FieldOf[User, Int]` of `reflection`, with its name and its notes. Libraries can take fields,
  and the compiler checks them. Editors complete, find and rename them.
- `kv.watch` tells an actor what changes in a store, below a prefix or at one key.
- `jobs` works with a Postgres that several machines share, with the pool of `swarm-pg`.
- `sqlite` reads several structs from one row into a tuple, from columns called `0.id` and `1?.id`.
- `swarm run --watch` and `swarm test --watch` start again when a file of the program changes.
- `swarm new hello` makes a small project that runs, and `--web` one with an HTTP server.
- `swarm repl` runs what you type, line by line, and shows each value with its type.
- `swarm test --coverage` says what the tests came to, shows the lines they missed, and writes LCOV.
- `swarm run --profile` says which functions the time goes to, and writes a file for speedscope and flamegraph.pl.
- Answers are packed with gzip when the browser takes it, and `http.get` and the like unpack. `http.uncompressed`
  switches it off for one answer. `bytes.gzip` and `bytes.gunzip` do it for anything.
- `http.file` sends files from the disk, whole or in parts. `http.asset`, `http.file` and `http.with_etag` answer 304
  to whoever has the newest already, and `http.stream` can say its size.
- Module `sessions` for who is logged in. Around a route: `http.limit` with a `Limiter`, `http.cors`,
  `http.same_origin` and `http.behind_proxy`. Also `http.visitor` and `http.too_many`.
- `html"..."` and the module `html`: a value in a page is only ever text, and where it could be more the program does
  not compile.
- Module `mail`: SMTP with TLS, text and HTML, files, any language.
- Module `openapi`: a description of what a program answers, out of its types, and a check that it is true.
- `http.kind_of` and `http.decode`.

### Changed

- A message of your own with the name `Start` needs another one.
- `strings.parse_int` gives `None` for a number that does not fit in an `Int`. It was a crash.
- A name for a part of a tuple that nobody uses is a mistake, as everywhere else.
- `lists.take` and `lists.drop` no longer copy.
- `http.asset` takes the request first: `http.asset(request, files, path)`.
- `http.html` takes `Html`: write `html"..."`, or `html.Html(text)` for a text that is safe. `http.escape` is gone.
- A route sees a `HEAD` as a `GET`.
- `sessions`, `html`, `mail` and `openapi` are modules of swarm, so files of a program need other names.

### Fixed

- A request that crashed right after an `http.stream` on the same connection sometimes got no answer at all, where it
  should have been a 500.
- `http.fold_answer` gives each piece at once, and does not wait for the next one.
- A limit of time that nobody needs any more is forgotten at once. Programs with many short transactions or other
  short-lived actors kept each of them for up to a minute, which was megabytes under load.

## 0.2.1 - 2026-12-26

### New

- `ci/image.py` makes the image `swarm:0.2` for Docker, and the guide shows how a program gets into a small one.

### Changed

- A registry belongs to its project or its package. Before, a name inside of a package could get in the way of
  one outside.
- When a package is written for an older swarm, the message says which of its versions is for this one.

## 0.2.0 - 2026-12-26

### New

- Types can have rules of their own, also between their fields: `impl Rules for SignUp` lists them with
  `Holds(is_true, message)` and `At(field, is_true, message)`. `validations.json`, `form`, `check` and `args`
  find them wherever the type is.
- Programs can call functions of C libraries: `extern "libz.so.1" do ... end`. `Out` and `InOut` bring back
  what C writes, a `type` in there is a pointer that only C can look into, NULL is `None`, and
  `on other threads` and `on one thread` are for calls that take long.
- Packages that call C have to be listed in `calls_c` in `swarm.toml`. `swarm add` says which do.
- `http.upload` sends a file of any size, and `http.with_pieces` a body that a function makes meanwhile, with
  the same `Address[Stream]` as `http.stream`. A server that does not want the body stops it.
- `http.serve(443, route, http.Certificate(chain:, key:))`, `HttpsServer` and `TlsListener`: TLS 1.2 and 1.3
  without a proxy in front. New certificates count without a restart.
- Web servers speak HTTP/2, over TLS and with prior knowledge. Routes stay the same.
- Packages from a folder: `swarm add ../folder` writes `{ path = "../folder" }` into `swarm.toml`, for everybody.
  With `--local` it only counts on this computer, in `swarm.local.toml`.
- Module `assets`: pages, migrations and pictures become a part of the program, also in a built file.
  `http.asset` sends them to a browser.
- `swarm build --for aarch64-linux` (or `x86_64-linux`) makes a program for another system.

### Changed

- `Stream` is a protocol and no server any more. Programs that name `Address[Stream]` stay as they are.
- The HTTP client sets the header `expect` by itself, so requests cannot.
- A server that very many actors ask at once answers two to five times as many with 8 threads, as it takes all
  of its messages together. A `call` finds room in a mailbox up to 1,024 messages.
- An actor that waits in the middle of a function takes 2.8 KB instead of 5.5 KB after a second or two.
- No file of a program can be called `assets`, as that is a module of swarm now.
- Names of a package can only be changed inside of that package.

### Fixed

- `timeout` of the HTTP and WebSocket client, and the 10 seconds of `tcp.connect` and `tcp.open`, include
  looking up the name. The error says when that took too long.
- If the first address of a host does not answer, the next one is tried 0.25 seconds later.
- `--time` no longer counts the memory of whoever started the program.

## 0.1.3 - 2026-12-26

### New

- `crypto.sign` and `crypto.is_signed` with two keys from `crypto.new_keys`: Ed25519.
- `crypto.hash_password` uses Argon2id. Texts that it made before still work with `is_password`, and
  `crypto.is_outdated` finds them. Hashes with Argon2id from other programs work too.
- `Bytes` can be in what `json`, `yaml`, `log`, `kv`, `jobs` and `args` write and read: as a text in base64.

### Fixed

- What was taken from the front of a list with `[first | rest]` is gone as soon as only `rest` is left.
  Before, the list still held it for a while. A `Caller` that went that way without an answer was not
  told, and waited until its time was up.
- A server that sent itself a message while its mailbox was full waited for ever. It could also happen
  to `http.stream`, whose answer then stopped in the middle. What a server sends to itself always fits.
- `http.fold_answer` and `http.download` kept back what came for as long as more came, up to 256 KB. Now
  the first pieces are there at once.

## 0.1.2 - 2026-12-26

### New

- A server can reply later: `on Take Item from caller do` names whoever waits, the server keeps it, and
  `actors.reply(caller, item)` replies when the time has come. It says whether somebody still waited.
  The guide shows it under "Replies that wait for something".

## 0.1.1 - 2026-12-26

### New

- `tcp.open`: a connection that is read by asking, for protocols where one side asks and the other
  answers. `Secure` goes on with TLS.
- `crypto.derive_key`: PBKDF2, which other systems ask for in their logins.

## 0.1.0 - 2026-12-26

The first version with a number. Everything that the guide in `docs/` describes is in it: the language,
actors with supervisors, the library, `swarm build`, the formatter and the language server.

### New

- Packages from Git: `swarm add`, `swarm remove`, `swarm update` and `swarm fetch`, with `swarm.lock`.
- `swarm = "0.1"` in `swarm.toml` says which swarm a project needs, and `swarm version` which one it is.
- `swarm top`: the actors, messages, memory and requests of a running program.
- `metrics` and `traces`, and both of them by themselves for actors and HTTP. They go to a collector of
  OpenTelemetry, and `metrics.text` is for Prometheus. Logs say which trace they belong to.

### Fixed

- Texts in the values of a log arrived wrong at a collector. On the error output they were right.

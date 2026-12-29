# Tetramorium

A small language with actors built in. One Rust program, `terium`, reads, checks,
compiles (Cranelift, in memory) and runs `.terium` files.

Progress, open work and decisions are in @context.md. Read it before starting, and
update it in the same change whenever something gets done, decided or found out.

## Rules

- `tetramorium-spec.md` decides what the language does. It is exported from PL Studio (`~/projects/plstudio`), so do not edit it by hand: say what should change. Where it says that Tetramorium compiles to Go, it is out of date (see context.md).
- Rust only. No Go, and no other language as output. The one in `bench/` is only there to compare with.
- The scheduler stays our own and preemptive, like Erlang's. `corosensei` only switches stacks.
- Few dependencies. Ask before adding one.
- Code, comments, error messages and docs are in English. Replies to the user are in Indonesian and short.
- Commit and push only when the user asks. GitHub account: `bllyanos`, over SSH.

## Commands

Before a release, or whenever it should be sure. Nothing starts it but you:

```sh
ci/run.py                 # every check: warnings, tests, docs, style, examples, a minute of stress
ci/run.py --commit        # the same for the last commit, without what is not committed
ci/licenses.py            # after a change of Cargo.lock: THIRD-PARTY-LICENSES.txt
ci/locales.py             # the data of the module `locales`, from the CLDR of Unicode
ci/publish.py 0.2.0       # files for the page Releases of GitHub, after the tag is pushed. Every version gets them
ci/release.py 0.2.0       # a version, from what stands in CHANGELOG.md under `## Unreleased`
```

If the user needs the machine for something else, builds and tests get 1 core and 2 GB, one at a time:

```sh
lim() { systemd-run --user --scope --quiet -p CPUQuota=100% -p MemoryMax=2G -p MemorySwapMax=0 nice -n 10 taskset -c 0 "$@"; }
export CARGO_BUILD_JOBS=1

lim cargo build --release          # about 30 s; the first time, with Cranelift, takes minutes
lim cargo test --release           # everything
lim cargo test --release check::   # only the checker
lim cargo test --release --test run library   # one whole program
YAML_SUITE=folder lim cargo test --release yaml::   # also the suite of yaml.org: github.com/yaml/yaml-test-suite, branch data
target/release/terium format src examples programs   # the style of all .terium files here
target/release/terium docs --check .   # all code and links in the documentation
target/release/terium run --time file.terium      # --ir shows what Cranelift is given, --threads=4 sets the threads
```

Always use `--release`, for tests too.

## Where things are

| Path | What it does |
| --- | --- |
| `src/main.rs` | the command line, and finding projects |
| `src/packages.rs` | packages from Git: `terium.toml`, `terium.lock`, which versions, and `packages/` |
| `src/top.rs` | `terium top` |
| `src/rt/otlp.rs`, `metrics.rs`, `traces.rs`, `log.rs` | what goes to a collector |
| `src/release.rs` | which Tetramorium this is, and which one a project needs |
| `ci/` | all checks, and making a version |
| `src/syntax/` | text to tree |
| `src/syntax/format.rs` | the formatter: spaces, indentation, empty lines, order of imports |
| `src/check/` | modules, types, exhaustive matches. `builtins.rs` knows what is odd about the library |
| `src/library/` | a file for each module of the library: signatures, comments, and what is written in Tetramorium |
| `src/compile/lower.rs` | one copy of a function for each set of types |
| `src/compile/tree.rs` | the tree machine code is made of, and last uses |
| `src/compile/code.rs` | machine code |
| `src/rt/` | runtime: `actors.rs` (scheduler, supervisors, timers), `heap.rs`, `values.rs`, `library.rs`, `world.rs` (files, pages), `net.rs` (connections), `table.rs` (what many actors look at), `data.rs` with `json.rs` and `yaml.rs` |
| `src/rt/client.rs`, `src/rt/dial.rs` | the HTTP client, and how it finds and reaches another machine |
| `src/rt/nodes.rs`, `src/rt/wire.rs`, `src/rt/actors/far.rs` | a cluster: how nodes meet, how values go over, and everything about actors on other nodes |
| `src/rt/actors/topics.rs` | topics: who listens, and the values that wait for them |
| `src/check/c.rs`, `src/rt/c.rs` | functions of C libraries: what may go over, and how a call gets there. `to_c` in `code.rs` makes the code for each |
| `src/check/marks.rs` | what every name in the source stands for, and what fits where the cursor is |
| `src/docs/`, `docs/` | `terium docs`: every page is Markdown first, written by hand or made from comments. `snippets.rs` makes programs of the code in there |
| `src/lsp.rs`, `editors/` | the language server, and how editors start it |
| `tests/lsp.rs` | talks to it as an editor does |
| `tests/run.rs`, `tests/expected/` | whole programs and what they print |
| `tests/oracle.json` | what the parser of PL Studio makes of many programs |
| `bench/http/run.py` | the HTTP server against those of Go, Rust and Elixir. `--save` keeps the results, `--ramp 1000` goes up to so many connections and back to none, `--memory 500000` shows the memory |
| `bench/websocket/run.py` | how many WebSockets the server holds with one core and 1 GB. `--server plug` is Elixir instead. `--latency 10000,80000` shows how long a text takes at so many. `--save` keeps the results |
| `bench/starts.terium` | how many actors start and end in a second, by threads |
| `bench/json.terium` | how long JSON takes, in and out |
| `bench/cores/run.py` | what more cores bring, also for several versions at once: `old=path new=path` |
| `bench/languages/run.py` | Tetramorium, Go, Rust and Elixir as servers with 2 cores and 1 GB. `--hold` counts WebSockets instead of answers |
| `bench/report.py` | makes `report.html` of those results and of `context.md`. Run it whenever one of them changes |

## Good to know

- Everything the compiler makes is leaked on purpose (`&'static`), so trees can point at each other. That is why the language server does every check in a forked copy of itself.
- Every value is one 64-bit word. Counted values start with a 16-byte head. An expression gives a value that is owned or borrowed. Functions own their arguments, and the last use of a name hands its value over, so lists and maps can change in place.
- What `data::read` gives borrows its texts, although its type says `'static`. Whatever keeps it for later takes `owned()`.
- Every actor has its own heap and stack, and 20,000 calls and loop turns before the next one runs. Messages are copied.
- Calls at the end of a function take no stack. `[x | itself(...)]` and `a + itself(...)` for lists and texts become such calls in `compile/lower.rs` (`tail`): a second version of the function hands on what it has gathered.
- Threads: what only the actor uses is in `Mine`, and needs no lock. What others see is in `World`, and only touched inside `shared(|| ...)`, together with others and with a `grip` on whatever changes, or inside `locked(|w| ...)`, alone. An actor found in `shared` may be gone by the time of the `grip`, which is None then. One grip at a time, and `will_wait` comes before the last look, or what wakes it gets lost. Never pause or crash in there: give a `Result` back and use `or_crash` outside.
- After every change of the scheduler: `cargo build --release --features scatter --target-dir /tmp/scatter`, and `tests/stress.py /tmp/scatter/release/terium 100`. It found what 3,500 usual runs did not.
- An actor can go on in another thread after any pause. So variables of a thread are only read through functions that are not inlined (see `heap::heap`).
- An actor that waits for work has no stack (`Life::Rests`). It borrows one from its thread when a message comes. So nothing may stay on the stack at the bottom of `serve`.
- Stacks start with 128 KB of addresses and go on in one of 16 MB (`grow` and `with_room` in `rt/actors.rs`). A function of the runtime has 32 KB for sure. One that calls itself has to do so inside `with_room`.
- `actors.cast` and `actors.call` are `!` and `!?`: `call_odd` in `check/builtins.rs` hands them to the same `send_to`. Their `extern fn` lines are only there for names and editors. Examples and docs use `call Total on counter` and `cast Add(1) on counter`, and `|> cast Add(1) |> call Total` in a chain.
- A protocol is an `Actor` without code: `is_protocol()`. `lacks` in `check/types.rs` says whether an actor keeps it. A message remembers what its sender knew the receiver as (`Message::spec`), and `serve` looks the handler up by name if that was a protocol.
- A trait is a small `Module` (`Trait::space`, `is_trait`) with one function for each that it lists, whose only type parameter is `Self: Trait`. So `Shape.area` is found like `lists.map`. Such a function has no body (`Func::of`): `instance` in `compile/lower.rs` takes that of the impl once the type is known. All of the rules are in `check/traits.rs`.
- `World.kinds` remembers what every actor was, for `actors.as`. The registry of a protocol can hold another kind of actor later, so a message is only delivered if its receiver knows the actor or protocol it was written for.
- A task is an actor with `Job::Errand`. What comes out waits in `errands` of the actor that started it, where `None` means that it still runs. `ended` and `stop_children` take those along.
- `HttpServer` is written in Tetramorium too (`src/library/http.terium`), and has its connections itself, without a `Socket`: that one only gives text. `src/rt/http.rs` turns bytes into requests, knows nothing about actors, and has its own tests.
- `http.websocket` hands a connection from `HttpConnection` to a `WebSocket` (`upgrade`, then `take_over`). `on Ready()` and `on Look()` of actors in the library are their own business: programs neither see nor send them.
- `Listener` and `Socket` are written in Tetramorium (`src/library/tcp.terium`). A thread without work asks epoll (`net::wait`), and so does `look_at_news` now and then while there is work. `News::Ready` goes into the mailbox of whoever has the connection, once for each `await`. No actor ever waits in a system call. `cast Ready()` in a module of the library is such news, so programs cannot send it.
- What takes long and cannot be asked for with epoll (names, pages) runs in a thread: `elsewhere`.
- An end that takes other actors along (links, `restart all`) waits in `World::ends` until no actor runs.
- Threads of the scheduler have 8 MB of stack, because functions of C run on it (`on_thread_stack`). Rust's handler of SIGSEGV resets itself and returns, so `raise(SIGSEGV)` does not end a program, but a real bad access does.
- A request whose body is still made stands in `SENDING` (`rt/actors.rs`), as the caller waits while `RequestStream` passes the pieces on. It goes when the caller ends. `client::Going` never waits in `add`, and `go_on` needs a thread.
- `src/rt/tls.rs` has the certificates of servers and their renewal. The handshake is in `rt/actors.rs` (`shake_hands`, `Secret`).
- HTTP/2: `Session` in `rt/http2.rs` turns bytes into requests and back, and knows no actors, with `rt/hpack.rs` for headers. `Http2Connection` in `http.terium` drives it with the `*_many` functions of `rt/actors.rs`. After every message `settle` sends what can go out and replies to those who wait. It never waits for the network.
- An `extern fn` of the library has three parameters at most: the fourth place in `library.rs` is the type of the result.
- **Other nodes:** the id of an actor there has the place of its node above bit 44. `actor(id)` and `awake(id)` know only those here, and `is_there` and `find` both. Locks go in this order: the world, `NAMES`, then those of a link. Whoever holds one of them never asks for the world: that stood still once. Threads of the net take a `Seat` to use `shared`.
- **Names across nodes:** `NAMES` keeps all who claim a name, and `World.names` whoever has had it for longest. Change both only with `change_name`. After every change there: `tests/cluster_stress.py <terium> 40 <seed>` with several seeds, also with a build that has the feature `scatter`.
- The lock of `SWEEP` is taken inside of `shared`, never around it: whoever is alone with the world may want it too.
- After a change in `src/library`: `npm run library -- compare ../tetramorium-lang` in PL Studio, then `update`, then export the spec. A new `extern` function needs a counterpart in `public/js/core/library/`, and so does new SQL in `kv` or `jobs`.
- `ci/dist.py --install` makes Tetramorium for other systems in Docker, from the last commit. Without it `terium build --for` finds nothing.
- `tests/soak/` is a bank that has to stay right for days, with customers and faults, in Docker: `soak.py`. `alone 24 24` runs it without anybody looking after it. It needs the image `terium:0.5` from `ci/image.py`.
- **`Ready` can come once more than expected**, also while a request is worked on: when an actor takes over a connection, when the server closes. So a handler of `Ready` looks at the state first. `programs/after_stream.terium` holds that for HTTP/1.1.
- **Every call that leaves compiled code needs `leads_to(name)` before it** (`src/compile/code.rs`; `rt()` does that itself). Otherwise `--profile` can crash. While compiled code runs, `Ctx.top` may be out of date and must not be read.
- **With `--watch`, the parent forks copies**: one compiles, reports what it looked at, and waits until the old one is gone.
- **The REPL is one module that grows.** Forms, functions, globals and actors keep their numbers, so `set_program`, `set_types` and `c::load` can be called again with more behind the same.
- **A map inside of a struct in the state of an actor is copied at each change**, as two hold it for a moment. `Limiter` has its maps as states of their own: 0.8 µs instead of 145.
- **An actor has one alarm at most, and takes it along when it ends** (`look_at`, `forget_alarm` in `src/rt/actors.rs`). `forgets_limits_that_nobody_needs` in `tests/run.rs` holds that.
- **Nothing that has to be freed may stand on the stack of an actor where it can pause or end** (`leave`, `hang_up`, `crash`, `end`, `pause`, `elsewhere`): stacks are thrown away without clearing them. Free it before, or give it to `hold`. `tests/leaks/run.py` finds what was forgotten.
- `src/rt/sort.rs` sorts in parts of 2,048 with a `turn()` in between, and its state is kept with `hold`.
- **What waits at a connection counts in `HELD`** (`may_hold` in `src/rt/actors.rs`): all together get a quarter of the memory. A new reader needs `held()` and a way to give up.
- **What reads the data of strangers runs in `careful`** (`rt/library.rs`): a panic there ends one actor. Anywhere else it ends the program.
- `tests/fuzz.py 600 yaml json` looks for broken input that does harm, for ten minutes each. What it found goes into `tests/fuzz/<what>/` with a name that says what it is. A new part that reads what others send gets a target in `src/rt/fuzz.rs`.
- `tests/hostile/run.py <terium>` does to a server what somebody would who wants it to fail. Each new hole gets a function there.
- What belongs to the program (literals, constants) has a count below zero, and is never written to.
- A new function of the library goes into its file in `src/library/`, with a comment in `##` above it, which editors show. `extern fn` means that the code is in `rt/library.rs`. One that calls a function of the program is written in Tetramorium, so it can be interrupted.
- The shapes of `Json` in `src/library/json.terium` have numbers in `rt/data.rs`: keep them in the same order.
- Types of the library need no module in front, like those of an import. A type of the program with the same name goes first.
- A function belongs to the module of its first argument (`lists`, `strings`, ...), so it can stand after `|>`. Nothing new goes to the top level.
- Values have no methods, and the main style is `|>`. Examples, docs and tests are written that way.
- A change to what programs print means new files in `tests/expected`. Look at the difference before accepting it.
- What changes in the language or the library changes in `docs/` too, in the same commit. `terium docs --check .` says which code there is wrong now, and a test runs it. `docs/reference/comments.md` says how code is marked: `# => 3`, `# error: ...`, and `#| ` for lines nobody sees.
- What somebody who uses Tetramorium notices goes into `CHANGELOG.md` under `## Unreleased`, in the same commit.
- Every mistake that gets fixed gets a test: `src/check/tests.rs` for messages, `tests/run.rs` for behaviour.

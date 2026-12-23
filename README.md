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

## The library

Every function stands in a module, and the modules are always there without an import:
`actors`, `assert`, `files`, `http`, `io`, `json`, `lists`, `maps`, `math`, `options`,
`results`, `strings`, `time` and `yaml`. Their files in `src/library/` say what is in them.

```swarm
fn main() do
  ["b", "a"] |> lists.sort |> lists.map(strings.upper) |> io.print
end
```

A value has no methods: a dot stands before a field or after a module. `|>` hands a value to
the next function, as its first argument, and `?` after a step leaves with the error or with
`None`: `x |> f(y)?` is `f(x, y)?`.

Only `panic` and what makes a value need no module: `Some`, `None`, `Ok`, `Err`,
`Decimal` and the sizes of numbers, like `U8`.

### Protocols

A protocol names messages. Every server that accepts them all has an address that fits,
without saying so, like an interface in TypeScript. It may accept more, but not through
the protocol.

```swarm
protocol Receiver do
  cast Received(data: String)
  call Seen() Int
end

fn greet(to: Address[Receiver]) Int do
  to ! Received("hello")
  to !? Seen()
end
```

A registry can hold a protocol too: `registry receivers: Receiver`. There is a longer
example in `programs/protocols.swr`.

### JSON and YAML

Both give the same type, `Json`, so a program looks into them in the same way. Every value
can be written, but functions, addresses, open files and a `Result` cannot.

```swarm
fn port_of(config: Json) Option[Int] do
  config |> json.get("server")? |> json.get("port")? |> json.as_int
end

fn describe(value: Json) String
fn describe(Text(value:)), do: value
fn describe(Array(items:)), do: "#{lists.length(items)} items"
fn describe(other), do: json.write(other)

struct User do
  name: String
  email: Option[String] = None
end

fn main() do
  match yaml.parse("server: {port: 8080}") do
    Ok(config) -> io.print(port_of(config))   # Some(8080)
    Err(reason) -> io.print(reason)           # line 1, column 9: ...
  end
  io.print(json.write(User(name: "Ada")))     # {"name":"Ada","email":null}
end
```

- The shapes of `Json` are `Null`, `Flag`, `Whole`, `Number`, `Text`, `Array` and `Object`.
- A type with several shapes is written with a `type`: `{"type":"Paid","amount":5}`. One without fields is only its name.
- YAML is version 1.2, so `no` is a text. `<<` works too. Tags of your own, like `!Ref`, and lists or objects as keys are mistakes.
- A whole number that does not fit in an `Int` is a mistake, and so is a text that goes deeper than 128 levels.

## Where things are

- `swarm-spec.md`: the language, exported from PL Studio
- `examples/`: sample programs, and `examples/project` is one with several files
- `programs/`: programs that try out the runtime
- `src/syntax/`: lexer and parser, compared with the parser of PL Studio in its tests
- `src/check/`: modules, types, and whether every case is covered.
- `src/library/`: the library, with a file for each module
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

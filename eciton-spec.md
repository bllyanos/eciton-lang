# Eciton Language Specification

Files end in `.etn`. The command is `eciton`. Generated with PL Studio.

## 1. Core Identity

| Decision | Choice | What it means |
| --- | --- | --- |
| Primary paradigm | Functional-First | Expressions, composition and immutable data. |
| Execution model | Transpiled | Emits another language and borrows its ecosystem. TypeScript, Gleam. |
| Target language | Go | Brings goroutines, a garbage collector and a network library. Borgo |
| Target domain | General Purpose | Balanced defaults for most software. |

## 2. Syntax & Grammar

| Decision | Choice | What it means |
| --- | --- | --- |
| Block structure | Keyword blocks | Reads like prose, as in Ruby and Lua. |
| Statement terminator | Newline / optional | A line break ends the statement. |
| Line comments | # | Python, Ruby, shell. |
| Naming convention | snake\_case | Python, Rust, C. |

## 3. Variables, Types & Values

| Decision | Choice | What it means |
| --- | --- | --- |
| Binding keyword | Implicit | The first assignment declares the variable, as in Python. |
| Mutability | Purely immutable | No reassignment anywhere in the language. |
| Shadowing | Anywhere | Also in an inner block, where the new binding goes out of scope at the end. The old value itself never changes. Rust, Elixir, Gleam. |
| Unused variables | Compile error | Strict, also while trying something out. Go, Zig. |
| Marking a variable as unused | A comment: --ignore | At the end of the line, with room for a reason. The name stays the same. Like eslint-disable-line. |
| Assignment operator | = | Universal, easy to confuse with ==. |
| Nullability | Option\<T\> | Some / None, unwrapped explicitly. |
| Typing discipline | Static | Checked at compile time. |
| Type inference | Local | Signatures annotated, bodies inferred. |
| Type annotation syntax | x: Int | Name first, type after a colon. |
| Type compatibility | Nominal | Types match by declared name. |
| Generics | List\[T\] | Unambiguous to parse. |
| Bounds on type parameters | Declared in the signature | T: Ord can be compared, T: Num can be added. Rust, Haskell, Swift. |
| Integer types | Int and fixed-size integers | Also I8 to I64 and U8 to U64, for files, networks and C. Rust, Go, Swift. |
| Integer overflow | Crash | Int has 64 bits, and overflow is a crash. Swift. |
| Integer division | Gives an Int | Int / Int stays Int, and the remainder is dropped. C, Rust, Go. |
| Rounding of negative quotients | Truncated, towards zero | The remainder has the sign of the dividend, so -7 % 2 is -1. C, Rust, Go, Java. |
| Mixing Int and Float | Implicit conversion | Int becomes Float, but large integers may lose precision. C, Java, Python. |
| Float division by zero | Crash | The mistake shows where it happens. Python, Erlang. |
| Decimal numbers | A Decimal type | Slower than Float, but exact. C#, Swift, SQL. |
| String interpolation | Hash and braces | Ruby, Elixir. |
| String and list concatenation | a + b | The addition operator is overloaded. Java, Python, Rust. |
| Character unit | Unicode code point | Simple and fast, but some emoji count as several. Python. |
| Character type | A String of length one | One type fewer to learn, and both quotes mean the same. Python, JavaScript, Gleam. |
| String indexing | Through a list of characters | chars(...) makes the list, so nobody expects O(1) access. Rust, Gleam, Elixir. |
| Raw strings | r"..." | A backslash is literal there, and an unknown escape sequence in any other string is an error. Python, Rust. |
| Binary data | A Bytes type | Compact, with b"..." literals. Python, Elixir, C#. |
| HTML templates | html"..." | A type of its own, which escapes every interpolated value. A value where escaping is not enough, like in a script, does not compile. JSX, HEEx, html/template in Go. |

## 4. Functions, Control Flow & Data

| Decision | Choice | What it means |
| --- | --- | --- |
| Function keyword | fn | Rust, Zig. |
| Function clauses | Multiple clauses | Clauses have patterns for parameters and are tried from top to bottom. Elixir, Haskell. |
| One-line functions | Like a block | The usual block, opened and closed on one line. Elixir, Python. |
| Anonymous functions | x -\> … | A thin arrow. Java, Haskell, Julia. |
| Tuple parameters of anonymous functions | Destructured | Several names destructure one tuple, and next to other parameters it has parentheses of its own, to any depth. Loops that destructure tuples go as deep. Kotlin, close to Rust and Elixir. |
| Return style | Last expression | The last expression is the return value. |
| Return type notation | Type | Go. |
| Argument passing | Positional | One way to call a function. C, Go, Erlang. |
| Pipeline operator | \|\> enabled | Elixir, F#, Gleam. Steps read in order. |
| Branching | match | Exhaustive pattern matching, usable as an expression. |
| Separator in match arms | -\> | OCaml, Kotlin |
| Pattern guards | n when n \> 0 | A keyword of its own. Elixir, C#, OCaml. |
| Head and tail of a list | \[first \| rest\] | Elixir, Erlang, Prolog. |
| As-patterns | Circle(r) as shape | Reads like a sentence. Python, Gleam, OCaml, F#. |
| Or-patterns | 1 or 2 | One branch for several patterns, with the same variables in each. C# writes it like this, and Rust, Python and Gleam use \`\|\`. |
| String prefix patterns | "GET " + path | Concatenation as a pattern. One part is a variable, with a literal before it, after it or both. Elixir and Gleam only match a prefix. |
| Binary patterns | \<\<size: U16, data: Bytes(size)\>\> | Each segment has a name and a type for its encoding. The same syntax constructs bytes. After the bit syntax of Erlang, Elixir and Gleam. |
| Else-if keyword | elsif | Reads almost like English. Ruby, Perl, Ada. |
| Conditional expressions | if is an expression | One construct for statements and values. Rust, Kotlin. |
| Early exit | A plain if | Test for the bad case and return. |
| Primary loop | for x in iter | Iterate any collection. |
| Range syntax | 1..3 | Both ends are included. Ruby, Kotlin. |
| Looping with an index | for i, x in items | The index is built into the loop. Go, Odin. |
| Destructuring in loops | for (a, b) in pairs | The loop header destructures the tuple. Rust, Python, Swift. |
| List comprehensions | map and filter | No extra syntax. |
| Infinite loops | loop | Infinite on purpose, and the compiler knows. Rust. |
| Breaking out of nested loops | break the inner loop | To leave more, extract the loops into a function. C, Python. |
| Data model | Types + Functions | Only data. Behaviour is in ordinary functions. Haskell, OCaml, Gleam. |
| Types with one variant | A struct | Product types and sum types look different at first sight. Rust, Zig. |
| Ad-hoc polymorphism | trait and impl | A trait lists functions, and an impl implements them for one type. Values still have no methods. Haskell type classes, Elixir protocols. |
| What a variant can be | Only its own fields | An existing type is wrapped, as one of the fields. Rust, Haskell, Gleam. |
| Return type without a value | Void, and Ok() without a value | A familiar name, and a success without a value has nothing to carry. Swift. |
| Type aliases and newtypes | Both | Two keywords, so everyone sees which is meant. Rust, Go, Kotlin. |
| Construction and destructuring | Named fields | Like a call with named arguments. Kotlin, Swift, Gleam. |
| Omitting field names | In variants | Rect(3, 4) reads like a message. A struct still needs its field names. Swift. |
| Field shorthand | Name written once | A variable with the name of the field is enough. Rust, JavaScript. |
| Omitted fields in a pattern | Marked with .. | Rust, Gleam. |
| Default field values | In the declaration | Construction can omit them. Kotlin, Swift, Python, Elixir. |
| Record update syntax | With | The old value comes first. C#, F#, OCaml. |
| Default ordering | Only tuples | Lexicographic, good for sorting by several keys: by (-count, name). A struct has no ordering. Swift. |
| Visibility | pub | Private unless marked pub. |
| Field visibility | Always public | Every module that knows the type knows its fields. Elixir, C, TypeScript. |
| Map literals | Braces | Familiar from JSON. Python, JavaScript. |
| Sets | Not built in | A map with unused values does the same. Go, C. |
| Missing index or key | Crash | items\[9\] out of range is a bug. get(items, 9) is the safe lookup. Rust, Go, Python. |

## 5. Memory, Errors & Concurrency

| Decision | Choice | What it means |
| --- | --- | --- |
| Memory management | Tracing GC | Automatic, with occasional pauses. |
| Resource cleanup | Defer | Written right after opening, runs when the function returns. Go, Zig, Swift. |
| Open files | An actor | It receives messages like any other actor, so many can share one file, and a failure is a reply. Close to Erlang. |
| Error handling | Result\<T, E\> + ? | Errors are values, propagated with ?. |
| Unused results | Compile error | Assign it to \_ to ignore it on purpose. Zig, close to Rust. |
| Concurrency model | Actors | Isolated state, communicating only through messages. |
| Form of an actor | An actor | State plus message handlers; the receive loop is built in. This is GenServer as syntax. |
| Keyword | actor Counter | The word of the actor model. Akka, Pony, Swift. |
| Message handlers | One kind: on | The actor only declares a handler, and the sender decides whether to wait for the reply. Akka. |
| State updates | Together with the reply | reply left with (count: left). One place ends the handler, and all changes are applied at once. Akka, gen\_server in Erlang. |
| Delegated replies | delegate work(n) | A separate process computes the reply and sends it to the caller, while the actor handles the next message. If it crashes, the actor does not. GenServer.reply from a Task, in one keyword. |
| Deferred replies | on Take Item from caller | The handler names the caller, the actor keeps it in its state, and \`actors.reply(caller, item)\` replies later. It returns whether the caller was still waiting. The \`from\` of handle\_call and GenServer.reply, with types. |
| Initialization | on Start | A handler that runs once before the first message, and again after every restart. It can schedule messages to itself, load what takes a while and set the state. Nobody can send \`Start\`. The \`handle\_continue\` of GenServer. |
| Actor addresses | Name in a registry | Registries are global, and each is its own namespace. Names are plain strings, so programs can build them. Elixir Registry. |
| Address syntax | users("user:1") | The registry maps a name to an address, so it always shows which actor is meant. |
| Name conflicts | unless taken | \`spawn Room(name) as rooms(name) unless taken\` starts an actor if the name is free, and returns the registered address either way. The \`whereis\_or\_start\` that many write by hand in Erlang. |
| Distributed registries | across nodes | \`registry rooms: Room across nodes\` has the same names on all nodes of a cluster, and messages are routed to the node of the actor. The \`global\` of Erlang, and Horde in Elixir. Here a program that joins runs as three nodes. |
| Message typing | Statically checked | Every message, address and registry has a type, and receive has to be exhaustive. Gleam, Akka Typed. |
| Protocols | protocol | A protocol lists messages. Every actor that accepts them conforms, without declaring it. TypeScript interfaces, for messages. |
| Generic messages | on Query\[A\](text: String) List\[A\] | The sender determines the type arguments, as with a generic function. The same actor replies with users here and with orders there. |
| Downcasting an address | actors.as(who, Guest) | Returns the address with its type, if it is one of those. Also for an actor that has ended. |
| Message syntax | Operators | ! sends without waiting, !? waits for the reply. Erlang, Scala. |
| Keywords for messages | call Total() on counter | Reads like a sentence. The operators stay as shorthand. |
| Messages without arguments | Total | Only its name, in the declaration and where it is sent. Parentheses are still allowed. |
| Functions for messages | actors.cast, actors.call | Take the address first, so they work in a pipeline with \|\>. The operators stay as shorthand. GenServer. |
| Call timeout | Five seconds | Each call can set its own timeout. GenServer. |
| Failed calls | The caller crashes too | Its own supervisor handles it. GenServer. |
| Messages to an actor that has ended | Dropped | The sender never knows, as on a network. Erlang, Akka. |
| Mailbox | Bounded | Holds 16 messages, then senders wait: backpressure. |
| Crash handling | Its supervisor decides | Supervisors are part of the language: they start actors and know which ones to restart. Erlang, Elixir. |
| Supervisor keywords | one, on\_crash | Everyday words |
| Monitors and links | monitor and link | A monitor is notified when an actor ends. A link makes two actors end together. Erlang, Elixir. |
| Down notifications | As a message | Down is handled like any other message. Akka. |
| Tasks with a result | tasks.async, tasks.await | A function runs in an actor of its own, and the actor that started it awaits the result. Elixir Task. |
| Shared tables | tables.get, tables.put | A table lives outside of all actors and is read concurrently. A View of it is read-only. ETS in Erlang and Elixir. |
| Passing data between tasks | Moved | The data moves without being copied, and is copied only if the sender still needs it. Programs cannot tell, because all data is immutable. |
| Scheduling | Preemptive | The compiler adds checks to loops and calls, so no task can hog a core. Erlang, Go. |
| When main returns | The program exits | Tasks that still run are killed. Go, Rust, C. |

## 6. Modules, Packages & Tooling

| Decision | Choice | What it means |
| --- | --- | --- |
| Module unit | Each file | The file name is the module name. Python, JavaScript. |
| Import style | Qualified names | The import brings in the module, and every use of a function or a constant names it. Go, Elixir. |
| Import resolution | From the project root | The same path everywhere. Go, Rust. |
| Import cycles | Not allowed | Two modules cannot import each other. Go, Elm. |
| Entry point | main function | The top level only has declarations and constants. C, Go, Rust. |
| Package manifest | TOML file | Easy to read and edit by hand. Rust, Python. |
| Package source | Git repositories | No server to run. Names are repository URLs. |
| Version selection | Newest compatible | Picks up fixes automatically. Needs a lockfile. Cargo, npm. |
| Lockfile | Written automatically | Records exact versions and checksums. |
| Package storage | Inside the project | Easy to inspect, uses more disk. npm. |
| Command line | One command | Build, test and format in one install. Go, Cargo. |
| Tests | test blocks | A keyword of its own, and a string describes what is tested. Zig, Elixir. |
| Test location | In a tests folder | src holds only the program. Elixir, Gleam, Python. |
| Formatter | One style, no options | Ends style debates. gofmt, Black. |
| Editor support | Language server | Completion, errors and renames in every editor. |
| Documentation syntax | Doc comments | A line comment with one more character, above what it documents. Rust, Gleam, C#. |
| Module documentation | At the top of its file | The first thing a reader sees says what the file is for. Rust, Elixir, Go. |
| Markup | Markdown | Code, lists and links look right in the editor and on a page. Rust, Elixir, Swift. |
| Parameters and return values | In prose | Only what the signature does not say already. Rust, Go, Elixir. |
| Examples | Doctests | An example states its result, and the tests check it, so it cannot go stale. Rust, Elixir, Python. |
| Missing documentation | Allowed | People document what needs it. Go, Python. |
| Generated documentation | In the editor and on a website | One command generates pages with search and links. rustdoc, ExDoc, Javadoc. |

## 7. Serialization, Standard Library & Evolution

| Decision | Choice | What it means |
| --- | --- | --- |
| JSON decoding | Into a declared type | The type is the schema, and the error says where a value does not match. serde in Rust, encoding/json in Go, Codable in Swift. |
| Missing fields | Default value or None | Old data stays readable when a type gets another field. Without a default or an Option it is an error. serde, Codable. |
| Unknown fields | Ignored | The sender can add fields without breaking anybody. serde, Go, Swift. |
| Field names in JSON | Same as in the program | Searching for a name finds it everywhere. serde, Jackson. |
| Encoding of sum types | Internally tagged | {"type": "Card", "number": 4}. Easy to read for other languages, but no field can be called type. TypeScript, OpenAPI. |
| Annotations | Typed annotations | @json.Name("userName") before a field. An annotation is declared with its parameters, so a mistake in one does not compile. Java, C#, Kotlin. |
| Reflection | Read and construct | Libraries can construct any type themselves, like json does. Only data: no function is called by name, and no value is mutated. Go, Java, C#. |
| Field references | User.age | A typed reference to the field: a \`FieldOf\` of the user and of a number. So a library can take a field and a value for it, and a wrong name or a mix-up does not compile. Close to key paths in Swift and to Kotlin's User::age. |
| Standard library | With files and network | Batteries included: most programs need no packages. Go, Python. |
| Library namespaces | In modules | io.print(x), lists.map(list, f). Only constructors and functions that crash are global. Elixir, Erlang. |
| Importing library modules | Explicit imports | import io at the top, like any other module. The first lines of a file say whether it touches files or the network. Go, Python, Gleam. |
| Library for services | Built in | An HTTP server with WebSockets, TCP, SQLite, a store, jobs, YAML, validation, cryptography, command-line parsing, logs and metrics, all made of the actors and types of the language. Erlang, Go. |
| Method call syntax | Only as functions | length(list), or list \|\> length(). A dot stands before a field or after a module, and nowhere else. Elixir, Gleam, F#. |
| Foreign function interface (C) | Blocks for each library | A block names the library, its functions and its opaque pointer types. Out parameters become part of the return value. Eciton. |
| Metaprogramming | None | Code does what it says. Go, Gleam. |
| Language evolution | Backward compatible forever | Whatever compiles today always will. Go, C. |

### Without a module

| Function | What it does |
| --- | --- |
| `panic(A)` | Crashes with a message |
| `Decimal(String) -> Decimal` | An exact decimal number from a string like "1.10", or from an integer |
| `U8(Int) -> U8` | Converts to a fixed-size integer. Crashes on overflow. There is one for every size |

### actors

Message passing between actors, and functions to inspect and limit them. `call`, `cast`, `!` and
`!?` need no import.

```etn
pub struct Caller[R] do

end
```

A caller that waits for a reply of type `R`, for deferred replies. `on Take() R from caller do` binds it, and
the actor stores it to reply later. Any actor that has it can reply, and only the first reply counts. When
nobody holds a reference to it any more, the caller is told that no reply will come.

| Function | What it does |
| --- | --- |
| `fn cast[M](to: Address, message: M) Address`<br>`fn cast[M](to: Address, message: M, delay: Int) Address` | Sends a message without waiting, and returns the address, for use in a pipeline. `to ! Message()` is the short form. With `delay`, the message is sent after that many milliseconds. |
| `fn call[M, R](to: Address, message: M) R`<br>`fn call[M, R](to: Address, message: M, limit: Int) R` | Sends a message and waits for the reply. `to !? Message()` is the short form. `limit` is the timeout in milliseconds, by default 5 seconds. |
| `fn alive(address: Address) Bool` | Returns `true` if the actor is still running. |
| `fn as(address: Address, kind: Address) Option[Address]` | Returns the same address, typed as `kind`, if it belongs to this kind of actor, or to one that implements this protocol. This also works for an actor that has ended, so `Down` can use it: `actors.as(who, Guest)`. |
| `fn limit_memory(bytes: Int)` | Sets the memory limit of the current actor, in bytes. Above it the actor crashes, and the others keep running. The default is a quarter of the memory limit of the program. Only `main` has no limit. |
| `fn limit_time(milliseconds: Int)` | Sets a time limit for the current actor, in milliseconds from now. After that it crashes. In an actor the limit applies to the current message, and not to the next one. A request to an `HttpServer` starts with 60 seconds, and its route can set another limit. |
| `fn registered(names: fn(String) Address) List[Address]` | Returns the addresses in a registry. |
| `fn reply[R](to: Caller[R], value: R) Bool`<br>`fn reply(to: Caller[Void]) Bool` | Sends a deferred reply. Returns `true` if the caller was still waiting: not after another reply, not after its timeout, not when it has ended, and not after a `cast`. For a message without a return type, leave out `value`. |
| `fn address[R](caller: Caller[R]) Address` | Returns the address of the waiting caller, to `monitor` it. |

### archives

Zip and tar archives, on the disk and in memory. An archive can come from anybody: names that lead out of the folder, like
`../../x`, are an `Err`, and there is always a limit for what comes out.

| Function | What it does |
| --- | --- |
| `fn pack(folder: String, path: String) Result[Void, String]` | Packs everything in a folder into a file. The end of `path` says what it becomes: `.zip`, `.tar`, `.tar.gz` or `.tgz`. Links are kept as links, and never followed. The file is there when it is complete, and replaces an old one. A zip has room for 4 GB and 65,534 files. |
| `fn unpack(path: String, folder: String) Result[Void, String]` | Unpacks an archive into a folder, which is created if it does not exist. The content says whether it is a zip, a tar or a `.tar.gz`. No more than 1 GB comes out. |
| `fn unpack(path: String, folder: String, most: Int) Result[Void, String]` | The same with another limit in bytes. There can also be no more than 100,000 files. - Nothing is written outside of the folder: names and links that lead out of it are an `Err`, and so are devices. - Files that exist are replaced. A link that stands in the way of a file is replaced too, and one in the way of a folder is an `Err`. - Files get their permissions, but never the right to run as another user. - After an `Err`, what was unpacked before it stays. With `files.temp_folder` and `files.rename`, it is all or nothing. |
| `fn zip(files: Map[String, Bytes]) Result[Bytes, String]` | Creates a zip of files, by their names. The same files always result in the same bytes. |
| `fn unzip(data: Bytes, most: Int) Result[Map[String, Bytes], String]` | Returns the files of a zip, by their names. More than `most` bytes or 100,000 files are an `Err`, as a small archive can expand to very much (a zip bomb). Folders and links are left out. |
| `fn tar(files: Map[String, Bytes]) Result[Bytes, String]` | Creates a tar of files, by their names. `bytes.gzip` makes a `.tar.gz` of it. |
| `fn untar(data: Bytes, most: Int) Result[Map[String, Bytes], String]` | Returns the files of a tar, like `unzip`. A `.tar.gz` is decompressed first, with a limit too: `bytes.gunzip(data, most)? \|> archives.untar(most)`. |

### args

Parses command-line arguments into a struct: each field is an option, and its type decides which values are valid.

```eciton
## Counts words.
struct Options do
  ## What to read.
  @args.Positional
  file: String
  ## How many to show.
  @args.Short("n")
  top: Int = 10
  verbose: Bool
end

options: Options = args.read(Options) |> args.or_exit
```

parses `notes.txt -n 5 --verbose`. A field `dry_run` becomes `--dry-run`. A Bool is a flag without a value, and
`--no-verbose` turns it off. A List can be repeated. `--help` shows all options
with their `##` comments, and the rules of `validations` are checked too, unless they need `look`.

```etn
pub annotation Short(letter: String)
```

A short option with one letter, as in `-p 8080`.

```etn
pub annotation Positional
```

A positional argument, given without the name of the field. A List takes all remaining arguments.

```etn
pub type Stop =
  | Help(text: String)
  | Wrong(problem: String)
```

Why parsing returned no options: the user asked for help, or an argument is invalid.

| Function | What it does |
| --- | --- |
| `fn read[A](of: Type[A]) Result[A, Stop]` | Parses the command-line arguments of this program. |
| `fn parse[A](of: Type[A], words: List[String]) Result[A, Stop]` | Parses any list of arguments, for example in a test. |
| `fn or_exit[A](read: Result[A, Stop]) A` | Returns the options, or exits: with the help text and exit code 0, or with the error message and exit code 2. |
| `fn help[A](of: Type[A]) String` | Returns the text that `--help` shows. |

### assert

Assertions for tests. A test that crashes has failed.

| Function | What it does |
| --- | --- |
| `fn is_true(ok: Bool)` | Crashes if `ok` is `false`. |
| `fn equal[A](got: A, want: A)` | Crashes if `got` and `want` are not equal. |
| `fn eventually(is_so: fn() Bool)` | Waits until `is_so` returns `true`, and crashes if that takes longer than five seconds. This is for what happens in another actor at some time, like the effect of a `cast`: The function is called again and again, every 5 ms with this limit, so it should only look. After `time.pause` the time is that of the paused clock. |
| `fn eventually(is_so: fn() Bool, limit: Int)` | The same with another limit in milliseconds. |
| `fn eventually_equal[A](get: fn() A, want: A)` | Waits until `get` returns `want`, and otherwise fails like `equal`, with what it returned last. The limit is five seconds. |
| `fn eventually_equal[A](get: fn() A, want: A, limit: Int)` | The same with another limit in milliseconds. |

### assets

Files embedded into the program at compile time: pages, templates, migrations, pictures. So `eciton run` and
an executable from `eciton build` have the same ones, and there are no extra files
to deploy.

```eciton
PAGE = assets.text("templates/page.html")

fn main(), do: io.print(strings.replace(PAGE, "{name}", "Ada"))  # => <h1>Hello Ada</h1>
```

A path is relative to the folder with the `eciton.toml`, or to that of the package that it is written in. It has
to be a literal, and a missing file is a compile-time error. Later changes on the disk
do not affect a running program.

The limit is 64 MB for all of them together, and they stay in memory. A constant holds them once for all
actors. For larger files, or paths only known at runtime, there is the module `files`.

| Function | What it does |
| --- | --- |
| `fn text(path: String) String` | Returns the contents of a file as a string. The file has to be valid UTF-8. |
| `fn bytes(path: String) Bytes` | Returns the contents of a file as bytes, for binary files. |
| `fn folder(path: String) Map[String, Bytes]` | Returns all files in a folder, recursively, as a map from relative path to contents, sorted by name. Hidden files, whose names start with a dot, are left out. |

### bytes

Binary data, as in files and network protocols. `Bytes` are immutable: every function returns new
ones. `strings.bytes` and `strings.from_bytes` convert between strings and bytes.

| Function | What it does |
| --- | --- |
| `fn length(data: Bytes) Int` | Returns the number of bytes, in constant time. |
| `fn is_empty(data: Bytes) Bool` | Returns `true` if there are no bytes. |
| `fn at(data: Bytes, position: Int) Option[Int]` | Returns the byte at the index `position`, from 0 to 255, or `None` if it is out of bounds. Indices start at 0. |
| `fn slice(data: Bytes, from: Int, to: Int) Bytes` | Returns the slice from the index `from` up to `to`, exclusive. Indices out of bounds are clamped. The slice shares the underlying buffer, so nothing is copied. |
| `fn find(data: Bytes, part: Bytes) Option[Int]` | Returns the index of the first occurrence of `part`, or `None` if there is none. |
| `fn find_last(data: Bytes, part: Bytes) Option[Int]` | Returns the index of the last occurrence of `part`, or `None` if there is none. |
| `fn starts_with(data: Bytes, start: Bytes) Bool` | Returns `true` if `data` starts with the prefix `start`. |
| `fn join(parts: List[Bytes]) Bytes` | Concatenates a list of `Bytes`. |
| `fn from_list(numbers: List[U8]) Bytes` | Converts a list of numbers to bytes. |
| `fn to_list(data: Bytes) List[U8]` | Converts bytes to a list of numbers. |
| `fn to_base64(data: Bytes) String` | Encodes bytes as Base64, with four characters for three bytes. JSON has no type for binary data, so it needs this. |
| `fn from_base64(text: String) Result[Bytes, String]` | Decodes Base64. Returns an `Err` if `text` is invalid. |
| `fn to_base64_url(data: Bytes) String` | Encodes bytes as Base64 for URLs and file names, as in a JSON Web Token: with `-` and `_` instead of `+` and `/`, and without `=` at the end. |
| `fn from_base64_url(text: String) Result[Bytes, String]` | Decodes Base64 for URLs, with or without `=` at the end. Returns an `Err` if `text` is invalid. |
| `fn gzip(data: Bytes) Bytes` | Compresses bytes with gzip, the format of `.gz` files. Data with repetitions gets small, like text and JSON, while pictures and videos are compressed already. |
| `fn gunzip(data: Bytes, most: Int) Result[Bytes, String]` | Decompresses gzip data. A few bytes can expand to very many (a zip bomb), so more than `most` bytes of output are an `Err`, and so is corrupt or truncated data. |
| `fn deflate(data: Bytes) Bytes` | Compresses bytes with DEFLATE, which is what gzip has inside, without its head and its checksum. For formats that have it as a part, like zlib, PNG and PDF. |
| `fn inflate(data: Bytes, most: Int) Result[Bytes, String]` | Decompresses DEFLATE data, up to `most` bytes. What follows after its end is ignored, like the checksum of zlib. Zlib has two bytes in front, which have to be cut off: |
| `fn to_hex(data: Bytes) String` | Encodes bytes as hexadecimal, with two digits for each byte, like `ff00`. |
| `fn from_hex(text: String) Result[Bytes, String]` | Decodes hexadecimal digits. Returns an `Err` if `text` is invalid. |

### clib

Command-line programs with subcommands, like `git add` and `git log`.

```eciton
## Writes a note down.
struct Add do
  ## What to write.
  @args.Positional
  text: String
  @args.Short("t")
  tags: List[String]
end

fn main() do
  clib.run("notes", "Keeps notes in a file.", [
    clib.command("add", Add, add),
    clib.simple("list", "Shows all notes.", list),
  ])
end

fn add(options: Add) Result[Void, String], do: files.append("notes.txt", options.text)
```

Each command has a struct for its options, as in `args`. `notes --help` lists the commands, and
`notes add --help` the options of one.

```etn
pub struct Command do
  name: String
  about: String
  start: fn(String, List[String]) Result[Void, End]
end
```

A subcommand, created with `clib.command` or `clib.simple`.

```etn
pub type End =
  | Asked(help: String)
  | Misused(problem: String)
  | Failed(reason: String)
```

Why a program ends early: the user asked for help, the arguments are invalid, or the command
returned an error.

| Function | What it does |
| --- | --- |
| `fn command[A](name: String, of: Type[A], run: fn(A) Result[Void, String]) Command` | Creates a command with options, which are the struct `of`. The `##` comment of the struct is its description. |
| `fn simple(name: String, about: String, run: fn() Result[Void, String]) Command` | Creates a command without options. |
| `fn run(program: String, about: String, commands: List[Command])` | Parses the command-line arguments and runs the command. The exit code is 0 on success, 1 if the command fails, and 2 if the arguments are invalid. |
| `fn start(program: String, about: String, commands: List[Command], words: List[String]) Result[Void, End]` | Parses and runs any list of arguments, for example in a test. |
| `fn help(program: String, about: String, commands: List[Command]) String` | Returns the text that `--help` shows. |

### cluster

Distributed programs, like in Erlang: actors on several machines send messages to each other wherever
they run, and share registries. Nodes discover each other, so scaling out means only
starting one more.

```eciton
registry rooms: Room across nodes

fn main() do
  cluster.join(cluster.Settings(
    find: cluster.dns("chat:7000"),
    secret: options.unwrap(system.env("CLUSTER_SECRET")),
  ))
  spawn Room("lobby") as rooms("lobby") unless taken
  cast Say("hi") on rooms("lobby")
  time.sleep(time.infinity)
end
```

```etn
pub struct Settings do
  find: fn() List[String]
  secret: String
  port: Int = 7000
  name: String = ""
  strict: Bool = false
  observer: Bool = false
end
```

The configuration of a node. A node is a program that belongs to a cluster, and all nodes run the
same program, or versions of it.
- `find`: Returns the addresses of other nodes, as `host:port`. It is called every 5 seconds, so nodes can join and
leave. The node's own address may be among them. See `dns` and `fixed`.
- `secret`: The shared secret: only nodes with the same one connect. At least 16 characters, as from `openssl rand -hex 32`.
- `port`: The port on which this node listens for others.
- `name`: The name of the node in logs. The default is the host name.
- `strict`: Rejects nodes whose message types differ from those of this one. Without this, only the messages
that differ cannot be sent there.
- `observer`: For a program that only observes the cluster, like a dashboard. It can be another program than
the nodes, and may join and leave: `nodes`, `watch` and `wait_for` do not include it.

```etn
pub struct Node do
  name: String
  id: String
end
```

A node of a cluster. Its `id` is new each time that it starts, so two nodes can
have the same name.

```etn
pub protocol Watcher do
  on NodeUp(node: Node)
  on NodeDown(node: Node)
end
```

An actor that is notified when nodes join and leave. `cluster.watch(self)` subscribes it.

```etn
pub struct Report do
  node: Node
  name: String
  pid: Int
  uptime: Int
  cpu: Int
  memory: Int
  threads: Int
  ready: Int
  connections: Int
  refused: Int
  requests: List[Int]
  bounds: List[Float]
  errors: Int
  kinds: List[Kind]
  nodes: List[Way]
  crashes: List[Crash]
end
```

The metrics of a node, as `eciton top` shows them. Counters are cumulative from the start of the program,
so the difference between two reports is what happened in between. Times are in nanoseconds, and
memory is in bytes.
- `name`: The name of the program.
- `cpu`: The CPU time, summed over all cores.
- `threads`: How many threads run actors, and how many actors are ready and wait for a thread.
- `connections`: Open connections, and connections that were refused because of a limit.
- `requests`: A histogram of the durations of HTTP requests: how many took up to as many seconds as `bounds` has at the same
index. The last item counts those above all bounds.
- `errors`: How many requests ended with a status of 500 or more.
- `kinds`: Actors, grouped by kind.
- `nodes`: The connection to each other node.
- `crashes`: Why actors crashed, for the last 100 places in the code where that happened.

```etn
pub struct Crash do
  name: String
  place: String
  reason: String
  count: Int
  last: Int
end
```

All crashes of the same kind of actor at the same place in the code, in a `Report`.
- `place`: The source location, like `src/shop.etn:45`. Empty if it is unknown.
- `reason`: The reason of the last crash. It can contain user input, and is truncated.
- `last`: The time of the last crash, in milliseconds since 1970.

```etn
pub struct Kind do
  name: String
  alive: Int
  started: Int
  crashed: Int
  handled: Int
  busy: Int
  waiting: Int
  longest: Int
  memory: Int
  largest: Int
end
```

All actors of a node that run the same actor, or are tasks, in a `Report`.
- `handled`: The number of processed messages.
- `busy`: How long they ran.
- `waiting`: Messages in the mailboxes: of all these actors, and of the one with the most.
- `memory`: Memory of their own values: of all these actors, and of the one with the most.

```etn
pub struct Way do
  name: String
  latency: Int
  sent: Int
  received: Int
  unsent: Int
end
```

The connection between a node and another one, in a `Report`.
- `latency`: The round-trip time. 0 if it is not known yet.
- `sent`: Bytes sent, received, and still waiting to be sent.

| Function | What it does |
| --- | --- |
| `fn join(settings: Settings)` | Makes this program a node of a cluster. It does not block until others are there: alone, it works like any program, and keeps looking for them. From here on, registries `across nodes` are shared by all nodes, and an address reaches its actor on any node. |
| `fn dns(address: String) fn() List[String]` | Discovers nodes through a DNS name that resolves to all of them, like a service in Docker Compose, or a headless service in Kubernetes: `cluster.dns("chat:7000")`. |
| `fn fixed(addresses: List[String]) fn() List[String]` | Uses a fixed list of addresses: `cluster.fixed(["10.0.0.1:7000", "10.0.0.2:7000"])`. |
| `fn node() Node` | Returns this node. |
| `fn nodes() List[Node]` | Returns all connected nodes, with this one as the first. |
| `fn node_of(address: Address) Option[Node]` | Returns the node on which an actor runs, or `None` if that node is gone, or without a cluster. |
| `fn wait_for(count: Int, limit: Int) Result[Void, String]` | Waits until the cluster has `count` nodes, including this one. `limit` is the timeout in milliseconds. For programs that should not start alone. |
| `fn watch(watcher: Address[Watcher])` | Subscribes an actor to `NodeUp` and `NodeDown`. It gets `NodeUp` at once for each node that is connected already, but not for its own. |
| `fn watch_reports(tell: fn(Report)) Address[topics.Watch]` | Calls `tell` once a second with the report of each node, including this one, until the calling actor ends or the returned address gets a `Close`. Nodes that nobody watches like this do no work for it. An `observer` sends no reports about itself. `cluster.watch_reports(report -> board \|> cast Arrived(report))` |

### cron

Schedules like those of cron: every night at three, on the first of a month, every quarter of an hour on weekdays. For a
fixed interval, `cast ... after` is enough. What must not be missed while the program is not running belongs into `jobs.schedule`.

```etn
pub struct Schedule do
  minutes: List[Int]
  hours: List[Int]
  days: List[Int]
  months: List[Int]
  weekdays: List[Int]
  is_either: Bool
end
```

The times at which something happens. `cron.parse` returns one.

```etn
pub actor Cron(schedule: Schedule, zone: Zone, run: fn())
  on Due Option[Int]
```

Runs a function whenever a schedule is due, in the local time of a zone. It usually is the child of a supervisor.

- Each run has its own actor. A crash is logged, and does not affect the next run.
- If the last run is still going, the next one is skipped, with a warning in the log.
- Times that pass while the program is not running are lost. `jobs.schedule` makes up for them.

```eciton
supervisor App do
  restart one
  child Cron(nightly(), time.local_zone(), () -> io.print("cleaning up"))
end

fn nightly() Schedule, do: cron.parse("0 3 * * *") |> results.unwrap
```
- `Due`: Returns when the next run is due.

| Function | What it does |
| --- | --- |
| `fn parse(text: String) Result[Schedule, String]` | Parses the five fields of a cron expression: minute, hour, day of the month, month and day of the week. - A field is `*` for all, a number, a range like `9-17`, or a list of them like `0,30`. `/` sets a step: `*/15`. - Months and days of the week can have names, like `jan` and `mon-fri`. Sunday is 0 or 7. - If both the day of the month and the day of the week are restricted, one of them is enough, as in every cron. - `@hourly`, `@daily`, `@weekly`, `@monthly` and `@yearly` are short forms. |
| `fn next_after(schedule: Schedule, moment: Int, zone: Zone) Option[Int]` | Returns the first time after a moment at which a schedule is due, or `None` if there is none in the next 10 years, like on the 30th of February. When clocks are set forward, a time that is skipped is due as much later. When they are set back, a time that occurs twice is due once, but a schedule for every hour goes on as if nothing had happened. |

### crypto

Cryptography: hashes, passwords, tokens, signatures and encryption. Inputs and outputs are `Bytes`, and
`bytes.to_hex` or `bytes.to_base64` convert them to strings.

```eciton
stored = crypto.hash_password("correct horse")
crypto.is_password("correct horse", stored)     # => true
```

Always use `hash_password` for passwords: a plain hash of one is cracked in no time.

```etn
pub struct Keys do
  secret: Bytes
  public: Bytes
end
```

A key pair for signatures. What `secret` signs, everybody with `public` can verify, and
the public key alone cannot sign. `"#{keys}"` shows both, so do not write a key pair to a log.

| Function | What it does |
| --- | --- |
| `fn sha256(data: Bytes) Bytes` | Returns the SHA-256 hash of `data`, which has 32 bytes. |
| `fn sha512(data: Bytes) Bytes` | Returns the SHA-512 hash of `data`, which has 64 bytes. |
| `fn hmac(key: Bytes, data: Bytes) Bytes` | Returns a message authentication code: HMAC with SHA-256. Only holders of the key can compute it, so it proves that data comes from one of them, as with webhooks and signed cookies. An empty key works too, and everybody has it: if a key is missing in the configuration, stop, instead of going on with `""`. |
| `fn hmac_sha1(key: Bytes, data: Bytes) Bytes` | The same with SHA-1, for protocols that ask for it, like the codes in `totp` and some webhooks. For your own data, use `hmac`. |
| `fn sha1(data: Bytes) Bytes` | Returns the SHA-1 hash of `data`, which has 20 bytes. It is broken: two files with the same hash can be made. So it is only for formats that ask for it, like the identifiers of Git. |
| `fn is_hmac(key: Bytes, data: Bytes, code: Bytes) Bool` | Returns `true` if `code` is the valid HMAC for this key and data. |
| `fn is_same(one: Bytes, other: Bytes) Bool` | Compares two secrets in constant time: the duration does not depend on where the first difference is, so a timing attack learns nothing. |
| `fn hash_password(password: String) String` | Hashes a password for storage, with Argon2id and a random salt, so the result differs every time. It is slow on purpose: about 20 ms and 19 MB. Other actors keep running meanwhile. |
| `fn is_password(password: String, hash: String) Bool` | Returns `true` if `password` matches a hash from `hash_password`. Argon2id hashes from other programs work too. |
| `fn is_outdated(hash: String) Bool` | Returns `true` if `hash_password` uses stronger parameters today than this hash. Then create a new hash at the next login of the user, as only then the password is available. |
| `fn derive_key(password: String, salt: Bytes, rounds: Int) Bytes` | Derives a key from a password, with PBKDF2 and SHA-256: 32 bytes, the same for the same salt and rounds. Some protocols of other systems require it, and say how many rounds. If you choose, take 600,000 or more, and a random salt of 16 bytes. To store passwords, use `hash_password`. |
| `fn token() String` | Returns a random token that cannot be guessed, for sessions, links and API keys. It is safe to use in a URL. |
| `fn new_key() Bytes` | Returns a random key for `seal` and `hmac`, with 32 bytes. |
| `fn new_keys() Keys` | Returns a random key pair for `sign` and `is_signed`, with 32 bytes for each key. |
| `fn public_key(secret: Bytes) Result[Bytes, String]` | Returns the public key for a secret key, so only the secret key has to be stored. |
| `fn sign(secret: Bytes, data: Bytes) Result[Bytes, String]` | Signs data with Ed25519. The signature has 64 bytes. Unlike with `hmac`, verifying it needs no secret. |
| `fn is_signed(public: Bytes, data: Bytes, signature: Bytes) Bool` | Returns `true` if `signature` is valid: the owner of the secret key signed exactly this data. It is `false` for the few public keys that belong to no secret key (*small order*). |
| `fn seal(key: Bytes, data: Bytes) Result[Bytes, String]` | Encrypts data with AES-256-GCM, so only somebody with the key can read it. The key has 32 bytes. Use a key of its own for each purpose, as `open` cannot know what the data was meant for, and a new one after 2^32 messages at the latest: `crypto.hmac(key, b"cookies")` derives one from another. |
| `fn open(key: Bytes, sealed: Bytes) Result[Bytes, String]` | Decrypts the output of `seal`. Returns an `Err` if the key is wrong, or the data was changed. |
| `fn sign_rsa(key: String, data: Bytes) Result[Bytes, String]` | Signs data with RSA and SHA-256 (PKCS #1 v1.5), as services of Google and GitHub ask for it. `key` is a private key in the PEM format, `-----BEGIN PRIVATE KEY-----`, with 2048 to 4096 bits. `openssl genrsa -out key.pem 2048` makes one. For your own data, `sign` is faster and has shorter keys. |
| `fn is_signed_rsa(key: String, data: Bytes, signature: Bytes) Bool` | Returns `true` if `signature` is valid for this data and the public key, in the PEM format, `-----BEGIN PUBLIC KEY-----`. |
| `fn sign_ecdsa(key: String, data: Bytes) Result[Bytes, String]` | Signs data with ECDSA, the curve P-256 and SHA-256, as Apple asks for it. `key` is a private key in the PEM format, like the file `.p8` of Apple. The signature has 64 bytes: two numbers of 32 bytes, as in a JSON Web Token. |
| `fn is_signed_ecdsa(key: String, data: Bytes, signature: Bytes) Bool` | Returns `true` if `signature`, with 64 bytes, is valid for this data and the public key in the PEM format. |
| `fn rsa_public_key(modulus: Bytes, exponent: Bytes) Result[String, String]` | Makes a public key for `is_signed_rsa` of its two numbers, the modulus and the exponent, with the first byte first. |
| `fn ecdsa_public_key(x: Bytes, y: Bytes) Result[String, String]` | Makes a public key for `is_signed_ecdsa` of the point on the curve P-256 that it is, with 32 bytes for each number. |

### csv

Encoding and decoding of CSV, the format of spreadsheets and exports (RFC 4180). A row can be read directly into a struct,
whose fields are named in the first line:

```eciton
text = "item,unit price,note\ntea,2.50,\n\"jam, red\",3.10,\"a \"\"big\"\" jar\"\n"
orders: Result[List[Order], String] = csv.read(text)
results.unwrap(orders) |> lists.map(o -> o.price) |> lists.sum      # => 5.60
```

A cell in quotes can contain the separator, line breaks, and quotes, which are doubled. Everything is read strictly: a quote in the
wrong place is an error with its line, and not a guess. Empty lines are skipped, and so is the byte order mark that
Excel writes. Text has to be UTF-8.

Every function takes the separator as an optional last argument, for files with `;` or tabs.

```etn
pub annotation Name(value: String)
```

Sets the name of a column, if it is not that of the field: `@csv.Name("unit price")`.

```etn
pub struct Reader do
  separator: String
  lines: Int = 0
  began: Int = 0
  open: String = ""
  rest: Bytes = b""
end
```

Reads CSV that arrives in pieces, like an upload: `csv.feed` returns the rows that a piece completes, and `csv.finish` the last one.

| Function | What it does |
| --- | --- |
| `fn read[A](text: String) Result[List[A], String]`<br>`fn read[A](text: String, separator: String) Result[List[A], String]` | Decodes rows into a list of structs. The first line has the names of the columns, in any order. Columns without a field are ignored, and a missing one gives the default value of its field. An empty cell is `None` in an `Option`. The error says in which line a value does not fit: `line 3, price: expected a number, got "x"`. |
| `fn build[A](header: List[String], cells: List[String]) Result[A, String]` | Creates a struct from the cells of one row and the names of its columns. For rows from `csv.parse` or `csv.feed`. |
| `fn write[A](rows: List[A]) String`<br>`fn write[A](rows: List[A], separator: String) String` | Encodes structs as CSV, with the names of the fields in the first line. `None` is an empty cell. Lines end with `\r\n`. A spreadsheet runs a cell that begins with `=`, `+`, `-` or `@` as a formula, also if a stranger typed it as their name. Put a `'` in front of such texts if the file is for people who open it in one. |
| `fn header[A](rows: List[A]) List[String]` | Returns the names of the columns for a list of structs, also if it is empty. |
| `fn cells[A](row: A) List[String]` | Returns the cells of a struct, in the order of `csv.header`. |
| `fn line(cells: List[String]) String`<br>`fn line(cells: List[String], separator: String) String` | Encodes the cells of one row, with a line break at the end. Good for writing row by row. |
| `fn parse(text: String) Result[List[List[String]], String]`<br>`fn parse(text: String, separator: String) Result[List[List[String]], String]` | Parses CSV into its rows, each a list of cells. The first line is a row like any other, and rows can have different lengths. |
| `fn fold[A, B](path: String, first: B, f: fn(B, A) Result[B, String]) Result[B, String]`<br>`fn fold[A, B](path: String, first: B, f: fn(B, A) Result[B, String], separator: String) Result[B, String]` | Reads a large file row by row into structs, without having all of it in memory. `f` gets the accumulator, which starts as `first`, and a row, and an `Err` ends it at once. |
| `fn fold_rows[B](path: String, first: B, f: fn(B, List[String]) Result[B, String]) Result[B, String]`<br>`fn fold_rows[B](path: String, first: B, f: fn(B, List[String]) Result[B, String], separator: String) Result[B, String]` | The same with the cells of each row as they are, and the first line is a row like any other. |
| `fn reader() Reader`<br>`fn reader(separator: String) Reader` | Returns a `Reader` at the start of the data. |
| `fn feed(reader: Reader, piece: Bytes) Result[(List[List[String]], Reader), String]` | Reads the next piece of the data, which can end anywhere. Returns the rows that are complete now, and the reader for the next piece. A row has at most 1 MB. |
| `fn finish(reader: Reader) Result[List[List[String]], String]` | Returns the last row, if the data did not end with a line break. An `Err` says that a quote has no end. |

### dns

Looks up names in the domain name system (DNS). Programs seldom need it: `http` and `tcp` look up the names of hosts by
themselves.

```etn
pub struct MailServer do
  host: String
  preference: Int
end
```

A server that receives mail for a domain. The one with the lowest `preference` comes first.

| Function | What it does |
| --- | --- |
| `fn addresses(host: String) Result[List[String], String]` | Returns the IP addresses of a host, sorted. The operating system looks them up, so names from `/etc/hosts` are found too. The timeout is 5 seconds. |
| `fn texts(name: String) Result[List[String], String]` | Returns the TXT records of a name, for example to check that somebody owns a domain. They come from the name servers in `/etc/resolv.conf`, and nothing proves that they are genuine. A name that does not exist is an `Err`, and one without such records an empty list. |
| `fn texts(name: String, server: Peer) Result[List[String], String]` | Returns the TXT records that a certain name server knows. |
| `fn mail_servers(name: String) Result[List[MailServer], String]` | Returns the mail servers of a domain (MX records), the preferred one first. |
| `fn mail_servers(name: String, server: Peer) Result[List[MailServer], String]` | Returns the mail servers that a certain name server knows. |

### files

Files and folders. `files.read` and `files.write` take a path and read or write a whole
file. To read or write step by step, open the file with `files.open`. An open file is an actor, so
several actors can share it, one message after the other, and it is closed when the actor that opened it ends:

```eciton
log = files.open("app.log", Adding)?
call WriteLine("ready") on log?
```

`files.walk` and `files.glob` find files, and the module `paths` takes paths apart.

```etn
pub type Kind = File | Folder | Link | Other
```

What can be at a path. `Other` is a socket, a pipe or a device.

```etn
pub struct Info do
  path: String
  kind: Kind
  size: Int
  changed: Int
  mode: String
end
```

The metadata of a file or folder. `size` is in bytes, `changed` the Unix timestamp in milliseconds of the last
change of its contents, and `mode` its permissions as in `chmod`, like `644`.

```etn
pub type Access = Reading | Writing | Adding | Changing
```

The mode in which a file is opened.
- `Reading`: Read only, from the start. The file has to exist.
- `Writing`: Truncates the file: it starts empty.
- `Adding`: Keeps the contents and appends: writes go to the end, wherever it reads.
- `Changing`: Keeps the contents, and reads and writes at one position.

```etn
pub actor OpenFile(handle: Handle, owner: Address)
  on ReadLine Result[Option[String], String]
  on Read(most: Int) Result[Option[Bytes], String]
  on Write(data: Bytes) Result[Void, String]
  on WriteLine(line: String) Result[Void, String]
  on Seek(position: Int) Result[Void, String]
  on Size Result[Int, String]
  on Close
```

An open file. It processes one message after the other, so lines of several actors never interleave. It ends,
and closes the file, along with the actor that started it.
- `ReadLine`: Reads the next line, without its line break. Returns `None` at the end of the file.
- `Read`: Reads the next bytes, at most as many as given. Returns `None` at the end of the file.
- `Write`: Writes bytes. When the reply comes, the operating system has them.
- `WriteLine`: Writes a string and a line break.
- `Seek`: Moves to another position, in bytes from the start.
- `Size`: Returns the size of the file in bytes.
- `Close`: Closes the file, after all messages that were sent before.

```etn
pub actor FileWatch(owner: Address, path: String, tell: fn(String))
  on Close
```

What `watch` returns.
- `Close`: Stops watching.

| Function | What it does |
| --- | --- |
| `fn read(path: String) Result[String, String]` | Reads a whole file as a string. An `Err` says why it cannot be read. |
| `fn read_bytes(path: String) Result[Bytes, String]` | Reads a whole file as bytes, for binary files. An `Err` says why it cannot be read. |
| `fn lines(path: String) Result[List[String], String]` | Reads the lines of a file, without their line breaks. An `Err` says why it cannot be read. |
| `fn write(path: String, text: String) Result[Void, String]` | Writes `text` to a file, which is created or overwritten. An `Err` says why it cannot be written. |
| `fn write_bytes(path: String, data: Bytes) Result[Void, String]` | Writes bytes to a file, which is created or overwritten. |
| `fn append(path: String, text: String) Result[Void, String]` | Appends `text` to a file, and creates the file if it does not exist. |
| `fn exists(path: String) Bool` | Returns `true` if a file or folder exists at `path`. |
| `fn is_missing(error: String) Bool` | Returns `true` if this error of `files` says that a file or folder does not exist: the one at the path, or the folder that it should go into. It is for the error as it was returned, without anything added to it. |
| `fn is_denied(error: String) Bool` | Returns `true` if this error of `files` says that the user of the program does not have the permission. |
| `fn delete(path: String) Result[Void, String]` | Deletes a file or an empty folder. |
| `fn delete_all(path: String) Result[Void, String]` | Deletes a file, or a folder with everything in it. Symbolic links in there are deleted, and what they lead to stays. It is no error if nothing exists at `path`. After an `Err` a part may be gone. |
| `fn list(folder: String) Result[List[String], String]` | Returns the names of the entries of a folder, sorted. |
| `fn make_folder(path: String) Result[Void, String]` | Creates a folder and its parent folders. It is no error if it exists already. |
| `fn copy(from: String, to: String) Result[Void, String]` | Copies a file with its permissions. An existing file at `to` is overwritten. |
| `fn copy_all(from: String, to: String) Result[Void, String]` | Copies a file, or a folder with everything in it. Files that exist only in `to` stay there. Symbolic links are copied as links. Sockets, pipes and devices are an `Err`. |
| `fn rename(from: String, to: String) Result[Void, String]` | Renames or moves a file or folder, in one step. An existing file at `to` is replaced. Both have to be on the same file system: otherwise use `copy_all` and `delete_all`. |
| `fn write_atomic(path: String, text: String) Result[Void, String]` | Writes `text` to a file in one step: another program, or this one after a power failure, finds either the old contents or all of the new ones. It takes longer than `write`, as it waits until the disk has everything. |
| `fn write_bytes_atomic(path: String, data: Bytes) Result[Void, String]` | Writes bytes to a file in one step, like `write_atomic`. |
| `fn temp_folder() Result[String, String]` | Creates an empty folder for temporary files and returns its path. Only this user can open it, and it is deleted with everything in it when the actor that called this ends. |
| `fn temp_file() Result[String, String]` | Creates an empty temporary file and returns its path. Only this user can open it, and it is deleted when the actor that called this ends. |
| `fn info(path: String) Result[Info, String]` | Returns the metadata of a file or folder. Symbolic links are followed. |
| `fn link_info(path: String) Result[Info, String]` | Returns the metadata of the link itself, if there is a symbolic link at `path`. |
| `fn entries(folder: String) Result[List[Info], String]` | Returns the metadata of all entries of a folder, sorted by name. Symbolic links are not followed. |
| `fn walk(folder: String) Result[List[Info], String]` | Returns everything in a folder, recursively and sorted, each folder before what is in it. Symbolic links are not followed. |
| `fn walk(folder: String, enters: fn(Info) Bool) Result[List[Info], String]` | Returns everything in a folder like `walk`, but only enters the folders for which `enters` returns `true`: `files.walk(".", folder -> paths.name(folder.path) != ".git")`. The others are in the result, without what is in them. |
| `fn glob(pattern: String) List[String]` | Returns the paths of all files and folders that match a pattern as in `paths.matches`, sorted. Folders that cannot be read are skipped. `**` does not follow symbolic links. |
| `fn link(path: String, target: String) Result[Void, String]` | Creates a symbolic link at `path` that leads to `target`. A relative target starts at the folder of the link, and does not have to exist. |
| `fn link_target(path: String) Result[String, String]` | Returns where a symbolic link leads, as it is written in the link. |
| `fn resolve(path: String) Result[String, String]` | Returns the absolute path without any symbolic links and `..`. Everything in it has to exist. So `paths.is_inside(files.resolve(path)?, files.resolve(folder)?)` is `true` only if the file really is in the folder. |
| `fn set_mode(path: String, mode: String) Result[Void, String]` | Sets the permissions of a file or folder, as in `chmod`: `files.set_mode("deploy.sh", "755")`. |
| `fn open(path: String, access: Access) Result[Address[OpenFile], String]` | Opens a file as an actor. An `Err` says why it cannot be opened. |
| `fn watch(path: String, tell: fn(String)) Result[Address[FileWatch], String]` | Watches a file, or a folder with everything in it, until the calling actor ends or the returned address gets a `Close`. `tell` is called with the path of each file that was written, created, deleted or renamed. It usually sends a message: `files.watch("notes", path -> index \|> cast Changed(path))`. - It does not say what happened. Look at the file then, which may be gone again. - Several changes shortly after each other are told once, when nothing more has come for 50 ms, or after a second. - If very much changes at once, the system leaves something out. Then `path` is that of the folder itself. - It needs Linux, and changes made by other machines in a network folder are not seen. |

### html

HTML templates for web pages. `html"..."` has the type `Html`, and interpolated values are escaped,
which prevents cross-site scripting (XSS):

```eciton
name = "<script>alert(1)</script>"
html"<p>Hello #{name}</p>".value      # => "<p>Hello &lt;script&gt;alert(1)&lt;/script&gt;</p>"
```

A value of type `Html` is inserted unescaped, and so is a list of them:

```eciton
rows = ["tea", "cake"] |> lists.map(name -> html"<li>#{name}</li>")
html"<ul>#{rows}</ul>".value          # => "<ul><li>tea</li><li>cake</li></ul>"
```

In a quoted attribute, a Bool or an Option decides whether the attribute is there: `checked="#{is_done}"`. Where
escaping is not enough, like in a `<script>`, a value does not compile.

```etn
pub newtype Html = String
```

A fragment of HTML. `html.Html(text)` converts any string, without escaping. Use it only for trusted content that
contains no user input, for example a file of the program:
`html.Html(assets.text("templates/page.html"))`.

| Function | What it does |
| --- | --- |
| `fn data[A](id: String, value: A) Html` | Embeds a value for the scripts of a page, as JSON in an element with this `id`. A script reads it with `JSON.parse(document.getElementById("cart").textContent)`. |

### http

HTTP server and client, with streaming, server-sent events and WebSockets.
`http.serve(8080, route)` is all that a small server needs.

```etn
pub struct Request do
  method: String
  path: List[String]
  query: Map[String, String]
  headers: Map[String, String]
  body: Body = Here(b"")
  peer: String
  target: String = ""
  number: Int = 0
end
```

An HTTP request, as a route gets it. `path` has the segments of the path, so `/users/7` is
`["users", "7"]` and `/` is `[]`. A `HEAD` request arrives as a
`GET`, and the body of the response is not sent. The names of the headers are in lower case. If a
parameter is in the query twice, the last one wins. `http.body` returns the body as it was sent,
and `http.body_text` as a string. `target` is the request target as it was sent.

```etn
pub type Body =
  | Here(data: Bytes)
  | Coming(from: Upload)
```

The body of a request. If it has more than 1 MB, it is still being received when the route begins, so the
route decides how to consume it: `http.body` waits for all of it, `http.save_body` streams it to a
file, and `http.fold_body` processes it piece by piece. In a test, use
`http.Here(b"...")`.
- `Here`: The complete body.
- `Coming`: A body that is still being received. It can be read once, and only before the response is sent.

```etn
pub struct Upload do
  connection: Address[Uploading]
  number: Int
end
```

The source of a streamed request body.

```etn
pub struct Response do
  status: Int = 200
  headers: List[(String, String)] = []
  body: Bytes = b""
  url: String = ""
  socket: Option[fn(Address[WebSocket]) Address[Receiver]] = None
  make: Option[fn(Address[Stream])] = None
  size: Option[Int] = None
end
```

An HTTP response. `url` is the final URL after redirects, and only the response to an `Outgoing` request has it.
`socket` is set by `http.websocket`, and `make` and `size` by `http.stream` and `http.events`.

```etn
pub protocol Receiver do
  on Received(text: String)
end
```

The program has an actor for each WebSocket, which implements this protocol to receive messages. Every text
message arrives as a whole.

```etn
pub struct Outgoing do
  method: String = "GET"
  url: String
  headers: List[(String, String)] = []
  body: Bytes = b""
  timeout: Int = 30000
  follow: Bool = true
  make: Option[fn(Address[Stream]) Result[Void, String]] = None
  size: Option[Int] = None
end
```

A request to another server. `http.get` is enough to fetch a page, and this is for
everything else. `timeout` is in milliseconds, for the whole exchange. With `follow`,
redirects are followed, up to 10 times. If one leads to another server, headers that can hold a secret, like
`authorization` and `cookie`, are not sent there. `make` and `size` are set by
`http.with_pieces`.

```etn
pub struct Cookie do
  name: String
  value: String
  lifetime: Option[Int] = None
  path: String = "/"
  is_secure: Bool = true
  is_readable: Bool = false
end
```

A cookie, which the browser stores and sends with every request. Without a `lifetime`, in milliseconds,
it is deleted when the browser closes. By default it is only sent over TLS, or to the same computer, and
scripts cannot read it. Other sites cannot send it with a form.

```etn
pub struct Cors do
  origins: List[String]
  methods: List[String] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"]
  headers: List[String] = []
  readable: List[String] = []
  with_cookies: Bool = false
  lifetime: Int = 600000
end
```

The rules for cross-origin requests (CORS), see `http.cors`. An origin is the start of a URL, like
`https://app.example.com`, and `*` allows all of them. Without `headers`, a page can only send those that
every form could, and `content-type`. It can read the usual response headers, and those in `readable`.
Cookies are only sent `with_cookies`. A browser caches these permissions for `lifetime` milliseconds.

```etn
pub actor Limiter(most: Int, each: Int)
  on Take(key: String) Result[Void, Int]
```

A rate limiter. It allows bursts of `most` requests, and then one more whenever its
share of `each` milliseconds is over: with `Limiter(10, 60_000)` every six seconds. So nobody gets more than
twice `most` in any such interval.

```eciton
registry limiters: Limiter

supervisor App do
  restart one
  child Limiter(10, 60_000) as limiters("log in")
end

fn log_in(request: Request) Response do
  match call Take(http.visitor(request)) on limiters("log in") do
    Ok(_) -> http.text("welcome")
    Err(wait) -> http.too_many(wait)
  end
end
```

A key is any string: an IP address, a user, a token. It stores 100,000 of them, about 20 MB. If there are more within
the interval, the oldest ones are evicted.
- `Take`: Takes one request for this key. `Ok` allows it, and an `Err` has the milliseconds until the next one is allowed.

```etn
pub struct Certificate do
  chain: String
  key: String
end
```

A TLS certificate: two files in PEM format. `chain` is the
certificate, followed by the intermediate certificates up to a trusted certificate authority. `key` is
the private key. When the files are replaced, new connections use the new ones, so
no restart is needed.

```etn
pub actor HttpServer(port: Int, route: fn(Request) Response)
  on Port Int
  on Close
```

An HTTP server on a port. Every request runs in its own actor, so one that is
slow or crashes does not affect the others. Port 0 picks any free port, and `Port()` returns
it. A request that takes longer than 60 seconds crashes, unless its
route sets another limit with `actors.limit_time`.

It shuts down gracefully: when the program is asked to end, it accepts no more connections, finishes the requests
that it has begun, and closes WebSockets.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```etn
pub actor HttpServerAt(address: String, port: Int, route: fn(Request) Response)
  on Port Int
  on Close
```

Listens at one address of this machine only: `127.0.0.1` for a program behind a proxy on the same machine, or for
pages that nobody else should see, or the address of one network. Everything else is as for `HttpServer`.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```etn
pub actor HttpsServer(port: Int, route: fn(Request) Response, certificate: Certificate)
  on Port Int
  on Close
```

Like `HttpServer`, over TLS 1.2 and 1.3. If a file of the certificate is missing or invalid, it crashes with the
reason. If that happens later, the old certificate stays in use until the new files are valid, and a warning in the
log says what is wrong with them. The TLS handshake has a timeout of 10 seconds.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```etn
pub protocol Stream do
  on Send(data: Bytes)
  on Close
end
```

A streaming body while it is produced, see `http.stream`, `http.events` and `http.with_pieces`.
- `Send`: Sends the next piece. If the receiver reads more slowly, the sender has to wait (backpressure).
- `Close`: Ends the body, after all messages that were sent before.

```etn
pub actor WebSocket(line: Line, start: fn(Address[WebSocket]) Address[Receiver])
  on Send(text: String)
  on SendBytes(data: Bytes)
  on Close
  on Peer String
```

A WebSocket connection, on which both sides can send messages at any time. It ends when the
other side closes it, or when the actor of the program ends. That actor ends along with
it, unless it handles `on Down(who, reason)`: then it is notified, and has to `stop`
by itself. The reason is "normal" if there was no error.
- `Send`: Sends a text message. If the other side reads more slowly, the sender has to wait (backpressure).
- `SendBytes`: Sends a binary message, like an image. In a browser it arrives as a `Blob` or an `ArrayBuffer`, as its `binaryType` says.
- `Close`: Closes the connection, after all messages that were sent before.
- `Peer`: Returns the address of the other side, like `127.0.0.1:50312`.

| Function | What it does |
| --- | --- |
| `fn is_timeout(error: String) Bool` | Returns `true` if this error of a request says that `timeout` was over. The server may have done what the request asked for, unless `is_unreachable` is `true` too. It is for the error as it was returned, without anything added to it. |
| `fn is_unreachable(error: String) Bool` | Returns `true` if this error of a request or a WebSocket says that there was no connection to the server: its host is not known, nobody listens there, or it did not answer in time. No server has seen the request, so it can be sent again, also a `POST`. |
| `fn get(url: String) Result[Response, String]` | Sends a `GET` request. An `Err` says why there was no response. A status like 404 is a response, and no `Err`. |
| `fn send(request: Outgoing) Result[Response, String]` | Sends a request with any method: `http.send(http.Outgoing(method: "DELETE", url:))`. |
| `fn post_json[A](url: String, value: A) Result[Response, String]` | Sends a value as JSON in a `POST` request. |
| `fn fold_answer[A](request: Outgoing, first: A, f: fn(A, Bytes) Result[A, String]) Result[(Response, A), String]` | Sends a request and folds over the response body piece by piece, as it arrives, so it can be larger than the memory, or endless. `f` gets the accumulator, which starts as `first`, and the next piece. An `Err` stops it at once. With a status outside of 200 to 299 nothing is streamed: then the response has its body, and `f` is not called. `timeout` applies to each piece. |
| `fn download(url: String, path: String) Result[Int, String]` | Downloads a response of any size into a file, and returns its size. An existing file is overwritten. On an error the file is deleted. |
| `fn with_pieces(request: Outgoing, make: fn(Address[Stream]) Result[Void, String]) Outgoing` | Returns the request with a streaming body, which is produced piece by piece, so it can be larger than the memory. `make` works as in `http.stream`: it runs in its own actor, and is blocked while the server reads more slowly (backpressure). On an `Err` or a crash the request is aborted, so the server never takes a partial body for a complete one, and `http.send` returns that `Err`. `timeout` applies to each piece, and then to the response. If the server rejects the body, or responds before it has all of it, `make` is stopped, and its `defer` still runs. If the server redirects the request to another URL that needs the body too, `make` runs once more. |
| `fn with_pieces(request: Outgoing, size: Int, make: fn(Address[Stream]) Result[Void, String]) Outgoing` | The same for a body of known size, in bytes. Some servers require it. If `make` sends more or less than that, the request is aborted. |
| `fn upload(request: Outgoing, path: String) Result[Response, String]` | Uploads a file of any size as the body of a request: `http.Outgoing(method: "PUT", url:) \|> http.upload("film.mp4")`. `timeout` works as in `http.with_pieces`. |
| `fn text(body: String) Response` | Returns a response with a plain string as its body. |
| `fn body(request: Request) Result[Bytes, String]` | Returns the whole body of a request. An `Err` says why it did not arrive, or that it has more than 10 MB. |
| `fn body(request: Request, most: Int) Result[Bytes, String]` | The same with another limit, in bytes. The whole body is held in memory. |
| `fn body_text(request: Request) Result[String, String]` | Returns the body of a request as a string, with at most 10 MB. An `Err` says where it is invalid UTF-8. |
| `fn fold_body[A](request: Request, first: A, f: fn(A, Bytes) Result[A, String]) Result[A, String]` | Folds over a request body piece by piece, so it can be larger than the memory. `f` gets the accumulator, which starts as `first`, and the next piece. An `Err` stops it at once. Pieces are split at arbitrary positions, so a line can span two of them. The total size is unlimited. Waiting for them does not count towards `actors.limit_time`, but after a minute without data it fails with a timeout. |
| `fn save_body(request: Request, path: String, most: Int) Result[Int, String]` | Streams the body of a request into a file, and returns its size. An existing file is overwritten. On an error, or if there are more than `most` bytes, the file is deleted. |
| `fn bytes(body: Bytes, kind: String) Response` | Returns a response with binary data, like a picture. `kind` is its content type: `image/png`. |
| `fn asset(request: Request, files: Map[String, Bytes], path: List[String]) Response` | Serves a static file from a folder in `assets`, or a 404 if it does not exist. `path` is the path relative to the folder, and a subfolder is served as its `index.html`. The content type follows from the file extension. Nothing outside of `files` can be reached. If the client has the file cached already, the response is a 304 without a body. |
| `fn file(request: Request, path: String) Response` | Serves a file from the disk, of any size, or a 404 if it does not exist. The content type follows from the file extension. The file is streamed, so it does not have to fit into memory, and range requests are supported: players can seek in a video that way, and interrupted downloads resume. If the client has the file cached already, the response is a 304 without a body. The path is used as it is, so validate user input first. Segments of `request.path` never lead out of a folder (path traversal): If the file changes while it is sent, the connection is aborted, so the client never gets a mixture of two versions. |
| `fn with_etag(response: Response, request: Request) Response` | Returns the response with an `ETag`, a hash of its body. A client that has it cached sends the tag with its next request, and then the response is only a 304 (Not Modified). The page is still rendered, but not transferred: `http.json(users) \|> http.with_etag(request)`. If the response has an `etag` header already, that one is used. |
| `fn kind_of(name: String) String` | Returns the content type for a file name, by its extension: `text/css; charset=utf-8` for `style.css`. |
| `fn html(page: Html) Response` | Returns a response with an HTML page: `http.html(html"<h1>Hello #{name}</h1>")`. |
| `fn json[A](value: A) Response` | Returns a response with any value, serialized as JSON. |
| `fn status(code: Int) Response` | Returns a response with only a status code and its reason phrase, like `Not Found`, as the body. |
| `fn redirect(to: String) Response` | Redirects the browser to another URL, with the status 303. |
| `fn cookies(request: Request) Map[String, String]` | Returns the cookies of a request, by name. |
| `fn with_cookie(response: Response, cookie: Cookie) Response` | Returns the response with a cookie to set: `http.redirect("/") \|> http.with_cookie(cookie)`. |
| `fn without_cookie(response: Response, name: String) Response` | Returns the response with an instruction to delete a cookie. |
| `fn stream(kind: String, make: fn(Address[Stream])) Response` | Returns a response with a streaming body, which is produced piece by piece, so it can be larger than the memory, and its first part is sent before the last one is known. `make` runs in its own actor, without a time limit, and the body ends when it returns. Resources that it opened, like a file, are closed then. If the client disconnects, `make` is stopped, and its `defer` still runs. If it crashes, the connection is aborted, so the client never takes a partial body for a complete one. |
| `fn stream(kind: String, size: Int, make: fn(Address[Stream])) Response` | The same for a body of known size, in bytes, so the client can show the progress. If `make` sends more or less than that, the connection is aborted. |
| `fn events(make: fn(Address[Stream])) Response` | Returns a response that pushes events to a browser (server-sent events). The browser receives them with `new EventSource("/news")`, which reconnects if the connection breaks. Every event is created with `http.event`. If other actors send the events, `make` passes them the stream, and waits: An actor with a list of streams can `monitor` them, to be notified when a browser disconnects. |
| `fn event(data: String) Bytes` | Returns an event with data, for a `Stream` of `http.events`: `cast Send(http.event("hello")) on out`. |
| `fn event(data: String, name: String) Bytes` | The same with an event name, for `addEventListener(name, ...)` in the browser. |
| `fn event(data: String, name: String, id: String) Bytes` | The same with an `id`. A browser that reconnects sends the last one it received in the header `last-event-id`. For an event without a name, pass `""`. |
| `fn uncompressed(response: Response) Response` | Returns the response, marked to be sent without compression. By default, text, JSON and the like are compressed with gzip from 1 KB on, if the client accepts it. If an attacker can see the size of such responses, and can have the server repeat a string of theirs in them, they can guess other contents letter by letter (BREACH). So use this for responses that contain both a secret and user input: `http.json(found) \|> http.uncompressed`. It sets `cache-control: no-transform`, which proxies respect too. |
| `fn cors(route: fn(Request) Response, rules: Cors) fn(Request) Response` | Returns the route with cross-origin access for pages of other sites (CORS). It also answers the preflight requests with `OPTIONS`, in which browsers ask for permission: CORS only restricts what browsers let a page do. All other clients can send any request, as always. |
| `fn same_origin(route: fn(Request) Response) fn(Request) Response` | Returns the route with protection against cross-site request forgery (CSRF). A browser sends the cookies of a user with every request, whatever page caused it, so another site could act in their name. A request from such a page gets a 403. `GET` and `OPTIONS` are always allowed, so they must not change anything, but a WebSocket is checked. Forms need no CSRF token for this, as browsers send the origin of a request themselves. Clients that are no browsers do not, and are allowed. |
| `fn same_origin(route: fn(Request) Response, trusted: List[String]) fn(Request) Response` | The same, with other origins that are trusted too: `["https://admin.example.com"]`. |
| `fn visitor(request: Request) String` | Returns a key for the client of a request, for rate limiting: its IP address without the port. With IPv6 it is the first half (/64), as every home has all addresses in it. Behind a proxy, apply `http.behind_proxy` first. |
| `fn behind_proxy(route: fn(Request) Response) fn(Request) Response` | Returns the route for use behind a reverse proxy, like Caddy or nginx: `peer` becomes the client of the proxy, from the last entry of `x-forwarded-for`. Only for programs that are not reachable without the proxy, as any other client can forge this header. |
| `fn limit(route: fn(Request) Response, limiter: Address[Limiter], key: fn(Request) String) fn(Request) Response` | Returns the route with rate limiting: `key` returns the key of a request for the limiter. Above the limit, a client gets a 429, which says when to retry: |
| `fn too_many(milliseconds: Int) Response` | Returns a response with the status 429 (Too Many Requests), which tells the client to retry after `milliseconds`. |
| `fn websocket(start: fn(Address[WebSocket]) Address[Receiver]) Response` | Upgrades the connection to a WebSocket, so both sides can send messages at any time. `start` returns the actor that receives them. A browser lets every website connect, cookies included: where that matters, check `origin` in the headers of the request first. |
| `fn connect(url: String, start: fn(Address[WebSocket]) Address[Receiver]) Result[Address[WebSocket], String]` | Opens a WebSocket connection as a client, to a URL like `wss://example.com/chat`. `start` returns the actor that receives the messages, and it is running when this function returns: |
| `fn connect_with(request: Outgoing, start: fn(Address[WebSocket]) Address[Receiver]) Result[Address[WebSocket], String]` | The same with headers or another `timeout`, which applies until the connection is established. All other fields of the request are ignored: `http.Outgoing(url:, headers: [("authorization", token)])`. |
| `fn serve(port: Int, route: fn(Request) Response)` | Runs an HTTP server on a port, for as long as the program runs. |
| `fn serve(port: Int, route: fn(Request) Response, certificate: Certificate)` | The same over TLS, for `https://` and `wss://`: |
| `fn limit_connections(all: Int, from_one: Int)` | Sets the maximum number of open incoming connections of this program: in total, and per client IP address. Above it a client gets a 503, or is disconnected with TLS. The default follows from the limits of the system for open files and memory, and is a quarter of that for one address that is not in a private network. Behind a proxy all connections come from its address, so there the second limit has to be as high as the first. |

### ids

UUIDs: identifiers with 128 bits that can be made anywhere without asking anybody, as RFC 9562 defines them.

```eciton
order = Order(id: ids.v7(), item: "tea")
strings.length(order.id.value)      # => 36
```

Use `ids.v7` for keys in a database: it begins with the time, so new rows stand next to each other, and an index stays
fast. Use `ids.v4` if nobody may learn from an identifier when it was made. An identifier is no secret: for links and sessions
take `crypto.token`.

```etn
pub newtype Uuid = String
```

A UUID, as its usual text with small letters: `f47ac10b-58cc-4372-a567-0e02b2c3d479`. Create one with `ids.v4`, `ids.v7` or
`ids.parse`. In JSON and in a database it is a string. `validations.json` checks its form, and `json.read` does not.

| Function | What it does |
| --- | --- |
| `fn v4() Uuid` | Returns a random UUID (version 4). |
| `fn v7() Uuid` | Returns a UUID that begins with the current time in milliseconds, and is random otherwise (version 7). They sort by the time when they were made, but those of the same millisecond have no order. |
| `fn parse(text: String) Option[Uuid]` | Parses a UUID of any version, in small or capital letters. Returns `None` if `text` is something else. |
| `fn moment(id: Uuid) Option[Int]` | Returns the moment that a UUID of version 7 begins with, or `None` for all others. |
| `fn to_bytes(id: Uuid) Bytes` | Returns the 16 bytes of a UUID, for binary formats. |
| `fn from_bytes(data: Bytes) Option[Uuid]` | Creates a UUID from its 16 bytes, or returns `None` if there are more or fewer. |

### io

Standard input and output.

| Function | What it does |
| --- | --- |
| `fn print[A](values: A)` | Writes its arguments on one line, with spaces between them. It takes any number of values, of any types, which only this function can. A function of your own takes a list or a tuple. |
| `fn write(text: String)` | Writes a string without a line break, for example for a prompt. |
| `fn read_line() Option[String]` | Reads the next line from standard input. Returns `None` at the end of the input. |
| `fn read_all() String` | Reads standard input until its end: `eciton run count.etn < words.txt`. |
| `fn inspect[A](value: A) A`<br>`fn inspect[A](value: A, label: String) A` | Prints a value for debugging, in the syntax of the language with the names of its fields, and returns it unchanged. So it can be used in the middle of a pipeline. `label` is printed in front. |

### jobs

A persistent job queue for background work: jobs are stored in a database until they are done, also if the
program ends in between.

```eciton
emails: Queue[Email] = jobs.queue(db, "emails")?
jobs.add(emails, Email(to: "ada@example.com", text: "Welcome"))?
```

A `Worker` runs them, as a child of a supervisor:

```eciton
supervisor App(work: Work) do
  restart one
  child jobs.Worker(work, 4)
end
```

A job that returns an `Err` or crashes is retried with exponential backoff: after a second, two, four and so on, at
most an hour. After 10 attempts it counts as failed, and `jobs.failed` returns it. If the whole
program ends in the middle of a job, the job runs again half a minute later. So a job can
run twice (at-least-once delivery), and has to be idempotent.

With the pool of the package `pg` instead of `db`, the same jobs are stored in Postgres, and
workers on several machines share them.

```etn
pub protocol Statements do
  on Run(sql: String) Result[Int, String]
  on Run[A](sql: String, values: A) Result[Int, String]
  on First[A](sql: String) Result[Option[A], String]
  on First[A, B](sql: String, values: B) Result[Option[A], String]
  on Query[A, B](sql: String, values: B) Result[List[A], String]
end
```

A database that can store jobs: one of `sqlite`, a pool of the package `pg`, and the transactions of
both.

```etn
pub struct Queue[A] do
  db: Address[Statements]
  name: String
  is_postgres: Bool
end
```

A queue of jobs, each of type `A`.

```etn
pub struct Failed[A] do
  id: Int
  job: A
  error: String
end
```

A job that failed after all attempts, with the last error.

```etn
pub struct Work do
  db: Address[Statements]
  name: String
  is_postgres: Bool
  run: fn(String) Result[Void, String]
end
```

The configuration of a `Worker`: which jobs it runs, and how. `jobs.work` creates it.

```etn
pub actor Worker(work: Work, at_once: Int)
  on Running Int
```

Runs the jobs of a queue, at most `at_once` concurrently and each in its own actor. Several
workers, also in other programs, can share a queue, and each job goes to one of them. A job that this program adds
starts at once, and for those of others a worker polls four times a second. On a graceful shutdown it starts
no more jobs and finishes the running ones.
- `Running`: Returns the number of running jobs.

| Function | What it does |
| --- | --- |
| `fn queue[A](db: Address[Statements], name: String) Result[Queue[A], String]` | Returns the queue with this name in a database. It is created if it does not exist. |
| `fn within[A](queue: Queue[A], tx: Address[Statements]) Queue[A]` | Returns the queue as part of a transaction: `jobs.within(emails, tx)`. A job that is added to it only exists if the transaction is committed. |
| `fn add[A](queue: Queue[A], job: A) Result[Void, String]` | Adds a job to run as soon as possible. |
| `fn add_in[A](queue: Queue[A], job: A, milliseconds: Int) Result[Void, String]` | Adds a job to run after a delay in milliseconds. |
| `fn add_at[A](queue: Queue[A], job: A, moment: Int) Result[Void, String]` | Adds a job to run at a point in time, as returned by `time.now()` and `time.moment`. |
| `fn repeat[A](queue: Queue[A], name: String, every: Int, job: A) Result[Void, String]` | Schedules a recurring job, with an interval in milliseconds. `name` identifies it, so it exists only once however often the program starts, and on however many machines. Runs that were missed in the meantime are made up for by a single one. |
| `fn schedule[A](queue: Queue[A], name: String, schedule: Schedule, zone: Zone, job: A) Result[Void, String]` | Schedules a recurring job at the times of a cron expression, in the local time of a zone. `name` identifies it, as for `repeat`. The times are stored in the database, so the next run is not forgotten when the program ends: one that was missed in the meantime runs at the next start, and several are made up for by a single one. |
| `fn stop_repeating[A](queue: Queue[A], name: String) Result[Void, String]` | Removes a recurring job that `repeat` or `schedule` added. |
| `fn length[A](queue: Queue[A]) Result[Int, String]` | Returns the number of jobs that are waiting or running. |
| `fn failed[A](queue: Queue[A]) Result[List[Failed[A]], String]` | Returns the failed jobs, the latest first, and at most 1,000. |
| `fn retry[A](queue: Queue[A], id: Int) Result[Void, String]` | Retries a failed job, with all its attempts again. |
| `fn drop[A](queue: Queue[A], id: Int) Result[Void, String]` | Deletes a failed job. |
| `fn work[A](queue: Queue[A], run: fn(A) Result[Void, String]) Work` | Creates the configuration of a `Worker`: the queue, and the function that runs a job. |

### json

Encoding and decoding of JSON. Parsing returns a `Json`, and any value can be serialized. `Bytes` are encoded
as Base64 strings.

```etn
pub type Json =
  | Null
  | Flag(value: Bool)
  | Whole(value: Int)
  | Number(value: Float)
  | Text(value: String)
  | Array(items: List[Json])
  | Object(fields: Map[String, Json])
```

A JSON or YAML value.

```etn
pub annotation Name(value: String)
```

Sets the name of a field or a variant in JSON, if it differs.

| Function | What it does |
| --- | --- |
| `fn read[A](text: String) Result[A, String]` | Decodes JSON directly into a type, which has to be known from the context: `user: Result[User, String] = json.read(text)`. Unknown fields are ignored. A missing field gets its default value, or None if it is an Option. For a field that is an `Option[Option[A]]`, `null` is `Some(None)`, so it differs from a missing one. The error says where the JSON does not match the type. |
| `fn parse(text: String) Result[Json, String]` | Parses JSON into a `Json`. The error says where the syntax is invalid. |
| `fn from[A](value: A) Json` | Converts any value to `Json`: a struct becomes an Object, a list an Array, and None is Null. A field that is an `Option[Option[A]]` is left out if it is None. |
| `fn write[A](value: A) String` | Serializes any value as JSON, on one line. None is `null`, except for a field that is an `Option[Option[A]]`: there it is left out, and `Some(None)` is `null`. |
| `fn pretty[A](value: A) String` | Serializes any value as JSON, indented on several lines for people to read. |
| `fn get(value: Json, key: String) Option[Json]` | Returns the value of the field `key` of an Object, or `None`. |
| `fn at(value: Json, position: Int) Option[Json]` | Returns the item at the index `position` of an Array, or `None`. |
| `fn is_null(value: Json) Bool` | Returns `true` if `value` is Null. |
| `fn as_string(value: Json) Option[String]` | Returns the string, or `None` if `value` is something else. |
| `fn as_int(value: Json) Option[Int]` | Returns the integer, or `None` if `value` is something else. |
| `fn as_float(value: Json) Option[Float]` | Returns the number as a `Float`, or `None` if `value` is something else. Integers are converted. |
| `fn as_bool(value: Json) Option[Bool]` | Returns the boolean, or `None` if `value` is something else. |
| `fn as_list(value: Json) Option[List[Json]]` | Returns the items of an Array, or `None` if `value` is something else. |
| `fn as_map(value: Json) Option[Map[String, Json]]` | Returns the fields of an Object, or `None` if `value` is something else. |

### jwt

JSON Web Tokens: signed claims, as identity providers and many APIs use them. Everybody can read the claims of a token,
and nobody can change them without the key.

```eciton
struct Claims do
  sub: String
  exp: Int
end
token = jwt.sign(Claims(sub: "ada", exp: now + 3600), Hs256(key))
claims: Result[Claims, String] = jwt.verify(results.unwrap(token), [Hs256(key)])
```

For the log-in of a web page, use the module `sessions`: a session can be ended at once, and a token is valid until it
expires.

```etn
pub type SigningKey =
  | Hs256(secret: Bytes)
  | Rs256(pem: String)
  | Es256(pem: String)
```

How a token is signed, and the key for that. `Hs256` has one secret for both sides, of at least 32 bytes. The others
have a key pair in the PEM format: `sign` takes the private key and `verify` the public one.
- `Rs256`: RSA with SHA-256, the most common one.
- `Es256`: ECDSA with the curve P-256, as Apple uses it.

| Function | What it does |
| --- | --- |
| `fn sign[A](claims: A, key: SigningKey) Result[String, String]` | Signs the claims, which can be any value that `json.write` takes. `exp` is when the token expires, in seconds since 1970: without it, the token is valid forever. |
| `fn sign[A](claims: A, key: SigningKey, id: String) Result[String, String]` | The same with the name of the key in the header, `kid`, by which the other side finds the key. |
| `fn verify[A](token: String, keys: List[SigningKey]) Result[A, String]` | Checks the signature and the time of a token, and decodes its claims. It has to be signed with one of the keys, in the way that belongs to the key: what the token says about that alone is never trusted. `exp` and `nbf` are checked, with a minute of tolerance. What `iss` and `aud` have to be only the program knows, so compare them afterwards. |
| `fn key_id(token: String) Option[String]` | Returns the name of the key in the header of a token, `kid`, to find the key for `verify`. Nothing is checked yet. |
| `fn read_keys(text: String) Result[Map[String, SigningKey], String]` | Reads the public keys of a provider, by their name: a *JSON Web SigningKey Set*, as found under an address like `https://www.googleapis.com/oauth2/v3/certs`. Keys of other kinds are left out. Providers change them, so if a name is missing, fetch the keys again. |

### kv

A persistent key-value store, for data that needs no tables of its own: settings,
sessions, carts, counters. It is stored in a database of `sqlite`, next to the other tables.

```eciton
db = sqlite.open("app.db")?
carts: Store[(String, Int), Cart] = kv.store(db, "carts")?
kv.put(carts, ("ada", 1), cart)?
kv.get(carts, ("ada", 1))?          # Some(...)
kv.list(carts, "ada")?              # all carts of ada, in the order of their keys
```

A key is a string, an integer, a Bool, Bytes, or a tuple of them. Keys are ordered element by
element, as with `<`. A value is anything that can be serialized as JSON. If its type gets another
field later, the old values can still be read, as long as that field has a default value or is
an Option.

```etn
pub struct Store[K, V] do
  db: Address[Database]
  name: String
end
```

A store with keys of type `K` and values of type `V`.

```etn
pub struct Change[K, V] do
  key: K
  value: Option[V]
end
```

A change that `watch` reports: the current value of a key, or `None` if it was removed or has expired.

```etn
pub actor Watch(db: Address[Database], owner: Address, run: fn())
  on Close
```

A subscription, as returned by `watch`.
- `Close`: Cancels the subscription.

| Function | What it does |
| --- | --- |
| `fn store[K, V](db: Address[Database], name: String) Result[Store[K, V], String]` | Returns the store with this name in a database. Programs that use the same name share the values. |
| `fn within[K, V](store: Store[K, V], tx: Address[Database]) Store[K, V]` | Returns the store as part of a transaction: `kv.within(carts, tx)`. Changes through it are only kept if the transaction is committed. |
| `fn get[K, V](store: Store[K, V], key: K) Result[Option[V], String]` | Returns the value for `key`, or `None` if the key does not exist. |
| `fn has_key[K, V](store: Store[K, V], key: K) Result[Bool, String]` | Returns `true` if `key` exists. |
| `fn put[K, V](store: Store[K, V], key: K, value: V) Result[Void, String]` | Stores a value under `key`, and replaces an existing one. It does not expire. |
| `fn put_for[K, V](store: Store[K, V], key: K, value: V, milliseconds: Int) Result[Void, String]` | Stores a value that expires after some milliseconds, like a session. |
| `fn remove[K, V](store: Store[K, V], key: K) Result[Void, String]` | Removes `key` and its value, if it exists. |
| `fn update[K, V](store: Store[K, V], key: K, change: fn(Option[V]) V) Result[V, String]` | Updates the value for `key` atomically, and returns the new one. No other actor can change it between reading and writing: `kv.update(visits, page, n -> options.unwrap_or(n, 0) + 1)`. The expiry of the value does not change. |
| `fn update_for[K, V](store: Store[K, V], key: K, milliseconds: Int, change: fn(Option[V]) V) Result[V, String]` | The same, and a value that did not exist yet expires after some milliseconds. So this counts events in a time window: `kv.update_for(tries, name, 60_000, n -> options.unwrap_or(n, 0) + 1)`. |
| `fn list[K, V](store: Store[K, V]) Result[List[(K, V)], String]` | Returns all keys with their values, sorted by key. |
| `fn list[K, V, P](store: Store[K, V], prefix: P) Result[List[(K, V)], String]` | Returns the entries whose keys start with a prefix: `kv.list(carts, "ada")` for keys like `("ada", 1)`. |
| `fn page[K, V](store: Store[K, V], after: Option[K], limit: Int) Result[List[(K, V)], String]` | Returns the next page: at most `limit` entries after the key `after`, or the first ones with `None`. For stores that are too large for one list. |
| `fn watch[K, V](store: Store[K, V], tell: fn(Change[K, V])) Result[Address[Watch], String]` | Calls `tell` for every change in a store, until the calling actor ends, or the returned address gets a `Close`. `tell` usually sends a message, of a type that the receiver chooses: - It reports changes that this program makes through the same open database, also with its own SQL. Changes by other programs to the file are not reported. - Changes in a transaction are reported when it is committed, and never if it is rolled back. - Each key is reported with its current value. If a key changes several times before a slow watcher reads it, it is reported only once, with the last value, so nothing piles up. The order is that of the last changes. - When a value expires, it is reported as `None` at that time. |
| `fn watch[K, V, P](store: Store[K, V], prefix: P, tell: fn(Change[K, V])) Result[Address[Watch], String]` | The same for one key, or for all keys with this prefix: `kv.watch(carts, "ada", tell)` for keys like `("ada", 1)`. |
| `fn length[K, V](store: Store[K, V]) Result[Int, String]` | Returns the number of values. |

### lists

Lists: ordered, immutable collections. Every function that changes a list returns a new one.

| Function | What it does |
| --- | --- |
| `fn length[A](list: List[A]) Int` | Returns the number of items in `list`, in constant time. |
| `fn is_empty[A](list: List[A]) Bool` | Returns `true` if `list` has no items. |
| `fn get[A](list: List[A], position: Int) Option[A]` | Returns the item at the index `position`, or `None` if it is out of bounds. Takes constant time. |
| `fn first[A](list: List[A]) Option[A]` | Returns the first item, or `None` if `list` is empty. |
| `fn last[A](list: List[A]) Option[A]` | Returns the last item, or `None` if `list` is empty. |
| `fn contains[A](list: List[A], item: A) Bool` | Returns `true` if `item` is in `list`. Takes linear time. |
| `fn append[A](list: List[A], item: A) List[A]` | Returns `list` with `item` added at the end. |
| `fn put[A](list: List[A], position: Int, item: A) List[A]` | Returns `list` with the item at the index `position` replaced. An index out of bounds is a crash, as with `list[9]`. It takes constant time if `list` is uniquely referenced, and else copies it. |
| `fn insert[A](list: List[A], position: Int, item: A) List[A]` | Returns `list` with `item` inserted before the index `position`. Indices out of bounds are clamped. |
| `fn remove[A](list: List[A], position: Int) List[A]` | Returns `list` without the item at the index `position`. If it is out of bounds, nothing is removed. |
| `fn repeat[A](item: A, times: Int) List[A]` | Returns a list with `item` as often as `times` says. |
| `fn reverse[A](list: List[A]) List[A]` | Returns the items of `list` in reverse order. |
| `fn join[A](list: List[A], separator: String) String` | Joins the items into one string, with `separator` between them. |
| `fn sum[A: Num](list: List[A]) A` | Returns the sum of all items. |
| `fn sort[A: Ord](list: List[A]) List[A]` | Sorts `list` in ascending order. The sort is stable: equal items keep their order. A `Float` that is not a number, like the root of -1, comes last. |
| `fn sort_by[A, B: Ord](list: List[A], f: fn(A) B) List[A]` | Sorts `list` in ascending order by the key that `f` returns for each item. The sort is stable. |
| `fn binary_search[A: Ord](list: List[A], item: A) Result[Int, Int]` | Searches a sorted list in logarithmic time. Returns `Ok` with the index of `item`, or `Err` with the index where it would have to be inserted. Of equal items it finds the first. |
| `fn binary_search_by[A, B: Ord](list: List[A], key: B, f: fn(A) B) Result[Int, Int]` | The same for a list that is sorted by the key that `f` returns for each item. |
| `fn insert_sorted[A: Ord](list: List[A], item: A) List[A]` | Inserts `item` into a sorted list, so that it stays sorted. To add many items, append them all and sort once. |
| `fn map[A, B](list: List[A], f: fn(A) B) List[B]` | Applies a function to every item. |
| `fn filter[A](list: List[A], f: fn(A) Bool) List[A]` | Returns the items for which `f` returns `true`. |
| `fn filter_map[A, B](list: List[A], f: fn(A) Option[B]) List[B]` | Applies `f` to every item, and keeps the values that it returns in `Some`. |
| `fn flat_map[A, B](list: List[A], f: fn(A) List[B]) List[B]` | Applies `f`, which returns a list, to every item, and concatenates the results. |
| `fn flatten[A](parts: List[List[A]]) List[A]` | Concatenates a list of lists into one list. |
| `fn partition[A](list: List[A], f: fn(A) Bool) (List[A], List[A])` | Splits `list` into the items for which `f` returns `true`, and all others. |
| `fn group_by[A, B](list: List[A], f: fn(A) B) Map[B, List[A]]` | Groups the items by the key that `f` returns for each. Both the groups and the items in them keep the order of `list`. |
| `fn unique[A](list: List[A]) List[A]` | Removes duplicates. The first occurrence of each item stays, in the order of `list`. |
| `fn unique_by[A, B](list: List[A], f: fn(A) B) List[A]` | Removes items with the same key, which `f` returns for each. The first one of each key stays. |
| `fn frequencies[A](list: List[A]) Map[A, Int]` | Counts how often each item occurs, in the order of their first occurrence. |
| `fn index_by[A, B](list: List[A], f: fn(A) B) Map[B, A]` | Creates a map from the key that `f` returns for each item to the item. If several have the same key, the last one wins. `lists.group_by` keeps them all. |
| `fn find[A](list: List[A], f: fn(A) Bool) Option[A]` | Returns the first item for which `f` returns `true`, or `None` if there is none. |
| `fn find_index[A](list: List[A], f: fn(A) Bool) Option[Int]` | Returns the index of the first item for which `f` returns `true`, or `None` if there is none. |
| `fn any[A](list: List[A], f: fn(A) Bool) Bool` | Returns `true` if `f` returns `true` for at least one item. It stops at the first one. |
| `fn all[A](list: List[A], f: fn(A) Bool) Bool` | Returns `true` if `f` returns `true` for every item, and also if `list` is empty. |
| `fn count[A](list: List[A], f: fn(A) Bool) Int` | Returns the number of items for which `f` returns `true`. |
| `fn max[A: Ord](list: List[A]) Option[A]` | Returns the largest item, or `None` if `list` is empty. Of equal items it is the first. |
| `fn min[A: Ord](list: List[A]) Option[A]` | Returns the smallest item, or `None` if `list` is empty. Of equal items it is the first. |
| `fn max_by[A, B: Ord](list: List[A], f: fn(A) B) Option[A]` | Returns the item with the largest key returned by `f`, or `None` if `list` is empty. Of equal keys the first wins. |
| `fn min_by[A, B: Ord](list: List[A], f: fn(A) B) Option[A]` | Returns the item with the smallest key returned by `f`, or `None` if `list` is empty. Of equal keys the first wins. |
| `fn slice[A](list: List[A], from: Int, to: Int) List[A]` | Returns the slice from the index `from` up to `to`, exclusive. Indices out of bounds are clamped. The slice shares the items with `list`, so nothing is copied. |
| `fn take[A](list: List[A], count: Int) List[A]` | Returns the first `count` items, or all if there are fewer. |
| `fn drop[A](list: List[A], count: Int) List[A]` | Returns `list` without its first `count` items. |
| `fn take_while[A](list: List[A], f: fn(A) Bool) List[A]` | Returns the items before the first one for which `f` returns `false`. |
| `fn drop_while[A](list: List[A], f: fn(A) Bool) List[A]` | Returns the items from the first one on for which `f` returns `false`. |
| `fn chunk[A](list: List[A], size: Int) List[List[A]]` | Splits `list` into chunks of `size` items. The last one can have fewer. |
| `fn window[A](list: List[A], size: Int) List[List[A]]` | Returns all runs of `size` neighbours, each starting one item after the last (a sliding window). It is empty if `list` is shorter than that. The windows share the items with `list`. |
| `fn reduce[A, B](list: List[A], first: B, f: fn(B, A) B) B` | Reduces `list` to one value: calls `f` with the accumulator, which starts as `first`, and each item. |
| `fn scan[A, B](list: List[A], first: B, f: fn(B, A) B) List[B]` | Like `reduce`, but returns the accumulator after each item, for example for running totals. |
| `fn for_each[A](list: List[A], f: fn(A))` | Calls `f` for every item, for its side effects. |
| `fn enumerate[A](list: List[A]) List[(Int, A)]` | Returns a list of tuples, each with the index of an item and the item. |
| `fn zip[A, B](list: List[A], other: List[B]) List[(A, B)]` | Returns a list of tuples with the items at the same index in both lists. It is as long as the shorter list. |
| `fn unzip[A, B](pairs: List[(A, B)]) (List[A], List[B])` | Splits a list of pairs into two lists, the inverse of `lists.zip`. |

### locales

Dates, numbers and money as people in a country write them. There is English, and the languages of Southeast Asia. A
program keeps moments as timestamps and amounts as `Decimal`, and only turns them into text where somebody reads them.

```etn
pub struct Locale do
  tag: String
end
```

A language and a country, like `id-ID`. `locales.get` returns one.

```etn
pub type Style = Full | Long | Medium | Short
```

How much of a date is written: `Tuesday, December 29, 2026`, `December 29, 2026`, `Dec 29, 2026` or `12/29/26`.

| Function | What it does |
| --- | --- |
| `fn get(tag: String) Result[Locale, String]` | Finds a locale by its tag. A language alone is enough, and `_` works as well as `-`, as in the variable `LANG`. English of a country that is not here is written like in Britain, as most countries do. The tags are `en-US`, `en-GB`, `en-SG`, `en-PH`, `id-ID`, `ms-MY`, `ms-BN`, `fil-PH`, `th-TH`, `vi-VN`, `km-KH`, `lo-LA`, `my-MM` and `pt-TL`. |
| `fn all() List[Locale]` | Returns all locales. |
| `fn choose(wanted: String, offered: List[Locale]) Locale` | Chooses the locale that somebody prefers, out of those that a program offers. `wanted` is what a browser sends in the header `accept-language`. If nothing fits, it is the first one. |
| `fn date(locale: Locale, moment: Int, zone: Zone, style: Style) String` | Writes the date of a timestamp in a time zone. In Thailand the years are those of the Buddhist calendar. |
| `fn time_of_day(locale: Locale, moment: Int, zone: Zone) String` | Writes the time of day of a timestamp in a time zone, without seconds. |
| `fn date_time(locale: Locale, moment: Int, zone: Zone, style: Style) String` | Writes the date and the time of day. |
| `fn months(locale: Locale) List[String]` | Returns the names of the months, beginning with January. |
| `fn short_months(locale: Locale) List[String]` | Returns the short names of the months. Some languages write them with a point. |
| `fn weekdays(locale: Locale) List[String]` | Returns the names of the days of the week, beginning with Monday, as `time.weekday` counts them. |
| `fn number[A: Num](locale: Locale, n: A) String` | Writes a number, with at most three decimals. |
| `fn number[A: Num](locale: Locale, n: A, decimals: Int) String` | The same with exactly so many decimals. It is rounded like `math.round`. |
| `fn percent(locale: Locale, share: Float) String` | Writes a share of one as a percentage, without decimals. |
| `fn money[A: Num](locale: Locale, amount: A, currency: String) String` | Writes an amount of money. The currency is a code like `IDR`, and says how many decimals there are. The space that belongs between some symbols and the number is a non-breaking one, `\u{a0}`, so a line never ends there. |
| `fn relative(locale: Locale, moment: Int, now: Int) String` | Says how far a moment is away from another one, which is mostly `time.now()`: in seconds, minutes, hours, days, weeks, months or years, and only in full ones. |

### log

Structured logging, for people and for other programs.

```eciton
log.info("link added", {"code": code})
log.warn("slow answer", SlowAnswer(url:, took: 1_200))
```

Logs go to standard error, as text or, with `LOG_FORMAT=json`, as one line of JSON for each
message. `LOG_LEVEL` sets the minimum level: `debug`, `info` (the default), `warn` or
`error`. With `OTEL_EXPORTER_OTLP_ENDPOINT` everything is also exported to an OpenTelemetry
collector at that address.

Keep the message constant, and pass everything variable as values.
So a program can count and search the messages. The values are a map, or a struct if they have different
types.

| Function | What it does |
| --- | --- |
| `fn debug(message: String)`<br>`fn debug[A](message: String, values: A)` | Logs details for debugging. They are only visible with `LOG_LEVEL=debug`. |
| `fn info(message: String)`<br>`fn info[A](message: String, values: A)` | Logs an expected event. |
| `fn warn(message: String)`<br>`fn warn[A](message: String, values: A)` | Logs something unusual that does not stop the program. |
| `fn error(message: String)`<br>`fn error[A](message: String, values: A)` | Logs a failure that somebody should look at. |

### mail

Sends mail over SMTP, through the mail server of any provider.

```eciton
fn welcome(name: String, email: String) Mail do
  mail.Mail(
    from: "Tea shop <shop@example.com>",
    to: ["#{name} <#{email}>"],
    subject: "Welcome, #{name}",
    text: "Hello #{name}, good to have you here.",
    html: Some(html"<p>Hello <b>#{name}</b>, good to have you here.</p>"),
  )
end

fn main() do
  through = results.unwrap(mail.from_url("smtp://shop:secret@mail.example.com"))
  match mail.send(welcome("Ada", "ada@example.com"), through) do
    Ok(_) -> io.print("sent")
    Err(problem) -> io.print(problem)
  end
end
```

- Nothing is sent without TLS, and the certificate of the server is verified. Only a server on the same computer may
  go without.
- A line break in a name or a subject becomes a space, which prevents header injection.
- Sending takes a moment and can fail, so do it in a background job, with the module `jobs`.

```etn
pub struct Mail do
  from: String
  to: List[String]
  subject: String
  text: String = ""
  html: Option[Html] = None
  attachments: List[Attachment] = []
  cc: List[String] = []
  bcc: List[String] = []
  reply_to: List[String] = []
  headers: List[(String, String)] = []
end
```

A mail. An address is `ada@example.com`, or `Ada Lovelace <ada@example.com>` with a display name. Recipients in
`bcc` are hidden from all others. With both `text` and `html`, the mail program of the reader picks one.

```etn
pub struct Attachment do
  name: String
  data: Bytes
  kind: Option[String] = None
end
```

A file attached to a mail. Without a `kind`, like `application/pdf`, the content type follows from its name.

```etn
pub struct MailServer do
  host: String
  port: Int = 587
  user: String = ""
  password: String = ""
  security: Security = StartTls
  certificates: Option[String] = None
  timeout: Int = 60000
end
```

The configuration of a mail server, created with `mail.from_url`. `timeout` is in milliseconds, for each reply, and
`certificates` is a file with certificate authorities to trust instead of the usual ones.

```etn
pub type Security = StartTls | Tls | Unprotected
```

The encryption of the connection. `StartTls` starts unencrypted and upgrades to TLS first, mostly at port 587. `Tls`
encrypts from the start, at port 465. With `Unprotected`, anybody on the network can read the mails and the password.

```etn
pub type Unsent =
  | Refused(reason: String)
  | NotNow(reason: String)
```

Why a mail was not sent. `Refused` is permanent, for example because there is no such address, so do not retry.
`NotNow` is temporary, so a retry can succeed.

| Function | What it does |
| --- | --- |
| `fn from_url(url: String) Result[MailServer, String]` | Parses the URL of a mail server: `smtp://user:password@mail.example.com:587`, or with `smtps://` for TLS from the start. Special characters in the password are URL-encoded, as `urls.encode` does it. With `smtp://localhost` there is no TLS, as for a server that only displays mails during development. |
| `fn send(mail: Mail, through: MailServer) Result[Void, Unsent]` | Sends a mail. `Ok` means that the server has accepted it and is responsible for the delivery. If it refuses one of the recipients, nobody gets the mail. |
| `fn to_bytes(mail: Mail) Result[Bytes, String]` | Encodes a mail as it is sent to the server, for example for an `.eml` file. Recipients in `bcc` are left out. |

### maps

Maps: immutable collections of key-value pairs, as hash tables that keep insertion order. `put` returns a new map.

| Function | What it does |
| --- | --- |
| `fn from[K, V](pairs: List[(K, V)]) Map[K, V]` | Creates a map from a list of key-value pairs. |
| `fn length[K, V](map: Map[K, V]) Int` | Returns the number of entries, in constant time. |
| `fn is_empty[K, V](map: Map[K, V]) Bool` | Returns `true` if `map` has no entries. |
| `fn get[K, V](map: Map[K, V], key: K) Option[V]` | Returns the value for `key`, or `None` if the key does not exist. Takes constant time. |
| `fn put[K, V](map: Map[K, V], key: K, value: V) Map[K, V]` | Returns `map` with `value` stored under `key`. An existing value is replaced. |
| `fn update[K, V](map: Map[K, V], key: K, first: V, f: fn(V) V) Map[K, V]` | Returns `map` with the value for `key` replaced by the result of `f`, which gets the current value. If the key does not exist, `first` is stored. |
| `fn remove[K, V](map: Map[K, V], key: K) Map[K, V]` | Returns `map` without `key`. |
| `fn has_key[K, V](map: Map[K, V], key: K) Bool` | Returns `true` if `key` exists in `map`. Takes constant time. |
| `fn keys[K, V](map: Map[K, V]) List[K]` | Returns all keys, in insertion order. |
| `fn values[K, V](map: Map[K, V]) List[V]` | Returns all values, in insertion order. |
| `fn entries[K, V](map: Map[K, V]) List[(K, V)]` | Returns all entries as key-value tuples, in insertion order. `maps.from` is the inverse. |
| `fn merge[K, V](map: Map[K, V], other: Map[K, V]) Map[K, V]` | Merges two maps. If a key is in both, the value of `other` wins. |
| `fn merge[K, V](map: Map[K, V], other: Map[K, V], f: fn(V, V) V) Map[K, V]` | Merges two maps. If a key is in both, `f` gets the value of `map` and that of `other`, and returns the one to store. |
| `fn map_values[K, V, W](map: Map[K, V], f: fn(V) W) Map[K, W]` | Applies `f` to every value. The keys stay the same. |
| `fn filter[K, V](map: Map[K, V], f: fn(K, V) Bool) Map[K, V]` | Returns the entries for which `f` returns `true`. It is called with the key and the value. |

### math

Mathematical functions: conversion, rounding, comparison, powers and logarithms, trigonometry, and the bits of
integers.

```eciton
area = math.PI * math.pow(2.5, 2)
math.format(area, 2)  # => "19.63"
```

Arithmetic that is not defined, like `math.sqrt(-1.0)`, gives `nan`, and what is too large for a `Float` gives `inf`. For `Int` and
`Decimal` both do not exist, and there it is a crash.

| Function | What it does |
| --- | --- |
| `PI` | The ratio of the circumference of a circle to its diameter. |
| `E` | The base of the natural logarithm. |
| `fn to_float[A: Num](number: A) Float` | Converts a number to a `Float`. |
| `fn to_int[A: Num](number: A) Int` | Converts a number to an `Int`, and truncates the fractional part. |
| `fn round[A: Num](number: A) Int` | Rounds to the nearest integer. Halves are rounded up. |
| `fn round[A: Num](number: A, decimals: Int) A` | Rounds to so many decimals, from 0 to 1000. Halves are rounded up. A `Float` is rounded by the digits that `io.print` shows, and for display `math.format` is better, as it keeps the zeros at the end. |
| `fn floor[A: Num](number: A) Int` | Rounds down to an integer. |
| `fn ceil[A: Num](number: A) Int` | Rounds up to an integer. |
| `fn sqrt(number: Float) Float` | Returns the square root. |
| `fn abs[A: Num](number: A) A` | Returns the absolute value. |
| `fn min[A: Ord](a: A, b: A) A` | Returns the smaller of two values. |
| `fn max[A: Ord](a: A, b: A) A` | Returns the larger of two values. |
| `fn clamp[A: Ord](number: A, low: A, high: A) A` | Limits a number to the range from `low` to `high`, inclusive. |
| `fn mod[A: Num + Ord](number: A, by: A) A` | Returns the modulus, which has the sign of `by`. So it stays in the range from 0 to `by`, also for a negative `number`, unlike the remainder `number % by`. |
| `fn pow[A: Num](number: A, exponent: A) A` | Raises a number to a power. An `Int` or a `Decimal` takes an integer as exponent and the result is exact. A `Float` takes any exponent. The result of a `Decimal` has at most 10,000 digits. |
| `fn exp(number: Float) Float` | Returns `E` raised to the power of `number`, the inverse of `math.log`. |
| `fn log(number: Float) Float` | Returns the natural logarithm. |
| `fn log2(number: Float) Float` | Returns the logarithm to base 2. |
| `fn log10(number: Float) Float` | Returns the logarithm to base 10. |
| `fn sin(angle: Float) Float` | Returns the sine of an angle in radians. |
| `fn cos(angle: Float) Float` | Returns the cosine of an angle in radians. |
| `fn tan(angle: Float) Float` | Returns the tangent of an angle in radians. |
| `fn asin(number: Float) Float` | Returns the angle in radians with this sine, from `-PI / 2` to `PI / 2`. |
| `fn acos(number: Float) Float` | Returns the angle in radians with this cosine, from 0 to `PI`. |
| `fn atan(number: Float) Float` | Returns the angle in radians with this tangent, from `-PI / 2` to `PI / 2`. |
| `fn atan2(y: Float, x: Float) Float` | Returns the angle in radians from the x-axis to the point `(x, y)`, from `-PI` to `PI`. Note the order: `y` comes first, as in other languages. |
| `fn is_nan(number: Float) Bool` | Returns `true` if a number is `nan`, which is not equal to anything, not even to itself. |
| `fn format[A: Num](number: A, decimals: Int) String` | Formats a number with exactly so many decimals, from 0 to 1000. It is rounded like `math.round`. |
| `fn format[A: Num](number: A, decimals: Int, group: String, point: String) String` | The same with `group` between groups of three digits, and `point` before the decimals. |
| `fn to_base(number: Int, base: Int) String` | Writes an integer in another base, from 2 to 36, with small letters. `strings.parse_int(text, base)` is the inverse. |
| `fn bit_and[A: Num](a: A, b: A) A` | Returns the bits that are 1 in both integers. |
| `fn bit_or[A: Num](a: A, b: A) A` | Returns the bits that are 1 in at least one of two integers. |
| `fn bit_xor[A: Num](a: A, b: A) A` | Returns the bits that are 1 in exactly one of two integers. |
| `fn bit_not[A: Num](number: A) A` | Inverts all bits of an integer. |
| `fn shift_left[A: Num](number: A, by: Int) A` | Shifts the bits of an integer to the left. Bits that leave its width are lost, which is no overflow. |
| `fn shift_right[A: Num](number: A, by: Int) A` | Shifts the bits of an integer to the right. A negative number stays negative. |
| `fn bit_count[A: Num](number: A) Int` | Returns the number of bits that are 1. |

### metrics

Metrics of a running program: counters for events, gauges for current values, and histograms for
distributions, like durations.

```eciton
metrics.count("orders")
metrics.count("orders.items", 3, {"shop": "berlin"})
metrics.gauge("temperature", 21.5)
metrics.record("order.price", 12.5)
```

Eciton itself records actors, messages, crashes, memory, and requests to and from other servers.
With `OTEL_EXPORTER_OTLP_ENDPOINT` all metrics are exported to an OpenTelemetry collector once a
minute, and `metrics.text` returns them for Prometheus.

The last argument, a map or a struct, has the labels. Each combination of labels is a time series that takes memory,
so keep their number low: use the kind of an order, and never its id. After 2,000 combinations, all others
are counted together.

| Function | What it does |
| --- | --- |
| `fn count(name: String)` | Increments a counter by one. |
| `fn count(name: String, amount: Int)` | Increments a counter by `amount`. A counter never decreases. |
| `fn count[A](name: String, amount: Int, labels: A)` | Increments a counter with labels, like `{"kind": "new"}`. |
| `fn gauge(name: String, value: Float)` | Sets a gauge to its current value, which can go up and down. |
| `fn gauge[A](name: String, value: Float, labels: A)` | Sets a gauge with labels. |
| `fn record(name: String, value: Float)` | Records a value in a histogram, which shows the distribution: how many values were up to 0.1, 0.2, 0.5, 1 and so on, from 0.001 to 10,000. |
| `fn record[A](name: String, value: Float, labels: A)` | Records a value in a histogram with labels. |
| `fn time[A](name: String, work: fn() A) A` | Calls a function, and records its duration in seconds. |
| `fn time[A, B](name: String, labels: B, work: fn() A) A` | Calls a function, and records its duration in seconds, with labels. |
| `fn text() String` | Returns all metrics in the text format of Prometheus. The program itself decides on the route, and on who may access it: `fn route(Request(path: ["metrics"], ..)), do: http.text(metrics.text())`. |

### openapi

Describes an HTTP API as OpenAPI 3.1, for people and for client generators. Every operation has
examples, from which the schema is derived: the fields, their types, their rules from `validations`, and
their `##` comments.

```eciton
struct Tea do
  ## As it stands on the box.
  name: String
  @validations.Min(Fixed(1))
  grams: Int = 100
end

ASSAM = Tea(name: "Assam")

API = openapi.Api(name: "Tea shop", version: "1", operations: [
  openapi.Operation(method: "GET", path: "/teas", does: "All teas", answers: [openapi.gives_json(200, "the teas", [ASSAM])]),
  openapi.Operation(
    method: "GET",
    path: "/teas/{id}",
    does: "One tea",
    parameters: [openapi.in_path("id", 7, "its number")],
    answers: [openapi.gives_json(200, "the tea", ASSAM), openapi.gives_nothing(404, "there is no such tea")],
  ),
])

fn route(request: Request) Response
fn route(Request(method: "GET", path: ["teas"], ..)), do: http.json([ASSAM])
fn route(Request(method: "GET", path: ["teas", "7"], ..)), do: http.json(ASSAM)
fn route(Request(method: "GET", path: ["openapi.json"], ..)), do: http.json(openapi.document(API))
fn route(_), do: http.status(404)

io.print(openapi.check(API, route))      # => []
```

`openapi.check` sends the examples of every operation to the route, and reports where a response differs. So
a test keeps the description correct.

```etn
pub struct Api do
  name: String
  version: String
  operations: List[Operation]
  about: String = ""
  servers: List[String] = []
  login: Option[Login] = None
end
```

The description of an API. `servers` are the URLs where it runs, and `about` is a description in Markdown.

```etn
pub type Login =
  | Bearer
  | InCookie(name: String)
  | InHeader(name: String)
```

The authentication scheme: `authorization: Bearer ...`, or a secret in a cookie or a header with
this name.

```etn
pub struct Operation do
  method: String
  path: String
  does: String
  answers: List[Answer]
  parameters: List[Parameter] = []
  takes: Option[Body] = None
  about: String = ""
  group: String = ""
  is_open: Bool = false
end
```

An operation of the API: a method and a path. `does` is a summary, and `about` a longer description. In the path,
`{id}` is a parameter. The first of the answers is the expected response to the examples. Operations with the same
`group` are listed together. An operation that `is_open` needs no authentication.

```etn
pub struct Parameter do
  place: String
  name: String
  means: String
  example: Json
  schema: Json
end
```

A path parameter, a query parameter or a header. `openapi.in_path`, `openapi.in_query` and
`openapi.in_header` create one.

```etn
pub struct Body do
  kind: String
  text: String
  example: Json
  schema: Json
end
```

The body of a request, from `openapi.takes_json` or `openapi.takes_form`.

```etn
pub struct Answer do
  status: Int
  means: String
  kind: String
  example: Json = Null
  schema: Json = Object({})
  fits: fn(String) Bool = _ -> true
end
```

A response: a status, its meaning, and the body.

| Function | What it does |
| --- | --- |
| `fn in_path[A](name: String, example: A, means: String) Parameter` | Creates a path parameter: `openapi.in_path("id", 7, "the number of the tea")` for `/teas/{id}`. |
| `fn in_query[A](name: String, example: A, means: String) Parameter` | Creates a query parameter, which is optional. |
| `fn in_header[A](name: String, example: A, means: String) Parameter` | Creates a parameter for a request header, which is optional. |
| `fn takes_json[A](example: A) Option[Body]` | Describes a request body in JSON, by an example. |
| `fn takes_form[A](example: A) Option[Body]` | Describes the body of an HTML form, by an example. |
| `fn gives_json[A](status: Int, means: String, example: A) Answer` | Describes a response in JSON, by an example: `openapi.gives_json(200, "the user", ADA)`. |
| `fn gives_text(status: Int, means: String) Answer` | Describes a response in plain text. |
| `fn gives_html(status: Int, means: String) Answer` | Describes a response with an HTML page. |
| `fn gives_other(status: Int, means: String, kind: String) Answer` | Describes a response of any other content type, like `image/png`. |
| `fn gives_nothing(status: Int, means: String) Answer` | Describes a response without a meaningful body, like a 204, or a 404 from `http.status`. |
| `fn document(api: Api) Json` | Returns the OpenAPI document as JSON, for `http.json`. |
| `fn check(api: Api, route: fn(Request) Response) List[String]` | Calls the route for every operation, one after the other, with the examples of its parameters and its body. Each response has to match the first of its answers: the status, the content type, and in JSON exactly the fields of the example. Mismatches are returned as messages, so a test is `assert.equal(openapi.check(API, route), [])`. Test data for the examples has to exist before, like a user with that id, or a function around the route that logs in. Operations that the route supports but the description lacks are not detected, because only the route knows them. |

### options

Optional values: `Some(value)` or `None`. `?` returns early from a function with `None`.

| Function | What it does |
| --- | --- |
| `fn is_some[A](option: Option[A]) Bool` | Returns `true` if `option` is `Some`. |
| `fn is_none[A](option: Option[A]) Bool` | Returns `true` if `option` is `None`. |
| `fn unwrap[A](option: Option[A]) A` | Returns the value in `Some`. Crashes on `None`. |
| `fn unwrap_or[A](option: Option[A], other: A) A` | Returns the value in `Some`, or the default `other` on `None`. |
| `fn ok_or[A, B](option: Option[A], error: B) Result[A, B]` | Converts an `Option` to a `Result`: `Some(value)` to `Ok(value)`, and `None` to `Err(error)`. |
| `fn map[A, B](option: Option[A], f: fn(A) B) Option[B]` | Applies `f` to the value in `Some`. `None` stays `None`. |
| `fn then[A, B](option: Option[A], f: fn(A) Option[B]) Option[B]` | Applies `f`, which returns an `Option` itself, to the value in `Some`. `None` stays `None`. |
| `fn all[A](list: List[Option[A]]) Option[List[A]]` | Returns `Some` with all values, or `None` if at least one item is `None`. |

### paths

File paths as strings: their parts, and how they fit together. These functions only look at the text of a path
and not at the disk, so they work for files that do not exist, and know nothing of symbolic links. A path
has `/` between its parts, and one that starts with `/` is absolute.

```eciton
"/srv/films" |> paths.join("alien.mp4")          # => "/srv/films/alien.mp4"
"/srv/films/alien.mp4" |> paths.with_extension("txt") |> paths.name  # => "alien.txt"
```

| Function | What it does |
| --- | --- |
| `fn join(path: String, other: String) String` | Joins two paths and normalizes the result. An absolute second path is appended too. For a path that comes from outside there is `join_inside`. |
| `fn join_inside(folder: String, path: String) Result[String, String]` | Joins a folder and a path that comes from outside, like the name of an upload. An absolute path, or one that leads out of the folder with `..`, is an `Err`. A symbolic link in the folder can still lead out: see `files.resolve`. |
| `fn normalize(path: String) String` | Returns the path without `.`, `..` and `/` that it does not need. The empty path becomes `.`. |
| `fn parent(path: String) String` | Returns the folder that contains the path. The parent of `/` is `/`. |
| `fn name(path: String) String` | Returns the last part of the path, or the empty string if there is none, as for `/`. |
| `fn stem(path: String) String` | Returns the name without its extension. |
| `fn extension(path: String) String` | Returns what follows the last dot of the name, or the empty string if there is no extension. The dot at the start of a hidden file is none. |
| `fn with_extension(path: String, ending: String) String` | Replaces the extension of the path, or adds one. An empty `ending` removes it. A path without a name, like `/` or `..`, stays as it is. |
| `fn is_absolute(path: String) Bool` | Returns `true` if the path starts with `/`. |
| `fn absolute(path: String) String` | Returns the path as an absolute one, starting from the current folder of the program. |
| `fn relative(path: String, folder: String) Option[String]` | Returns the path as seen from a folder, or `None` if that cannot be said: if only one of the two is absolute, or if `folder` starts with `..`. |
| `fn is_inside(path: String, folder: String) Bool` | Returns `true` if the path is the folder or something in it. The disk is not asked, so links are not followed. |
| `fn matches(path: String, pattern: String) Bool` | Returns `true` if the whole path matches a pattern, as in a shell: `*` is any part of a name, `?` one character, `[a-z]` one of several, `[!a-z]` any other, `{jpg,png}` one of these texts, and `**` any number of folders. A backslash takes the special meaning away. Hidden names, which start with a dot, need a dot in the pattern too. |
| `fn matches_name(name: String, pattern: String) Bool` | Returns `true` if a single name matches a pattern without `/`. |

### processes

Runs other programs. The arguments are a list and no shell reads them, so a file name with spaces, quotes or `;` in it is
only a file name.

```eciton
processes.output("echo", ["two words"])  # => Ok("two words")
```

`processes.output` is for what a program writes, `processes.run` also returns the exit code, and `processes.start` sends
the output to an actor while the program still runs. A program ends along with the actor that waits for it or
receives its output, however that ends, and so does everything that it started in the background.

```etn
pub struct Command do
  program: String
  args: List[String] = []
  folder: Option[String] = None
  variables: Map[String, String] = {}
  inherits: Bool = true
  input: Bytes = b""
  takes_input: Bool = false
  timeout: Option[Int] = None
  most: Int = 100000000
end
```

What to run, and how.
- `program`: A name that is looked up in the variable `PATH`, or a path with a `/`.
- `folder`: Its current folder. The default is that of this program.
- `variables`: Environment variables, in addition to those of this program.
- `inherits`: If this is `false`, it only gets `variables`. Without a `PATH` in there, `program` is best a path.
- `input`: What it reads from its standard input.
- `takes_input`: With `processes.start`, keeps the standard input open for `call Input on process`.
- `timeout`: The timeout in milliseconds, after which it is killed. The default is none.
- `most`: The limit for each of the two outputs in bytes, for `processes.run` and `processes.output`.

```etn
pub struct Finished do
  code: Int
  output: Bytes
  errors: Bytes
end
```

The outcome of a program that has ended.
- `code`: The exit code: 0 means success. If a signal ended it, this is 128 plus the number of the signal.
- `output`: What it wrote to its standard output.
- `errors`: What it wrote to its standard error.

```etn
pub protocol Receiver do
  on Output(data: Bytes)
  on Errors(data: Bytes)
  on Exit(code: Int)
end
```

The program has an actor for each process that it starts, which implements this protocol to receive its output.
- `Output`: Bytes from its standard output, in pieces of any size.
- `Errors`: Bytes from its standard error.
- `Exit`: It has ended, with this exit code. This is the last message.

```etn
pub actor Process(handle: Handle, command: Command, start: fn(Address[Process]) Address[Receiver])
  on Id Int
  on Input Address[Input]
  on Stop(patience: Int)
  on Kill
  on Signal(number: Int)
```

A running program. It ends after `Exit` was sent.
- `Id`: Returns the process ID.
- `Input`: Returns the actor for the standard input of the program. The command needs `takes_input: true`.
- `Stop`: Asks the program to end, with the signal SIGTERM. If it still runs after `patience` milliseconds, it is killed.
- `Kill`: Ends the program at once, with the signal SIGKILL.
- `Signal`: Sends a signal to the program and everything that it started, like 1 for SIGHUP.

```etn
pub actor Input(handle: Handle, first: Bytes, process: Address[Process])
  on Write(data: Bytes) Result[Void, String]
  on Close
```

The standard input of a running program.
- `Write`: Writes bytes. When the reply comes, the program has read them, or the operating system keeps them for it. If it
reads more slowly, the caller waits. After its end this is an `Err`.
- `Close`: Closes the input, so the program reads its end.

| Function | What it does |
| --- | --- |
| `fn run(program: String, args: List[String]) Result[Finished, String]` | Runs a program to its end, and returns its output and its exit code. An `Err` means that it could not be started, took longer than its timeout, or wrote too much. An exit code other than 0 is no `Err`. |
| `fn run(command: Command) Result[Finished, String]` | Runs a command, with a folder, variables, input or a timeout. |
| `fn output(program: String, args: List[String]) Result[String, String]` | Runs a program and returns its standard output as a string, without whitespace at the end. An exit code other than 0 is an `Err` with what it wrote to its standard error. |
| `fn output(command: Command) Result[String, String]` | Runs a command and returns its output as a string. |
| `fn attach(program: String, args: List[String]) Result[Int, String]`<br>`fn attach(command: Command) Result[Int, String]` | Runs a program that uses the terminal of this one, like an editor, and returns its exit code. It reads the same standard input, and its output appears at once. Ctrl-C reaches both programs. Of a `Command`, `input`, `timeout` and `most` do not apply. |
| `fn start(command: Command, start: fn(Address[Process]) Address[Receiver]) Result[Address[Process], String]` | Starts a program and returns its actor. `start` returns the actor that receives the output. If that one ends, the program is killed. While it is still handling a message, nothing more is read, so a program that writes too fast has to wait. |

### queues

Priority queues: immutable collections that return the item with the smallest priority first, as a binary heap. For what is
due next, for the shortest path, or for the best of many.

```eciton
queue = queues.new() |> queues.put(5, "sweep") |> queues.put(1, "open the shop") |> queues.put(5, "count the cups")
queues.first(queue)                      # => Some("open the shop")
queues.to_list(queue)                    # => ["open the shop", "sweep", "count the cups"]
```

Priorities are numbers, strings or tuples of them. For the largest one first, use the negative number. A queue without
priorities needs no module: append to a list, and take `[first | rest]` from it.

```etn
pub struct PriorityQueue[P, A] do
  heap: List[(P, Int, A)] = []
  added: Int = 0
end
```

A queue of items of the type `A`, with priorities of the type `P`.

| Function | What it does |
| --- | --- |
| `fn new[P, A]() PriorityQueue[P, A]` | Returns an empty queue. |
| `fn length[P, A](queue: PriorityQueue[P, A]) Int` | Returns the number of items, in constant time. |
| `fn is_empty[P, A](queue: PriorityQueue[P, A]) Bool` | Returns `true` if `queue` has no items. |
| `fn put[P: Ord, A](queue: PriorityQueue[P, A], priority: P, item: A) PriorityQueue[P, A]` | Returns `queue` with `item` in it, in logarithmic time. Items with the same priority keep the order in which they were added. |
| `fn first[P, A](queue: PriorityQueue[P, A]) Option[A]` | Returns the item with the smallest priority, or `None` if `queue` is empty. Takes constant time. |
| `fn first_priority[P, A](queue: PriorityQueue[P, A]) Option[P]` | Returns the smallest priority, or `None` if `queue` is empty. |
| `fn pop[P: Ord, A](queue: PriorityQueue[P, A]) Option[(A, PriorityQueue[P, A])]` | Removes the item with the smallest priority, in logarithmic time. Returns it and the rest of the queue, or `None` if it is empty. |
| `fn to_list[P: Ord, A](queue: PriorityQueue[P, A]) List[A]` | Returns all items, in the order in which `queues.pop` would return them. |

### random

Random values. They come from the operating system and are cryptographically secure, so they are suitable for
passwords and tokens too. Only those that begin with `next_` can be repeated, from a `seed`.

```etn
pub struct Seed do
  a: Int
  b: Int
  c: Int
  d: Int
end
```

The state of a generator whose values can be repeated: the same seed always gives the same ones, on every machine and in
every version. It is for tests, games and simulations, and not for secrets, because who sees some values can work out the
next ones.

```eciton
start = random.seed(42)
dice, later = random.next_int(start, 1, 6)
coin, _ = random.next_int(later, 0, 1)
```

| Function | What it does |
| --- | --- |
| `fn int(from: Int, to: Int) Int` | Returns a random integer between `from` and `to`, inclusive: `random.int(1, 6)`. |
| `fn float() Float` | Returns a random number from 0.0 up to 1.0, exclusive. |
| `fn bytes(length: Int) Bytes` | Returns `length` random bytes: `random.bytes(16) \|> bytes.to_hex` creates a token. |
| `fn pick[A](list: List[A]) Option[A]` | Returns a random item of `list`, or `None` if it is empty. |
| `fn shuffle[A](list: List[A]) List[A]` | Returns the items of `list` in random order. |
| `fn seed(number: Int) Seed` | Returns the start of a generator. Every number gives other values. |
| `fn next_int(seed: Seed, from: Int, to: Int) (Int, Seed)` | Returns an integer between `from` and `to`, inclusive, and the seed for the next value. |
| `fn next_float(seed: Seed) (Float, Seed)` | Returns a number from 0.0 up to 1.0, exclusive, and the seed for the next value. |
| `fn next_shuffle[A](seed: Seed, list: List[A]) (List[A], Seed)` | Returns the items of `list` in another order, and the seed for the next value. |

### reflection

Reflection: inspects the types of a program at runtime: their fields, their annotations, and
their documentation comments. For libraries that work with any type.

```eciton
for field in reflection.fields(User) do
  io.print(field.name, field.kind, reflection.note(field, Column))
end
```

A type is passed by its name. A function that takes a type has a parameter `Type[A]`. A single field is
written `User.name`, and is a `FieldOf[User, String]`.

```etn
pub struct Field do
  place: Place
  name: String
  kind: String
  default: Option[String]
  docs: String
end
```

A field of a type. `kind` is its type as written in source code, like `Option[Int]`. `default`
is its default value as a string, unless that is computed each time.

```etn
pub struct FieldOf[A, B] do
  place: Place
  name: String
  kind: String
  default: Option[String]
  docs: String
end
```

A typed reference to a field of the struct `A` with values of type `B`: `User.age`, or `users.User.age` with a module.
A field that is an `Option[Int]` is a `FieldOf[User, Int]` too, and `kind` says that it is optional. So a
library can take a field and a value for it, and a type mismatch is a compile-time
error.

```eciton
fn pair[A, B](field: FieldOf[A, B], value: B) String, do: "#{field.name} = #{value}"

fn main() do
  io.print(pair(User.age, 36), User.age.kind)      # => age = 36 Option[Int]
  io.print(pair(User.name, 36))      # error: `value` in `pair` expects String, got Int
end
```

`reflection.note` accepts it like a `Field`.

```etn
pub struct Variant do
  place: Place
  name: String
  docs: String
  fields: List[Field]
end
```

A variant of a type. A struct has one.

| Function | What it does |
| --- | --- |
| `fn name[A](of: Type[A]) String` | Returns the name of a type, as written in source code. |
| `fn docs[A](of: Type[A]) String` | Returns the `##` documentation comment of a type. |
| `fn fields[A](of: Type[A]) List[Field]` | Returns the fields of a struct, in declaration order. For a type with several variants, use `variants`. |
| `fn variants[A](of: Type[A]) List[Variant]` | Returns the variants of a type, in declaration order. |
| `fn note[A, B](of: A, annotation: B) Option[Void]` | Returns the arguments of an annotation on a field, a variant or a type: `reflection.note(field, Column)`. With one parameter it is that value, and with several a tuple of them, so this one returns an `Option[(String, Int)]` for `annotation Column(name: String, width: Int)`. It is `None` if the annotation is missing. |
| `fn build[A](of: Type[A], fields: Map[String, Json]) Result[A, String]` | Creates a value from a map of its fields, and checks their types, as `json.read` does. The names are those in the source code, and not those of `@json.Name`. |

### regex

Regular expressions. A pattern is written as `r"..."`, where a
backslash needs no escaping. A literal pattern is checked at compile time.

```eciton
regex.contains("order 66", r"\d+")                  # => true
regex.replace("2026-12-24", r"(\d+)-(\d+)-(\d+)", "$3.$2.$1")  # => "24.12.2026"
```

| Pattern | Matches |
| --- | --- |
| `abc` | these characters |
| `.` | any character except a line break |
| `[a-z_]`, `[^a-z]` | a character class, and a negated one |
| `\d` `\w` `\s` | an ASCII digit, an ASCII letter, digit or `_`, and whitespace. `\D` `\W` `\S` are all others |
| `\p{L}` `\p{Lu}` `\p{Ll}` `\p{N}` | Unicode classes: letters, upper case, lower case and numbers of any language |
| `a*` `a+` `a?` `a{2,5}` | quantifiers: zero or more, one or more, zero or one, from 2 to 5 |
| `a*?` | a lazy quantifier: as few as possible, and so for the others |
| `a\|b` | alternation: one or the other |
| `(a)`, `(?<name>a)`, `(?:a)` | a capturing group, a named group, and a non-capturing group |
| `^` `$` `\b` | the start and the end of the string, and a word boundary |
| `(?i)` `(?m)` `(?s)` | flags: ignore case, `^` and `$` match at line breaks, `.` matches line breaks too |

Matching takes linear time in the length of the string, whatever the pattern, so there is no catastrophic backtracking
(ReDoS). Backreferences like `\1` and lookahead like `(?=...)` would need more, and do not exist. An invalid
pattern is a crash, so validate one from user input with `regex.check` first.

```etn
pub struct Match do
  text: String
  groups: List[Option[String]] = []
  names: Map[String, String] = {}
end
```

A match. `groups` are the captures, in the order of their `(`, and `None` if
a group did not take part in the match. Named groups that did are in `names` too.

| Function | What it does |
| --- | --- |
| `fn matches(text: String, pattern: String) Bool` | Returns `true` if `pattern` matches the whole string. |
| `fn contains(text: String, pattern: String) Bool` | Returns `true` if `pattern` matches anywhere in the string. |
| `fn find(text: String, pattern: String) Option[Match]` | Returns the first match, or `None` if there is none. |
| `fn find_all(text: String, pattern: String) List[Match]` | Returns all matches that do not overlap, from left to right. |
| `fn replace(text: String, pattern: String, by: String) String` | Replaces every match with `by`, in which `$1` is the first group, `${name}` a named group, `$0` the whole match, and `$$` a literal dollar sign. |
| `fn replace_with(text: String, pattern: String, f: fn(Match) String) String` | Replaces every match with the string that `f` returns for it. |
| `fn split(text: String, pattern: String) List[String]` | Splits a string at every match. |
| `fn escape(text: String) String` | Escapes a string, so that it matches literally inside of a pattern: `"^" + regex.escape(name)`. |
| `fn check(text: String) Result[Void, String]` | Checks if a string is a valid pattern. An `Err` says what is wrong with it, and where. |

### results

Error handling with `Ok(value)` or `Err(error)`. `?` propagates the error: it returns early from a function.

| Function | What it does |
| --- | --- |
| `fn is_ok[A, B](result: Result[A, B]) Bool` | Returns `true` if `result` is `Ok`. |
| `fn is_err[A, B](result: Result[A, B]) Bool` | Returns `true` if `result` is `Err`. |
| `fn unwrap[A, B](result: Result[A, B]) A` | Returns the value in `Ok`. Crashes on `Err`. |
| `fn unwrap_or[A, B](result: Result[A, B], other: A) A` | Returns the value in `Ok`, or the default `other` on `Err`. |
| `fn unwrap_err[A, B](result: Result[A, B]) B` | Returns the error in `Err`. Crashes on `Ok`. |
| `fn map[A, B, V](result: Result[A, B], f: fn(A) V) Result[V, B]` | Applies `f` to the value in `Ok`. An `Err` stays as it is. |
| `fn then[A, B, V](result: Result[A, B], f: fn(A) Result[V, B]) Result[V, B]` | Applies `f`, which returns a `Result` itself, to the value in `Ok`. The first `Err` is the result. |
| `fn ok[A, B](result: Result[A, B]) Option[A]` | Converts a `Result` to an `Option`: `Ok(value)` to `Some(value)`, and `Err` to `None`. The error is lost. |
| `fn map_err[A, B, V](result: Result[A, B], f: fn(B) V) Result[A, V]` | Applies `f` to the error in `Err`, for example to convert its type. An `Ok` stays as it is. |
| `fn all[A, B](list: List[Result[A, B]]) Result[List[A], B]` | Returns `Ok` with all values, or the first `Err`. |

### sessions

Sessions for logged-in users. The browser stores a token in a cookie, and a database the data of the session: the user,
a cart, anything that can be serialized as JSON.

```eciton
fn log_in(request: Request, all: Sessions[Int], user: Int) Result[Response, String] do
  Ok(http.redirect("/") |> http.with_cookie(sessions.start(all, request, user)?))
end

fn home(request: Request, all: Sessions[Int]) Result[Response, String] do
  match sessions.find(all, request)? do
    Some(user) -> Ok(http.text("Hello #{user}"))
    None -> Ok(http.redirect("/login"))
  end
end

fn log_out(request: Request, all: Sessions[Int]) Result[Response, String] do
  Ok(http.redirect("/login") |> http.with_cookie(sessions.finish(all, request)?))
end
```

- Tokens cannot be guessed, and every login creates a new one, which prevents session
  fixation.
- The database only has a hash of the token: a leaked database does not let anybody log in.
- The cookie is only sent over TLS, scripts cannot read it, and other sites cannot send forms with it. For the rest
  there is `http.same_origin`.
- The server enforces the expiry of a session, also if somebody kept the cookie.

```etn
pub struct Sessions[A] do
  store: Store[String, A]
  lifetime: Int = 2592000000
  cookie: String = "session"
end
```

The sessions of a program, each with data of type `A`. `lifetime` is in milliseconds and counts from the login, and
`cookie` is the name of the cookie. With the prefix `__Host-`, no other host of the same domain can set
it, but then some browsers do not accept it from `http://localhost`.

| Function | What it does |
| --- | --- |
| `fn open[A](db: Address[Database], name: String) Result[Sessions[A], String]` | Opens the sessions with this name in a database. They expire after 30 days, and `with` changes that: `sessions.open(db, "sessions")? with (lifetime: 3_600_000)`. |
| `fn find[A](all: Sessions[A], request: Request) Result[Option[A], String]` | Returns the data of the session that `request` belongs to, or `None` without a valid session. |
| `fn start[A](all: Sessions[A], request: Request, value: A) Result[Cookie, String]` | Starts a session, and returns the cookie for `http.with_cookie`. An existing session of the browser ends. |
| `fn update[A](all: Sessions[A], request: Request, change: fn(A) A) Result[Option[A], String]` | Updates the data of a session, if there is one, and returns the new value. The expiry does not change. |
| `fn finish[A](all: Sessions[A], request: Request) Result[Cookie, String]` | Ends the session of `request`, and returns the cookie that deletes the one in the browser. |
| `fn finish_all[A](all: Sessions[A], is_meant: fn(A) Bool) Result[Void, String]` | Ends all sessions for which `is_meant` returns `true`: `sessions.finish_all(all, user -> user == 7)`. Use it for example when a user changes their password. It checks every session, in linear time. Sessions whose data does not fit `A` any more end too, as nobody can tell whose they are. |

### sets

Sets: immutable collections of distinct items, in insertion order. Lookup, adding and removing take constant time.

```eciton
seen = sets.from(["tea", "jam", "tea"])
sets.length(seen)              # => 2
sets.contains(seen, "jam")     # => true
```

Two sets are equal if they have the same items, in any order. To iterate, or to use the functions of `lists`, convert with
`sets.to_list`. Do that for JSON too, as a set would become an object.

```etn
pub newtype Set[A] = Map[A, Bool]
```

A set of items of one type.

| Function | What it does |
| --- | --- |
| `fn from[A](list: List[A]) Set[A]` | Creates a set from a list. Duplicates are dropped. |
| `fn to_list[A](set: Set[A]) List[A]` | Returns the items as a list, in insertion order. |
| `fn length[A](set: Set[A]) Int` | Returns the number of items, in constant time. |
| `fn is_empty[A](set: Set[A]) Bool` | Returns `true` if `set` has no items. |
| `fn contains[A](set: Set[A], item: A) Bool` | Returns `true` if `item` is in `set`. Takes constant time. |
| `fn put[A](set: Set[A], item: A) Set[A]` | Returns `set` with `item` in it. |
| `fn remove[A](set: Set[A], item: A) Set[A]` | Returns `set` without `item`. |
| `fn union[A](set: Set[A], other: Set[A]) Set[A]` | Returns the items that are in at least one of the sets. |
| `fn intersection[A](set: Set[A], other: Set[A]) Set[A]` | Returns the items that are in both sets. |
| `fn difference[A](set: Set[A], other: Set[A]) Set[A]` | Returns the items of `set` that are not in `other`. |
| `fn filter[A](set: Set[A], f: fn(A) Bool) Set[A]` | Returns the items for which `f` returns `true`. |
| `fn is_subset[A](set: Set[A], other: Set[A]) Bool` | Returns `true` if every item of `set` is in `other`. |

### sqlite

SQLite databases: a whole database in one file, with nothing to install.

```eciton
db = sqlite.open("app.db")?
call Run("create table if not exists users (id integer primary key, name text)") on db?
call Run("insert into users (name) values (?)", "ada") on db?
users: List[User] = call Query("select id, name from users") on db?
```

Never put values into the SQL string. Pass them as parameters of the statement, which prevents SQL
injection. A tuple or a list fills every `?` in order, one value fills the only one, and a
struct or a map fills named parameters, like `:name`.

A row is converted to a struct by its column names, to a tuple by their order, and with
one column, to that value. NULL is `None`, a Bool is 0 or 1, and a Decimal is stored as a string.
Columns called `0.id`, `0.name` and `1.id` are the fields of the structs in a tuple, and with
`1?.id` the second one is `None` if all of its columns are NULL.

A database is an actor that only forwards statements. A separate process executes them,
with a pool of connections: one for writing, and a few for reading concurrently. The statements of one actor
are executed in order, so it always reads its own writes.

```etn
pub annotation Name(value: String)
```

Sets the name of a field or a variant in tables, if it differs there:
`@sqlite.Name("created_at")` is written before it.

```etn
pub actor Database(door: Door, owner: Address)
  on Run(sql: String) Result[Int, String]
  on Run[A](sql: String, values: A) Result[Int, String]
  on Query[A](sql: String) Result[List[A], String]
  on Query[A, B](sql: String, values: B) Result[List[A], String]
  on First[A](sql: String) Result[Option[A], String]
  on First[A, B](sql: String, values: B) Result[Option[A], String]
  on Close
```

An open database, for every actor that has its address. It is closed along with the actor
that opened it.
- `Run`: Executes statements that return no rows, one or several separated by `;`, and returns the number of
rows they changed.
- `Run`: Executes a statement with parameters, and returns the number of rows it changed.
- `Query`: Returns all rows of a query, each as an `A`. Statements with `returning` return rows too.
- `Query`: Returns all rows of a query with parameters, each as an `A`.
- `First`: Returns the first row of a query, or `None` if there is none.
- `First`: Returns the first row of a query with parameters, or `None` if there is none.
- `Close`: Closes the database, after all messages that were sent before. Afterwards every statement returns
an `Err`.

| Function | What it does |
| --- | --- |
| `fn open(path: String) Result[Address[Database], String]` | Opens a database, and creates the file if it does not exist. `:memory:` is an in-memory database without a file. |
| `fn is_conflict(error: String) Bool` | Returns `true` if this error of a statement says that a `unique` or `primary key` constraint does not allow the value, because another row has it already. It is for the error as it was returned, without anything added to it. |
| `fn is_busy(error: String) Bool` | Returns `true` if this error of a statement says that others kept the database busy for too long: a transaction of this program, or another program with the same file. Nothing was changed, so the same can be tried again later. In a transaction, that means all of it. |
| `fn transaction[A](db: Address[Database], work: fn(Address[Database]) Result[A, String]) Result[A, String]` | Runs a function in a transaction, so its changes are atomic. If it returns an `Ok`, they are committed. If it returns an `Err` or crashes, they are rolled back. Only the statements sent to the address that the function gets are part of the transaction. Meanwhile others can read, and their writes wait. Transactions can be nested, and an inner one can be rolled back on its own. |

### strings

Strings: immutable text in UTF-8. Every function returns a new string. A character is a Unicode code point,
and indices count characters from 0.

| Function | What it does |
| --- | --- |
| `fn from[A](value: A) String` | Converts any value to a string. |
| `fn length(text: String) Int` | Returns the number of characters, in linear time. |
| `fn is_empty(text: String) Bool` | Returns `true` if `text` is the empty string. |
| `fn contains(text: String, part: String) Bool` | Returns `true` if `part` is a substring of `text`. |
| `fn starts_with(text: String, start: String) Bool` | Returns `true` if `text` starts with the prefix `start`. |
| `fn ends_with(text: String, part: String) Bool` | Returns `true` if `text` ends with the suffix `part`. |
| `fn find(text: String, part: String) Option[Int]` | Returns the index of the first occurrence of `part`, or `None` if there is none. |
| `fn find_last(text: String, part: String) Option[Int]` | Returns the index of the last occurrence of `part`, or `None` if there is none. |
| `fn count(text: String, part: String) Int` | Returns the number of occurrences of `part` that do not overlap. |
| `fn slice(text: String, from: Int, to: Int) String` | Returns the substring from the index `from` up to `to`, exclusive. Indices out of bounds are clamped. It counts characters from the start each time, so to iterate over all characters, use `chars`. |
| `fn split_once(text: String, separator: String) Option[(String, String)]` | Splits `text` at the first occurrence of `separator`, or returns `None` if there is none. |
| `fn split_last(text: String, separator: String) Option[(String, String)]` | Splits `text` at the last occurrence of `separator`, or returns `None` if there is none. |
| `fn split(text: String, separator: String) List[String]` | Splits `text` at every occurrence of `separator`. |
| `fn lines(text: String) List[String]` | Splits `text` into lines, at `\n` or `\r\n`. A trailing line break adds no empty line. |
| `fn words(text: String) List[String]` | Splits `text` at whitespace, however much of it there is. No word is empty. |
| `fn trim(text: String) String` | Removes leading and trailing whitespace. |
| `fn trim_start(text: String) String` | Removes leading whitespace. |
| `fn trim_end(text: String) String` | Removes trailing whitespace. |
| `fn trim_prefix(text: String, start: String) String` | Removes `start` if `text` starts with it. |
| `fn trim_suffix(text: String, part: String) String` | Removes `part` if `text` ends with it. |
| `fn pad_start(text: String, width: Int, by: String) String` | Pads `text` at the start with `by` until it has `width` characters. A longer string is not truncated. |
| `fn pad_end(text: String, width: Int, by: String) String` | Pads `text` at the end with `by` until it has `width` characters. |
| `fn repeat(text: String, times: Int) String` | Repeats `text` as often as `times` says. A result of more than 4 GB is a crash. |
| `fn replace(text: String, old: String, by: String) String` | Replaces every occurrence of `old` with `by`. |
| `fn replace_first(text: String, old: String, by: String) String` | Replaces the first occurrence of `old` with `by`. |
| `fn upper(text: String) String` | Converts `text` to upper case. |
| `fn lower(text: String) String` | Converts `text` to lower case. |
| `fn capitalize(text: String) String` | Converts the first character to upper case. The others stay as they are. |
| `fn truncate(text: String, width: Int) String` | Truncates `text` to at most `width` characters. The last one is `…` if something is missing. |
| `fn width(text: String) Int` | Returns how many columns `text` takes in a terminal. Chinese characters and emoji take two, and an accent none, so `length` would make a table crooked. |
| `fn take_width(text: String, columns: Int) String` | Returns the longest start of `text` that fits into so many columns of a terminal. No character is cut in half. |
| `fn normalize(text: String) String` | Writes characters that can be encoded in several ways in one of them (the form NFC of Unicode). An `é` can be one character, or an `e` with an accent behind it, and files from macOS often have the second. They look the same, but `==` says that they differ. So normalize names before you compare or store them. |
| `fn wrap(text: String, width: Int) String` | Wraps `text` at whitespace into lines of at most `width` characters. A longer word gets a line of its own. Line breaks in `text` stay. |
| `fn indent(text: String, by: String) String` | Puts `by` in front of every line that is not empty. |
| `fn distance(text: String, other: String) Int` | Returns the edit distance (Levenshtein): how many characters have to be inserted, deleted or replaced to turn one string into the other. Good for "did you mean" messages. It takes time in proportion to the product of both lengths. |
| `fn parse_int(text: String) Option[Int]` | Parses an integer. Returns `None` if `text` is not one, or on overflow of `Int`. |
| `fn parse_int(text: String, base: Int) Option[Int]` | Parses an integer in another base, from 2 to 36. `math.to_base` is the inverse. |
| `fn parse_float(text: String) Option[Float]` | Parses a floating-point number like `3`, `-0.5` or `1e6`. Returns `None` if `text` is not one, or on overflow. |
| `fn parse_decimal(text: String) Option[Decimal]` | Parses an exact decimal number like `3` or `-0.50`. Returns `None` if `text` is not one. `Decimal(text)` is for string constants of the program itself, and crashes if they are invalid. |
| `fn chars(text: String) List[String]` | Returns the characters of `text` as a list of strings. |
| `fn code_points(text: String) List[Int]` | Returns the numbers of the characters in Unicode. |
| `fn from_code_points(numbers: List[Int]) Option[String]` | Makes a string of characters given by their numbers in Unicode, or returns `None` if one of them is no character. |
| `fn bytes(text: String) Bytes` | Returns the UTF-8 encoding of `text`. |
| `fn from_bytes(data: Bytes) Result[String, String]` | Decodes UTF-8. An `Err` says at which position `data` is invalid. |

### system

What a program finds around it: command-line arguments, environment variables, and the machine it runs on. The module
`processes` runs other programs.

| Function | What it does |
| --- | --- |
| `fn args() List[String]` | Returns the command-line arguments: `["add", "milk"]` for `eciton run notes.etn add milk`. |
| `fn env(name: String) Option[String]` | Returns the value of an environment variable, like `PORT`, or `None` if it is not set. |
| `fn environment() Map[String, String]` | Returns all environment variables. They cannot be changed, but `processes.Command` sets some for another program. |
| `fn current_folder() String` | Returns the current folder of the program, where relative paths start. It is the one in which the program was started, and never changes. |
| `fn host_name() String` | Returns the name of this machine in the network. |
| `fn cores() Int` | Returns the number of processor cores that the program may use. A container can have fewer than the machine. |
| `fn process_id() Int` | Returns the process ID of this program. |
| `fn exit(code: Int)` | Ends the whole program at once, whatever its actors are doing. The exit code 0 means success, and 1 to 255 an error. Pending `defer` expressions do not run. |

### tables

Shared in-memory tables, which many actors read concurrently without sending messages. A map belongs to one actor,
and others have to ask it. A table is accessible to all actors that have a reference to it.

```eciton
rates: Table[String, Float] = tables.new()
tables.put(rates, "USD", 16_500.0)
tables.get(rates, "USD")               # => Some(16500.0)
```

A `View` is read-only, so it is clear who writes: mostly one actor. A table is
there as long as any actor has a reference to it, also after the one that created it has ended. It is only
in memory: persistent data belongs in a database.

Every single call is atomic. Between two calls others can change the table, so to update a value
depending on the previous one, use one actor, or `tables.add`.

```etn
pub struct Table[K, V] do

end
```

A mutable key-value table, shared by many actors. `tables.new` creates one, and all
actors with a reference see the same entries.

```etn
pub struct View[K, V] do

end
```

A read-only view of a table. A `Table` is accepted wherever a `View` is expected.

| Function | What it does |
| --- | --- |
| `fn new[K, V]() Table[K, V]` | Creates an empty table. |
| `fn view[K, V](table: Table[K, V]) View[K, V]` | Returns a read-only view of the same table. |
| `fn get[K, V](table: View[K, V], key: K) Option[V]` | Returns a copy of the value for `key`, or `None` if the key does not exist. Copying a large value takes time. |
| `fn has_key[K, V](table: View[K, V], key: K) Bool` | Returns `true` if `key` exists. |
| `fn length[K, V](table: View[K, V]) Int` | Returns the number of entries. |
| `fn put[K, V](table: Table[K, V], key: K, value: V)` | Stores `value` under `key`. An existing value is replaced. |
| `fn remove[K, V](table: Table[K, V], key: K)` | Removes `key` and its value, if it exists. |
| `fn add[K, V: Num](table: Table[K, V], key: K, amount: V) V` | Adds `amount` to a number atomically, and returns the sum. A key that does not exist counts as 0. |

### tasks

Concurrent work: a task runs a function in its own actor and returns its result.
`tasks.async` starts it, and `tasks.await` waits for the result.

```etn
pub struct Task[A] do
  started: Number
end
```

A running computation with a result of type `A` (a future). Only the actor that started it can
await it, and only once. When that actor ends, the task ends too.

| Function | What it does |
| --- | --- |
| `fn async[A](work: fn() A) Task[A]` | Runs a function concurrently in its own actor, and returns at once. |
| `fn await[A](task: Task[A]) Result[A, String]`<br>`fn await[A](task: Task[A], limit: Int) Result[A, String]` | Waits for the result of a task. If it crashed, or on a timeout, this is an `Err` that says why. `limit` is the timeout in milliseconds, by default 5 seconds. After a timeout the task can be awaited again. |
| `fn map[A, B](list: List[A], f: fn(A) B) Result[List[B], String]` | Applies a function to every item concurrently, and returns the results in the order of the items, or the `Err` of the first one that crashed. There is no timeout. |
| `fn retry[A, E](attempts: Int, work: fn() Result[A, E]) Result[A, E]` | Runs a function until it returns an `Ok`, at most `attempts` times, and returns the last `Err` otherwise. It waits in between, for about 1, 2, 4 seconds and so on, up to 30. Each wait is up to half shorter by chance, so that many who failed together do not come back together. A crash is not caught. Only repeat what may happen twice: if a payment timed out, it can still have been made. For work that has to survive a restart of the program, there is the module `jobs`. |
| `fn retry[A, E](attempts: Int, wait: Int, work: fn() Result[A, E]) Result[A, E]` | The same with another first wait, in milliseconds. |

### tcp

TCP connections, as a client and as a server, with bytes in both directions.

```etn
pub protocol Connection do
  on Received(data: Bytes)
end
```

The program has an actor for each connection, which implements this protocol to receive data.
Bytes arrive in pieces of any size, so a line can be split across two of them, and so can a character.

```etn
pub actor Listener(port: Int, start: fn(Address[Socket]) Address[Connection])
  on Port Int
  on Close
```

Listens on a port and accepts connections. Each one gets a Socket and an actor of the program,
which `start` returns for it. Port 0 picks any free port, and `Port()` returns it.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```etn
pub actor ListenerAt(address: String, port: Int, start: fn(Address[Socket]) Address[Connection])
  on Port Int
  on Close
```

Listens at one address of this machine only: `127.0.0.1` for programs on the same machine, or that of one network.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```etn
pub actor UnixListener(path: String, start: fn(Address[Socket]) Address[Connection])
  on Path String
  on Close
```

Listens on a Unix socket: a path in the file system, for programs on the same machine. Whoever may write to that file can
connect, so `files.set_mode` and the permissions of its folder decide who can. The file is deleted when the
listener ends. One that a crashed program left behind is replaced.
- `Path`: Returns the path. When the reply comes, others can connect.
- `Close`: Stops accepting connections. Open ones continue.

```etn
pub actor TlsListener(port: Int, start: fn(Address[Socket]) Address[Connection], certificate: Certificate)
  on Port Int
  on Close
```

The same as `Listener`, over TLS 1.2 and 1.3. `start` is only called after the TLS handshake, which has a
timeout of 10 seconds. If a file of the certificate is missing or invalid, it crashes with the reason.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```etn
pub struct Certificate do
  chain: String
  key: String
end
```

A TLS certificate: two files in PEM format. `chain` is the certificate, followed by the
intermediate certificates up to a trusted certificate authority. `key` is the private key.
When the files are replaced, new connections use the new ones, so no restart is needed.

```etn
pub actor Socket(handle: Handle, start: fn(Address[Socket]) Address[Connection])
  on Send(data: Bytes)
  on Close
  on Peer String
```

A TCP connection. It ends when the other side closes it, or when the actor of the
program ends. That actor ends along with it, unless it handles `on Down(who, reason)`:
then it is notified, and has to `stop` by itself. The reason is "normal" if
there was no error.
- `Send`: Sends bytes. If the other side reads more slowly, the sender has to wait (backpressure).
- `Close`: Closes the connection, after all messages that were sent before.
- `Peer`: Returns the address of the other side, like `127.0.0.1:50312`.

```etn
pub actor LineSocket(socket: Address[Socket], start: fn(Address[LineSocket]) Address[LineReceiver])
  on Send(text: String)
  on Close
  on Peer String
```

A connection where both sides send lines, as in many protocols. It stands between a `Socket` and an actor of the program,
which receives whole lines:

```eciton
actor Greets(lines: Address[LineSocket]) do
  on Line(text: String), do: cast Send("hello #{text}") on lines
end

fn main() do
  spawn Listener(7000, socket -> spawn LineSocket(socket, lines -> spawn Greets(lines)))
  time.sleep(time.infinity)
end
```

If one of the three ends, so do the others, unless the actor of the program handles `on Down(who, reason)`, as with
`Socket`. The connection also ends after a line of more than 64 KB, or one that is not valid UTF-8, and `reason` says
so. A last line without a line break is never received, as nobody can know whether it is complete.
- `Send`: Sends a line and a line break, `\\n`. For protocols that need `\\r\\n`, `text` ends with `\\r`.
- `Close`: Closes the connection, after all messages that were sent before.
- `Peer`: Returns the address of the other side, like `127.0.0.1:50312`.

```etn
pub protocol LineReceiver do
  on Line(text: String)
end
```

What the actor behind a `LineSocket` implements.
- `Line`: A line without its line break, which is `\\n` or `\\r\\n`.

```etn
pub actor OpenConnection(handle: Handle, owner: Address)
  on Read Result[Option[Bytes], String]
  on Read(limit: Int) Result[Option[Bytes], String]
  on ReadLine(limit: Int) Result[Option[String], String]
  on Write(data: Bytes) Result[Void, String]
  on Secure(host: String) Result[Void, String]
  on Secure(host: String, certificates: String) Result[Void, String]
  on IsQuiet Bool
  on Peer String
  on Close
```

A connection that is read on demand, like an open file: for request-response protocols, where one side asks and
the other answers. It is closed along with the actor that opened it.

```eciton
connection = tcp.open("example.com", 7)?
call Write(b"hello") on connection?
answer = call Read on connection?      # Some(b"hello"), and None at the end
```
- `Read`: Reads the next bytes, in pieces of any size. It waits without a limit, so the caller sets a
timeout. Returns `None` at the end of the stream.
- `Read`: Reads the next bytes, or returns an `Err` if none arrive within a timeout in milliseconds.
- `ReadLine`: Reads the next line, without its line break, or returns an `Err` if it does not come within a timeout in
milliseconds. Returns `None` at the end of the stream. A line of more than 64 KB, one that is not valid UTF-8, and an end
in the middle of a line are an `Err`.
- `Write`: Sends bytes. When the reply comes, they are on their way.
- `Secure`: Upgrades the connection to TLS, for protocols that start unencrypted (STARTTLS). The certificate of the
other side has to be valid for `host`. After an `Err` the connection cannot be used any more.
- `Secure`: The same, but trusts only the certificates in a file.
- `IsQuiet`: Returns `true` if the connection is still open, and has no unread data. So an idle connection
can be reused, as in a pool.
- `Peer`: Returns the address of the other side, like `127.0.0.1:50312`.
- `Close`: Closes the connection, after all messages that were sent before.

| Function | What it does |
| --- | --- |
| `fn limit_connections(all: Int, from_one: Int)` | Sets the maximum number of open incoming connections of this program: in total, and per client IP address. Above it, new connections are closed at once. It is the same limit as `http.limit_connections`. |
| `fn connect(host: String, port: Int, start: fn(Address[Socket]) Address[Connection]) Result[Address[Socket], String]` | Connects to a port of a host. When this function returns, the server that `start` returns is running. After a timeout of 10 seconds it is an `Err`. |
| `fn connect_unix(path: String, start: fn(Address[Socket]) Address[Connection]) Result[Address[Socket], String]` | Connects to the Unix socket at a path, like `connect`. |
| `fn open(host: String, port: Int) Result[Address[OpenConnection], String]` | Connects to a port of a host, for reading on demand. After a timeout of 10 seconds it is an `Err`. |
| `fn open_unix(path: String) Result[Address[OpenConnection], String]` | Connects to the Unix socket at a path, for reading on demand. |

### terminal

The terminal of the program, for apps that react to every key, like an editor or a menu. For a program that only
prints and asks for a line, `io` is enough.

```eciton
actor Menu(terminal: Address[Terminal]) do
  on Key(key: Key) do
    match key do
      ArrowUp -> io.write("up\n")
      Char(text) -> io.write("#{text}\n")
      # Nothing happens by itself, so an app has to end when somebody presses Ctrl-C.
      Ctrl("c") -> cast Close on terminal
      _ -> None
    end
  end
  on Pasted(text: String), do: io.write(text)
  on Mouse(_: Mouse), do: None
  on Resized(_: Size), do: None
end

fn main() do
  match terminal.run(terminal -> spawn Menu(terminal)) do
    Ok(_) -> io.print("bye")
    Err(why) -> io.print(why)
  end
end
```

Write with `io.write`, and move the cursor and set colours with the escape sequences of terminals. `strings.width` says
how many columns a text takes. However the program ends, the terminal is as it was before.

```etn
pub struct Size do
  rows: Int
  columns: Int
end
```

The size of the window, in characters.

```etn
pub type Key =
  | Char(text: String)
  | Ctrl(letter: String)
  | Alt(text: String)
  | Enter
  | Tab
  | BackTab
  | Backspace
  | Escape
  | ArrowUp
  | ArrowDown
  | ArrowLeft
  | ArrowRight
  | Home
  | End
  | PageUp
  | PageDown
  | Insert
  | Delete
  | Function(number: Int)
  | Released(key: Key)
```

A key. With Shift, Ctrl or Alt, arrows and the other keys without a letter are the same as without.
- `Char`: One character, also a space, as the keyboard makes it: with Shift it is `A`.
- `Ctrl`: A letter with Ctrl, in lower case. Terminals send the same for Ctrl-I and Tab, Ctrl-M and Enter, and Ctrl-H and Backspace.
- `Alt`: A character with Alt.
- `BackTab`: Tab with Shift.
- `Function`: `Function(1)` is F1.
- `Released`: Only with `releases: true`: the key is not pressed any more. A character is the one without Shift, Ctrl or Alt.

```etn
pub struct Mouse do
  kind: MouseKind
  row: Int
  column: Int
  button: MouseButton = NoButton
end
```

What happened with the mouse, and where. Rows and columns count from 0.
- `button`: The button of `Press` and `Release`. With `Move`, the one that is down, or `NoButton`.

```etn
pub type MouseButton = LeftButton | MiddleButton | RightButton | NoButton
```

A button of the mouse.

```etn
pub type MouseKind = Press | Release | ScrollUp | ScrollDown | Move
```

What the mouse did.
- `Move`: Only with `mouse_moves: true`.

```etn
pub protocol Receiver do
  on Key(key: Key)
  on Pasted(text: String)
  on Mouse(mouse: Mouse)
  on Resized(size: Size)
end
```

The program has an actor for the terminal, which implements this protocol.
- `Pasted`: Somebody pasted a text. Its keys do not come one by one.
- `Mouse`: Only with `mouse: true`.

```etn
pub struct Settings do
  full_screen: Bool = false
  mouse: Bool = false
  mouse_moves: Bool = false
  releases: Bool = false
end
```

How to use the terminal.
- `full_screen`: Whether the app has a screen of its own, which is empty at first. What was there before comes back at the end.
- `mouse`: Whether clicks come to the app. Then nobody can select text with the mouse as usual.
- `mouse_moves`: Whether the app also gets a `Move` for each character that the mouse passes. This includes `mouse`.
- `releases`: Whether the app also gets `Released(key)`, as for a game. It needs a terminal with the keyboard protocol of kitty, like
kitty, foot, Ghostty and WezTerm. All others never send one.

```etn
pub actor Terminal(settings: Settings, start: fn(Address[Terminal]) Address[Receiver])
  on Close
```

The terminal, as returned by `open`.
- `Close`: Gives the terminal back, after all messages that were sent before.

| Function | What it does |
| --- | --- |
| `fn is_terminal() Bool` | Returns whether somebody sits in front of this program: input and output are a terminal, and no file or pipe. |
| `fn size() Option[Size]` | Returns the size of the window, or `None` if the output is no terminal. |
| `fn read_secret(question: String) Result[String, String]` | Asks for a password or a key, and shows nothing of what is typed. If the input is no terminal, it is the next line. |
| `fn run(start: fn(Address[Terminal]) Address[Receiver]) Result[Void, String]` | Does the same as `open`, and waits until the app has ended. Most programs do that in `main`. If the app crashed, this is an `Err` that says why, as the log went to a screen that is gone. |
| `fn run(settings: Settings, start: fn(Address[Terminal]) Address[Receiver]) Result[Void, String]` | The same with settings: `terminal.run(terminal.Settings(full_screen: true), start)`. |
| `fn open(start: fn(Address[Terminal]) Address[Receiver]) Result[Address[Terminal], String]` | Takes the terminal, so every key arrives at once. `start` returns the actor of the program that receives them. If one of the two ends, so does the other. An `Err` means that there is no terminal, or another actor has it. |
| `fn open(settings: Settings, start: fn(Address[Terminal]) Address[Receiver]) Result[Address[Terminal], String]` | The same with settings: `terminal.open(terminal.Settings(full_screen: true), start)`. |

### time

Clocks, dates, time zones and sleeping. All durations are in milliseconds, and a moment is a Unix timestamp: the
milliseconds since 1970. It is the same everywhere, and only a date depends on the time zone. Without
a `Zone` dates are in UTC.

```etn
pub struct Date do
  year: Int
  month: Int = 1
  day: Int = 1
  hour: Int = 0
  minute: Int = 0
  second: Int = 0
  millisecond: Int = 0
end
```

A calendar date with a time of day. Months and days start at 1.

```etn
pub struct Zone do
  name: String
end
```

A time zone, with its past and future changes of the clocks. `time.zone` returns one.

| Function | What it does |
| --- | --- |
| `fn sleep(ms: Int)` | Suspends the current actor for `ms` milliseconds, or forever with `time.infinity`. |
| `fn now() Int` | Returns the current Unix timestamp in milliseconds. The clock can be set, so measure durations with `time.ticks`. |
| `fn ticks() Int` | Returns the milliseconds of a monotonic clock, which never goes back. Only the difference of two values has a meaning. |
| `fn pause()` | Pauses the clock of a test, so it never has to wait: time stands still while an actor runs, and as soon as all of them wait, it jumps to the next timer. This crashes outside of tests. - This applies to `time.sleep`, `cast ... after`, timeouts, `time.now` and `time.ticks`, and to all that is built on them, like `cron`, `jobs` and the values in `kv` that expire. The clock of a database itself is still that of the system. - While something from outside can still come, time passes as usual: there is a file, a database or another program at work, or a connection or a port is open. So a `call` does not time out only because a query takes a while. - Call it first in a test. The next test begins with the usual clock again. |
| `fn date(moment: Int) Date` | Converts a timestamp to a date in UTC. |
| `fn moment(date: Date) Int` | Converts a date in UTC to a timestamp. Fields out of range overflow into the next one, so the 32nd of January is the first of February: `date with (day: date.day + 30)` is 30 days later. |
| `fn weekday(moment: Int) Int` | Returns the day of the week, from 1 for Monday to 7 for Sunday. |
| `fn to_iso(moment: Int) String` | Formats a timestamp as ISO 8601 in UTC: `2026-12-24T07:27:35.599Z`. |
| `fn parse_iso(text: String) Option[Int]` | Parses an ISO 8601 string like `2026-12-24` or `2026-12-24T07:27:35+07:00`, or returns `None` if it is invalid. Without an offset it is UTC. |
| `fn zone(name: String) Result[Zone, String]` | Returns the time zone with a name like `Asia/Jakarta` or `UTC`, or an `Err` if it is unknown. The time zone database comes from the system, and in a small container the package `tzdata` may be missing. |
| `fn local_zone() Zone` | Returns the time zone of this computer, or that of the variable `TZ`. If neither is set, it is UTC. |
| `fn offset(moment: Int, zone: Zone) Int` | Returns the offset of a time zone from UTC at a moment, in milliseconds. |
| `fn date(moment: Int, zone: Zone) Date` | Converts a timestamp to the local date and time in a zone. |
| `fn moment(date: Date, zone: Zone) Int` | Converts a local date and time in a zone to a timestamp. When clocks are set back, some times occur twice, and the first one is used. When they are set forward, some times are skipped, and then the result is as much later. |
| `fn weekday(moment: Int, zone: Zone) Int` | Returns the day of the week in a zone, from 1 for Monday to 7 for Sunday. |
| `fn to_iso(moment: Int, zone: Zone) String` | Formats a timestamp as ISO 8601, with the local time and the offset of a zone. |
| `fn format(moment: Int, pattern: String) String` | Formats a timestamp in UTC by a pattern. For people, the module `locales` writes dates as they are used to. \| In the pattern \| Stands for \| \| --- \| --- \| \| `yyyy`, `yy` \| the year: `2026`, `26` \| \| `MM`, `M` \| the month: `07`, `7` \| \| `MMMM`, `MMM` \| its name: `July`, `Jul` \| \| `dd`, `d` \| the day: `05`, `5` \| \| `EEEE`, `EEE` \| the day of the week: `Sunday`, `Sun` \| \| `HH`, `H` \| the hour from 0 to 23 \| \| `hh`, `h`, and `a` \| the hour from 1 to 12, and `AM` or `PM` \| \| `mm`, `ss`, `SSS` \| minutes, seconds and milliseconds \| \| `XXX` \| the offset from UTC: `+07:00` or `Z` \| \| `'at'` \| exactly this text. `''` is one quote \| Everything that is no letter stands for itself. These are the patterns of Unicode, as in Java and Swift, so a year is `yyyy` and not `YYYY`. An unknown letter crashes. |
| `fn format(moment: Int, pattern: String, zone: Zone) String` | The same with the local time of a zone. |
| `fn format(moment: Int, pattern: String, zone: Zone, months: List[String]) String` | The same with the names of the months in another language, for `MMMM` and `MMM`. `locales.months` returns them. |
| `fn parse(text: String, pattern: String) Result[Int, String]` | Parses a date and time in UTC by a pattern, as in `format`, and returns the timestamp. What the pattern does not have is the first possible: the 1st, or midnight. `yy` is a year from 1970 to 2069. Upper and lower case are the same in names. An `Err` says what is wrong, and a date that does not exist is wrong too. |
| `fn parse(text: String, pattern: String, zone: Zone) Result[Int, String]` | The same for the local time in a zone. With `XXX` in the pattern, the offset in the text counts. |
| `fn parse(text: String, pattern: String, zone: Zone, months: List[String]) Result[Int, String]` | The same with the names of the months in another language, for `MMMM` and `MMM`. With `locales.months` and `locales.short_months`, both kinds can be there. |

### toml

Decoding of TOML 1.0, the format of many configuration files. It uses the same `Json` as the module `json`.

```eciton
struct Settings do
  name: String
  ports: List[Int] = []
end
settings: Result[Settings, String] = toml.read("name = 'tea'\nports = [80, 443]")
```

| Function | What it does |
| --- | --- |
| `fn read[A](text: String) Result[A, String]` | Decodes TOML directly into a type, as `json.read` does. Dates and times arrive as a `String`, which `time.parse_iso` can read. |
| `fn parse(text: String) Result[Json, String]` | Parses TOML into a `Json`, whose outermost value is always an `Object`. Dates and times are a `Text`, and `inf` and `nan` are an error, as JSON does not have them. The error says where the syntax is invalid. |

### topics

Publish/subscribe (pub/sub). The publisher does not know the subscribers, and nobody has
to keep a list: a page shows an order as soon as it changes, a cache invalidates its entries.

```eciton
ORDERS: Topic[Order] = topics.topic("orders")

actor Page do
  on Start, do: follow(self)
  on Changed(order: Order), do: io.print("order #{order.id} is paid: #{order.is_paid}")
end

fn follow(page: Address[Page]) do
  topics.watch(ORDERS, order -> page |> cast Changed(order))
end

fn pay(order: Order) do
  topics.publish(ORDERS, order with (is_paid: true))
end
```

Messages only reach current subscribers, and are not stored. For delivery that must not fail, use
`jobs`, and what is needed later belongs in a database.

```etn
pub struct Topic[T] do
  name: String
  is_across: Bool
end
```

A topic with messages of type `T`. The same name always means the same topic, so a
constant is a good place for it.

```etn
pub actor Watch(owner: Address, begin: fn() Result[Bool, String], work: fn() Bool)
  on Close
```

A subscription, as returned by `watch`.
- `Close`: Cancels the subscription.

| Function | What it does |
| --- | --- |
| `fn topic[T](name: String) Topic[T]` | Returns the topic with this name in this program. Its values can be of any type, except for those that only have a meaning locally, like functions and tables. |
| `fn across_nodes[T](name: String) Topic[T]` | Returns a topic for all nodes of a cluster: subscribers on other nodes get the messages too. Without a cluster it is like `topic`. |
| `fn publish[T](topic: Topic[T], value: T)` | Publishes a value to all subscribers, including the calling actor if it is one. It does not block, and costs next to nothing without subscribers. |
| `fn watch[T](topic: Topic[T], tell: fn(T)) Address[Watch]` | Subscribes to a topic, until the calling actor ends, or the returned address gets a `Close`. `tell` is called for every value, and usually sends a message, of a type that the receiver chooses: `topics.watch(ORDERS, order -> page \|> cast Changed(order))`. - The values that one actor publishes arrive in order. - `tell` runs in its own actor. If it is too slow, up to 1,000 values or 16 MB are buffered. After that the oldest ones are dropped, with a warning in the log. The publisher and other subscribers are not affected. - Values from another node can be lost if the connection to it breaks. |

### totp

Codes for a log-in with two steps: six digits that change every 30 seconds, as Google Authenticator, 1Password and other
apps show them (RFC 6238).

```eciton
secret = totp.new_secret()                       # store it with the user, encrypted with `crypto.seal`
totp.url(secret, "Tea shop", "ada@example.com")  # show it as a QR code, once
totp.check(secret, code, None) |> options.is_some  # => true
```

| Function | What it does |
| --- | --- |
| `fn new_secret() String` | Returns a random secret for one user, with 160 bits, in the letters that apps expect. |
| `fn url(secret: String, issuer: String, account: String) String` | Returns the address that an app reads from a QR code. `issuer` is the name of your program, and `account` that of the user. |
| `fn code(secret: String, moment: Int) String` | Returns the code at a point in time. It crashes if the secret is invalid. |
| `fn check(secret: String, code: String, last: Option[Int]) Option[Int]` | Checks the code that a user has typed. The one before and the next one are valid too, as clocks differ. Returns the number of the time step if it is right: store it with the user, and hand it in as `last` the next time, so nobody can use a code twice. A code only has a million possibilities, so also limit the attempts, with `http.Limiter`. |

### traces

Distributed tracing: follows one request through all actors that take part in it, and into other servers.

```eciton
receipt = traces.span("charge card", {"order": order}, () -> charge(order))
```

It needs an OpenTelemetry collector: `OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318`.
Without one, these functions do nothing and cost next to nothing.

Most spans are created automatically: for each request to an `HttpServer`, for each request to
another server, for each `call` and `cast` that follows from them, and for each task. Log messages of the
program belong to the current span.

| Function | What it does |
| --- | --- |
| `fn span[A](name: String, work: fn() A) A` | Runs a function in its own span, with a name that says what it does. Outside of any request it starts a new trace. |
| `fn span[A, B](name: String, values: B, work: fn() A) A` | The same with attributes, which describe the span: a map, or a struct if they have different types. |
| `fn note[A](values: A)` | Adds attributes to the current span. In a route, that is the span of the request. |
| `fn rename(name: String)` | Renames the current span. In a route, that is the span of the request, which is only called `GET` without this: `traces.rename("GET /users/:id")`. |
| `fn id() Option[String]` | Returns the id of the current trace, for example to show it to a user who reports a problem. |

### udp

UDP: single packets, without a connection. A packet arrives as a whole or not at all, and nobody hears if one gets lost, so
it is for protocols that can bear that, like DNS, metrics and games. Everything else is easier with `tcp`.

```etn
pub struct Peer do
  address: String
  port: Int
end
```

One end of the exchange: an IP address and a port.

```etn
pub protocol Receiver do
  on Received(data: Bytes, from: Peer)
end
```

The program has an actor for each `UdpSocket`, which implements this protocol to receive packets.

```etn
pub actor UdpSocket(address: String, port: Int, start: fn(Address[UdpSocket]) Address[Receiver])
  on Send(data: Bytes, to: Peer) Result[Void, String]
  on Port Int
  on Close
```

A port for UDP. `address` is one of this machine, like `127.0.0.1` for programs on the same one, or `::` for all of
them. Port 0 picks any free port. `start` returns the actor of the program that receives the packets. If one of the
two ends, so does the other. The next packet is received when that actor has handled the last one, and the operating
system drops what does not fit into its buffer meanwhile.

```eciton
actor Echo(socket: Address[UdpSocket]) do
  on Received(data: Bytes, from: Peer), do: cast Send(data, from) on socket
end

fn main() do
  echo = spawn UdpSocket("127.0.0.1", 0, socket -> spawn Echo(socket))
  io.print(udp.ask("localhost", call Port on echo, b"hello", 5_000))  # => Ok(b"hello")
end
```
- `Send`: Sends a packet to an address, as in `Received` or from `udp.peer`. It can have about 65,000 bytes, and up to 1,200
get through every network. An `Err` means that it was not sent, and `Ok` not that it arrived.
- `Port`: Returns the port.
- `Close`: Closes the port, after all messages that were sent before.

| Function | What it does |
| --- | --- |
| `fn ask(host: String, port: Int, data: Bytes, limit: Int) Result[Bytes, String]` | Sends a packet and waits for one packet back from there, with a timeout in milliseconds. `host` is a name or an address. Without a response it is an `Err`, and the caller decides whether to ask again. |
| `fn peer(host: String, port: Int) Result[Peer, String]` | Looks up a host, for `Send`. |

### urls

URLs: their parts, query parameters, and percent-encoding. `http` reads its addresses with the same code, so a host that a program
has checked is the one that is connected to.

```eciton
url = urls.parse("https://shop.example/search?q=green+tea&page=2") |> results.unwrap
io.print(url.host, url.path)                      # => shop.example /search
urls.get(url, "q")                                # => Some("green tea")
url |> urls.put("page", "3") |> urls.write        # => "https://shop.example/search?q=green%20tea&page=3"
```

```etn
pub struct Url do
  scheme: String = "https"
  host: String
  port: Option[Int] = None
  path: String = "/"
  query: List[(String, String)] = []
  fragment: Option[String] = None
  user: Option[String] = None
  password: Option[String] = None
end
```

The parts of a URL. `path` is as written, so a `/` within a segment stays `%2F`. All others are decoded. `port` is `None` if
the URL has none, and the usual one of the scheme applies.

| Function | What it does |
| --- | --- |
| `fn parse(text: String) Result[Url, String]` | Parses an absolute URL, with a scheme and `://`. Scheme and host become lower case, and characters that need it are percent-encoded. An address without a host, like `mailto:ada@example.com`, is an `Err`, and so are names with letters outside of ASCII, which have to be written in Punycode. |
| `fn write(url: Url) String` | Returns a URL as a string. Everything is encoded where it needs to be. |
| `fn get(url: Url, name: String) Option[String]` | Returns the first query parameter called `name`, or `None` if there is none. |
| `fn put(url: Url, name: String, value: String) Url` | Returns `url` with one query parameter called `name`. Others with this name are removed. |
| `fn join(base: String, link: String) Result[String, String]` | Resolves a link that stands on the page `base`, as a browser does it. A link that leads to no address with a host, like `javascript:...`, is an `Err`. |
| `fn encode(text: String) String` | Encodes a string so that it is safe in any part of a URL. |
| `fn decode(text: String) String` | Decodes percent-encoding, the inverse of `urls.encode`. A string that is not encoded correctly stays as it is. |
| `fn encode_query(pairs: List[(String, String)]) String` | Encodes query parameters. `maps.entries` turns a map into such a list. |
| `fn decode_query(text: String) Result[List[(String, String)], String]` | Decodes query parameters, in their order. A `+` is a space. `maps.from` turns them into a map, where the last one wins. |

### validations

Validation rules for the values of a type, as annotations in its declaration.

```eciton
struct SignUp do
  @validations.Min(Fixed(3))
  @validations.Max(Config("MAX_NAME_LENGTH"))
  name: String
  @validations.Email
  email: String
end
```

On their own the annotations do nothing. `validations.json`, `validations.form` and `validations.check` evaluate them,
and report all errors, not only the first one. A rule is written before a field or
before a `newtype`, and then it applies wherever that type is used. For an `Option` it only applies
to a value in `Some`.

For rules that no annotation can express, implement the trait `Rules`. All of these functions evaluate it too:

```eciton
struct Trip do
  from: Int
  to: Int
end

impl Rules for Trip do
  fn of(trip), do: [At("to", trip.from <= trip.to, "is before the start")]
end
```

```etn
pub type Limit =
  | Fixed(value: Int)
  | Config(key: String)
```

The source of the limit in a rule: a constant, or a configuration key that is looked up
each time a value is validated.

```etn
pub annotation Min(limit: Limit)
```

The minimum of a number, or the minimum number of characters, bytes, items or entries.

```etn
pub annotation Max(limit: Limit)
```

The maximum of a number, or the maximum number of characters, bytes, items or entries.

```etn
pub annotation Email
```

A string in the format of an email address. Only sending a mail tells whether it exists.

```etn
pub annotation Url
```

A string that is a URL, with `http://` or `https://`.

```etn
pub annotation Pattern(pattern: String, message: String)
```

A string that matches a pattern of the module `regex` as a whole, and the error message if it does not:
`@validations.Pattern(r"[a-z0-9-]+", "only has small letters, digits and `-`")`.

```etn
pub type Rule =
  | Holds(is_true: Bool, message: String)
  | At(field: String, is_true: Bool, message: String)
```

A condition that has to be true, and the error message if it is not. The problem of `Holds` is reported for the
whole value, and that of `At` for a field of it, or for something in there, like `lines[2]`.

```etn
pub trait Rules do
  fn of(value: Self) List[Rule]
end
```

Custom rules of a type, for a value or between its fields. They apply wherever the
type is used. All of them are evaluated each time, also if others have failed already.

```etn
pub struct Problem do
  path: String
  message: String
end
```

A validation error, with its path: `address.lines[2]`. The path of the whole value is empty.

| Function | What it does |
| --- | --- |
| `fn json[A](text: String) Result[A, List[Problem]]` | Decodes JSON directly into a type, and validates it. The rules are evaluated after all types have been checked. |
| `fn json[A](text: String, look: fn(String) Option[Int]) Result[A, List[Problem]]` | The same for rules with a `Config`: `look` returns the limit for a key, for example by calling an actor. It is called once for every key. If it returns `None`, the rule counts as failed. |
| `fn form[A](text: String) Result[A, List[Problem]]` | Decodes and validates the body of an HTML form. An empty field is `None` in an `Option`, a checkbox is a `Bool`, and a `List` has all fields with its name. |
| `fn form[A](text: String, look: fn(String) Option[Int]) Result[A, List[Problem]]` | The same for rules with a `Config`. |
| `fn check[A](value: A) Result[A, List[Problem]]` | Validates an existing value, and returns it. |
| `fn check[A](value: A, look: fn(String) Option[Int]) Result[A, List[Problem]]` | The same for rules with a `Config`. |

### xml

Reading and writing XML 1.0, as in RSS feeds, sitemaps, SOAP and the files of other programs.

```eciton
feed = xml.parse("<feed><post id='1'>Tea &amp; cake</post><post id='2'>Milk</post></feed>")?
xml.all(feed, "post") |> lists.map(xml.text)  # => ["Tea & cake", "Milk"]
```

A document cannot declare entities of its own. Those can blow up a small document into gigabytes, or read files of the
server, so `parse` refuses them.

```etn
pub struct Element do
  name: String
  attributes: List[(String, String)] = []
  children: List[Node] = []
end
```

An element with its attributes, in the order in which they are written. A name keeps its prefix, as in `soap:Body`.

```etn
pub type Node =
  | Child(element: Element)
  | Text(text: String)
```

What is inside an element.

| Function | What it does |
| --- | --- |
| `fn parse(text: String) Result[Element, String]` | Parses a document and returns its outermost element. Comments and instructions like `<?xml ...?>` are left out, and whitespace between elements stays, as text. An `Err` says in which line the mistake is. |
| `fn write(element: Element) String` | Writes a document in UTF-8. An `Element` without children becomes one tag, like `<br/>`. Names have to be valid, and so do not take them from users. |
| `fn escape(text: String) String` | Escapes the characters that have a meaning in XML. `write` does that by itself. Control characters, which XML cannot contain, are left out. |
| `fn text(element: Element) String` | Returns all text inside of an element, also that of the elements in it. |
| `fn first(element: Element, name: String) Option[Element]` | Returns the first element with this name directly inside of `element`. |
| `fn all(element: Element, name: String) List[Element]` | Returns all elements with this name directly inside of `element`. |
| `fn elements(element: Element) List[Element]` | Returns all elements directly inside of `element`, without the text between them. |
| `fn attribute(element: Element, name: String) Option[String]` | Returns the value of an attribute. |

### yaml

Encoding and decoding of YAML 1.2. It uses the same `Json` as the module `json`.

```etn
pub annotation Name(value: String)
```

Sets the name of a field or a variant in YAML, if it differs.

| Function | What it does |
| --- | --- |
| `fn read[A](text: String) Result[A, String]` | Decodes YAML 1.2 directly into a type, as `json.read` does. |
| `fn parse(text: String) Result[Json, String]` | Parses YAML 1.2 into a `Json`. The error says where the syntax is invalid. |
| `fn parse_all(text: String) Result[List[Json], String]` | Parses a string with several documents, separated by `---`. |
| `fn write[A](value: A) String` | Serializes any value as YAML. |

## 8. Rules That Always Hold

These have one sensible answer, so the design does not ask. An implementation has to follow them all the same.

### Values and types

- `==` is structural equality, never identity.
- Comparing two types that can never be equal does not compile.
- The only implicit conversion is from Int to Float or Decimal, and they are compared by value. Every other conversion is explicit, as in `math.to_int(x)` or `strings.from(x)`.
- Int is a signed 64-bit integer. Float is a 64-bit IEEE 754 number.
- I8 to I64 and U8 to U64 have exactly that many bits. Overflow is a crash, and a conversion that overflows is always a crash. They mix neither with Int nor with each other.
- Decimal keeps every digit, so 1.10 stays 1.10 and equals 1.1. Only a division with a repeating result is truncated, after 28 digits. It is made from a string or an integer, never implicitly from a Float.
- Division by zero is a crash.
- `%` takes the sign of the dividend.
- Strings are UTF-8 and immutable. Indexes start at 0.
- Bytes are immutable, and never convert to a String implicitly. A byte is an integer from 0 to 255, and `\xff` is the escape sequence for one.
- `r"\d+"` is a raw string, so a backslash is literal and there is no interpolation. One with quotes in it is written `r"""..."""`. In any other string, an unknown escape sequence with a letter or digit is an error.
- `html"..."` and `html"""..."""` are HTML templates, of the type `Html` in the module `html`. In `html"<p>#{name}</p>"` the value is escaped, whatever is in it. An `Html` is inserted as it is, and so does a list of them or an Option of one. `html.Html(text)` makes one of any string, without escaping.
- A value stands between tags, or in the quotes of an attribute. There a Bool or an Option can be the whole value, and decides whether the attribute is present: `checked="#{is_done}"`. In `<script>`, in `<style>`, in the name of a tag or an attribute, and in event handlers like `onclick`, a value does not compile. In `style` only a number does.
- A URL that starts with a value, as in `href`, is checked at runtime: one that could run code, like `javascript:`, becomes `about:invalid#`. The URL of a script has to start with a literal: `src="/assets/...`. A template that ends inside of a tag, a comment or quotes does not compile.
- A backslash escapes `#{`, so there is no interpolation. Multiline strings stand between `"""` and lose their indentation.
- Maps keep insertion order, which does not matter for equality. Any value can be a key.
- A condition has to be Bool. There are no truthy or falsy values.
- Type arguments are inferred and never written in a call. `List[Int]` is not a `List[Float]`.

### Data types

- Fields that every variant has can be read directly. Others need a match on the variant first.
- A tuple has a lexicographic ordering if all of its elements have one. Lists and structs have none, and `lists.sort_by` takes a tuple to sort them by several keys.
- A function without a return type returns `Void`. `Ok()` is a success without a value.
- A default value is evaluated again for every value that needs it. It can use constants and functions, but not the other fields.
- Fields can be given in any order.
- A variant can be constructed and destructured by position, without the names of its fields: `Rect(3, 4)`. A struct always needs them. Fields at the end that have a default can be omitted.
- A pattern resolves the name of a variant in the type of its value. So two modules can have variants with the same name, and no pattern has to qualify it. It can, with the module in front: `Err(users.NotFound)`.
- Types, their variants and actors need no module in front, also where a value is constructed. They have to be qualified, as in `row: users.Row`, where several imported modules have this name: the compiler asks which one is meant.
- The arguments of a message are positional, like those of a function.
- A binding can destructure a value if its type has one variant. Several variants need a match.
- A newtype has none of the operations of its inner type: no addition, no concatenation. `UserId(5)` wraps a value, and `.value` or a pattern unwraps it. It has no runtime cost.
- A trait lists functions without their bodies. `Self` is the type that implements the trait, and every function takes at least one value of it: that value decides which impl runs.
- An impl has all functions of one trait for one type, and nothing else. It can omit the types, because the trait has them. There is at most one impl for every trait and type, and no type implements a trait without one.
- A function of a trait is called by the name of the trait: `Shape.area(circle)`. Values still have no methods, and `area` alone means nothing.
- An impl stands in the module of its trait or in the module of its type. Types that come with the language, like Int and List, get theirs next to the trait.
- A module that imports the one with the trait can use the trait by its own name, without the name of the module.
- A type parameter can have a trait as a bound: `T: Shape` takes every type with an impl. An impl for a generic type can have bounds too, so a list implements a trait if its items do.
- There are no trait objects, so a list cannot hold different types that implement a trait. A sum type does that.

### Names and order

- Functions and types can be used before the line that declares them. Variables cannot.
- A binding is in scope until the end of its block. After that, a shadowed one is visible again.
- Library functions stand in modules, and a file imports those it uses, like `import io`. Constructors like `Some`, functions that crash like `panic`, and the built-in types need no import. A module of the program cannot have the name of one, and a variable with such a name shadows it.
- Translations are in the folder `locales` of a project, with a YAML file for each language, like `locales/en.yaml`. `import texts` makes a module of them, with a function for every text: `welcome: "Hello, {name}!"` is `texts.welcome(locale, name: "Ana")`. Only these functions take arguments by name. `{count}` is an Int and chooses between the forms `zero`, `one` and `other`, by the rules of the language, and every other value is a String. It is an error if a language lacks a text or a value that another one has. `texts.offered()` returns the locales. The simulator has no such folder.
- Values have no methods from the library. A dot is for field access, or for a name in a module.
- `|>` passes a value to the function after it, as the first argument: `x |> f(y)` is `f(x, y)`.
- `?` right after a message applies to its reply: `file !? ReadLine()?` is `(file !? ReadLine())?`, and the expression can go on from there. With `within` it needs the parentheses.
- `?` after a step of `|>` applies to the whole step: `x |> f(y)?` is `f(x, y)?`.
- An unused variable does not compile, unless its line ends with `# --ignore`. A reason can follow. Parameters may stay unused, and `_` is the wildcard for a value to ignore.
- The clauses of a function stand together and are tried from top to bottom. They differ in their patterns, never in their types.
- The signature of a multi-clause function is written once, in a line above the clauses. Modifiers like visibility go there too.
- Clauses have to be exhaustive, and an unreachable one does not compile.
- The same name with another arity is a function of its own, and so it is with messages. Methods always have one arity.
- Handlers can have multiple clauses as well, with patterns for the arguments of a message.
- An arm with a guard may not apply, so exhaustiveness checking ignores it.
- `[first | rest]` destructures a list in a pattern, and constructs one anywhere else.
- `"GET " + path` matches a string with this prefix, and `"/users/" + id + ".json"` one with this suffix as well. One part is a variable, and may be empty. Bytes work the same: `b"\x89PNG" + rest`.
- `<<size: U16, data: Bytes(size) | rest>>` is a binary pattern, and constructs bytes anywhere else. Segments are `U8` to `U64`, `I8` to `I64`, `F32` and `F64` for a Float, `Bits(4)` and `Bytes(4)`, or bytes as they are. Numbers are big-endian, and `Little(U16)` is little-endian.
- A size can use the segments before it, with `+`, `-` and `*`. Bytes that are too short or too long do not match, which is no crash. Without a rest, the pattern has to match all bytes. Bits have to fill whole bytes.
- An integer that overflows its segment is a crash where bytes are constructed. `F32` rounds to single precision, and what is too large becomes infinity. A pattern takes a float out with a name, and cannot compare it with a literal.
- `pattern as name` also binds the whole value, with the type it had before. It can stand anywhere in a pattern. A name alone or `_` needs none.
- `1 or 2` is an or-pattern, which matches if one of its sides does. It can stand anywhere in a pattern. Every side binds the same variables, with the same types. `as` after it binds the whole value, whichever side matched. A side that can never match does not compile.
- The sides are tried from left to right, and a guard is evaluated again for each side that matches.
- After `Circle(..) as c` the variant of `c` is known, so its fields can be read and updated without another match.
- A one-line function holds one statement.
- The body of an anonymous function is one expression or a block. `return` returns from that function, and not from the enclosing one.
- It can also send a message and return nothing: `() -> cast Add(1) on counter`.
- Where the argument is one tuple, an anonymous function can destructure it in its parameters: `(name, price) -> price`. Next to other parameters the tuple has parentheses of its own, to any depth: `(sum, (name, price)) -> sum + price`. Loops do the same: `for (name, (first, last)) in ...`.
- If the type of the argument is unknown, several names for one value make it a tuple. An unused element is like any other unused variable, and `_` ignores it.
- `?` returns early from the innermost function, anonymous or not.
- An anonymous function has no type annotations. Its types are inferred from the function it is passed to.
- Arguments and operands are evaluated from left to right. `and` and `or` short-circuit.
- `&&`, `||` and `!` can be written for `and`, `or` and `not`. A formatter picks one.
- A new line ends a statement, except inside ( ) and [ ], after an operator or a comma, and before `|>` or `.`.
- Top-level constants are initialized before `main` runs, imported files first.
- `main` returns nothing, or `Result[Void, String]` with any error type. If `main` returns an `Err`, the error goes to standard error as a string, and the program ends with exit code 1.
- A loop that always ends in its first iteration does not compile, unless it ends in a crash.
- Branches are tried from top to bottom, and the first match is taken.
- A `match` has to be exhaustive, or it does not compile.

### Errors and crashes

- A crash ends the actor it happens in. In `main` it ends the program with exit code 1.
- A crash cannot be caught. It is for bugs in the program, and errors are for everything that can be expected.
- `?` works in functions that return a Result with the same error type, or an Option. `results.map_err` converts one error into another.
- An open file is an actor. `files.open(path, Adding)` gives an `Address[OpenFile]`, which takes ReadLine, Read, Write, WriteLine, Seek, Size and Close, and every reply is a Result. It is opened for Reading, Writing, Adding or Changing, and closes when the actor that opened it ends.
- Deferred calls run in reverse order, the last one first.

### Tasks and messages

- Messages from one actor to another arrive in the order they were sent. Between different senders there is no order.
- An actor handles one message at a time.
- A handler that changes the state ends with the new values: `reply left with (count: left)` in a call, and `next with (count: left)` where no caller waits for a reply. Both leave the handler, like `return`.
- State that is not named there stays the same. If nothing changes, the value alone is the reply.
- The reply and all changes are evaluated with the old state, and applied at once. An error propagated in there, or a crash, changes nothing.
- `reply` and `next` only stand in a handler, and not in an anonymous function or a `defer` inside of it.
- A message can have type parameters, like a generic function. They are inferred from its arguments, or from how the reply is used. An actor cannot keep a value of a type parameter in its state.
- `delegate work(n)` ends a handler: a separate process computes the reply, and the actor handles the next message. It sees the old state, and `with` changes the state at once, as in `delegate work(n) with (started: started + 1)`.
- A handler with `from caller` after its reply type has the caller as a value, a `Caller` of that type. It can end with `next`, with or without changes, and then the reply is deferred: `actors.reply(caller, value)` sends it, from any actor that has the `Caller`. A value or `reply` still replies at once.
- `actors.reply` returns whether the caller was still waiting: not after another reply, not after the timeout of the call, not when the caller has ended, and not after a cast. The first reply counts.
- A message without a reply type has a `Caller` without a value, and the caller waits until `actors.reply(caller)`, also when the handler just ends.
- If the actor ends, or nobody has the `Caller` any more, the call fails. `from` cannot be combined with `delegate`, nor with a generic message. With multiple clauses, it stands in the line with the types.
- `on Start` of an actor is no message but its initialization: it runs once, before the first message. It has no parameters and no reply, and can do what other handlers can, like `next with`, `stop` or sending the actor itself a message for later. Nobody can send `Start`, and no protocol lists it.
- `spawn` does not wait for `on Start`. Messages that arrive meanwhile wait in the mailbox. A crash in there is a crash of the actor, and after a restart it runs again.
- If a delegated call crashes, the call fails for the caller, and the actor keeps running. Delegated replies are sent in the order in which they finish.
- The sender of a message decides whether to wait for its reply. If it does not, the reply is dropped, also an error. A call without a reply type waits until the message was handled.
- A message without arguments is only its name: `Total` is `Total()`, where it is declared and where it is sent.
- `call Total() on counter` is `counter !? Total()`, and `cast Add(1) on counter` is `counter ! Add(1)`. The timeout or delay comes last: `call Total() on counter within 500` and `cast Add(1) on counter after 500`. A `?` at the end applies to the reply: `call ReadLine() on file?`. An address that needs one of its own stands in parentheses. What follows applies to the reply too, so `call Total() on counter + 1` adds to it. In a pipeline the address comes from `|>`, so there is no `on`, and `cast` returns it: `counter |> cast Add(1) |> call Total()`.
- `actors.cast(to, Message())` is `to ! Message()` and returns the address, and `actors.call(to, Message())` is `to !? Message()`. A third argument is the delay for `after` or the timeout for `within`. The message is written right there, as messages are not first-class values.
- A task is an actor that runs one function. If it crashed, `tasks.await` returns an `Err` with the reason, and the same goes for one that takes more than 5 seconds. A second argument is another timeout in milliseconds. A task that is not done yet can be awaited again. `tasks.map` has no timeout.
- Only the actor that started a task can await it, and once. When that actor ends, its tasks end too. A task that crashes does not crash that actor.
- A table lives outside of all actors, and every actor that has it can access it concurrently, without a message. Values are copied in and out. It lives as long as there is a reference to it, also when the actor that created it has ended, and only in memory.
- Every operation on a table is atomic. Between two of them other actors can change it, so read-modify-write belongs to one actor, or to `tables.add`.
- A `Table` is a subtype of the `View` with the same types, and never the other way. A program cannot construct either directly, and they cannot be serialized.
- `actors.as(who, Guest)` returns the typed address if it points to a Guest, and else no value. That also works for an actor that has ended. An unregistered name has the type of its registry. With a protocol, it accepts every actor that conforms to it.
- A message is type-checked where it is sent: the actor has to accept it, with arguments of the right types. An address of an unknown type can be compared and monitored, but not sent to.
- An actor accepts exactly the messages it has handlers for, so there are no unhandled messages.
- A protocol lists messages, with their parameters and replies. Protocols are structural: every actor that accepts all of them conforms, without declaring it, and it may accept more. Its address is then accepted wherever one of the protocol is expected. Through that only the messages of the protocol can be sent. A registry may have a protocol as its type as well, and then takes every actor that conforms to it.
- A protocol cannot be started and has no state. It is no type of a value either: only addresses have it.
- A registry is a function from names to addresses, and works wherever a function does. `address.name` returns the name. Two addresses are equal if registry and name are.
- With `unless taken`, an actor only starts if its name is free. The address points to the actor registered under the name, so there is no race between looking a room up and starting it. The arguments of the call are evaluated either way.
- The names in a registry `across nodes` are the same on all nodes of a cluster, and its actors get messages from every node. Functions, callers and tables are local to a node, so no message of such an actor can carry them. An actor stays on the node that started it. When that node is gone, every actor that monitors it gets `Down`, and the name is free again. Without a cluster, such a registry is like any other.
- A registry has one type of actor, so `users` always returns the type `Address[User]`.
- An actor that monitors others has to handle `Down`.
- After a restart an actor has its initial state again. The message that crashed it is gone, and the mailbox keeps the others.
- A mailbox holds 16 messages. The sender waits while it is full (backpressure).
- A call has a timeout of 5 seconds. A late reply is dropped.
- A supervisor starts its actors in the order they are listed, and stops them in reverse.
- By default, it gives up after more than 3 restarts in 5 seconds, and always restarts its actors.
- An address belongs to one actor at a time. Taking one that is in use is a crash.
- For a graceful shutdown, every actor that handles `Shutdown` gets this message when the system asks the program to end, in reverse start order. The program waits until they are done, but not forever. It has no arguments, and a program can send it too.
- When every task waits for another one, the program stops and reports a deadlock.
- `time.sleep(time.infinity)` never returns. At the end of `main` it keeps a service running until somebody stops the program.
- `time.infinity` is accepted wherever a number of milliseconds is, so it also disables the timeout of a call. It is no number, so there is no arithmetic with it.

### Tests

- Every test runs isolated, in a program of its own. It fails if it crashes.
- `?` works in a test: an `Err` or a `None` fails it, with the error and its line.
- A file with tests is a module of its own. It imports what it tests and sees only the public API.
- A test in any other file does not compile. Everything in `tests` is for tests only, and never becomes part of the program.

### Serialization

- The return type of `json.read` has to be known where it is called: from an annotation, or from the return type of the enclosing function. A type parameter is not enough.
- A mismatch is an `Err` and never a crash. It starts with the path, as in `tags[1]: expected a string, got 2`.
- Of duplicate keys in the JSON, the last one counts.
- A default value of a field is used where the field is missing, and has to be a literal for that. `null` is None, and nothing else.
- Integer overflow is an error. A Decimal keeps every digit of the JSON. The keys of a Map are strings or integers.
- A sum type is internally tagged: an object with the name of its variant in `type`. A variant without fields is only its name, as a string.
- A newtype like `UserId` is serialized as its inner value. Functions, addresses and open files cannot be serialized: a type with one of them does not compile where it is read.
- `Bytes` are a Base64 string there, as JSON has no binary type.
- An annotation is declared like a type with fields: `annotation Column(name: String)`. `@Column("id")` stands before a type, a variant or a field, and each one only once.
- Annotations are only metadata. They change nothing by themselves, and their arguments are literals.
- `@json.Name("userName")` sets the name of a field or a variant in JSON. Those names have to be unique.
- `User.age` is a reference to the field, a `FieldOf[User, Int]` of the module `reflection`, and so is `users.User.age` with a module in front. A field that is an Option of an Int is a `FieldOf[User, Int]` too, as one compares it with what is inside, and its `kind` says the rest.
- That works for structs and their aliases. A variable, a constant or a trait with the name of the type takes precedence.
- The module `reflection` returns the fields of a type with their names, types, comments and annotations, and constructs a value from a map with one entry for each. That checks everything a literal would, and returns a Result. It cannot call a function by its name, or mutate a value.

### Documentation

- A doc comment belongs to the declaration right below it. With an empty line in between it is an ordinary comment.
- A multi-clause function is documented once, above the first clause.
- The ordinary comment at the top of a file documents its module, if an empty line follows it.
- Doc comments are CommonMark.
- A doctest has its expected result after `# =>`. The tests run it in the scope of its module, and compare the result.
- The generated documentation has only the public API, module by module, in the order of the file.

### Calling C

- A block names a C library, as the system finds it (`"libz.so.1"`) or as an absolute path. It stands at the top level of a file, any number of times, and has at least one function. Libraries are loaded at startup, and the program does not start without them.
- Its functions belong to their file and are never public. There they work like any other, also as first-class values and after `|>`. They have no type parameters, defaults or bodies. `as "name"` is the C symbol of a function, if it has another name.
- A `type` in a block is an opaque pointer that only C can create. It can be compared with `==`, be a key, be sent and be stored. It has no ordering, and cannot be serialized. Other modules can use a public one.
- These types can cross the boundary: I8 to I64 and U8 to U64, `Int` as 64 bits, `Float` as double, `F32` as float, `Bool` as bool, `String` as a null-terminated string, `Bytes` as a pointer to them, a `type` of a block, and newtypes of any of these. Nothing else can. `F32` only has this name in a block and in binary patterns, and is a Float everywhere else.
- A pointer that can be NULL is written `Option[Stream]`. NULL from a function that does not declare it is a crash. So is a string with a `\0` in it, or one from C that is no UTF-8. A returned string is a copy, and the memory of C is untouched.
- `Out[I32]` is an out parameter. It is omitted in the call, and its value is returned. `InOut[I32]` is also passed in. For `Out[Bytes]` a call takes the size of the buffer, and returns all of it. The return value comes first and these follow in their order, as a tuple if it is more than one value. A pointer in there has to declare that it can be NULL, and a string is not allowed there, because its ownership would be unclear.
- A call runs on the scheduler thread and is not preempted. With `on other threads` it runs in a pool of up to 256 threads, and with `on one thread` always on the same one for this library, one call after the other. Then it only blocks the task that calls.
- Variadic functions like `printf` are rejected. No other part of a declaration can be checked against the library, and a wrong one can crash the whole program.
- A package can only have such blocks if the project lists its name in `calls_c`.

### The library for services

- The modules are written in the language itself, as anybody could write them, on top of a few `extern` functions for system calls. So their actors and types follow every rule here, and their signatures are their whole API.
- Tail calls are optimized: they need no more stack, so tail recursion can run forever, also between several functions. That does not hold while the function has a pending `defer`.
- External input is never trusted. Invalid input is an Err, but it cannot crash the program, and memory for each connection is bounded.
- A web server takes 64 KB of headers and 100 of them. A body with more than 1 MB is streamed, and a route has a timeout of 60 seconds, without the time it waits for the body. A WebSocket message has at most 10 MB, and a response from another server at most 100 MB.
- JSON and YAML can be nested 128 levels deep. More is an Err.
- A connection belongs to one actor, and is closed when that actor ends, however it ends.
- A message about a connection is only sent when the last one was handled. This backpressure slows the other side down instead of filling the memory.

## 9. Design Notes

- **Note: Dangling addresses.** The checker knows the registries, but not their entries. Whether "user:7" is registered only shows at runtime.
- **Note: Full mailboxes can deadlock.** Two actors that send to each other while both mailboxes are full wait forever. The simulator reports it as a deadlock.
- **Note: A goroutine cannot be killed from outside.** Stopping an actor has to wait until it has handled its message.
- **Note: A stack overflow ends everything.** A stack overflow in Go ends the whole program, and no supervisor can help. The output has to count the call depth.
- **Note: C goes through cgo.** Such calls are slower, and cross-compiling needs a C compiler for the target.
- **Note: Accidental shadowing.** total = total + n inside a loop is a new binding. The compiler notices because the new one is unused, but not if the loop prints it as well.
- **Note: A service needs main to stay.** Everything stops when main returns, supervisors included. End main with sleep(infinity).
- **Note: C code is not preempted.** The compiler adds no checks to a C function, so a slow one blocks its core. Say \`on other threads\` for those.
- **Note: C does not know your memory model.** A value that C keeps a pointer to has to be kept alive by hand.
- **Synergy: No unhandled messages.** A message that an actor does not accept does not compile, and every accepted one has a handler.
- **Synergy: Pattern matching everywhere.** Functions, match and message handlers destructure values with the same patterns, and the compiler checks that they are exhaustive.
- **Synergy: The scheduler is already there.** Go preempts tasks, also in the middle of a loop.
- **Synergy: No silent failures.** Every error has to be handled, and files are closed however a function returns.
- **Synergy: Reliable by construction.** Static types, Option and Result together make absent values and failures impossible to ignore.
- **Synergy: LL(1)-friendly generics.** List\[T\] parses with a single token of lookahead.
- **Synergy: IDs cannot be mixed up.** An order number where a user number belongs does not compile, and newtypes have no runtime cost.
- **Synergy: Exhaustiveness checking.** The compiler can point at every match that misses a new variant.
- **Synergy: Let it crash.** Actors need no code for every failure: a supervisor restarts them, and their monitors are notified.
- **Synergy: Names outlive crashes.** An address always resolves to the actor registered now, so callers never have to look one up again.
- **Synergy: Nothing to set up.** Building, testing and formatting work the same in every project from the first day.
- **Synergy: Examples stay correct.** A doctest that no longer works fails like any other test.
- **Synergy: No data races.** What one task reads, another cannot change at the same time.
- **Synergy: Data flows left to right.** Pipelines show function composition in the order it runs.

## 10. Sample Code

`user_service.etn`

```etn
import io

pub type User =
  | Admin(name: String, email: Option[String])
  | Member(name: String, email: Option[String])

# An absent email is None, never null
fn contact_line(user: User) String do
  match user.email do
    Some(email) -> email
    None -> "no email"
  end
end

fn find_user(id: Int) Result[User, String] do
  match id do
    1 -> Ok(Admin(name: "Ada", email: Some("ada@example.dev")))
    2 -> Ok(Member(name: "Linus", email: None))
    _ -> Err("user not found")
  end
end

# Errors are values, ? hands them to the caller
pub fn greet_user(id: Int, greeting: String) Result[String, String] do
  user = find_user(id)?
  contact = contact_line(user)
  message = "#{greeting}, #{user.name} <#{contact}>"
  Ok(message)
end

fn report(id: Int) do
  greeting = "Hello"
  match greet_user(id, greeting) do
    Ok(message) -> io.print(message)
    Err(reason) -> io.print("Error:", reason)
  end
end

fn main() do
  for id in 1..3 do
    report(id)
  end
end
```

`values.etn`

```etn
import bytes
import files
import io
import maps
import results
import strings

pub struct Item do
  name: String
  price: Int
end

## The name and price of an item, ready to print
fn price_tag(item: Item, sign: String) String do
  "#{item.name}: #{sign}#{item.price}"
end

fn larger[T: Ord](a: T, b: T) T do
  if a > b do
    a
  else
    b
  end
end

## What a file says
fn read_note(path: String) Result[String, String] do
  defer io.print("Looked for", path)
  files.read(path)
end

fn main() do
  io.print("7 / 2 =", 7 / 2)
  io.print("-7 % 2 =", -7 % 2)
  io.print("0.1 + 0.2 =", Decimal("0.1") + Decimal("0.2"))
  hours = 3
  io.print("Pay:", hours * 12.5)
  io.print("One byte:", U8(250) + 5)
  greeting = "Zoë 👋🏽"
  io.print("Characters:", strings.length(greeting), "First:", strings.chars(greeting)[0])
  io.print("Joined:", "tea" + "pot")
  io.print("Bytes:", bytes.length(b"No\xc3\xabl"))
  stock = {"tea": 3, "jam": 0}
  io.print("Tea:", stock["tea"], "Milk:", maps.has_key(stock, "milk"))
  tea = Item(name: "tea", price: 4)
  io.print(price_tag(tea, "$"))
  sale = tea with (price: 3)
  io.print(price_tag(sale, "€"))
  io.print("Larger:", larger(3, 5))
  io.print("Note:", results.unwrap_or(read_note("notes.txt"), "none"))
end
```

`data_types.etn`

```etn
import io

## Another name for a type that exists
pub alias Seats = Int

## A type of its own: no other Int is a ticket number
pub newtype TicketId = Int

## One shape, with everything in it
pub struct Ticket do
  id: TicketId
  guest: String
  seats: Seats = 1
end

## A type by itself, and a part of the next one
pub struct Card do
  name: String
end

## Several shapes, and one of them has a whole Card in it
pub type Payment =
  | Cash
  | ByCard(card: Card)
  | Voucher(name: String, amount: Int)

fn describe(payment: Payment) String
fn describe(Cash), do: "cash"
fn describe(ByCard(card:)), do: card.name
fn describe(Voucher(name:, ..)), do: "voucher #{name}"

## One function, with its own version for every type that has an impl
trait Titled do
  fn title(item: Self) String
end

impl Titled for Ticket do
  fn title(item), do: item.guest
end

impl Titled for Card do
  fn title(item), do: item.name
end

## Takes any type that has one
fn titled[T: Titled](item: T) String, do: "for #{Titled.title(item)}"

fn main() do
  first = Ticket(id: TicketId(7), guest: "Ada")
  io.print("Ticket:", first.id, first.guest, first.seats)
  same = Ticket(id: TicketId(7), guest: "Ada")
  io.print("Equal:", first == same)
  second = first with (seats: 4)
  io.print("Seats:", second.seats)
  io.print("Smaller:", same.seats < second.seats)
  Ticket(guest:, seats:, ..) = second
  io.print("Taken apart:", guest, seats)
  io.print("Paid with", describe(Cash))
  card = Card(name: "Visa")
  io.print("Paid with", describe(ByCard(card:)))
  io.print("Paid with", describe(Voucher(name: "TEA", amount: 5)))
  io.print("Titles:", titled(second), titled(card))
end
```

`json_data.etn`

```etn
import io
import json

## An annotation of this program. Whoever looks at the type finds it there
annotation Table(name: String)

pub type Role =
  | Guest
  | @json.Name("member") Member(level: Int)

## The type says what the text has to look like
@Table("users")
pub struct User do
  @json.Name("userName")
  name: String
  tags: List[String]
  role: Role = Guest
end

fn read_user(text: String) Result[User, String], do: json.read(text)

fn show(found: Result[User, String]) do
  match found do
    Ok(user) -> io.print(json.write(user))
    Err(why) -> io.print(why)
  end
end

fn main() do
  show(read_user("""{"userName": "Ada", "tags": ["math", "code"], "role": {"type": "member", "level": 3}}"""))
  show(read_user("""{"userName": "Linus", "tags": [1]}"""))
  show(read_user("""{"nobody": true}"""))
end
```

`control_flow.etn`

```etn
import io
import lists

fn grade(score: Int) String do
  if score < 0 do
    return "invalid"
  end
  if score >= 90 do
    "A"
  elsif score >= 75 do
    "B"
  else
    "C"
  end
end

## Nothing can be reassigned, so a function calls itself
fn doublings(size: Int, times: Int) Int do
  if size > 100 do
    times
  else
    doublings(size * 2, times + 1)
  end
end

## Returns to leave both loops at once
fn find_six() do
  for row in 1..3 do
    for col in 1..3 do
      if row * col == 6 do
        io.print("Found", row, col)
        return
      end
    end
  end
end

fn main() do
  io.print(grade(95), grade(60), grade(-1))
  names = ["Ada", "Linus"]
  for i, name in names do
    io.print(i, name)
  end
  even = 1..3 |> lists.map(n -> n * 2)
  io.print(even)
  times = doublings(3, 0)
  pace = if times > 9 do
    "slow"
  else
    "fast"
  end
  io.print(times, pace)
  find_six()
end
```

`health_check.etn`

```etn
import http
import io
import lists
import time

registry checkers: HealthChecker

pub actor HealthChecker do
  state watched: List[String] = []

  on Watch(url: String) do
    next with (watched: lists.append(watched, url))
  end

  on Report List[String], do: watched |> lists.map(check)
end

pub supervisor App do
  restart one
  child HealthChecker() as checkers("checker:1")
end

fn check(url: String) String do
  match http.get(url) do
    Ok(res) -> "#{url} #{res.status}"
    Err(why) -> "#{url}: #{why}"
  end
end

fn main() do
  spawn App()
  checker = checkers("checker:1")
  # Watch is sent and forgotten; Report waits for its reply
  cast Watch("/api/v1/health") on checker
  cast Watch("/api/v1/ready") on checker
  report = call Report on checker
  for line in report do
    io.print(line)
  end
  # The program ends with main, so a service keeps main asleep
  time.sleep(time.infinity)
end
```

`crashes.etn`

```etn
import io

registry counters: Counter

pub actor Counter do
  state count: Int = 0

  on Add(n: Int) do
    if n < 0 do
      panic("negative amount")
    end
    next with (count: count + n)
  end

  on Total Int, do: count
end

pub supervisor App do
  restart one
  child Counter() as counters("counter:1")
end

fn main() do
  spawn App()
  counter = counters("counter:1")
  monitor counter
  cast Add(5) on counter
  io.print("Total", call Total on counter)
  cast Add(-1) on counter
  # Whoever monitors an actor is told how it ended
  receive do
    Down(_, reason) -> io.print("Down:", reason)
  end
  # It started over with its first state
  io.print("Total", call Total on counter)
end
```

`prices.etn`

````etn
# Prices, in whole cents.
# Nothing is rounded before the end.

import io

## What several of the same cost.
## `price` is what one costs, in cents.
## `count` is how many there are.
## Returns the sum.
##
## ```
## total(10, 3)  # => 30
## ```
pub fn total(price: Int, count: Int) Int, do: price * count

## Takes a tenth off.
##
## ```
## reduced(30)  # => 27
## ```
pub fn reduced(price: Int) Int, do: price - tenth(price)

# Nobody outside sees this one, so an ordinary comment is enough
fn tenth(price: Int) Int, do: price / 10

fn main() do
  sum = total(10, 3)
  io.print(sum)
  io.print(reduced(sum))
end
````

## 11. Starter EBNF Grammar

```ebnf
(* Eciton grammar, ISO-style EBNF *)

(* Structure *)
program       = { import | declaration | test | binding , terminator } ;
import        = "import" , source , terminator ;
source        = string | identifier , { "." , identifier } ;
test          = "test" , string , block ;
block         = "do" , { statement } , "end"   (* value: last expression *) ;
statement     = simple , terminator | compound ;
terminator    = ";" | NEWLINE ;
simple        = defer | binding | return | leave | send | next | reply | delegate | watch
                | "stop" | expression ;
compound      = if | match | loop | receive ;

(* Declarations *)
declaration   = function | extern | struct | variants | alias | newtype | annotation |
                trait | impl | actor | protocol | supervisor | registry ;
visibility    = "pub" ;
signature     = [ visibility ] , "fn" , identifier , [ type_params ] , "(" , [ params ] ,
                ")" , [ type ] ;
function      = signature , body
                | [ signature , terminator ] , version , { version }   (* one name, one
                arity *) ;
version       = [ visibility ] , "fn" , identifier , "(" , [ patterns ] , ")" , [
                condition ] , body ;
patterns      = pattern , { "," , pattern } ;
body          = block | "," , "do" , ":" , statement ;
extern        = "extern" , string , [ "on" , ( "one" , "thread" | "other" , "threads" ) ] ,
                "do" , { c_type } , { c_function } , "end"   (* types and functions in
                any order *) ;
c_type        = [ visibility ] , "type" , type_name , terminator ;
c_function    = "fn" , identifier , "(" , [ params ] , ")" , [ type ] , [ "as" , string ] ,
                terminator   (* its name in C *) ;
type_params   = "[" , type_param , { "," , type_param } , "]" ;
type_param    = type_name , [ ":" , type_name , { "+" , type_name } ] ;
params        = param , { "," , param } ;
param         = typed_name | "self" ;
typed_name    = identifier , [ ":" , type ] ;
struct        = { note } , [ visibility ] , "struct" , type_name , [ type_params ] , "do" ,
                { field_decl , ( "," | ";" | NEWLINE ) } , "end" ;
variants      = { note } , [ visibility ] , "type" , type_name , [ type_params ] , "=" ,
                [ "|" ] , variant , { "|" , variant } , terminator ;
variant       = { note } , type_name , [ fields ] ;
fields        = "(" , [ field_decl , { "," , field_decl } ] , ")" ;
field_decl    = { note } , typed_name , [ "=" , expression ] ;
annotation    = [ visibility ] , "annotation" , type_name , [ "(" , params , ")" ] ,
                terminator ;
note          = "@" , [ identifier , "." ] , type_name , [ "(" , [ literal , { "," ,
                literal } ] , ")" ] , [ NEWLINE ]   (* `literal` is any value without a
                calculation *) ;
alias         = [ visibility ] , "alias" , type_name , [ type_params ] , "=" , type ,
                terminator   (* the same type *) ;
newtype       = { note } , [ visibility ] , "newtype" , type_name , [ type_params ] , "=" ,
                type , terminator   (* a distinct type *) ;
trait         = [ visibility ] , "trait" , type_name , "do" , { signature , ( "," | ";" |
                NEWLINE ) } , "end" ;
impl          = "impl" , type_name , "for" , type_name , [ type_params ] , "do" , {
                function } , "end" ;
actor         = [ visibility ] , "actor" , type_name , [ "(" , [ params ] , ")" ] , "do" ,
                { state } , { handler } , "end" ;
state         = "state" , typed_name , "=" , expression , terminator ;
handler       = accepts , body
                | [ accepts , terminator ] , answer , { answer }   (* one message *) ;
accepts       = "on" , type_name , [ type_params ] , [ "(" , [ params ] , ")" ] , [ type
                ] , [ "from" , identifier ] ;
answer        = "on" , type_name , [ "(" , [ patterns ] , ")" ] , [ condition ] , body ;
protocol      = [ visibility ] , "protocol" , type_name , "do" , { promised } , "end" ;
promised      = ( "on" , type_name , [ type_params ] , [ "(" , [ params ] , ")" ] , [
                type ] ) , terminator ;
supervisor    = [ visibility ] , "supervisor" , type_name , [ "(" , [ params ] , ")" ] ,
                "do" , { ( strategy | limit | child ) , terminator } , "end" ;
strategy      = "restart" , ( "one" | "all" | "rest" ) ;
limit         = "limit" , number , "per" , number   (* milliseconds *) ;
child         = "child" , postfix , [ "as" , address ] , [ "always" | "on_crash" |
                "never" ] ;
registry      = "registry" , typed_name , [ "across" , "nodes" ] , terminator ;
address       = or   (* registry(name), or any other expression with an address *) ;
type          = type_name , [ "[" , type , { "," , type } , "]" ]
                | "(" , type , { "," , type } , ")"
                | "fn" , "(" , [ type , { "," , type } ] , ")" , [ type ]   (* a function
                *) ;

(* Statements *)
binding       = typed_name , { "," , identifier } , "=" , expression
                | pattern , "=" , expression   (* a value with one shape, taken apart *) ;
return        = "return" , [ expression , { "," , expression } ] ;
defer         = "defer" , expression ;
if            = "if" , expression , "do" , { statement } ,
                { "elsif" , expression , "do" , { statement } } ,
                [ "else" , { statement } ] , "end" ;
match         = "match" , expression , "do" , arm , { arm } , "end" ;
arm           = pattern , [ condition ] , "->" , ( block | simple ) , ( "," | ";" |
                NEWLINE ) ;
loop          = ( for | while | "loop" , block ) ;
loop_variable = names ;
for           = "for" , loop_variable , [ "," , loop_variable ] , "in" , expression ,
                block ;
while         = "while" , expression , block ;
leave         = ( "break" | "continue" ) ;
send          = expression , "!" , expression , [ "after" , sum ]
                | "cast" , postfix , "on" , postfix , [ "after" , sum ] ;
next          = "next" , [ state_changes ] ;
reply         = "reply" , expression , state_changes ;
delegate      = "delegate" , expression , [ state_changes ] ;
state_changes = "with" , "(" , identifier , ":" , expression , { "," , identifier , ":" ,
                expression } , ")" ;
watch         = ( "monitor" | "link" ) , expression ;
receive       = "receive" , "do" , arm , { arm } , [ "after" , expression , "->" , simple
                ] , "end" ;
field_pattern = identifier , ":" , [ pattern ] ;
pattern       = either , [ "as" , identifier ] ;
either        = plain_pattern , { ( "or" | "||" ) , plain_pattern } ;
plain_pattern = "_" | literal | identifier
                | type_name , [ "(" , pattern , { "," , pattern } , ")" ]
                | type_name , "(" , [ field_pattern , { "," , field_pattern } ] , [ [ ","
                ] , ".." ] , ")"
                | "(" , pattern , { "," , pattern } , ")"
                | "[" , [ pattern , { "," , pattern } , [ "|" , pattern ] ] , "]"
                | joined
                | packed ;
joined        = known , "+" , part , [ "+" , known ]
                | part , "+" , known ;
known         = string | bytes ;
part          = "_" | identifier ;
packed        = "<<" , stored , { "," , stored } , [ "|" , sum ] , ">>"   (* segments are
                sums in an expression, and names, "_" or numbers in a pattern *) ;
stored        = bytes | sum , ":" , unit ;
unit          = number_type | "Little" , "(" , number_type , ")" | "Bits" , "(" , number ,
                ")" | "Bytes" , [ "(" , sum , ")" ] ;
number_type   = ( "U" | "I" ) , ( "8" | "16" | "32" | "64" ) | "F32" | "F64" ;
condition     = "when" , or ;

(* Expressions, loosest binding first *)
expression    = lambda | request , { "|>" , ( or | sent ) } ;
request       = or , [ "!?" , or , [ "within" , sum ] ] ;
lambda        = ( identifier | "(" , [ names , { "," , names } ] , ")" ) , "->" , (
                expression | send | block ) ;
names         = identifier | "(" , names , "," , names , { "," , names } , ")" ;
or            = and , { ( "||" | "or" ) , and } ;
and           = equality , { ( "&&" | "and" ) , equality } ;
equality      = comparison , { ( "==" | "!=" ) , comparison } ;
comparison    = range , { ( "<" | ">" | "<=" | ">=" ) , range } ;
range         = sum , [ ".." , sum ] ;
sum           = product , { ( "+" | "-" ) , product } ;
product       = unary , { ( "*" | "/" | "%" ) , unary } ;
unary         = ( "-" | "!" | "not" ) , unary | postfix | said | "spawn" , unary , [ "as" ,
                address , [ "unless" , "taken" ] ] , [ "under" , unary ] ;
sent          = "cast" , postfix , [ "after" , sum ] | "call" , postfix , [ "within" ,
                postfix ] ;
said          = "call" , postfix , "on" , postfix , [ "within" , postfix ] ;
postfix       = primary , { arguments | update |  "[" , expression , "]" | "." ,
                identifier | "?" } ;
arguments     = "(" , [ argument , { "," , argument } ] , ")" ;
argument      = expression ;
update        = "with" , "(" , change , { "," , change } , ")" ;
primary       = literal | identifier | type_name , "." , identifier | "self" | construct
                | packed | list | map | "(" , expression , { "," , expression } , ")" |
                if | match ;
construct     = type_name , [ "(" , [ field , { "," , field } ] , ")" ] ;
field         = identifier , ":" , [ expression ] ;
change        = identifier , ":" , expression ;
list          = "[" , [ expression , { "," , expression } , [ "|" , expression ] ] , "]" ;
map           = "{" , [ entry , { "," , entry } ] , "}" ;
entry         = expression , ":" , expression ;
literal       = number | string | raw_string | bytes | html | boolean | "None" ;

(* Lexical *)
identifier    = ( letter | "_" ) , { letter | digit | "_" } ;
type_name     = uppercase , { letter | digit } ;
number        = digits , [ "." , digits ] , [ ( "e" | "E" ) , [ "+" | "-" ] , digits ]
                | "0x" , hex , { hex | "_" } | "0b" , bit , { bit | "_" } ;
digits        = digit , { digit | "_" } ;
string        = '"' , { character | hole } , '"' | "'" , { character } , "'"
                | '"""' , { character | newline | hole } , '"""'   (* loses its
                indentation *) ;
raw_string    = 'r"' , { any , except '"' } , '"' | 'r"""' , { any | newline } , '"""'  
                (* no escape sequences *) ;
hole          = "#{" , expression , "}" ;
html          = "html" , string   (* without a space between them. Interpolated values
                are escaped *) ;
bytes         = 'b"' , { character | "\x" , hex , hex } , '"' ;
character     = any , except quotes and "\" | "\" , ( "n" | "t" | "r" | "0" | "u{" , hex ,
                { hex } , "}" | any , except letter and digit ) ;
boolean       = "true" | "false" ;
comment       = "#" , { any } , newline ;
doc_comment   = "##" , { any } , newline   (* documents what follows *) ;
```

## 12. Scorecard & Recommended Stack

| Metric | Score |
| --- | --- |
| Runtime Performance | 67 / 100 |
| Type & Memory Safety | 100 / 100 |
| Developer Ergonomics | 100 / 100 |
| Beginner Friendliness | 60 / 100 |
| Compiler Build Complexity (lower is easier) | 93 / 100 |

Closest real-world cousins: Gleam (65%), Elixir (60%), F# (59%), OCaml (58%).

- **Front end:** Hand-written recursive descent + Pratt parser. Closing keywords make error recovery easy: resynchronize on end.
- **Semantics:** Bidirectional type checker. Check against annotations, synthesize the rest.
- **Backend:** Emit Go and call go build. Name the original file and line with //line, so errors lead there. Turn tail recursion into loops, and count the call depth of the rest: a stack overflow ends the whole program.
- **Memory:** Left to Go. Its garbage collector does the work. Values are immutable, so use a persistent data structure for lists, which can grow without a full copy.
- **Concurrency:** A goroutine and a channel with a buffer of 16 for every actor. Recover from a panic in the loop of the actor, so only that one ends and its monitors are notified. A goroutine cannot be killed from outside: check for a stop signal between two messages, and wherever it blocks.
- **Packages:** PubGrub version solver. It explains conflicts in plain language. Cargo and uv use the same idea.
- **Tooling:** Language server on the compiler front end. Add error recovery to the parser, so completion works in incomplete code.

### Roadmap

1. **Lexer and parser** (Weeks 1–3). Turn the exported EBNF into a Pratt parser. Use the sample programs as golden tests.
2. **Semantics** (Weeks 4–9). Add a bidirectional type checker with exhaustiveness checking for match, and Result with ? propagation.
3. **Execution** (Weeks 8–16). Build a Go emitter. Prototype with a tree-walk evaluator first, so semantics settle before code generation.
4. **Runtime** (After that). Add actors with mailboxes, then supervisors, in a small Go library that every program uses. Call one small C library early, as it tests the memory layout of values.
5. **Standard library** (Along the way). Start with strings, lists and maps. Then files and the network, which people will expect from the first day.
6. **Modules and packages** (Before others use it). Resolve imports from the project root and fetch packages from Git. Write the lockfile from the first version on.
7. **Tooling** (Before 1.0). Ship a test runner, a formatter, a documentation generator and a language server, all behind one command.

# swarm Language Specification

Files end in `.swr`. Generated with PL Studio.

## 1. Core Identity

| Decision | Choice | What it means |
| --- | --- | --- |
| Primary paradigm | Functional-First | Expressions, composition and immutable data. |
| Execution model | Transpiled | Emits another language and borrows its ecosystem. TypeScript, Gleam. |
| Which language comes out | Go | Brings goroutines, a collector and a network library. Borgo |
| Target domain | General Purpose | Balanced defaults for most software. |

## 2. Syntax & Grammar

| Decision | Choice | What it means |
| --- | --- | --- |
| Block structure | Keyword blocks | Reads like prose, as in Ruby and Lua. |
| Statement terminator | Newline / optional | A line break ends the statement. |
| Line comments | # | Python, Ruby, shell. |
| Identifier convention | snake\_case | Python, Rust, C. |

## 3. Variables, Types & Values

| Decision | Choice | What it means |
| --- | --- | --- |
| Binding keyword | Implicit | The first assignment declares, as in Python. |
| Mutability | Purely immutable | No reassignment anywhere in the language. |
| Shadowing: a second value for a name | Anywhere | Also in an inner block, where it is gone at the end. The old value itself never changes. Rust, Elixir, Gleam. |
| A value nobody uses | Does not compile | Strict, also while trying something out. Go, Zig. |
| When that is meant | A comment: --ignore | At the end of the line, with room for a reason. The name stays what it is. Like eslint-disable-line. |
| Assignment operator | = | Universal, easy to confuse with ==. |
| Absence of a value | Option\<T\> | Some / None, unwrapped explicitly. |
| Typing discipline | Static | Checked before the program runs. |
| Type inference | Local | Signatures annotated, bodies inferred. |
| Annotation syntax | x: Int | Name first, type after a colon. |
| Type compatibility | Nominal | Types match by declared name. |
| Generics | List\[T\] | Unambiguous to parse. |
| What generic code may do with a value | What its signature asks for | T: Ord can be compared, T: Num can be added. Rust, Haskell, Swift. |
| Types for whole numbers | Int and fixed sizes | Also I8 to I64 and U8 to U64, for files, networks and C. Rust, Go, Swift. |
| When a whole number gets too big | The program stops | Int has 64 bits, and leaving that range is a crash. Swift. |
| Dividing whole numbers | Gives a whole number | Int stays Int, and the rest is dropped. C, Rust, Go. |
| Below zero, the rest is dropped | Towards zero | As if the sign was not there, so -7 % 2 is -1. C, Rust, Go, Java. |
| Int and Float in one calculation | Int becomes Float | Works without a word, but large numbers may lose digits. C, Java, Python. |
| Dividing a Float by zero | The program stops | The mistake shows where it happens. Python, Erlang. |
| Exact decimal numbers | A Decimal type | Slower than Float, and right to the last digit. C#, Swift, SQL. |
| Values inside text | Hash and braces | Ruby, Elixir. |
| Joining two texts or lists | a + b | The sign for adding does both. Java, Python, Rust. |
| What counts as one character | A Unicode code point | Simple and quick, but some emoji count as several. Python. |
| The type of one character | A short text | One type less to learn, and both quotes mean the same. Python, JavaScript, Gleam. |
| Looking into a text | As a list of characters | chars(...) makes the list, so nobody expects it to be free. Rust, Gleam, Elixir. |
| Text without escapes | r"..." | A backslash stands for itself there, and one without a meaning in any other text is a mistake. Python, Rust. |
| Raw bytes | A Bytes type | Compact, with b"..." in source. Python, Elixir, C#. |
| Pages for a browser | html"..." | A type of its own, in which every value is only text, whatever somebody typed. A value where that is not enough, like in a script, does not compile. JSX, HEEx, html/template in Go. |

## 4. Functions, Control Flow & Data

| Decision | Choice | What it means |
| --- | --- | --- |
| Function keyword | fn | Rust, Zig. |
| Different cases | One version per case | Versions have patterns for parameters and are tried from top to bottom. Elixir, Haskell. |
| Functions on one line | Like a block | The usual block, opened and closed on one line. Elixir, Python. |
| Functions without a name | x -\> … | A thin arrow. Java, Haskell, Julia. |
| A tuple for a function without a name | Every part has a name | Several names take one tuple apart, and next to other values it has parentheses of its own, to any depth. Loops that name the parts of a tuple go as deep. Kotlin, close to Rust and Elixir. |
| Return style | Last expression | The final expression is the result. |
| Return type notation | Type | Go. |
| Passing arguments | By position | One way to call a function. C, Go, Erlang. |
| Pipeline operator | \|\> enabled | Elixir, F#, Gleam. Steps read in order. |
| Branching | match | Exhaustive pattern matching, usable as an expression. |
| Between pattern and result | -\> | OCaml, Kotlin |
| Condition on a pattern | n when n \> 0 | A word of its own. Elixir, C#, OCaml. |
| First item and the rest | \[first \| rest\] | Elixir, Erlang, Prolog. |
| A name for the whole value | Circle(r) as shape | Reads like a sentence. Python, Gleam, OCaml, F#. |
| The start of a text | "GET " + path | Joining, read backwards. One part is open, with known text before it, after it or both. Elixir and Gleam know the start only. |
| Numbers in bytes | \<\<size: U16, data: Bytes(size)\>\> | Each part has a name and says how it is stored. The same form makes the bytes. After Erlang, Elixir and Gleam. |
| Further conditions | elsif | Reads almost like English. Ruby, Perl, Ada. |
| Choosing a value | if is an expression | One construct for both uses. Rust, Kotlin. |
| Leaving early | A plain if | Test for the bad case and return. |
| Main way to loop | for x in iter | Iterate any collection. |
| Ranges | 1..3 | Both ends count. Ruby, Kotlin. |
| Looping with an index | for i, x in items | The loop counts by itself. Go, Odin. |
| Looping over tuples | for (a, b) in pairs | Every part has a name at once. Rust, Python, Swift. |
| Building lists | map and filter | No extra syntax. |
| Endless loops | loop | Says it on purpose, and the compiler knows. Rust. |
| Leaving nested loops | break the inner loop | For more, move the loops into a function. C, Python. |
| Types with several fields | Types + Functions | Only data. Behaviour is in ordinary functions. Haskell, OCaml, Gleam. |
| A type with one shape | A struct | Tells one shape and several apart at first sight. Rust, Zig. |
| One function for many types | trait and impl | A trait lists functions, and an impl has them for one type. Values still have no methods. Haskell classes, Elixir protocols. |
| What such a shape can be | Only fields of its own | A type that exists goes inside, as one of the fields. Rust, Haskell, Gleam. |
| The type of nothing at all | Void, and Ok() without a value | A name that many know, and what only worked has nothing to carry. Swift. |
| A new name for a type | Both | Two words, so everyone sees which is meant. Rust, Go, Kotlin. |
| Making a value, and taking it apart | By name | Like a call with named arguments. Kotlin, Swift, Gleam. |
| Leaving the names out | Also in shapes of a type | Rect(3, 4) reads like a message. A struct still needs its names. Swift. |
| A variable with the name of the field | Is written once | Rust, JavaScript. |
| Fields a pattern leaves out | Shown with .. | Rust, Gleam. |
| Fields with a default value | In the declaration | A value can leave them out. Kotlin, Swift, Python, Elixir. |
| Changing one field | With | The old value comes first. C#, F#, OCaml. |
| Which of two values is smaller | Only tuples, part by part | Good for sorting by several things: by (-count, name). A struct says nothing about its order. Swift. |
| Visibility | pub | Private unless marked pub. |
| Fields seen from another module | All of them | Whoever knows the type knows its fields. Elixir, C, TypeScript. |
| Writing a map | Braces | Familiar from JSON. Python, JavaScript. |
| Sets, where every value is there once | Not built in | A map does the same with an unused value. Go, C. |
| An index or key that does not exist | The program stops | items\[9\] is a mistake. get(items, 9) asks first. Rust, Go, Python. |

## 5. Memory, Errors & Concurrency

| Decision | Choice | What it means |
| --- | --- | --- |
| Memory management | Tracing GC | Automatic, with occasional pauses. |
| Closing files and connections | Defer | Says right after opening what runs when the function ends. Go, Zig, Swift. |
| An open file | An actor | It gets messages like any other, so many can use one file, and a failure is a reply. Close to Erlang. |
| Error handling | Result\<T, E\> + ? | Errors are values, propagated with ?. |
| A Result nobody looks at | Does not compile | Give it to \_ to ignore it on purpose. Zig, close to Rust. |
| Concurrency model | Actors | Isolated state, talking only through messages. |
| What an actor is | A server | State plus handlers; the loop is built in. This is GenServer as syntax. |
| Kinds of messages | One kind: on | A server only says what it does on a message. Whoever sends it decides whether to wait. Akka. |
| Changing the state | At the end, with the reply | reply left with (count: left). One place says how a message ends, and all of the change happens at once. Akka, gen\_server in Erlang. |
| Replies that take long | delegate work(n) | A process of its own works out the reply and gives it to whoever waits, while the server goes on with the next message. If it crashes, the server does not. GenServer.reply from a Task, in one word. |
| Replies that wait for something | on Take Item from caller | The handler names whoever waits, the server keeps that in its state, and \`actors.reply(caller, item)\` replies when the time has come. It says whether somebody still waited. The \`from\` of handle\_call and GenServer.reply, with types. |
| What a server does first | on Start | A handler that runs once before the first message, and again after every restart. It can plan messages to itself, load what takes a while and set the state. Nobody can send \`Start\`. The \`handle\_continue\` of GenServer. |
| How an actor is addressed | Name in a registry | Registries are global, and each holds its own names. Names are plain strings, so programs can build them. Elixir Registry. |
| Writing the address | users("user:1") | The registry turns a name into an address, so it always shows which actor is meant. |
| Starting an actor whose name is in use | unless taken | \`spawn Room(name) as rooms(name) unless taken\` starts an actor if the name is free, and gives the address of whoever has it either way. The \`whereis\_or\_start\` that many write by hand in Erlang. |
| Names on several machines | across nodes | \`registry rooms: Room across nodes\` has the same names on all machines that joined a cluster, and messages go wherever the actor is. The \`global\` of Erlang, and Horde in Elixir. Here a program that joins runs as three nodes. |
| What can be sent to an actor | Only what it accepts | Every message, address and registry has a type, and receiving has to cover everything that can arrive. Gleam, Akka Typed. |
| An address of more than one kind of server | protocol | A protocol names some messages. Every server that accepts them fits, without saying so. TypeScript interfaces, for messages. |
| Types a message leaves open | on Query\[A\](text: String) List\[A\] | Whoever sends it settles them, like with a generic function. The same server answers with users here and with orders there. |
| An address of an unknown kind | actors.as(who, Guest) | Gives the address with its kind, if it is one of those. Also for an actor that is gone. |
| Sending a message | Operators | ! sends and moves on, !? waits for the reply. Erlang, Scala. |
| Sending with words too | call Total() on counter | Reads like a sentence. The operators stay as short forms. |
| A message with nothing in it | Total | Only its name, where it is declared and where it is sent. The parentheses may still be there. |
| Sending with a function too | actors.cast, actors.call | Take the address first, so they stand in a chain of \|\>. The operators stay as short forms. GenServer. |
| How long a call waits | Five seconds | A single call can set its own limit. GenServer. |
| When a call gets no answer | The caller crashes too | Its own supervisor deals with it. GenServer. |
| A message to an actor that is gone | Disappears | The sender never knows, as on a network. Erlang, Akka. |
| Mailbox | Bounded | Holds 16 messages, then senders wait. |
| When an actor crashes | Its supervisor decides | Supervisors are part of the language: they start actors and know which ones to restart. Erlang, Elixir. |
| Words in a supervisor | one, on\_crash | Everyday words |
| Watching another actor | monitor and link | monitor hears that an actor ended. link makes two actors end together. Erlang, Elixir. |
| How a server hears it | As a message | Down is handled like any other message. Akka. |
| Work that gives a value back | tasks.async, tasks.await | A function runs in an actor of its own, and whoever started it waits for what comes out. Elixir Task. |
| Values that many actors look up | tables.get, tables.put | A table stands outside of all actors, and those who have it look at the same time. A View of it can only be read. ETS in Erlang and Elixir. |
| Data sent to another task | Handed over | The data moves without being copied, and is copied only if the sender still needs it. Programs cannot tell, because nothing ever changes. |
| How tasks share the processor | Everyone gets a turn | The compiler adds checks to loops and calls, so nobody can hog a core. Erlang, Go. |
| When main is done | The program ends | Whatever still runs is cut off. Go, Rust, C. |

## 6. Modules, Packages & Tooling

| Decision | Choice | What it means |
| --- | --- | --- |
| What is a module | Each file | The file name is the module name. Python, JavaScript. |
| What an import brings in | The module | Every use says where it comes from. Go, Elixir. |
| How imports find files | From the project root | The same path everywhere. Go, Rust. |
| Import cycles | Not allowed | Two modules cannot import each other. Go, Elm. |
| Where a program starts | In main | Outside functions there are only declarations and constants. C, Go, Rust. |
| Where dependencies are listed | TOML file | Easy to read and edit by hand. Rust, Python. |
| Where packages come from | Git repositories | No server to run. Names are repository URLs. |
| Which version is chosen | Newest compatible | Picks up fixes by itself. Needs a lockfile. Cargo, npm. |
| Lockfile | Written automatically | Records exact versions and checksums. |
| Where packages are stored | Inside the project | Easy to inspect, uses more disk. npm. |
| Command line | One command | Build, test and format in one install. Go, Cargo. |
| Tests | test blocks | A word of its own, and a sentence says what is tested. Zig, Elixir. |
| Where tests stand | In a tests folder | src holds only the program. Elixir, Gleam, Python. |
| Formatter | One style, no options | Ends style debates. gofmt, Black. |
| Editor support | Language server | Completion, errors and renames in every editor. |
| How something is described | Doc comments | A comment with one more sign, line by line above what it describes. Rust, Gleam, C#. |
| Describing a whole module | At the top of its file | The first thing a reader sees says what the file is for. Rust, Elixir, Go. |
| What the text is written in | Markdown | Code, lists and links look right in the editor and on a page. Rust, Elixir, Swift. |
| Parameters and results | In sentences | Only what the signature does not say already. Rust, Go, Elixir. |
| Examples in the text | They are tested | An example says what comes out, and the tests check it, so it cannot get old. Rust, Elixir, Python. |
| Something public without a description | Is fine | People describe what needs it. Go, Python. |
| Where people read it | In the editor and on a website | One command makes pages with search and links. rustdoc, ExDoc, Javadoc. |

## 7. Data as Text, Standard Library & Evolution

| Decision | Choice | What it means |
| --- | --- | --- |
| Reading JSON | Right into a declared type | The type says what is expected, and the error says where something does not fit. serde in Rust, encoding/json in Go, Codable in Swift. |
| A field that is missing in the text | Is its default value, or None | Old data stays readable when a type gets another field. Without a default or an Option it is an error. serde, Codable. |
| A field that the type does not have | Is left out | The other side can add fields without breaking anybody. serde, Go, Swift. |
| What fields are called there | Like in the program | Searching for a name finds it everywhere. serde, Jackson. |
| A type with several shapes | A field says which one | {"type": "Card", "number": 4}. Easy to read for other languages, but no field can be called type. TypeScript, OpenAPI. |
| Notes about types and fields | Declared annotations | @json.Name("userName") before a field. An annotation is declared with its parameters, so a mistake in one does not compile. Java, C#, Kotlin. |
| Looking at types while running | Reading them and making values | Libraries can fill any type themselves, like json does. Only data: nothing is called by its name, and no value changes. Go, Java, C#. |
| A field on its own | User.age | The field itself, as a value that knows its type: a \`FieldOf\` of the user and of a number. So a library can take a field and a value for it, and a wrong name or a mix-up does not compile. Close to key paths in Swift and to Kotlin's User::age. |
| What comes with the language | Files and network too | Most programs need no packages. Go, Python. |
| Where its functions stand | In modules | io.print(x), lists.map(list, f). Only what makes a value or crashes stands on its own. Elixir, Erlang. |
| Using one of these modules | They are imported | import io at the top, like any other module. The first lines of a file say whether it touches files or the network. Go, Python, Gleam. |
| Programs that run as a service | All of it comes along | An HTTP server with WebSockets, TCP, SQLite, a store, jobs, YAML, rules for data, cryptography, command lines, logs and metrics, all made of the actors and types of the language. Erlang, Go. |
| Calling them on a value | Only as functions | length(list), or list \|\> length(). A dot stands before a field or after a module, and nowhere else. Elixir, Gleam, F#. |
| Calling C | Blocks for each library | A block names the library, its functions and the types that only C can make. What C writes to a pointer comes back as a part of the result. Swarm. |
| Code that writes code | Not possible | Code does what it says. Go, Gleam. |
| When the language changes | Never breaks | Whatever compiles today always will. Go, C. |

### Without a module

| Function | What it does |
| --- | --- |
| `panic(A)` | Crashes with a message |
| `Decimal(String) -> Decimal` | An exact decimal number from a string like "1.10", or from an integer |
| `U8(Int) -> U8` | The same number in another size. Crashes if it does not fit. There is one for every size |

### actors

Message passing between actors, and functions to inspect and limit them. `call`, `cast`, `!` and
`!?` need no import.

```swr
pub struct Caller[R] do

end
```

A caller that waits for a reply of type `R`, for deferred replies. `on Take() R from caller do` binds it, and
the server stores it to reply later. Any actor that has it can reply, and only the first reply counts. When
nobody holds a reference to it any more, the caller is told that no reply will come.

| Function | What it does |
| --- | --- |
| `fn cast[M](to: Address, message: M) Address`<br>`fn cast[M](to: Address, message: M, delay: Int) Address` | Sends a message without waiting, and returns the address, for use in a pipeline. `to ! Message()` is the short form. With `delay`, the message is sent after that many milliseconds. |
| `fn call[M, R](to: Address, message: M) R`<br>`fn call[M, R](to: Address, message: M, limit: Int) R` | Sends a message and waits for the reply. `to !? Message()` is the short form. `limit` is the timeout in milliseconds, by default 5 seconds. |
| `fn alive(actor: Address) Bool` | Returns `true` if the actor is still running. |
| `fn as(address: Address, kind: Address) Option[Address]` | Returns the same address, typed as `kind`, if it belongs to this kind of server, or to one that implements this protocol. This also works for an actor that has ended, so `Down` can use it: `actors.as(who, Guest)`. |
| `fn limit_memory(bytes: Int)` | Sets the memory limit of the current actor, in bytes. Above it the actor crashes, and the others keep running. The default is a quarter of the memory limit of the program. Only `main` has no limit. |
| `fn limit_time(milliseconds: Int)` | Sets a time limit for the current actor, in milliseconds from now. After that it crashes. In a server the limit applies to the current message, and not to the next one. A request to an `HttpServer` starts with 60 seconds, and its route can set another limit. |
| `fn registered(names: fn(String) Address) List[Address]` | Returns the addresses in a registry. |
| `fn reply[R](to: Caller[R], value: R) Bool`<br>`fn reply(to: Caller[Void]) Bool` | Sends a deferred reply. Returns `true` if the caller was still waiting: not after another reply, not after its timeout, not when it has ended, and not after a `cast`. For a message without a return type, leave out `value`. |
| `fn address[R](caller: Caller[R]) Address` | Returns the address of the waiting caller, to `monitor` it. |

### args

Parses command-line arguments into a struct: each field is an option, and its type decides which values are valid.

```swarm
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

```swr
pub annotation Short(letter: String)
```

A short option with one letter, as in `-p 8080`.

```swr
pub annotation Positional
```

A positional argument, given without the name of the field. A List takes all remaining arguments.

```swr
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

### assets

Files embedded into the program at compile time: pages, templates, migrations, pictures. So `swarm run` and
an executable from `swarm build` have the same ones, and there are no extra files
to deploy.

```swarm
PAGE = assets.text("templates/page.html")

fn main(), do: io.print(strings.replace(PAGE, "{name}", "Ada"))  # => <h1>Hello Ada</h1>
```

A path is relative to the folder with the `swarm.toml`, or to that of the package that it is written in. It has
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
| `fn starts_with(data: Bytes, start: Bytes) Bool` | Returns `true` if `data` starts with the prefix `start`. |
| `fn join(parts: List[Bytes]) Bytes` | Concatenates a list of `Bytes`. |
| `fn from_list(numbers: List[U8]) Bytes` | Converts a list of numbers to bytes. |
| `fn to_list(data: Bytes) List[U8]` | Converts bytes to a list of numbers. |
| `fn to_base64(data: Bytes) String` | Encodes bytes as Base64, with four characters for three bytes. JSON has no type for binary data, so it needs this. |
| `fn from_base64(text: String) Result[Bytes, String]` | Decodes Base64. Returns an `Err` if `text` is invalid. |
| `fn gzip(data: Bytes) Bytes` | Compresses bytes with gzip, the format of `.gz` files. Data with repetitions gets small, like text and JSON, while pictures and videos are compressed already. |
| `fn gunzip(data: Bytes, most: Int) Result[Bytes, String]` | Decompresses gzip data. A few bytes can expand to very many (a zip bomb), so more than `most` bytes of output are an `Err`, and so is corrupt or truncated data. |
| `fn to_hex(data: Bytes) String` | Encodes bytes as hexadecimal, with two digits for each byte, like `ff00`. |
| `fn from_hex(text: String) Result[Bytes, String]` | Decodes hexadecimal digits. Returns an `Err` if `text` is invalid. |

### clib

Command-line programs with subcommands, like `git add` and `git log`.

```swarm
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

```swr
pub struct Command do
  name: String
  about: String
  start: fn(String, List[String]) Result[Void, End]
end
```

A subcommand, created with `clib.command` or `clib.simple`.

```swr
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

```swarm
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

```swr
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

```swr
pub struct Node do
  name: String
  id: String
end
```

A node of a cluster. Its `id` is new each time that it starts, so two nodes can
have the same name.

```swr
pub protocol Watcher do
  on NodeUp(node: Node)
  on NodeDown(node: Node)
end
```

A server that is notified when nodes join and leave. `cluster.watch(self)` subscribes it.

```swr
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

The metrics of a node, as `swarm top` shows them. Counters are cumulative from the start of the program,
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

```swr
pub struct Crash do
  name: String
  place: String
  reason: String
  count: Int
  last: Int
end
```

All crashes of the same kind of actor at the same place in the code, in a `Report`.
- `place`: The source location, like `src/shop.swr:45`. Empty if it is unknown.
- `reason`: The reason of the last crash. It can contain user input, and is truncated.
- `last`: The time of the last crash, in milliseconds since 1970.

```swr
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

All actors of a node that run the same server, or are tasks, in a `Report`.
- `handled`: The number of processed messages.
- `busy`: How long they ran.
- `waiting`: Messages in the mailboxes: of all these actors, and of the one with the most.
- `memory`: Memory of their own values: of all these actors, and of the one with the most.

```swr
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
| `fn watch(watcher: Address[Watcher])` | Subscribes a server to `NodeUp` and `NodeDown`. It gets `NodeUp` at once for each node that is connected already, but not for its own. |
| `fn watch_reports(tell: fn(Report)) Address[topics.Watch]` | Calls `tell` once a second with the report of each node, including this one, until the calling actor ends or the returned address gets a `Close`. Nodes that nobody watches like this do no work for it. An `observer` sends no reports about itself. `cluster.watch_reports(report -> board \|> cast Arrived(report))` |

### crypto

Cryptography: hashes, passwords, tokens, signatures and encryption. Inputs and outputs are `Bytes`, and
`bytes.to_hex` or `bytes.to_base64` convert them to strings.

```swarm
stored = crypto.hash_password("correct horse")
crypto.is_password("correct horse", stored)     # => true
```

Always use `hash_password` for passwords: a plain hash of one is cracked in no time.

```swr
pub struct Keys do
  secret: Bytes
  public: Bytes
end
```

A key pair for signatures. What `secret` signs, everybody with `public` can verify, and
the public key alone cannot sign.

| Function | What it does |
| --- | --- |
| `fn sha256(data: Bytes) Bytes` | Returns the SHA-256 hash of `data`, which has 32 bytes. |
| `fn sha512(data: Bytes) Bytes` | Returns the SHA-512 hash of `data`, which has 64 bytes. |
| `fn hmac(key: Bytes, data: Bytes) Bytes` | Returns a message authentication code: HMAC with SHA-256. Only holders of the key can compute it, so it proves that data comes from one of them, as with webhooks and signed cookies. |
| `fn is_hmac(key: Bytes, data: Bytes, code: Bytes) Bool` | Returns `true` if `code` is the valid HMAC for this key and data. |
| `fn is_same(one: Bytes, other: Bytes) Bool` | Compares two secrets in constant time: the duration does not depend on where the first difference is, so a timing attack learns nothing. |
| `fn hash_password(password: String) String` | Hashes a password for storage, with Argon2id and a random salt, so the result differs every time. It is slow on purpose: about 20 ms and 19 MB. Other actors keep running meanwhile. |
| `fn is_password(password: String, hash: String) Bool` | Returns `true` if `password` matches a hash from `hash_password`. Argon2id hashes from other programs work too. |
| `fn is_outdated(hash: String) Bool` | Returns `true` if `hash_password` uses stronger parameters today than this hash. Then create a new hash at the next login of the user, as only then the password is available. |
| `fn derive_key(password: String, salt: Bytes, rounds: Int) Bytes` | Derives a key from a password, with PBKDF2 and SHA-256: 32 bytes, the same for the same salt and rounds. Some protocols of other systems require it. To store passwords, use `hash_password`. |
| `fn token() String` | Returns a random token that cannot be guessed, for sessions, links and API keys. It is safe to use in a URL. |
| `fn new_key() Bytes` | Returns a random key for `seal` and `hmac`, with 32 bytes. |
| `fn new_keys() Keys` | Returns a random key pair for `sign` and `is_signed`, with 32 bytes for each key. |
| `fn public_key(secret: Bytes) Result[Bytes, String]` | Returns the public key for a secret key, so only the secret key has to be stored. |
| `fn sign(secret: Bytes, data: Bytes) Result[Bytes, String]` | Signs data with Ed25519. The signature has 64 bytes. Unlike with `hmac`, verifying it needs no secret. |
| `fn is_signed(public: Bytes, data: Bytes, signature: Bytes) Bool` | Returns `true` if `signature` is valid: the owner of the secret key signed exactly this data. |
| `fn seal(key: Bytes, data: Bytes) Result[Bytes, String]` | Encrypts data with AES-256-GCM, so only somebody with the key can read it. The key has 32 bytes. |
| `fn open(key: Bytes, sealed: Bytes) Result[Bytes, String]` | Decrypts the output of `seal`. Returns an `Err` if the key is wrong, or the data was changed. |

### files

Files and folders. `files.read` and `files.write` take a path and read or write a whole
file. To read or write step by step, open the file with `files.open`. An open file is an actor, so
several actors can share it, one message after the other, and it is closed when the actor that opened it ends:

```swarm
log = files.open("app.log", Adding)?
call WriteLine("ready") on log?
```

```swr
pub type Access = Reading | Writing | Adding | Changing
```

The mode in which a file is opened.
- `Reading`: Read only, from the start. The file has to exist.
- `Writing`: Truncates the file: it starts empty.
- `Adding`: Keeps the contents and appends: writes go to the end, wherever it reads.
- `Changing`: Keeps the contents, and reads and writes at one position.

```swr
pub server OpenFile(handle: Handle, owner: Address)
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

| Function | What it does |
| --- | --- |
| `fn read(path: String) Result[String, String]` | Reads a whole file as a string. An `Err` says why it cannot be read. |
| `fn read_bytes(path: String) Result[Bytes, String]` | Reads a whole file as bytes, for binary files. An `Err` says why it cannot be read. |
| `fn lines(path: String) Result[List[String], String]` | Reads the lines of a file, without their line breaks. An `Err` says why it cannot be read. |
| `fn write(path: String, text: String) Result[Void, String]` | Writes `text` to a file, which is created or overwritten. An `Err` says why it cannot be written. |
| `fn write_bytes(path: String, data: Bytes) Result[Void, String]` | Writes bytes to a file, which is created or overwritten. |
| `fn append(path: String, text: String) Result[Void, String]` | Appends `text` to a file, and creates the file if it does not exist. |
| `fn exists(path: String) Bool` | Returns `true` if a file or folder exists at `path`. |
| `fn delete(path: String) Result[Void, String]` | Deletes a file or an empty folder. |
| `fn list(folder: String) Result[List[String], String]` | Returns the names of the entries of a folder, sorted. |
| `fn make_folder(path: String) Result[Void, String]` | Creates a folder and its parent folders. It is no error if it exists already. |
| `fn open(path: String, access: Access) Result[Address[OpenFile], String]` | Opens a file as an actor. An `Err` says why it cannot be opened. |

### html

HTML templates for web pages. `html"..."` has the type `Html`, and interpolated values are escaped,
which prevents cross-site scripting (XSS):

```swarm
name = "<script>alert(1)</script>"
html"<p>Hello #{name}</p>".value      # => "<p>Hello &lt;script&gt;alert(1)&lt;/script&gt;</p>"
```

A value of type `Html` is inserted unescaped, and so is a list of them:

```swarm
rows = ["tea", "cake"] |> lists.map(name -> html"<li>#{name}</li>")
html"<ul>#{rows}</ul>".value          # => "<ul><li>tea</li><li>cake</li></ul>"
```

In a quoted attribute, a Bool or an Option decides whether the attribute is there: `checked="#{is_done}"`. Where
escaping is not enough, like in a `<script>`, a value does not compile.

```swr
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

```swr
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

```swr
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

```swr
pub struct Upload do
  connection: Address[Uploading]
  number: Int
end
```

The source of a streamed request body.

```swr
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

```swr
pub protocol Receiver do
  on Received(text: String)
end
```

The program has a server for each WebSocket, which implements this protocol to receive messages. Every text
message arrives as a whole.

```swr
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
redirects are followed, up to 10 times. `make` and `size` are set by
`http.with_pieces`.

```swr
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

```swr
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

```swr
pub server Limiter(most: Int, each: Int)
  on Take(key: String) Result[Void, Int]
```

A rate limiter. It allows bursts of `most` requests, and then one more whenever its
share of `each` milliseconds is over: with `Limiter(10, 60_000)` every six seconds. So nobody gets more than
twice `most` in any such interval.

```swarm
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

```swr
pub struct Certificate do
  chain: String
  key: String
end
```

A TLS certificate: two files in PEM format. `chain` is the
certificate, followed by the intermediate certificates up to a trusted certificate authority. `key` is
the private key. When the files are replaced, new connections use the new ones, so
no restart is needed.

```swr
pub server HttpServer(port: Int, route: fn(Request) Response)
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

```swr
pub server HttpsServer(port: Int, route: fn(Request) Response, certificate: Certificate)
  on Port Int
  on Close
```

The same over TLS 1.2 and 1.3. If a file of the certificate is missing or invalid, it crashes with the
reason. If that happens later, the old certificate stays in use until the new files are valid, and a warning in the
log says what is wrong with them. The TLS handshake has a timeout of 10 seconds.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```swr
pub protocol Stream do
  on Send(data: Bytes)
  on Close
end
```

A streaming body while it is produced, see `http.stream`, `http.events` and `http.with_pieces`.
- `Send`: Sends the next piece. If the receiver reads more slowly, the sender has to wait (backpressure).
- `Close`: Ends the body, after all messages that were sent before.

```swr
pub server WebSocket(line: Line, start: fn(Address[WebSocket]) Address[Receiver])
  on Send(text: String)
  on Close
  on Peer String
```

A WebSocket connection, on which both sides can send messages at any time. It ends when the
other side closes it, or when the server of the program ends. That server ends along with
it, unless it handles `on Down(who, reason)`: then it is notified, and has to `stop`
by itself. The reason is "normal" if there was no error.
- `Send`: Sends a text message. If the other side reads more slowly, the sender has to wait (backpressure).
- `Close`: Closes the connection, after all messages that were sent before.
- `Peer`: Returns the address of the other side, like `127.0.0.1:50312`.

| Function | What it does |
| --- | --- |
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
| `fn decode(text: String) String` | Decodes a URL-encoded string, the inverse of `http.encode`. |
| `fn encode(text: String) String` | URL-encodes a string, so it is safe in any part of a URL: `"/search?q=" + http.encode(words)`. |
| `fn cookies(request: Request) Map[String, String]` | Returns the cookies of a request, by name. |
| `fn with_cookie(response: Response, cookie: Cookie) Response` | Returns the response with a cookie to set: `http.redirect("/") \|> http.with_cookie(cookie)`. |
| `fn without_cookie(response: Response, name: String) Response` | Returns the response with an instruction to delete a cookie. |
| `fn stream(kind: String, make: fn(Address[Stream])) Response` | Returns a response with a streaming body, which is produced piece by piece, so it can be larger than the memory, and its first part is sent before the last one is known. `make` runs in its own actor, without a time limit, and the body ends when it returns. Resources that it opened, like a file, are closed then. If the client disconnects, `make` is stopped, and its `defer` still runs. If it crashes, the connection is aborted, so the client never takes a partial body for a complete one. |
| `fn stream(kind: String, size: Int, make: fn(Address[Stream])) Response` | The same for a body of known size, in bytes, so the client can show the progress. If `make` sends more or less than that, the connection is aborted. |
| `fn events(make: fn(Address[Stream])) Response` | Returns a response that pushes events to a browser (server-sent events). The browser receives them with `new EventSource("/news")`, which reconnects if the connection breaks. Every event is created with `http.event`. If other actors send the events, `make` passes them the stream, and waits: A server with a list of streams can `monitor` them, to be notified when a browser disconnects. |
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
| `fn websocket(start: fn(Address[WebSocket]) Address[Receiver]) Response` | Upgrades the connection to a WebSocket, so both sides can send messages at any time. `start` returns the server that receives them. A browser lets every website connect, cookies included: where that matters, check `origin` in the headers of the request first. |
| `fn connect(url: String, start: fn(Address[WebSocket]) Address[Receiver]) Result[Address[WebSocket], String]` | Opens a WebSocket connection as a client, to a URL like `wss://example.com/chat`. `start` returns the server that receives the messages, and it is running when this function returns: |
| `fn connect_with(request: Outgoing, start: fn(Address[WebSocket]) Address[Receiver]) Result[Address[WebSocket], String]` | The same with headers or another `timeout`, which applies until the connection is established. All other fields of the request are ignored: `http.Outgoing(url:, headers: [("authorization", token)])`. |
| `fn serve(port: Int, route: fn(Request) Response)` | Runs an HTTP server on a port, for as long as the program runs. |
| `fn serve(port: Int, route: fn(Request) Response, certificate: Certificate)` | The same over TLS, for `https://` and `wss://`: |
| `fn limit_connections(all: Int, from_one: Int)` | Sets the maximum number of open incoming connections of this program: in total, and per client IP address. Above it a client gets a 503, or is disconnected with TLS. The default follows from the limits of the system for open files and memory, and is a quarter of that for one address that is not in a private network. Behind a proxy all connections come from its address, so there the second limit has to be as high as the first. |

### io

Standard input and output.

| Function | What it does |
| --- | --- |
| `fn print[A](values: A)` | Writes its arguments on one line, with spaces between them. |
| `fn write(text: String)` | Writes a string without a line break, for example for a prompt. |
| `fn read_line() Option[String]` | Reads the next line from standard input. Returns `None` at the end of the input. |
| `fn read_all() String` | Reads standard input until its end: `swarm run count.swr < words.txt`. |
| `fn inspect[A](value: A) A`<br>`fn inspect[A](value: A, label: String) A` | Prints a value for debugging, in the syntax of the language with the names of its fields, and returns it unchanged. So it can be used in the middle of a pipeline. `label` is printed in front. |

### jobs

A persistent job queue for background work: jobs are stored in a database until they are done, also if the
program ends in between.

```swarm
emails: Queue[Email] = jobs.queue(db, "emails")?
jobs.add(emails, Email(to: "ada@example.com", text: "Welcome"))?
```

A `Worker` runs them, as a child of a supervisor:

```swarm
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

```swr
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

```swr
pub struct Queue[A] do
  db: Address[Statements]
  name: String
  is_postgres: Bool
end
```

A queue of jobs, each of type `A`.

```swr
pub struct Failed[A] do
  id: Int
  job: A
  error: String
end
```

A job that failed after all attempts, with the last error.

```swr
pub struct Work do
  db: Address[Statements]
  name: String
  is_postgres: Bool
  run: fn(String) Result[Void, String]
end
```

The configuration of a `Worker`: which jobs it runs, and how. `jobs.work` creates it.

```swr
pub server Worker(work: Work, at_once: Int)
  on Running Int
```

Runs the jobs of a queue, at most `at_once` concurrently and each in its own actor. Several
workers, also in other programs, can share a queue, and each job goes to one of them. A worker
polls for jobs four times a second. On a graceful shutdown it starts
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
| `fn stop_repeating[A](queue: Queue[A], name: String) Result[Void, String]` | Removes a recurring job that `repeat` added. |
| `fn length[A](queue: Queue[A]) Result[Int, String]` | Returns the number of jobs that are waiting or running. |
| `fn failed[A](queue: Queue[A]) Result[List[Failed[A]], String]` | Returns the failed jobs, the latest first, and at most 1,000. |
| `fn retry[A](queue: Queue[A], id: Int) Result[Void, String]` | Retries a failed job, with all its attempts again. |
| `fn drop[A](queue: Queue[A], id: Int) Result[Void, String]` | Deletes a failed job. |
| `fn work[A](queue: Queue[A], run: fn(A) Result[Void, String]) Work` | Creates the configuration of a `Worker`: the queue, and the function that runs a job. |

### json

Encoding and decoding of JSON. Parsing returns a `Json`, and any value can be serialized. `Bytes` are encoded
as Base64 strings.

```swr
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

```swr
pub annotation Name(value: String)
```

Sets the name of a field or a variant in JSON, if it differs.

| Function | What it does |
| --- | --- |
| `fn read[A](text: String) Result[A, String]` | Decodes JSON directly into a type, which has to be known from the context: `user: Result[User, String] = json.read(text)`. Unknown fields are ignored. A missing field gets its default value, or None if it is an Option. The error says where the JSON does not match the type. |
| `fn parse(text: String) Result[Json, String]` | Parses JSON into a `Json`. The error says where the syntax is invalid. |
| `fn from[A](value: A) Json` | Converts any value to `Json`: a struct becomes an Object, a list an Array, and None is Null. |
| `fn write[A](value: A) String` | Serializes any value as JSON, on one line. |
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

### kv

A persistent key-value store, for data that needs no tables of its own: settings,
sessions, carts, counters. It is stored in a database of `sqlite`, next to the other tables.

```swarm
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

```swr
pub struct Store[K, V] do
  db: Address[Database]
  name: String
end
```

A store with keys of type `K` and values of type `V`.

```swr
pub struct Change[K, V] do
  key: K
  value: Option[V]
end
```

A change that `watch` reports: the current value of a key, or `None` if it was removed or has expired.

```swr
pub server Watch(db: Address[Database], owner: Address, run: fn())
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
| `fn reverse[A](list: List[A]) List[A]` | Returns the items of `list` in reverse order. |
| `fn join[A](list: List[A], separator: String) String` | Joins the items into one string, with `separator` between them. |
| `fn sum[A: Num](list: List[A]) A` | Returns the sum of all items. |
| `fn sort[A: Ord](list: List[A]) List[A]` | Sorts `list` in ascending order. The sort is stable: equal items keep their order. |
| `fn sort_by[A, B: Ord](list: List[A], f: fn(A) B) List[A]` | Sorts `list` in ascending order by the key that `f` returns for each item. The sort is stable. |
| `fn map[A, B](list: List[A], f: fn(A) B) List[B]` | Applies a function to every item. |
| `fn filter[A](list: List[A], f: fn(A) Bool) List[A]` | Returns the items for which `f` returns `true`. |
| `fn filter_map[A, B](list: List[A], f: fn(A) Option[B]) List[B]` | Applies `f` to every item, and keeps the values that it returns in `Some`. |
| `fn flat_map[A, B](list: List[A], f: fn(A) List[B]) List[B]` | Applies `f`, which returns a list, to every item, and concatenates the results. |
| `fn flatten[A](parts: List[List[A]]) List[A]` | Concatenates a list of lists into one list. |
| `fn partition[A](list: List[A], f: fn(A) Bool) (List[A], List[A])` | Splits `list` into the items for which `f` returns `true`, and all others. |
| `fn group_by[A, B](list: List[A], f: fn(A) B) Map[B, List[A]]` | Groups the items by the key that `f` returns for each. Both the groups and the items in them keep the order of `list`. |
| `fn unique[A](list: List[A]) List[A]` | Removes duplicates. The first occurrence of each item stays, in the order of `list`. |
| `fn find[A](list: List[A], f: fn(A) Bool) Option[A]` | Returns the first item for which `f` returns `true`, or `None` if there is none. |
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
| `fn chunk[A](list: List[A], size: Int) List[List[A]]` | Splits `list` into chunks of `size` items. The last one can have fewer. |
| `fn reduce[A, B](list: List[A], first: B, f: fn(B, A) B) B` | Reduces `list` to one value: calls `f` with the accumulator, which starts as `first`, and each item. |
| `fn for_each[A](list: List[A], f: fn(A))` | Calls `f` for every item, for its side effects. |
| `fn enumerate[A](list: List[A]) List[(Int, A)]` | Returns a list of tuples, each with the index of an item and the item. |
| `fn zip[A, B](list: List[A], other: List[B]) List[(A, B)]` | Returns a list of tuples with the items at the same index in both lists. It is as long as the shorter list. |

### log

Structured logging, for people and for other programs.

```swarm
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

```swarm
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

```swr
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

```swr
pub struct Attachment do
  name: String
  data: Bytes
  kind: Option[String] = None
end
```

A file attached to a mail. Without a `kind`, like `application/pdf`, the content type follows from its name.

```swr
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

```swr
pub type Security = StartTls | Tls | Unprotected
```

The encryption of the connection. `StartTls` starts unencrypted and upgrades to TLS first, mostly at port 587. `Tls`
encrypts from the start, at port 465. With `Unprotected`, anybody on the network can read the mails and the password.

```swr
pub type Unsent =
  | Refused(reason: String)
  | NotNow(reason: String)
```

Why a mail was not sent. `Refused` is permanent, for example because there is no such address, so do not retry.
`NotNow` is temporary, so a retry can succeed.

| Function | What it does |
| --- | --- |
| `fn from_url(url: String) Result[MailServer, String]` | Parses the URL of a mail server: `smtp://user:password@mail.example.com:587`, or with `smtps://` for TLS from the start. Special characters in the password are URL-encoded, as `http.encode` does it. With `smtp://localhost` there is no TLS, as for a server that only displays mails during development. |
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
| `fn map_values[K, V, W](map: Map[K, V], f: fn(V) W) Map[K, W]` | Applies `f` to every value. The keys stay the same. |
| `fn filter[K, V](map: Map[K, V], f: fn(K, V) Bool) Map[K, V]` | Returns the entries for which `f` returns `true`. It is called with the key and the value. |

### math

Mathematical functions: conversion, rounding and comparison of numbers.

| Function | What it does |
| --- | --- |
| `fn to_float[A: Num](number: A) Float` | Converts a number to a `Float`. |
| `fn to_int[A: Num](number: A) Int` | Converts a number to an `Int`, and truncates the fractional part. |
| `fn round[A: Num](number: A) Int` | Rounds to the nearest integer. Halves are rounded up. |
| `fn sqrt(number: Float) Float` | Returns the square root. |
| `fn abs[A: Num](number: A) A` | Returns the absolute value. |
| `fn min[A: Ord](a: A, b: A) A` | Returns the smaller of two values. |
| `fn max[A: Ord](a: A, b: A) A` | Returns the larger of two values. |

### metrics

Metrics of a running program: counters for events, gauges for current values, and histograms for
distributions, like durations.

```swarm
metrics.count("orders")
metrics.count("orders.items", 3, {"shop": "berlin"})
metrics.gauge("temperature", 21.5)
metrics.record("order.price", 12.5)
```

swarm itself records actors, messages, crashes, memory, and requests to and from other servers.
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

```swarm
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

```swr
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

```swr
pub type Login =
  | Bearer
  | InCookie(name: String)
  | InHeader(name: String)
```

The authentication scheme: `authorization: Bearer ...`, or a secret in a cookie or a header with
this name.

```swr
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

```swr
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

```swr
pub struct Body do
  kind: String
  text: String
  example: Json
  schema: Json
end
```

The body of a request, from `openapi.takes_json` or `openapi.takes_form`.

```swr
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

### random

Random values. They all come from the operating system and are cryptographically secure, so they are suitable for
passwords and tokens too.

| Function | What it does |
| --- | --- |
| `fn int(from: Int, to: Int) Int` | Returns a random integer between `from` and `to`, inclusive: `random.int(1, 6)`. |
| `fn float() Float` | Returns a random number from 0.0 up to 1.0, exclusive. |
| `fn bytes(length: Int) Bytes` | Returns `length` random bytes: `random.bytes(16) \|> bytes.to_hex` creates a token. |
| `fn pick[A](list: List[A]) Option[A]` | Returns a random item of `list`, or `None` if it is empty. |
| `fn shuffle[A](list: List[A]) List[A]` | Returns the items of `list` in random order. |

### reflection

Reflection: inspects the types of a program at runtime: their fields, their annotations, and
their documentation comments. For libraries that work with any type.

```swarm
for field in reflection.fields(User) do
  io.print(field.name, field.kind, reflection.note(field, Column))
end
```

A type is passed by its name. A function that takes a type has a parameter `Type[A]`. A single field is
written `User.name`, and is a `FieldOf[User, String]`.

```swr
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

```swr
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

```swarm
fn pair[A, B](field: FieldOf[A, B], value: B) String, do: "#{field.name} = #{value}"

fn main() do
  io.print(pair(User.age, 36), User.age.kind)      # => age = 36 Option[Int]
  io.print(pair(User.name, 36))      # error: `value` in `pair` expects String, got Int
end
```

`reflection.note` accepts it like a `Field`.

```swr
pub struct Shape do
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
| `fn fields[A](of: Type[A]) List[Field]` | Returns the fields of a struct, in declaration order. For a type with several variants, use `shapes`. |
| `fn shapes[A](of: Type[A]) List[Shape]` | Returns the variants of a type, in declaration order. |
| `fn note[A, B](of: A, annotation: B) Option[Void]` | Returns the arguments of an annotation on a field, a variant or a type: `reflection.note(field, Column)`. With one parameter it is that value, and with several a tuple of them, so this one returns an `Option[(String, Int)]` for `annotation Column(name: String, width: Int)`. It is `None` if the annotation is missing. |
| `fn build[A](of: Type[A], fields: Map[String, Json]) Result[A, String]` | Creates a value from a map of its fields, and checks their types, as `json.read` does. The names are those in the source code, and not those of `@json.Name`. |

### regex

Regular expressions. A pattern is written as `r"..."`, where a
backslash needs no escaping. A literal pattern is checked at compile time.

```swarm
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

```swr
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

```swarm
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

```swr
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
| `fn finish_all[A](all: Sessions[A], is_meant: fn(A) Bool) Result[Void, String]` | Ends all sessions for which `is_meant` returns `true`: `sessions.finish_all(all, user -> user == 7)`. Use it for example when a user changes their password. It checks every session, in linear time. |

### sqlite

SQLite databases: a whole database in one file, with nothing to install.

```swarm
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

```swr
pub annotation Name(value: String)
```

Sets the name of a field or a variant in tables, if it differs there:
`@sqlite.Name("created_at")` is written before it.

```swr
pub server Database(door: Door, owner: Address)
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
| `fn slice(text: String, from: Int, to: Int) String` | Returns the substring from the index `from` up to `to`, exclusive. Indices out of bounds are clamped. It counts characters from the start each time, so to iterate over all characters, use `chars`. |
| `fn split_once(text: String, separator: String) Option[(String, String)]` | Splits `text` at the first occurrence of `separator`, or returns `None` if there is none. |
| `fn split(text: String, separator: String) List[String]` | Splits `text` at every occurrence of `separator`. |
| `fn lines(text: String) List[String]` | Splits `text` into lines, at `\n` or `\r\n`. A trailing line break adds no empty line. |
| `fn trim(text: String) String` | Removes leading and trailing whitespace. |
| `fn trim_start(text: String) String` | Removes leading whitespace. |
| `fn trim_end(text: String) String` | Removes trailing whitespace. |
| `fn pad_start(text: String, width: Int, by: String) String` | Pads `text` at the start with `by` until it has `width` characters. A longer string is not truncated. |
| `fn pad_end(text: String, width: Int, by: String) String` | Pads `text` at the end with `by` until it has `width` characters. |
| `fn repeat(text: String, times: Int) String` | Repeats `text` as often as `times` says. A result of more than 4 GB is a crash. |
| `fn replace(text: String, old: String, by: String) String` | Replaces every occurrence of `old` with `by`. |
| `fn upper(text: String) String` | Converts `text` to upper case. |
| `fn lower(text: String) String` | Converts `text` to lower case. |
| `fn parse_int(text: String) Option[Int]` | Parses an integer. Returns `None` if `text` is not one, or on overflow of `Int`. |
| `fn parse_float(text: String) Option[Float]` | Parses a floating-point number like `3`, `-0.5` or `1e6`. Returns `None` if `text` is not one, or on overflow. |
| `fn parse_decimal(text: String) Option[Decimal]` | Parses an exact decimal number like `3` or `-0.50`. Returns `None` if `text` is not one. `Decimal(text)` is for string constants of the program itself, and crashes if they are invalid. |
| `fn chars(text: String) List[String]` | Returns the characters of `text` as a list of strings. |
| `fn bytes(text: String) Bytes` | Returns the UTF-8 encoding of `text`. |
| `fn from_bytes(data: Bytes) Result[String, String]` | Decodes UTF-8. An `Err` says at which position `data` is invalid. |

### system

Command-line arguments, environment variables, and the exit code of a program.

| Function | What it does |
| --- | --- |
| `fn args() List[String]` | Returns the command-line arguments: `["add", "milk"]` for `swarm run notes.swr add milk`. |
| `fn env(name: String) Option[String]` | Returns the value of an environment variable, like `PORT`, or `None` if it is not set. |
| `fn exit(code: Int)` | Ends the whole program at once, whatever its actors are doing. The exit code 0 means success, and 1 to 255 an error. Pending `defer` expressions do not run. |

### tables

Shared in-memory tables, which many actors read concurrently without sending messages. A map belongs to one actor,
and others have to ask it. A table is accessible to all actors that have a reference to it.

```swarm
rates: Table[String, Float] = tables.new()
tables.put(rates, "USD", 16_500.0)
tables.get(rates, "USD")               # => Some(16500.0)
```

A `View` is read-only, so it is clear who writes: mostly one server. A table is
there as long as any actor has a reference to it, also after the one that created it has ended. It is only
in memory: persistent data belongs in a database.

Every single call is atomic. Between two calls others can change the table, so to update a value
depending on the previous one, use one server, or `tables.add`.

```swr
pub struct Table[K, V] do

end
```

A mutable key-value table, shared by many actors. `tables.new` creates one, and all
actors with a reference see the same entries.

```swr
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

```swr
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

### tcp

TCP connections, as a client and as a server, with bytes in both directions.

```swr
pub protocol Connection do
  on Received(data: Bytes)
end
```

The program has a server for each connection, which implements this protocol to receive data.
Bytes arrive in pieces of any size, so a line can be split across two of them, and so can a character.

```swr
pub server Listener(port: Int, start: fn(Address[Socket]) Address[Connection])
  on Port Int
  on Close
```

Listens on a port and accepts connections. Each one gets a Socket and a server of the program,
which `start` returns for it. Port 0 picks any free port, and `Port()` returns it.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```swr
pub server TlsListener(port: Int, start: fn(Address[Socket]) Address[Connection], certificate: Certificate)
  on Port Int
  on Close
```

The same over TLS 1.2 and 1.3. `start` is only called after the TLS handshake, which has a
timeout of 10 seconds. If a file of the certificate is missing or invalid, it crashes with the reason.
- `Port`: Returns the port on which it listens.
- `Close`: Stops accepting connections. Open ones continue.

```swr
pub struct Certificate do
  chain: String
  key: String
end
```

A TLS certificate: two files in PEM format. `chain` is the certificate, followed by the
intermediate certificates up to a trusted certificate authority. `key` is the private key.
When the files are replaced, new connections use the new ones, so no restart is needed.

```swr
pub server Socket(handle: Handle, start: fn(Address[Socket]) Address[Connection])
  on Send(data: Bytes)
  on Close
  on Peer String
```

A TCP connection. It ends when the other side closes it, or when the server of the
program ends. That server ends along with it, unless it handles `on Down(who, reason)`:
then it is notified, and has to `stop` by itself. The reason is "normal" if
there was no error.
- `Send`: Sends bytes. If the other side reads more slowly, the sender has to wait (backpressure).
- `Close`: Closes the connection, after all messages that were sent before.
- `Peer`: Returns the address of the other side, like `127.0.0.1:50312`.

```swr
pub server OpenConnection(handle: Handle, owner: Address)
  on Read Result[Option[Bytes], String]
  on Read(limit: Int) Result[Option[Bytes], String]
  on Write(data: Bytes) Result[Void, String]
  on Secure(host: String) Result[Void, String]
  on Secure(host: String, certificates: String) Result[Void, String]
  on IsQuiet Bool
  on Peer String
  on Close
```

A connection that is read on demand, like an open file: for request-response protocols, where one side asks and
the other answers. It is closed along with the actor that opened it.

```swarm
connection = tcp.open("example.com", 7)?
call Write(b"hello") on connection?
answer = call Read on connection?      # Some(b"hello"), and None at the end
```
- `Read`: Reads the next bytes, in pieces of any size. It waits without a limit, so the caller sets a
timeout. Returns `None` at the end of the stream.
- `Read`: Reads the next bytes, or returns an `Err` if none arrive within a timeout in milliseconds.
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
| `fn open(host: String, port: Int) Result[Address[OpenConnection], String]` | Connects to a port of a host, for reading on demand. After a timeout of 10 seconds it is an `Err`. |

### time

Clocks, dates, time zones and sleeping. All durations are in milliseconds, and a moment is a Unix timestamp: the
milliseconds since 1970. It is the same everywhere, and only a date depends on the time zone. Without
a `Zone` dates are in UTC.

```swr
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

```swr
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

### topics

Publish/subscribe (pub/sub). The publisher does not know the subscribers, and nobody has
to keep a list: a page shows an order as soon as it changes, a cache invalidates its entries.

```swarm
ORDERS: Topic[Order] = topics.topic("orders")

server Page do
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

```swr
pub struct Topic[T] do
  name: String
  is_across: Bool
end
```

A topic with messages of type `T`. The same name always means the same topic, so a
constant is a good place for it.

```swr
pub server Watch(owner: Address, begin: fn() Result[Bool, String], work: fn() Bool)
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

### traces

Distributed tracing: follows one request through all actors that take part in it, and into other servers.

```swarm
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

### validations

Validation rules for the values of a type, as annotations in its declaration.

```swarm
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

```swarm
struct Trip do
  from: Int
  to: Int
end

impl Rules for Trip do
  fn of(trip), do: [At("to", trip.from <= trip.to, "is before the start")]
end
```

```swr
pub type Limit =
  | Fixed(value: Int)
  | Config(key: String)
```

The source of the limit in a rule: a constant, or a configuration key that is looked up
each time a value is validated.

```swr
pub annotation Min(limit: Limit)
```

The minimum of a number, or the minimum number of characters, bytes, items or entries.

```swr
pub annotation Max(limit: Limit)
```

The maximum of a number, or the maximum number of characters, bytes, items or entries.

```swr
pub annotation Email
```

A string in the format of an email address. Only sending a mail tells whether it exists.

```swr
pub annotation Url
```

A string that is a URL, with `http://` or `https://`.

```swr
pub annotation Pattern(pattern: String, message: String)
```

A string that matches a pattern of the module `regex` as a whole, and the error message if it does not:
`@validations.Pattern(r"[a-z0-9-]+", "only has small letters, digits and `-`")`.

```swr
pub type Rule =
  | Holds(is_true: Bool, message: String)
  | At(field: String, is_true: Bool, message: String)
```

A condition that has to be true, and the error message if it is not. The problem of `Holds` is reported for the
whole value, and that of `At` for a field of it, or for something in there, like `lines[2]`.

```swr
pub trait Rules do
  fn of(value: Self) List[Rule]
end
```

Custom rules of a type, for a value or between its fields. They apply wherever the
type is used. All of them are evaluated each time, also if others have failed already.

```swr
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

### yaml

Encoding and decoding of YAML 1.2. It uses the same `Json` as the module `json`.

```swr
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

- `==` compares contents, never identity.
- Comparing two types that can never be equal does not compile.
- Only Int turns into Float or Decimal by itself, and they are compared by value. Every other conversion is written out, as in `math.to_int(x)` or `strings.from(x)`.
- Int has 64 bits and a sign. Float is a 64-bit IEEE 754 number.
- I8 to I64 and U8 to U64 have exactly that many bits. A result that does not fit is a crash, and converting a number that does not fit is always one. They mix neither with Int nor with each other.
- Decimal keeps every digit, so 1.10 stays 1.10 and equals 1.1. Only a division that never ends is cut off, after 28 digits. It is made from a text or a whole number, never from a Float in passing.
- Dividing by zero is a crash.
- `%` takes the sign of the left side.
- Text is UTF-8 and never changes. Positions start at 0.
- Bytes never change, and never turn into a text by themselves. A byte is a number from 0 to 255, and `\xff` writes one that is no letter.
- In `r"\d+"` nothing is special, so a backslash stands for itself and there are no values in it. If it has quotes, it stands in `r"""..."""`. In any other text, a backslash before a letter or digit has to mean something.
- `html"..."` and `html"""..."""` are a piece of a page, of the type `Html` in the module `html`. In `html"<p>#{name}</p>"` the value is only text, whatever is in it. An `Html` goes in as it is, and so does a list of them or an Option of one. `html.Html(text)` makes one of any text, as it is.
- A value stands between tags, or in the quotes of an attribute. There a Bool or an Option can be all of it, and says whether there is an attribute at all: `checked="#{is_done}"`. In `<script>`, in `<style>`, in the name of a tag or an attribute, and in one like `onclick`, a value does not compile. In `style` only a number does.
- An address that a value begins, as in `href`, is checked when the page is made: one that could run something, like `javascript:`, becomes `about:invalid#`. Whose scripts run has to be written out: `src="/assets/...`. A page that ends inside of a tag, a comment or quotes does not compile.
- A backslash before `#{` makes it ordinary text. Text over several lines stands between `"""` and loses its indentation.
- Maps keep the order in which keys were added, and are equal without it. Any value can be a key.
- A condition has to be Bool. Nothing else counts as true or false.
- Type parameters are found out from the arguments and never written in a call. `List[Int]` is not a `List[Float]`.

### Data types

- Fields that every variant has can be read directly. Others need a look at the variant first.
- A tuple has an order if all of its parts do: the first parts that differ decide. Lists and structs have none, and `lists.sort_by` takes a tuple to sort them by several things.
- A function that says no type gives `Void`. `Ok()` is a result that worked and has nothing to carry.
- A default value is worked out again for every value that needs it. It can use constants and functions, but not the other fields.
- Fields can be given in any order.
- A shape of a type can be made and taken apart in order, without the names of its fields: `Rect(3, 4)`. A struct always needs them. Fields at the end that have a default can be left out.
- A pattern looks for the name of a shape in the type of its value. So two modules can have shapes with the same name, and no pattern has to say which one is meant. It can, with the module in front: `Err(users.NotFound)`. Making such a value takes the module if the name alone is not clear.
- A type can have its module in front, as in `row: users.Row`. It needs that where two imported modules have a type with this name.
- What a message carries is given and taken apart in order, like the arguments of a function.
- A binding can take a value apart if its type has one shape. Several shapes need branches.
- A new type can do nothing its inner type can: no adding, no joining. `UserId(5)` makes one, and `.value` or a pattern takes it out. It costs nothing at run time.
- A trait lists functions without their bodies. `Self` stands for the type that has the trait, and every function takes at least one value of it: that value decides which impl runs.
- An impl has all functions of one trait for one type, and nothing else. It can leave out the types, because the trait has them. There is one impl for every trait and type, and nothing has a trait without one.
- A function of a trait is called by the name of the trait: `Shape.area(circle)`. Values still have no methods, and `area` alone means nothing.
- An impl stands in the module of its trait or in the module of its type. Types that come with the language, like Int and List, get theirs next to the trait.
- A module that imports the one with the trait can use the trait by its own name, without the name of the module.
- A bound asks for a trait: `T: Shape` takes every type with an impl. An impl for a type that holds others can ask for one too, so a list has a trait if what it holds has it.
- A trait is no type of a value, so a list cannot hold different types that have it. A type with several shapes does that.

### Names and order

- Functions and types can be used before the line that declares them. Variables cannot.
- A new binding counts until the end of its block. After that, the name means what it meant before.
- Functions of the library stand in modules, and a file imports those it uses, like `import io`. What makes a value or crashes, like `Some` and `panic`, needs no import, and neither do the types of the language. A module of the program cannot have the name of one, and a variable with such a name hides it.
- Values have no methods from the library. A dot stands before a field, or after a module.
- `|>` hands a value to the function after it, as the first argument: `x |> f(y)` is `f(x, y)`.
- `?` right after a message counts for its reply: `file !? ReadLine()?` is `(file !? ReadLine())?`, and the expression can go on from there. With `within` it needs the parentheses.
- `?` after a step of `|>` counts for the whole step: `x |> f(y)?` is `f(x, y)?`.
- A name nobody uses does not compile, unless its line ends with `# --ignore`. A reason can follow. Parameters may stay unused, and `_` alone is a place for a value nobody needs.
- The versions of a function stand together and are tried from top to bottom. They differ in their patterns, never in their types.
- The types of a function with versions are written once, in a line above them. Modifiers like visibility go there too.
- Versions that miss a case do not compile, and neither does one that can never run.
- The same name with another number of parameters is a function of its own, and so it is with messages. Methods always have one number.
- Handlers can have versions as well, one for each kind of content a message can have.
- A branch with a condition may not apply, so it covers nothing.
- `[first | rest]` takes a list apart in a pattern, and puts one together anywhere else.
- `"GET " + path` fits a text that starts like this, and `"/users/" + id + ".json"` one that ends like that as well. One part is open, and may be empty. Bytes work the same: `b"\x89PNG" + rest`.
- `<<size: U16, data: Bytes(size) | rest>>` takes bytes apart in a pattern, and makes them anywhere else. Parts are `U8` to `U64`, `I8` to `I64`, `Bits(4)` and `Bytes(4)`, or bytes as they are. The first byte of a number is the highest one, and `Little(U16)` turns that around.
- A size can use the parts before it, with `+`, `-` and `*`. Bytes that are too short or too long do not fit, which is no crash. Without a rest, nothing may be left. Bits have to fill whole bytes.
- A number that does not fit in its part is a crash where bytes are made.
- `pattern as name` also names the whole value, with the type it had before. It can stand at any part of a pattern. A name alone or `_` needs none.
- A function on one line holds one statement.
- A function without a name holds one value or a whole block. `return` leaves that function, and not the one around it.
- Where one tuple comes, a function without a name can have a name for each of its parts: `(name, price) -> price`. Next to other values the tuple has parentheses of its own, to any depth: `(sum, (name, price)) -> sum + price`. Loops do the same: `for (name, (first, last)) in ...`.
- If nothing says what comes, several names for one value make it a tuple. A part that nobody uses is like any other name nobody uses, and `_` leaves it out.
- `?` leaves the function it stands in as well, with or without a name.
- A function without a name has no types written in it. They follow from the function it is given to.
- Arguments and operands are evaluated from left to right. `and` and `or` stop as soon as the answer is known.
- `&&`, `||` and `!` can be written for `and`, `or` and `not`. A formatter picks one.
- A new line ends a statement, except inside ( ) and [ ], after an operator or a comma, and before `|>` or `.`.
- Constants outside functions are computed before `main` runs, imported files first.
- Branches are tried from top to bottom, and the first that fits is taken.
- A `match` that misses a case does not compile.

### When something goes wrong

- A crash ends the actor it happens in. In `main` it ends the program with exit code 1.
- A crash cannot be caught. It is for mistakes in the program, and errors are for everything that can be expected.
- `?` works in functions that return a Result with the same kind of error, or an Option. `results.map_err` turns one error into another.
- An open file is an actor. `files.open(path, Adding)` gives an `Address[OpenFile]`, which takes ReadLine, Read, Write, WriteLine, Seek, Size and Close, and every reply is a Result. It is opened for Reading, Writing, Adding or Changing, and closes when the actor that opened it ends.
- What was put off last runs first.

### Tasks and messages

- Messages from one actor to another arrive in the order they were sent. Between different senders there is no order.
- An actor handles one message at a time.
- A handler that changes the state ends by saying so: `reply left with (count: left)` in a call, and `next with (count: left)` where nobody waits for a reply. Both leave the handler, like `return`.
- What is not named there stays as it is. If nothing changes, the value alone is the reply.
- The reply and all changes are worked out with the old state, and only then does it change. An error handed on in there, or a crash, changes nothing.
- `reply` and `next` only stand in a handler, and not in a function inside of it or in what is put off.
- A message can leave types open, like a generic function. What it carries, or what its reply is used as, settles them. A server cannot keep a value of an open type in its state.
- `delegate work(n)` ends a handler: a process of its own works out the reply, and the server goes on with the next message. It sees the state as it was, and `with` changes that at once, as in `delegate work(n) with (started: started + 1)`.
- A handler with `from caller` after its reply has whoever waits as a value, a `Caller` of the type of that reply. It can end with `next`, with or without changes, and then the reply comes later: `actors.reply(caller, value)` gives it, from any actor that has the `Caller`. A value or `reply` still replies at once.
- `actors.reply` says whether somebody still waited: not after another reply, not when the time of the call was over, not when whoever waited is gone, and not after a cast. The first reply counts.
- A message without a reply has a `Caller` without a value, and whoever called waits until `actors.reply(caller)`, also when the handler just ends.
- If the server ends, or nobody has the `Caller` any more, whoever waits hears that no reply comes. `from` does not go with `delegate`, nor with a message that leaves types open. With versions, it stands in the line with the types.
- `on Start` of a server is no message: it runs by itself, once and before the first message. It takes nothing, replies nothing, and can do what other handlers can, like `next with`, `stop` or sending the server itself a message for later. Nobody can send `Start`, and no protocol lists it.
- Whoever starts a server does not wait for `on Start`. Messages that come meanwhile wait until it is done. A crash in there is a crash of the server, and after a restart it runs again.
- If what was delegated crashes, whoever waits hears that, and the server goes on. Replies that were delegated come in the order in which they are done.
- Whoever sends a message decides whether to wait for its reply. If nobody does, the reply is dropped, also one that says what went wrong. Waiting for a message without a reply takes until it was handled.
- A message that carries nothing is only its name: `Total` is `Total()`, where it is declared and where it is sent.
- `call Total() on counter` is `counter !? Total()`, and `cast Add(1) on counter` is `counter ! Add(1)`. The time comes last: `call Total() on counter within 500` and `cast Add(1) on counter after 500`. A `?` at the end is about the reply: `call ReadLine() on file?`. An address that needs one of its own stands in parentheses. What follows is about the reply too, so `call Total() on counter + 1` adds to it. In a chain the address comes from `|>`, so there is no `on`, and `cast` gives it back: `counter |> cast Add(1) |> call Total()`.
- `actors.cast(to, Message())` is `to ! Message()` and gives the address back, and `actors.call(to, Message())` is `to !? Message()`. A third argument is the time for `after` or `within`. The message is written right there, as it is no value of its own.
- A task is an actor that runs one function. If it crashed, `tasks.await` gives an `Err` that says why, and the same goes for one that takes more than 5 seconds. A second argument is another limit in milliseconds. A task that is not done yet can be asked again. `tasks.map` waits as long as it takes.
- Only the actor that started a task can wait for it, and once. When that actor ends, its tasks end too. A task that crashes does not take that actor along.
- A table stands outside of all actors, and everybody who has it sees the same, at the same time and without a message. What goes in or comes out is a copy. It is there as long as anybody has it, also when the actor that made it is gone, and only in memory.
- Every call on a table does one thing as a whole. Between two calls others can change it, so a value that depends on the one before belongs to one server, or to `tables.add`.
- A `Table` goes wherever a `View` of the same types is wanted, and never the other way. A program cannot make either by itself, and they are no data that can be written.
- `actors.as(who, Guest)` gives the address with its kind if it leads to a Guest, and else nothing. It also knows this for an actor that is gone. A name that nobody has counts as what its registry holds. With a protocol, it fits every server that keeps it.
- A message is checked where it is sent: the actor has to accept it, with values of the right types. An actor whose kind is unknown can be compared and watched, but gets no messages.
- The handlers of a server are all it accepts, so no message arrives that nobody handles.
- A protocol names messages, with their values and answers. Every server that accepts them all in the same way keeps it, without saying so, and it may accept more. Its address then goes wherever one of the protocol is expected. Through that only the messages of the protocol can be sent. A registry may hold a protocol as well, and then takes every server that keeps it.
- A protocol starts nothing and has no state. It is no type of a value either: only addresses lead to it.
- A registry is a function from names to addresses, and works wherever a function does. `address.name` gives the name back. Two addresses are equal if registry and name are.
- With `unless taken`, an actor only starts if its name is free. The address leads to whoever has the name, so everybody can ask for a room without knowing whether it is open. The values of the call are worked out either way.
- The names in a registry `across nodes` are the same on all nodes of a cluster, and its actors get messages from everywhere. Functions, callers and tables only mean something where they were made, so no message of such an actor can carry them. An actor stays on the node that started it. When that is gone, whoever monitors the actor gets `Down`, and the name is free again. Without a cluster, such a registry is like any other.
- A registry holds one kind of actor, so whatever `users` gives is of the type `Address[User]`.
- An actor that monitors others has to handle `Down`.
- After a restart an actor has its first state again. The message that crashed it is gone, and the others are still waiting.
- A mailbox holds 16 messages. Whoever sends to a full one waits.
- A call gives up after 5 seconds. The answer is dropped if it still comes.
- A supervisor starts its actors in the order they are listed, and stops them in reverse.
- It gives up after more than 3 restarts in 5 seconds, unless it says otherwise. An actor is always restarted, unless its line says otherwise.
- An address belongs to one actor at a time. Taking one that is in use is a crash.
- When the system asks the program to end, every server that handles `Shutdown` gets this message, the last that started first. The program waits until they are done, but not for ever. It carries nothing, and a program can send it too.
- When every task waits for another one, the program stops and says so.
- `time.sleep(time.infinity)` never comes back. At the end of `main` it keeps a service running until somebody stops the program.
- `time.infinity` goes wherever a number of milliseconds goes, so it also takes the limit off a call. It is no number, so nothing can be calculated with it.

### Tests

- Every test runs in a program of its own, so none depends on what another one did. It fails if it crashes.
- A file with tests is a module of its own. It imports what it tests and sees only what is public.
- A test in any other file does not compile. Everything in `tests` is for tests only, and never becomes part of the program.

### Data as text

- The type that `json.read` gives has to be known where it is called: from a type that is written there, or from what the function around it gives back. A type parameter is not enough.
- What does not fit is an `Err` and never a crash. It starts with the place, as in `tags[1]: expected a string, got 2`.
- Of two fields with the same name in the text, the last one counts.
- A default value of a field is used where the field is missing, and has to be written out for that. `null` is None, and nothing else.
- Whole numbers have to fit in their type. A Decimal keeps every digit of the text. The keys of a Map are texts or whole numbers.
- A type with several shapes is an object with the name of its shape in `type`. A shape without fields is only its name, as a text.
- A type with one value inside, like `UserId`, is written as that value. Functions, addresses and open files are no data: a type with one of them does not compile where it is read.
- `Bytes` are a text in Base64 there, as JSON has no place for them.
- An annotation is declared like a type with fields: `annotation Column(name: String)`. `@Column("id")` stands before a type, a shape or a field, and each one only once.
- Annotations are only data. They change nothing by themselves, and take values that are written out, not calculated.
- `@json.Name("userName")` says what a field or a shape is called in JSON. Two of them cannot have the same name there.
- `User.age` is the field itself, a `FieldOf[User, Int]` of the module `reflection`, and so is `users.User.age` with a module in front. A field that is an Option of an Int is a `FieldOf[User, Int]` too, as one compares it with what is inside, and its `kind` says the rest.
- That works for structs and other names for them. If a variable, a constant or a trait has the name of the type, that one is meant.
- The module `reflection` gives the fields of a type with their names, types, comments and annotations, and makes a value from a map with one entry for each. That checks everything a literal would, and gives a Result. It cannot call a function by its name, or change a value.

### Documentation

- A description belongs to the declaration right below it. With an empty line in between it is an ordinary comment.
- A function with several versions is described once, above the first.
- The ordinary comment at the top of a file describes its module, if an empty line follows it.
- The text is CommonMark.
- An example says what it gives behind `# =>`. The tests run it with the names of its module, and compare what comes out.
- The manual has only what is public, module by module, in the order of the file.

### Calling C

- A block names a C library, as the system finds it (`"libz.so.1"`) or as a whole path that begins with `/`. It stands at the top level of a file, any number of times, and has at least one function. What the program can reach has to be there when it starts, or it ends before anything runs.
- Its functions belong to their file and are never public. There they work like any other, also as values and after `|>`. They have no type parameters, defaults or bodies. `as "name"` says what a function is called in C, if that is something else.
- A `type` in a block is a pointer that only C can make. It can be compared with `==`, be a key, be sent and be stored. It has no order, and is no data that can be written. A public one can be named by other modules.
- These go over: I8 to I64 and U8 to U64, `Int` as 64 bits, `Float` as double, `F32` as float, `Bool` as bool, `String` as text with a 0 at its end, `Bytes` as a pointer to them, a `type` of a block, and new types around any of these. Nothing else does. `F32` only has this name in a block, and is a Float everywhere else.
- A pointer that can be NULL is written `Option[Stream]`. NULL from a function that does not say so is a crash. So is a text with a `\0` in it, or one from C that is no UTF-8. A text that comes back is a copy, and what C has stays as it was.
- `Out[I32]` is a parameter that C writes to. Nothing is given for it, and what is there afterwards comes back. `InOut[I32]` is also given. For `Out[Bytes]` a call says how many bytes there is room for, and all of them come back. The result comes first and these follow in their order, as a tuple if it is more than one value. A pointer in there says that it can be NULL, and a text cannot stand in there, because nobody could say who frees it.
- A call runs at once and is not interrupted. With `on other threads` one of up to 256 other threads does it, and with `on one thread` always the same one for this library, one call after the other. Only the task that calls waits then.
- Functions that take any number of values at their end, like `printf`, are refused. Nobody can check whether the rest of a declaration is true, and a wrong one can take the whole program along.
- A package can only have such blocks if the project lists its name in `calls_c`.

### The library for services

- The modules are written in the language itself, as anybody could write them, on top of a few `extern` functions that ask the system. So their servers and types follow every rule here, and what they give away is in their signatures.
- A call that is the last thing a function does takes no more room, so a function can go on for ever by calling itself or another one like this. That does not hold while the function has something put off with `defer`.
- What comes from outside is never trusted. It can be wrong, and is an Err then, but it cannot crash the program, and it cannot make it take more than a fixed amount of memory for each connection.
- A web server takes 64 KB of headers and 100 of them. A body with more than 1 MB is given in pieces, and a route may take 60 seconds, without the time it waits for the body. A text over a WebSocket has at most 10 MB, and an answer from another server at most 100 MB.
- JSON and YAML can have 128 levels inside each other. More is an Err.
- A connection belongs to one server, and is closed when that server ends, however it ends.
- A message about a connection is only sent when the last one was dealt with, so whoever is slow makes the other side wait, and not the memory full.

## 9. Design Notes

- **Note: An address can lead nowhere.** The checker knows the registries, but not who is in them. Whether "user:7" is there only shows when the message is sent.
- **Note: Full mailboxes can block each other.** Two servers that send to each other while both are full wait forever. The simulator reports it as a deadlock.
- **Note: A goroutine cannot be stopped from outside.** Whoever stops an actor has to wait until it is done with its message.
- **Note: Too deep a call ends everything.** A stack overflow in Go ends the whole program, and no supervisor can help. The output has to count how deep calls go.
- **Note: C goes through cgo.** Such calls are slower, and building for another system needs a C compiler for it.
- **Note: A name can be hidden by mistake.** total = total + n inside a loop makes a new total. The compiler notices because nobody uses the new one, but not if the loop prints it as well.
- **Note: A service needs main to stay.** Everything stops when main is done, supervisors included. End main with sleep(infinity).
- **Note: C code does not take turns.** The compiler adds no checks to a C function, so a slow one holds its core. Say \`on other threads\` for those.
- **Note: C does not know your memory rules.** A value that C holds on to has to be kept alive by hand.
- **Synergy: No message without a handler.** What an actor does not accept cannot be sent, and what it accepts has to be handled.
- **Synergy: One way to look at values.** Functions, branches and messages take values apart with the same patterns, and the compiler finds the case that is missing.
- **Synergy: The scheduler is already there.** Go gives everyone a turn, also in the middle of a loop.
- **Synergy: Nothing fails in silence.** Every failure is looked at, and files close whichever way a function ends.
- **Synergy: Reliable by construction.** Static types, Option and Result together make absent values and failures impossible to ignore.
- **Synergy: LL(1)-friendly generics.** List\[T\] parses with a single token of lookahead.
- **Synergy: Ids cannot be mixed up.** An order number where a user number belongs does not compile, and costs nothing at run time.
- **Synergy: Variants meet matching.** The compiler can point at every place that forgot a new shape.
- **Synergy: Let it crash.** Actors need no code for every failure: a supervisor starts them again, and whoever depends on them is told.
- **Synergy: Names outlive crashes.** An address leads to whoever holds the name now, so callers never have to look an actor up again.
- **Synergy: Nothing to set up.** Building, testing and formatting work the same in every project from the first day.
- **Synergy: Descriptions stay true.** An example that no longer works fails like any other test.
- **Synergy: No data races.** What one task reads, another cannot change at the same time.
- **Synergy: Data flows left to right.** Pipelines keep composed functions readable in the order they run.

## 10. Sample Code

`user_service.swr`

```swr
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

`values.swr`

```swr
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

`data_types.swr`

```swr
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

`json_data.swr`

```swr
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

`control_flow.swr`

```swr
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

`health_check.swr`

```swr
import http
import io
import lists
import time

registry checkers: HealthChecker

pub server HealthChecker do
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

`crashes.swr`

```swr
import io

registry counters: Counter

pub server Counter do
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

`prices.swr`

````swr
# Prices, in whole cents.
# Nothing is rounded before the end.

import io

## What several of the same cost.
## `price` is what one costs, in cents.
## `count` is how many there are.
## Gives the sum.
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
(* swarm grammar, ISO-style EBNF *)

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
                trait | impl | server | protocol | supervisor | registry ;
visibility    = "pub" ;
signature     = [ visibility ] , "fn" , identifier , [ type_params ] , "(" , [ params ] ,
                ")" , [ type ] ;
function      = signature , body
                | [ signature , terminator ] , version , { version }   (* one name, one
                number of parameters *) ;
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
                literal } ] , ")" ] , [ NEWLINE ]   (* `literal` is any value that is
                written out *) ;
alias         = [ visibility ] , "alias" , type_name , [ type_params ] , "=" , type ,
                terminator   (* the same type *) ;
newtype       = { note } , [ visibility ] , "newtype" , type_name , [ type_params ] , "=" ,
                type , terminator   (* a type of its own *) ;
trait         = [ visibility ] , "trait" , type_name , "do" , { signature , ( "," | ";" |
                NEWLINE ) } , "end" ;
impl          = "impl" , type_name , "for" , type_name , [ type_params ] , "do" , {
                function } , "end" ;
server        = [ visibility ] , "server" , type_name , [ "(" , [ params ] , ")" ] , "do" ,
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
address       = or   (* registry(name), or anything else that gives an address *) ;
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
pattern       = plain_pattern , [ "as" , identifier ] ;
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
packed        = "<<" , stored , { "," , stored } , [ "|" , sum ] , ">>"   (* parts are
                sums where bytes are made, and names, "_" or numbers in a pattern *) ;
stored        = bytes | sum , ":" , unit ;
unit          = number_type | "Little" , "(" , number_type , ")" | "Bits" , "(" , number ,
                ")" | "Bytes" , [ "(" , sum , ")" ] ;
number_type   = ( "U" | "I" ) , ( "8" | "16" | "32" | "64" ) ;
condition     = "when" , or ;

(* Expressions, loosest binding first *)
expression    = lambda | request , { "|>" , ( or | sent ) } ;
request       = or , [ "!?" , or , [ "within" , sum ] ] ;
lambda        = ( identifier | "(" , [ names , { "," , names } ] , ")" ) , "->" , (
                expression | block ) ;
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
                (* a backslash stands for itself *) ;
hole          = "#{" , expression , "}" ;
html          = "html" , string   (* without a space between them. A value in it is only
                text *) ;
bytes         = 'b"' , { character | "\x" , hex , hex } , '"' ;
character     = any , except quotes and "\" | "\" , ( "n" | "t" | "r" | "0" | "u{" , hex ,
                { hex } , "}" | any , except letter and digit ) ;
boolean       = "true" | "false" ;
comment       = "#" , { any } , newline ;
doc_comment   = "##" , { any } , newline   (* describes what follows *) ;
```

## 12. Scorecard & Recommended Stack

| Metric | Score |
| --- | --- |
| Runtime Performance | 67 / 100 |
| Type & Memory Safety | 100 / 100 |
| Developer Ergonomics | 100 / 100 |
| Beginner Friendliness | 60 / 100 |
| Compiler Build Complexity (lower is easier) | 93 / 100 |

Closest real-world cousins: Gleam (65%), F# (60%), Elixir (60%), OCaml (58%).

- **Front end:** Hand-written recursive descent + Pratt parser. Closing keywords make error recovery easy: resynchronize on end.
- **Semantics:** Bidirectional type checker. Check against annotations, synthesize the rest.
- **Backend:** Emit Go and call go build. Name the original file and line with //line, so errors lead there. Turn functions that end by calling themselves into loops, and count how deep the others go: a stack overflow ends the whole program.
- **Memory:** Left to Go. Its collector does the work. Values never change, so find a list that can grow without being copied every time.
- **Concurrency:** A goroutine and a channel with 16 places for every actor. Recover from a panic in the loop of the actor, so only that one ends and whoever watches it is told. A goroutine cannot be stopped from outside: look for a stop between two messages, and wherever it waits.
- **Packages:** PubGrub version solver. It explains conflicts in plain language. Cargo and uv use the same idea.
- **Tooling:** Language server on the compiler front end. Keep parsing after an error, so completion works in half-written code.

### Roadmap

1. **Lexer and parser** (Weeks 1–3). Turn the exported EBNF into a Pratt parser. Use the sample programs as golden tests.
2. **Semantics** (Weeks 4–9). Add a bidirectional type checker with exhaustiveness checking for match, and Result with ? propagation.
3. **Execution** (Weeks 8–16). Build a Go emitter. Prototype with a tree-walk evaluator first, so semantics settle before code generation.
4. **Runtime** (After that). Add servers with mailboxes, then supervisors, in a small Go library that every program uses. Call one small C library early, as it tests how values are laid out.
5. **Standard library** (Along the way). Start with text, lists and maps. Then files and the network, which people will expect from the first day.
6. **Modules and packages** (Before others use it). Resolve imports from the project root and fetch packages from Git. Write the lockfile from the first version on.
7. **Tooling** (Before 1.0). Ship a test runner, a formatter, a documentation generator and a language server, all behind one command.

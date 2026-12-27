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
| `Decimal(String) -> Decimal` | An exact decimal number from a text like "1.10", or from a whole number |
| `U8(Int) -> U8` | The same number in another size. Crashes if it does not fit. There is one for every size |

### actors

Messages between actors, and what is known about them. `call`, `cast`, `!` and
`!?` need no import.

```swr
pub struct Caller[R] do

end
```

Somebody who waits for a reply of type `R`. `on Take() R from caller do` gives it, and the server
keeps it to reply later. Any actor that has it can reply, and the first reply counts. When nobody
has it any more, whoever waits hears that no reply comes.

| Function | What it does |
| --- | --- |
| `fn cast[M](to: Address, message: M) Address`<br>`fn cast[M](to: Address, message: M, delay: Int) Address` | Sends a message, and gives the address back, for the next step. `to ! Message()` is short for it. With a delay, it goes off so many milliseconds later. |
| `fn call[M, R](to: Address, message: M) R`<br>`fn call[M, R](to: Address, message: M, limit: Int) R` | Sends a message and waits for the reply. `to !? Message()` is short for it. Without a limit, it gives up after 5 seconds. |
| `fn alive(actor: Address) Bool` | Whether an actor still runs. |
| `fn as(address: Address, kind: Address) Option[Address]` | The same address, if it leads to this kind of server, or to one that keeps this protocol. It also knows for an actor that is gone, so `Down` can ask: `actors.as(who, Guest)`. |
| `fn limit_memory(bytes: Int)` | Sets how much memory the running actor may have, in bytes. With more it crashes, and the others go on. Without this it is a quarter of what the program may have. Only `main` has no limit. |
| `fn limit_time(milliseconds: Int)` | Sets how long the running actor may take from now on, in milliseconds. After that it crashes. A server has this limit for the message it is at, and not for the next one. A request to an `HttpServer` starts with 60 seconds, and its route can set another limit. |
| `fn registered(names: fn(String) Address) List[Address]` | The addresses in a registry. |
| `fn reply[R](to: Caller[R], value: R) Bool`<br>`fn reply(to: Caller[Void]) Bool` | Gives a reply to somebody who waits, and says whether anybody still did: not after another reply, not when its time was over, not when it is gone, and not after a `cast`. For a message without a reply there is no value. |
| `fn address[R](caller: Caller[R]) Address` | The address of whoever waits, to `monitor` it. |

### args

Reads the command line into a struct: each field is an option, and its type says what fits.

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

takes `notes.txt -n 5 --verbose`. A field `dry_run` is `--dry-run`. A Bool needs no value, and
`--no-verbose` turns it off. A List can be given several times. `--help` shows all of them
with the `##` comments, and rules of `validations` are looked at too, if they need no `look`.

```swr
pub annotation Short(letter: String)
```

One letter for a field, as in `-p 8080`.

```swr
pub annotation Positional
```

The field is given by its place, without its name. A List takes everything that is left.

```swr
pub type Stop =
  | Help(text: String)
  | Wrong(problem: String)
```

Why there are no options: somebody asked for help, or something does not fit.

| Function | What it does |
| --- | --- |
| `fn read[A](of: Type[A]) Result[A, Stop]` | The options that this program was started with. |
| `fn parse[A](of: Type[A], words: List[String]) Result[A, Stop]` | The same for words from anywhere, for example in a test. |
| `fn or_exit[A](read: Result[A, Stop]) A` | The options, or the end of the program: with the help and 0, or with what is wrong and 2. |
| `fn help[A](of: Type[A]) String` | What `--help` shows. |

### assert

What a test expects. A test that crashes has failed.

| Function | What it does |
| --- | --- |
| `fn is_true(ok: Bool)` | Crashes if it is false. |
| `fn equal[A](got: A, want: A)` | Crashes if the values differ. |

### assets

Files that become a part of the program: pages, templates, migrations, pictures. They are read when
the program is compiled, so `swarm run` and a file from `swarm build` find the same ones, and nobody
has to bring them along.

```swarm
PAGE = assets.text("templates/page.html")

fn main(), do: io.print(strings.replace(PAGE, "{name}", "Ada"))  # => <h1>Hello Ada</h1>
```

A path starts at the folder with the `swarm.toml`, or at that of the package it is written in. It is
written out, and a file that is not there is a mistake before the program runs. What changes on the
disk later changes nothing in a program that runs.

All of them together can have 64 MB, and they stay in the memory. A constant holds them once for all
actors. What is larger, or only known while the program runs, is for the module `files`.

| Function | What it does |
| --- | --- |
| `fn text(path: String) String` | The text in a file. It has to be UTF-8. |
| `fn bytes(path: String) Bytes` | Everything in a file, also if it is no text. |
| `fn folder(path: String) Map[String, Bytes]` | All files in a folder and in the folders inside of it, by their paths from there, in the order of their names. Those that start with a dot stay out. |

### bytes

Bytes, as they are in files and on the wire. They never change: every function gives new
ones. `strings.bytes` and `strings.from_bytes` turn a text into them and back.

| Function | What it does |
| --- | --- |
| `fn length(data: Bytes) Int` | How many bytes there are. |
| `fn is_empty(data: Bytes) Bool` | Whether there are no bytes. |
| `fn at(data: Bytes, position: Int) Option[Int]` | The byte at a position, from 0 to 255. The first one is at 0. |
| `fn slice(data: Bytes, from: Int, to: Int) Bytes` | The bytes from one position up to another, which is not part of it. Positions outside count as the ends. Nothing is copied. |
| `fn find(data: Bytes, part: Bytes) Option[Int]` | Where some bytes are in others for the first time. |
| `fn starts_with(data: Bytes, start: Bytes) Bool` | Whether bytes begin with others. |
| `fn join(parts: List[Bytes]) Bytes` | All of them in a row. |
| `fn from_list(numbers: List[U8]) Bytes` | Bytes from numbers. |
| `fn to_list(data: Bytes) List[U8]` | Bytes as numbers. |
| `fn to_base64(data: Bytes) String` | Bytes as letters and digits, four for three bytes. JSON has no other way to hold them. |
| `fn from_base64(text: String) Result[Bytes, String]` | The bytes that `to_base64` wrote. |
| `fn gzip(data: Bytes) Bytes` | Bytes in less room, as a `.gz` file has them. What repeats itself gets small, like text and JSON, and pictures and films stay as they are. |
| `fn gunzip(data: Bytes, most: Int) Result[Bytes, String]` | What `gzip` packed, or another program that knows the format. A few bytes can stand for very many, so with more than `most` of them it is an `Err`, and also if something is broken or missing. |
| `fn to_hex(data: Bytes) String` | Two digits for each byte, like `ff00`. |
| `fn from_hex(text: String) Result[Bytes, String]` | The bytes that such digits stand for. |

### clib

Programs for the command line that have several commands, like `git add` and `git log`.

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

Each command has a struct for its options, as in `args`. `notes --help` shows the commands, and
`notes add --help` what one of them takes.

```swr
pub struct Command do
  name: String
  about: String
  start: fn(String, List[String]) Result[Void, End]
end
```

One command, made by `clib.command` or `clib.simple`.

```swr
pub type End =
  | Asked(help: String)
  | Misused(problem: String)
  | Failed(reason: String)
```

Why a program ends early: somebody asked for help, the words make no sense, or the command
did not work.

| Function | What it does |
| --- | --- |
| `fn command[A](name: String, of: Type[A], run: fn(A) Result[Void, String]) Command` | A command with options, which are a struct. The comment of the struct says what it does. |
| `fn simple(name: String, about: String, run: fn() Result[Void, String]) Command` | A command that takes no options. |
| `fn run(program: String, about: String, commands: List[Command])` | Does what the command line says. The program ends with 0 if that worked, with 1 if not, and with 2 if the words make no sense. |
| `fn start(program: String, about: String, commands: List[Command], words: List[String]) Result[Void, End]` | The same for words from anywhere, for example in a test. |
| `fn help(program: String, about: String, commands: List[Command]) String` | What `--help` shows. |

### cluster

Several programs on several machines that work as one, like in Erlang: actors send messages to each
other wherever they run, and share names. Nodes find each other on their own, so one more is only one
more that starts.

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

How nodes find each other. A node is a program that belongs to a cluster, and all of them run the
same program, or versions of it.
- `find`: Where other nodes are, as `host:port`. It is asked again every 5 seconds, so nodes can come and
go. The own address may be among them. See `dns` and `fixed`.
- `secret`: Only nodes with the same secret meet. At least 16 letters, as `openssl rand -hex 32` makes them.
- `port`: Where this node waits for others.
- `name`: What people see in logs. Without one it is the name of the machine.
- `strict`: Turns nodes away whose messages differ from those of this one. Without this only the messages
that differ cannot be sent there.
- `observer`: For a program that only looks at the others, like a dashboard. It can be another program than
theirs, and may come and go: they do not count it in `nodes`, `watch` and `wait_for`.

```swr
pub struct Node do
  name: String
  id: String
end
```

One of the programs of a cluster. Its `id` is a new one each time that it starts, so two nodes can
have the same name.

```swr
pub protocol Watcher do
  on NodeUp(node: Node)
  on NodeDown(node: Node)
end
```

Who wants to hear when nodes come and go. `cluster.watch(self)` asks for it.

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

What a node is at, as `swarm top` shows it. Whatever counts goes on from the start of the program,
so the difference between two reports is what happened in between. Times are in nanoseconds, and
memory in bytes.
- `name`: What the program is called.
- `cpu`: How long all cores together worked for it.
- `threads`: How many threads run actors, and how many actors wait for one.
- `connections`: Connections that are open, and those for which there was no room.
- `requests`: How many requests of HTTP took up to so many seconds as stand in `bounds` at the same place. The
last ones took longer than all of them.
- `errors`: How many requests ended with a status of 500 or more.
- `kinds`: Actors by what they are.
- `nodes`: The way to each other node.
- `crashes`: Why actors crashed, for the last 100 places where that happened.

```swr
pub struct Crash do
  name: String
  place: String
  reason: String
  count: Int
  last: Int
end
```

All crashes of the same kind of actor at the same place in the program, in a `Report`.
- `place`: Where in the source it was, like `src/shop.swr:45`. Empty if nobody knows.
- `reason`: What the last one said. A reason can hold what somebody sent, and only its beginning is here.
- `last`: When the last one was, in milliseconds since 1970.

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

All actors of a node that are the same server, or tasks, in a `Report`.
- `handled`: Messages that are done.
- `busy`: How long they ran.
- `waiting`: Messages that wait, for all of them and for the one with the most.
- `memory`: Memory of their own values, for all of them and for the one with the most.

```swr
pub struct Way do
  name: String
  latency: Int
  sent: Int
  received: Int
  unsent: Int
end
```

How it goes between a node and another one, in a `Report`.
- `latency`: There and back. 0 if nobody knows yet.
- `sent`: Bytes that went there, came from there, and still wait to go.

| Function | What it does |
| --- | --- |
| `fn join(settings: Settings)` | Makes this program a node of a cluster. It does not wait for others: alone it works like any program, and goes on looking for them. From here on registries `across nodes` are the same on all nodes, and addresses lead to actors wherever they are. |
| `fn dns(address: String) fn() List[String]` | Finds nodes by a name that leads to all of them, as services have it in Docker Compose, and headless services in Kubernetes: `cluster.dns("chat:7000")`. |
| `fn fixed(addresses: List[String]) fn() List[String]` | Nodes that are always at the same addresses: `cluster.fixed(["10.0.0.1:7000", "10.0.0.2:7000"])`. |
| `fn node() Node` | This node. |
| `fn nodes() List[Node]` | All nodes that this one is connected with, and itself as the first. |
| `fn node_of(address: Address) Option[Node]` | The node on which an actor runs. `None` if nobody is there, or without a cluster. |
| `fn wait_for(count: Int, limit: Int) Result[Void, String]` | Waits until there are so many nodes, with this one, and gives up after a time in milliseconds. For programs that should not begin alone. |
| `fn watch(watcher: Address[Watcher])` | Sends `NodeUp` and `NodeDown` to a server from now on. It gets `NodeUp` at once for each node that is there already, but not for its own. |
| `fn watch_reports(tell: fn(Report)) Address[topics.Watch]` | Hears once a second what each node is at, also this one, until the actor that called this ends or somebody sends `Close` to what this gives. Nodes that nobody watches like this do nothing for it. An `observer` reports nothing about itself. `cluster.watch_reports(report -> board \|> cast Arrived(report))` |

### crypto

Hashes, passwords, tokens and secrets. What goes in and comes out are `Bytes`, and
`bytes.to_hex` or `bytes.to_base64` make a text of them.

```swarm
stored = crypto.hash_password("correct horse")
crypto.is_password("correct horse", stored)     # => true
```

Passwords only ever go through `hash_password`: a plain hash of one is found out in no time.

```swr
pub struct Keys do
  secret: Bytes
  public: Bytes
end
```

Two keys that belong together. What `secret` signs, everybody who has `public` can check, and
nobody who has only that can sign.

| Function | What it does |
| --- | --- |
| `fn sha256(data: Bytes) Bytes` | The SHA-256 of some data: 32 bytes that are always the same for the same data. |
| `fn sha512(data: Bytes) Bytes` | The SHA-512 of some data, which has 64 bytes. |
| `fn hmac(key: Bytes, data: Bytes) Bytes` | A code that only those can make who have the key: HMAC with SHA-256. It proves that data comes from one of them, as with webhooks and signed cookies. |
| `fn is_hmac(key: Bytes, data: Bytes, code: Bytes) Bool` | Whether a code is the right one for this key and data. |
| `fn is_same(one: Bytes, other: Bytes) Bool` | Whether two secrets are the same. It takes as long for a wrong one, wherever the first difference is, so nobody can guess it bit by bit. |
| `fn hash_password(password: String) String` | What to store instead of a password. It is another text every time, and takes time and memory on purpose: about 20 ms and 19 MB, with Argon2id. The other actors go on meanwhile. |
| `fn is_password(password: String, hash: String) Bool` | Whether a password is the one that `hash_password` made this text of. Those that other programs made with Argon2id work too. |
| `fn is_outdated(hash: String) Bool` | Whether `hash_password` makes something stronger today than this. Then make a new hash when its owner logs in, as only then the password is there. |
| `fn derive_key(password: String, salt: Bytes, rounds: Int) Bytes` | A key made of a password, with PBKDF2 and SHA-256: 32 bytes, the same for the same salt and rounds. Other systems ask for it in their protocols. To store passwords there is `hash_password`. |
| `fn token() String` | A text that nobody can guess, for sessions, links and API keys. It can stand in an address. |
| `fn new_key() Bytes` | A key by chance for `seal` and `hmac`, with 32 bytes. |
| `fn new_keys() Keys` | Two keys by chance for `sign` and `is_signed`, with 32 bytes each. |
| `fn public_key(secret: Bytes) Result[Bytes, String]` | The public key that belongs to a secret one, so only the secret one has to be kept. |
| `fn sign(secret: Bytes, data: Bytes) Result[Bytes, String]` | Signs data with Ed25519, in 64 bytes. Unlike a code of `hmac`, those who check it need no secret. |
| `fn is_signed(public: Bytes, data: Bytes, signature: Bytes) Bool` | Whether the one with the secret key signed exactly this data. |
| `fn seal(key: Bytes, data: Bytes) Result[Bytes, String]` | Encrypts data, so only those can read it who have the key. The key has 32 bytes. |
| `fn open(key: Bytes, sealed: Bytes) Result[Bytes, String]` | Decrypts what `seal` made. An `Err` if the key is another one, or anybody changed the data. |

### files

Files and folders. `files.read` and `files.write` take a path and are all it takes for a whole
file. An open file is for going through it step by step, and for writing. It is an actor, so
many can use it, one message after the other, and it is closed when whoever opened it ends:

```swarm
log = files.open("app.log", Adding)?
call WriteLine("ready") on log?
```

```swr
pub type Access = Reading | Writing | Adding | Changing
```

What an actor with a file is there for.
- `Reading`: Only reads, from the start. The file has to be there.
- `Writing`: Starts with an empty file, also if there was something in it.
- `Adding`: Keeps what is there and writes at the end, wherever it reads.
- `Changing`: Keeps what is there, and reads and writes at one position.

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

An open file. It does one thing after the other, so lines of several actors never mix. It ends,
and closes the file, along with the actor that started it.
- `ReadLine`: The next line, without what ends it. `None` is the end of the file.
- `Read`: The next bytes, at most so many. `None` is the end of the file.
- `Write`: Writes bytes. When the reply comes, the system has them.
- `WriteLine`: Writes a text and ends the line.
- `Seek`: Goes on at another position, in bytes from the start.
- `Size`: How many bytes the file has.
- `Close`: Closes the file, after everything that was sent before.

| Function | What it does |
| --- | --- |
| `fn read(path: String) Result[String, String]` | Everything in a file. An `Err` says why it cannot be read. |
| `fn read_bytes(path: String) Result[Bytes, String]` | Everything in a file, also if it is no text. An `Err` says why it cannot be read. |
| `fn lines(path: String) Result[List[String], String]` | The lines of a file, without what ends them. An `Err` says why it cannot be read. |
| `fn write(path: String, text: String) Result[Void, String]` | Makes a file with this text, or puts it in the place of what was there. An `Err` says why it cannot be written. |
| `fn write_bytes(path: String, data: Bytes) Result[Void, String]` | The same with bytes. |
| `fn append(path: String, text: String) Result[Void, String]` | Adds a text at the end of a file, and makes the file if there is none. |
| `fn exists(path: String) Bool` | Whether there is a file or a folder. |
| `fn delete(path: String) Result[Void, String]` | Deletes a file, or a folder with nothing in it. |
| `fn list(folder: String) Result[List[String], String]` | The names of what is in a folder, sorted. |
| `fn make_folder(path: String) Result[Void, String]` | Makes a folder, and those around it. It is fine if it is there already. |
| `fn open(path: String, access: Access) Result[Address[OpenFile], String]` | Opens a file as an actor of its own. An `Err` says why it cannot be opened. |

### html

Pages for a browser. What stands in `html"..."` is of the type `Html`, and every value in it is only
text there, whatever somebody typed:

```swarm
name = "<script>alert(1)</script>"
html"<p>Hello #{name}</p>".value      # => "<p>Hello &lt;script&gt;alert(1)&lt;/script&gt;</p>"
```

Another `Html` goes in as it is, and so does a list of them:

```swarm
rows = ["tea", "cake"] |> lists.map(name -> html"<li>#{name}</li>")
html"<ul>#{rows}</ul>".value          # => "<ul><li>tea</li><li>cake</li></ul>"
```

In the quotes of an attribute, a Bool or an Option says whether there is one: `checked="#{is_done}"`. Where a
text could become something else, like in a `<script>`, a value does not compile.

```swr
pub newtype Html = String
```

A piece of a page. `html.Html(text)` makes one of any text, as it is. Whoever writes that says that
nothing in it comes from somebody else, for example for a file of the program:
`html.Html(assets.text("templates/page.html"))`.

| Function | What it does |
| --- | --- |
| `fn data[A](id: String, value: A) Html` | A value for the scripts of a page, as JSON in an element with this `id`. A script reads it with `JSON.parse(document.getElementById("cart").textContent)`. |

### http

Web pages: a server that answers requests, and requests to other servers.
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

What somebody asks for. `path` has the parts of the address, so `/users/7` is
`["users", "7"]` and `/` is `[]`. Somebody who only wants the headers, with `HEAD`, is asked for as a
`GET`, and the body of the answer stays here. The names of the headers are in small letters. If a
name is in the query twice, the last one counts. `http.body` gives the body as it was sent,
and `http.body_text` as a text. `target` is the address as it was sent.

```swr
pub type Body =
  | Here(data: Bytes)
  | Coming(from: Upload)
```

The body of a request. One with more than 1 MB is still on its way when the route begins, so the
route decides what happens to it: `http.body` waits for all of it, `http.save_body` writes it to a
file, and `http.fold_body` does anything else with it, piece by piece. In a test it is
`http.Here(b"...")`.
- `Here`: All of it.
- `Coming`: It can be read once, and before the request has its answer.

```swr
pub struct Upload do
  connection: Address[Uploading]
  number: Int
end
```

Where the body of one request comes from.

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

The answer. `url` is where a page was found in the end, and only an answer from elsewhere has it.
`socket` is what `http.websocket` sets, and `make` and `size` are what `http.stream` and `http.events` set.

```swr
pub protocol Receiver do
  on Received(text: String)
end
```

A program has a server for each WebSocket, and it accepts what comes in. Every text
arrives as a whole.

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

A request to another server. `http.get` is enough to look at a page, and this is for
everything else. `timeout` is in milliseconds, for all of it together. With `follow` an
answer that leads to another address is followed there, up to 10 times. `make` and `size` are what
`http.with_pieces` sets.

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

What a browser keeps, and sends along with every request. Without a `lifetime`, in milliseconds,
it is gone when the browser closes. It is only sent over TLS, or to the same computer, and no
script can read it, unless this says otherwise. Other sites cannot send it with a form.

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

Which pages of other sites may use a route, see `http.cors`. An origin is the start of an address, like
`https://app.example.com`, and `*` means all of them. Without `headers` a page can only send those that
every form could, and `content-type`. Of an answer it reads the usual headers, and those in `readable`.
Cookies only come along `with_cookies`. A browser remembers for `lifetime` milliseconds what it may do.

```swr
pub server Limiter(most: Int, each: Int)
  on Take(key: String) Result[Void, Int]
```

Counts who does something too often. `most` times are fine at once, and after that one more whenever its
share of `each` milliseconds is over: with `Limiter(10, 60_000)` every six seconds. So nobody gets more than
twice `most` in any such time.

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

A key is any text: an address, a user, a token. It remembers 100,000 of them, about 20 MB. If more come within
that time, those that were here first are forgotten.
- `Take`: Whether one more is fine for this key, which counts then. The `Err` says in how many milliseconds it is.

```swr
pub struct Certificate do
  chain: String
  key: String
end
```

What proves to browsers that this is the right server: two files in the format PEM. `chain` is the
certificate, and behind it those that lead from there to an authority that everybody knows. `key` is
the secret that belongs to it. When new files take their place, new connections get those, so
nothing has to start again.

```swr
pub server HttpServer(port: Int, route: fn(Request) Response)
  on Port Int
  on Close
```

Answers requests at a port. Every request runs in an actor of its own, so one that is
slow or crashes does not hurt the others. Port 0 is any free one, and `Port()` says
which. A request that takes longer than 60 seconds crashes, unless its
route sets another limit with `actors.limit_time`.

When the program is asked to end, it takes no more connections, answers what it has begun, and
closes WebSockets.
- `Port`: The port it listens at.
- `Close`: Takes no more connections. Those that are there go on.

```swr
pub server HttpsServer(port: Int, route: fn(Request) Response, certificate: Certificate)
  on Port Int
  on Close
```

The same over TLS 1.2 and 1.3. If a file of the certificate is missing or wrong, it crashes and says
why. Later the old one stays until the new files are right, and a warning in the log says what is wrong
with them. A connection has to be secure within 10 seconds.
- `Port`: The port it listens at.
- `Close`: Takes no more connections. Those that are there go on.

```swr
pub protocol Stream do
  on Send(data: Bytes)
  on Close
end
```

A body while it is made, see `http.stream`, `http.events` and `http.with_pieces`.
- `Send`: Sends the next piece. Whoever sends faster than the other side reads has to wait.
- `Close`: Ends the body, after everything that was sent before.

```swr
pub server WebSocket(line: Line, start: fn(Address[WebSocket]) Address[Receiver])
  on Send(text: String)
  on Close
  on Peer String
```

A connection where both sides send texts whenever they like. It ends when the other
side closes it, and when the server of the program ends. That server ends along with
it, unless it has `on Down(who, reason)`: then it hears about it, and has to `stop`
by itself. The reason is "normal" if nothing went wrong.
- `Send`: Sends a text. Whoever sends faster than the other side reads has to wait.
- `Close`: Closes the connection, after everything that was sent before.
- `Peer`: The other side, like `127.0.0.1:50312`.

| Function | What it does |
| --- | --- |
| `fn get(url: String) Result[Response, String]` | Fetches a page. An `Err` says why there was no answer. A status like 404 is an answer. |
| `fn send(request: Outgoing) Result[Response, String]` | Sends any request: `http.send(http.Outgoing(method: "DELETE", url:))`. |
| `fn post_json[A](url: String, value: A) Result[Response, String]` | Sends a value as JSON with a `POST`. |
| `fn fold_answer[A](request: Outgoing, first: A, f: fn(A, Bytes) Result[A, String]) Result[(Response, A), String]` | Sends a request and goes through the answer piece by piece, as it comes, so it can be larger than the memory, or never end. `f` gets what it made of the pieces before and the next one. With an `Err` it ends at once. Any status but one from 200 to 299 is no answer to go through: then the response has its body, and `f` gets nothing. `timeout` counts for each piece. |
| `fn download(url: String, path: String) Result[Int, String]` | Writes a page of any size into a file, and gives its size. What was in there before is gone. If something goes wrong, the file is deleted. |
| `fn with_pieces(request: Outgoing, make: fn(Address[Stream]) Result[Void, String]) Outgoing` | The same request with a body that is made piece by piece, so it can be larger than the memory. `make` looks like that of `http.stream`: it runs in an actor of its own, and waits whenever the other side does not read as fast. With an `Err` or a crash the request breaks off, so nobody takes half of a body for all of it, and that is the `Err` of `http.send`. `timeout` counts for each piece, and then for the answer. If the server refuses the body, or answers before it has all of it, `make` is stopped, and its `defer` still runs. If the server sends the request on to another address that wants the body too, `make` runs once more. |
| `fn with_pieces(request: Outgoing, size: Int, make: fn(Address[Stream]) Result[Void, String]) Outgoing` | The same for a body whose size is known, in bytes. Some servers want to know it. If `make` sends more or less than that, the request breaks off. |
| `fn upload(request: Outgoing, path: String) Result[Response, String]` | Sends a file of any size as the body of a request: `http.Outgoing(method: "PUT", url:) \|> http.upload("film.mp4")`. `timeout` is as with `http.with_pieces`. |
| `fn text(body: String) Response` | A response with text in it. |
| `fn body(request: Request) Result[Bytes, String]` | The whole body of a request. An `Err` says why it did not come, or that it has more than 10 MB. |
| `fn body(request: Request, most: Int) Result[Bytes, String]` | The same with another limit, in bytes. All of it is in the memory at once. |
| `fn body_text(request: Request) Result[String, String]` | The body of a request as a text, with at most 10 MB. An `Err` says where it is none in UTF-8. |
| `fn fold_body[A](request: Request, first: A, f: fn(A, Bytes) Result[A, String]) Result[A, String]` | Goes through a body piece by piece, so it can be larger than the memory. `f` gets what it made of the pieces before and the next one. With an `Err` it ends at once. The pieces are as they come, so a line can be in two of them. There is no limit for the size of all of them. Waiting for them does not count for `actors.limit_time`, but if nothing comes for a minute, it is over. |
| `fn save_body(request: Request, path: String, most: Int) Result[Int, String]` | Writes the body of a request into a file, and gives its size. What was in there before is gone. If something goes wrong, or there are more than `most` bytes, the file is deleted. |
| `fn bytes(body: Bytes, kind: String) Response` | A response with any bytes, like a picture. `kind` says what they are: `image/png`. |
| `fn asset(request: Request, files: Map[String, Bytes], path: List[String]) Response` | A file from a folder in `assets`, or a 404 if there is none. `path` is what stands behind the address of the folder, and a folder in there stands for its `index.html`. Its ending says what kind of file it is. Nothing outside of `files` can be reached. Whoever has the file already only hears that it is still the same. |
| `fn file(request: Request, path: String) Response` | A file from the disk, of any size, or a 404 if there is none. Its ending says what kind of file it is. It goes out in pieces, so it does not have to fit into the memory, and the other side can ask for a part of it: players jump to any place in a film that way, and downloads go on where they broke off. Whoever has the file already only hears that it is still the same. The path is used as it is, so what comes from outside has to be checked first. Parts of `request.path` never lead out of a folder: If the file changes on its way, the connection breaks, so nobody takes a mixture for one of them. |
| `fn with_etag(response: Response, request: Request) Response` | The same response with an `ETag`, which stands for exactly this body. Whoever has it already says so the next time, and then the answer is only a 304, which means that nothing changed. The page is still made, but it does not go over the line: `http.json(users) \|> http.with_etag(request)`. If the response has the header `etag` already, it is that one. |
| `fn kind_of(name: String) String` | What kind of file a name stands for, by its ending: `text/css; charset=utf-8` for `style.css`. |
| `fn html(page: Html) Response` | A response with a page for a browser: `http.html(html"<h1>Hello #{name}</h1>")`. |
| `fn json[A](value: A) Response` | A response with any value, written as JSON. |
| `fn status(code: Int) Response` | A response with only a status and what it means, like `Not Found`. |
| `fn redirect(to: String) Response` | Sends the browser to another address. |
| `fn decode(text: String) String` | Text from an address as it was before `http.encode`. |
| `fn encode(text: String) String` | Text as it can stand in any part of an address: `"/search?q=" + http.encode(words)`. |
| `fn cookies(request: Request) Map[String, String]` | The cookies that came with a request. |
| `fn with_cookie(response: Response, cookie: Cookie) Response` | The same response with a cookie to keep: `http.redirect("/") \|> http.with_cookie(cookie)`. |
| `fn without_cookie(response: Response, name: String) Response` | The same response, and the browser forgets a cookie. |
| `fn stream(kind: String, make: fn(Address[Stream])) Response` | A response whose body is made piece by piece, so it can be larger than the memory, and its first part is there before the last one is known. `make` runs in an actor of its own, without a limit of time, and the body ends when it is done. What it opens, like a file, is closed then. If the other side goes away, it is stopped, and what it said with `defer` still runs. If it crashes, the connection breaks, so nobody takes half of a body for all of it. |
| `fn stream(kind: String, size: Int, make: fn(Address[Stream])) Response` | The same for a body whose size is known, in bytes, so the other side can tell how much is still to come. If `make` sends more or less than that, the connection breaks. |
| `fn events(make: fn(Address[Stream])) Response` | Sends events to a browser, whenever something happens (server-sent events). There they come from `new EventSource("/news")`, which connects again if the connection breaks. Every event is made with `http.event`. If others send them, `make` tells them where to, and waits: Whoever has a list of them can `monitor` them, and hears when a browser goes away. |
| `fn event(data: String) Bytes` | An event with a text, for a `Stream` of `http.events`: `cast Send(http.event("hello")) on out`. |
| `fn event(data: String, name: String) Bytes` | The same with a name, for `addEventListener(name, ...)` in the browser. |
| `fn event(data: String, name: String, id: String) Bytes` | The same with an `id`. A browser that connects again sends the last one it got in the header `last-event-id`. Without a name, that is `""`. |
| `fn uncompressed(response: Response) Response` | The same response, and it goes out as it is. Usually texts, JSON and the like are packed with gzip from 1 KB on, if the other side says that it can read that. Whoever sees how long such answers are, and can have the server repeat a text of theirs in them, finds out letter by letter what else stands there. So this is for answers that have both in them, a secret and something that others choose: `http.json(found) \|> http.uncompressed`. It says `cache-control: no-transform`, which proxies respect too. |
| `fn cors(route: fn(Request) Response, rules: Cors) fn(Request) Response` | The same route, which pages of other sites can use too. A browser asks first whether it may, with `OPTIONS`, and hears the answer from here: This is only about what browsers let a page do. Everybody else can send any request, as always. |
| `fn same_origin(route: fn(Request) Response) fn(Request) Response` | The same route, and only our own pages can change something. A browser sends the cookies of a user along, whatever page made it ask, so another site could act in their name (CSRF). What such a page sends is answered with a 403. `GET` and `OPTIONS` always go through, so they must not change anything, but a WebSocket does not. Nothing has to stand in forms for this, as browsers say themselves where a request comes from. Programs that are no browsers do not, and go through. |
| `fn same_origin(route: fn(Request) Response, trusted: List[String]) fn(Request) Response` | The same, and pages of these origins can do it too: `["https://admin.example.com"]`. |
| `fn visitor(request: Request) String` | Who asks, for counting: the address without its port. With IPv6 it is the first half, as every home has all addresses that begin so. Behind a proxy that is the proxy, so `http.behind_proxy` comes first. |
| `fn behind_proxy(route: fn(Request) Response) fn(Request) Response` | The same route behind a proxy, like Caddy or nginx: `peer` is whoever asked that, as it says in the last part of `x-forwarded-for`. Only for programs that nobody can reach without the proxy, as everybody else can write anything there. |
| `fn limit(route: fn(Request) Response, limiter: Address[Limiter], key: fn(Request) String) fn(Request) Response` | The same route, for so many requests as the limiter allows for each key. Whoever asks more often gets a 429, which says when to come back: |
| `fn too_many(milliseconds: Int) Response` | The answer for whoever asks too often, and can come back in so many milliseconds. |
| `fn websocket(start: fn(Address[WebSocket]) Address[Receiver]) Response` | Goes on as a WebSocket, so both sides can send texts at any time. `start` gives the server that gets them. A browser lets every page in the world connect, cookies included: where that matters, look at `origin` in the headers of the request first. |
| `fn connect(url: String, start: fn(Address[WebSocket]) Address[Receiver]) Result[Address[WebSocket], String]` | Connects to a WebSocket of another server, at an address like `wss://example.com/chat`. `start` gives the server of the program that hears what comes, and it is there when this is done: |
| `fn connect_with(request: Outgoing, start: fn(Address[WebSocket]) Address[Receiver]) Result[Address[WebSocket], String]` | The same with headers or another `timeout`, which is for the time until it is connected. Nothing else in the request counts: `http.Outgoing(url:, headers: [("authorization", token)])`. |
| `fn serve(port: Int, route: fn(Request) Response)` | Answers requests at a port, for as long as the program runs. |
| `fn serve(port: Int, route: fn(Request) Response, certificate: Certificate)` | The same over TLS, for addresses with `https://` and `wss://`: |
| `fn limit_connections(all: Int, from_one: Int)` | Sets how many connections may be open that came to the ports of this program: all together, and from one address. Whoever comes when it is full hears 503, or nothing over TLS. Without this it is what the system allows for files and memory, and a quarter of that for one address that is not in a private network. Behind a proxy all connections come from its address, so there the second limit has to be as large as the first. |

### io

Writing to the terminal, and reading from it.

| Function | What it does |
| --- | --- |
| `fn print[A](values: A)` | Writes its arguments on one line, with spaces between them. |
| `fn write(text: String)` | Writes a text as it is, without ending the line: for a question. |
| `fn read_line() Option[String]` | The next line somebody types, or that another program sends. `None` if nothing more comes. |
| `fn read_all() String` | Everything until nothing more comes: `swarm run count.swr < words.txt`. |
| `fn inspect[A](value: A) A`<br>`fn inspect[A](value: A, label: String) A` | Writes a value as it is made in a program, with the names of its fields, and gives it back. So it can stand in the middle of a chain. The label goes in front. |

### jobs

Work for later that does not get lost: jobs stand in a database until they are done, also if the
program ends in between.

```swarm
emails: Queue[Email] = jobs.queue(db, "emails")?
jobs.add(emails, Email(to: "ada@example.com", text: "Welcome"))?
```

A `Worker` does them, and stands in a supervisor:

```swarm
supervisor App(work: Work) do
  restart one
  child jobs.Worker(work, 4)
end
```

A job that gives an `Err` or crashes is tried again: after a second, two, four and so on, at
most an hour. After 10 times it is left alone, and `jobs.failed` shows it. If the whole
program ends in the middle of a job, it is done again half a minute later. So a job can
happen twice, and has to be made for that.

With the pool of the package `pg` in the place of `db`, the same jobs stand in a Postgres, and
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

What jobs can stand in: a database of `sqlite`, a pool of the package `pg`, and the transactions of
both.

```swr
pub struct Queue[A] do
  db: Address[Statements]
  name: String
  is_postgres: Bool
end
```

Jobs of one kind, each an `A`.

```swr
pub struct Failed[A] do
  id: Int
  job: A
  error: String
end
```

A job that was tried too often, and why it did not work the last time.

```swr
pub struct Work do
  db: Address[Statements]
  name: String
  is_postgres: Bool
  run: fn(String) Result[Void, String]
end
```

Which jobs a `Worker` does, and how. `jobs.work` makes it.

```swr
pub server Worker(work: Work, at_once: Int)
  on Running Int
```

Does the jobs of a queue, at most so many at once and each in an actor of its own. Several
workers, also in other programs, can share a queue, and each job goes to one of them. A worker
looks for jobs four times a second. When the program is asked to end, it begins
no more jobs and finishes those it is at.
- `Running`: How many jobs it is at.

| Function | What it does |
| --- | --- |
| `fn queue[A](db: Address[Statements], name: String) Result[Queue[A], String]` | The queue with this name in a database, which is made if there is none. |
| `fn within[A](queue: Queue[A], tx: Address[Statements]) Queue[A]` | The same queue as a part of a transaction: `jobs.within(emails, tx)`. A job that is added to it only exists if everything else in the transaction does. |
| `fn add[A](queue: Queue[A], job: A) Result[Void, String]` | Adds a job to do as soon as possible. |
| `fn add_in[A](queue: Queue[A], job: A, milliseconds: Int) Result[Void, String]` | Adds a job to do after so many milliseconds. |
| `fn add_at[A](queue: Queue[A], job: A, moment: Int) Result[Void, String]` | Adds a job to do at a moment, as `time.now()` and `time.moment` give it. |
| `fn repeat[A](queue: Queue[A], name: String, every: Int, job: A) Result[Void, String]` | Does a job again and again, with so many milliseconds between. It has a name, so it is there only once however often the program starts, and on however many machines. What was missed in the meantime is done once. |
| `fn stop_repeating[A](queue: Queue[A], name: String) Result[Void, String]` | Takes away a job that `repeat` added. |
| `fn length[A](queue: Queue[A]) Result[Int, String]` | How many jobs wait or are being done. |
| `fn failed[A](queue: Queue[A]) Result[List[Failed[A]], String]` | The jobs that were tried too often, the latest first, and at most 1,000. |
| `fn retry[A](queue: Queue[A], id: Int) Result[Void, String]` | Tries a job again that failed, as if it were new. |
| `fn drop[A](queue: Queue[A], id: Int) Result[Void, String]` | Forgets a job that failed. |
| `fn work[A](queue: Queue[A], run: fn(A) Result[Void, String]) Work` | What a `Worker` needs: the queue, and a function that does a job. |

### json

Data as text in JSON. Reading gives a `Json`, and any value can be written. `Bytes` are a text in
base64 there.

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

What a text in JSON or YAML can hold.

```swr
pub annotation Name(value: String)
```

What a field or a shape is called in JSON, if it has another name there.

| Function | What it does |
| --- | --- |
| `fn read[A](text: String) Result[A, String]` | Reads a text in JSON right into a type, which has to be known: `user: Result[User, String] = json.read(text)`. Fields of the text that the type does not have are left out. A missing one is its default value, or None if it is an Option. The error says where something does not fit. |
| `fn parse(text: String) Result[Json, String]` | Reads a text in JSON. The error says where the mistake is. |
| `fn from[A](value: A) Json` | Any value as Json: a struct becomes an Object, a list an Array, and None is Null. |
| `fn write[A](value: A) String` | Any value as a text in JSON, on one line. |
| `fn pretty[A](value: A) String` | Any value as a text in JSON, on many lines for people to read. |
| `fn get(value: Json, key: String) Option[Json]` | What an Object has at a key, if there is something. |
| `fn at(value: Json, position: Int) Option[Json]` | What an Array has at a position, if there is something. |
| `fn is_null(value: Json) Bool` | Whether this is Null. |
| `fn as_string(value: Json) Option[String]` | The text, if this is one. |
| `fn as_int(value: Json) Option[Int]` | The whole number, if this is one. |
| `fn as_float(value: Json) Option[Float]` | The number, if this is one. Whole numbers count too. |
| `fn as_bool(value: Json) Option[Bool]` | The truth value, if this is one. |
| `fn as_list(value: Json) Option[List[Json]]` | The items, if this is an Array. |
| `fn as_map(value: Json) Option[Map[String, Json]]` | The fields, if this is an Object. |

### kv

Values that stay on the disk under a key, for what needs no tables of its own: settings,
sessions, carts, counters. They stand in a database of `sqlite`, next to its other tables.

```swarm
db = sqlite.open("app.db")?
carts: Store[(String, Int), Cart] = kv.store(db, "carts")?
kv.put(carts, ("ada", 1), cart)?
kv.get(carts, ("ada", 1))?          # Some(...)
kv.list(carts, "ada")?              # all carts of ada, in the order of their keys
```

A key is a text, a whole number, a Bool, Bytes, or a tuple of them, and has an order: part by
part, as with `<`. A value is anything that can be written as JSON. If its type gets another
field later, the old values can still be read, as long as that field has a default value or is
an Option.

```swr
pub struct Store[K, V] do
  db: Address[Database]
  name: String
end
```

All values of one kind, each as a `V` under a `K`.

```swr
pub struct Change[K, V] do
  key: K
  value: Option[V]
end
```

Something that `watch` tells: the value that a key has now, or `None` if there is none any more.

```swr
pub server Watch(db: Address[Database], owner: Address, run: fn())
  on Close
```

What `watch` gives.
- `Close`: Tells nothing any more.

| Function | What it does |
| --- | --- |
| `fn store[K, V](db: Address[Database], name: String) Result[Store[K, V], String]` | The store with this name in a database. Programs that use the same name see the same values. |
| `fn within[K, V](store: Store[K, V], tx: Address[Database]) Store[K, V]` | The same store as a part of a transaction: `kv.within(carts, tx)`. What is done with it only counts if everything in the transaction does. |
| `fn get[K, V](store: Store[K, V], key: K) Result[Option[V], String]` | The value under a key, if there is one. |
| `fn has_key[K, V](store: Store[K, V], key: K) Result[Bool, String]` | Whether there is a value under a key. |
| `fn put[K, V](store: Store[K, V], key: K, value: V) Result[Void, String]` | Puts a value under a key, in the place of what was there. It stays until it is removed. |
| `fn put_for[K, V](store: Store[K, V], key: K, value: V, milliseconds: Int) Result[Void, String]` | The same for a value that is gone after so many milliseconds, like a session. |
| `fn remove[K, V](store: Store[K, V], key: K) Result[Void, String]` | Removes what is under a key, if there is something. |
| `fn update[K, V](store: Store[K, V], key: K, change: fn(Option[V]) V) Result[V, String]` | Changes the value under a key in one step, and gives the new one. Nobody else can change it between reading and writing: `kv.update(visits, page, n -> options.unwrap_or(n, 0) + 1)`. How long it stays there does not change. |
| `fn update_for[K, V](store: Store[K, V], key: K, milliseconds: Int, change: fn(Option[V]) V) Result[V, String]` | The same, and a value that was not there yet is gone after so many milliseconds. So this counts how often something happened in a while: `kv.update_for(tries, name, 60_000, n -> options.unwrap_or(n, 0) + 1)`. |
| `fn list[K, V](store: Store[K, V]) Result[List[(K, V)], String]` | All keys with their values, in the order of the keys. |
| `fn list[K, V, P](store: Store[K, V], prefix: P) Result[List[(K, V)], String]` | Those whose keys begin with these parts: `kv.list(carts, "ada")` for keys like `("ada", 1)`. |
| `fn page[K, V](store: Store[K, V], after: Option[K], limit: Int) Result[List[(K, V)], String]` | The next entries after a key, or the first ones after `None`, and at most so many. For what is too much for one list. |
| `fn watch[K, V](store: Store[K, V], tell: fn(Change[K, V])) Result[Address[Watch], String]` | Tells every change in a store from now on, until the actor that called this ends, or somebody sends `Close` to what this gives. `tell` mostly sends a message, which has the type that the actor likes: - It hears what this program does with the same open database, also with SQL of its own. What another program does with the file, nobody hears here. - What happens in a transaction is told when that counts, and never if it is taken back. - Each key is told with the value that it has by then. Whoever is slow gets a key that changed several times only once, with the last value, so nothing piles up. The order is that of the last changes. - A value whose time is over is told as `None` right then. |
| `fn watch[K, V, P](store: Store[K, V], prefix: P, tell: fn(Change[K, V])) Result[Address[Watch], String]` | The same for one key, or for all that begin with these parts: `kv.watch(carts, "ada", tell)` for keys like `("ada", 1)`. |
| `fn length[K, V](store: Store[K, V]) Result[Int, String]` | How many values there are. |

### lists

Values in a row. A list never changes: every function gives a new one.

| Function | What it does |
| --- | --- |
| `fn length[A](list: List[A]) Int` | How many items there are. |
| `fn is_empty[A](list: List[A]) Bool` | Whether there are no items. |
| `fn get[A](list: List[A], position: Int) Option[A]` | The item at a position, if there is one. |
| `fn first[A](list: List[A]) Option[A]` | The first item, if there is one. |
| `fn last[A](list: List[A]) Option[A]` | The last item, if there is one. |
| `fn contains[A](list: List[A], item: A) Bool` | Whether an item is in the list. |
| `fn append[A](list: List[A], item: A) List[A]` | A new list with one more item. |
| `fn reverse[A](list: List[A]) List[A]` | The other way round. |
| `fn join[A](list: List[A], separator: String) String` | One text from a list, with a separator. |
| `fn sum[A: Num](list: List[A]) A` | All items added up. |
| `fn sort[A: Ord](list: List[A]) List[A]` | From small to large. Equal items keep their order. |
| `fn sort_by[A, B: Ord](list: List[A], f: fn(A) B) List[A]` | Sorts by what the function returns for each item. |
| `fn map[A, B](list: List[A], f: fn(A) B) List[B]` | Applies a function to every item. |
| `fn filter[A](list: List[A], f: fn(A) Bool) List[A]` | Keeps the items for which the function is true. |
| `fn filter_map[A, B](list: List[A], f: fn(A) Option[B]) List[B]` | Applies a function to every item, and keeps what it gives in `Some`. |
| `fn flat_map[A, B](list: List[A], f: fn(A) List[B]) List[B]` | Applies a function that gives a list to every item, and puts all of them into one. |
| `fn flatten[A](parts: List[List[A]]) List[A]` | One list from several. |
| `fn partition[A](list: List[A], f: fn(A) Bool) (List[A], List[A])` | Those for which the function is true, and the others. |
| `fn group_by[A, B](list: List[A], f: fn(A) B) Map[B, List[A]]` | The items by what the function returns for each. Both the groups and what is in them keep the order of the list. |
| `fn unique[A](list: List[A]) List[A]` | Every item once, in the order in which they come first. |
| `fn find[A](list: List[A], f: fn(A) Bool) Option[A]` | The first item for which the function is true, if there is one. |
| `fn any[A](list: List[A], f: fn(A) Bool) Bool` | Whether the function is true for at least one item. It stops at the first one. |
| `fn all[A](list: List[A], f: fn(A) Bool) Bool` | Whether the function is true for every item, which it is if there are none. |
| `fn count[A](list: List[A], f: fn(A) Bool) Int` | How many items there are for which the function is true. |
| `fn max[A: Ord](list: List[A]) Option[A]` | The largest item, if there is one. Of equal ones it is the first. |
| `fn min[A: Ord](list: List[A]) Option[A]` | The smallest item, if there is one. Of equal ones it is the first. |
| `fn max_by[A, B: Ord](list: List[A], f: fn(A) B) Option[A]` | The item for which the function returns the most, if there is one. Of equal ones it is the first. |
| `fn min_by[A, B: Ord](list: List[A], f: fn(A) B) Option[A]` | The item for which the function returns the least, if there is one. Of equal ones it is the first. |
| `fn slice[A](list: List[A], from: Int, to: Int) List[A]` | The items from one position up to another, which is not part of it. Positions outside count as the ends. Nothing is copied. |
| `fn take[A](list: List[A], count: Int) List[A]` | The first items, at most so many. |
| `fn drop[A](list: List[A], count: Int) List[A]` | What is left without the first items. |
| `fn chunk[A](list: List[A], size: Int) List[List[A]]` | Lists of so many items each. The last one can have fewer. |
| `fn reduce[A, B](list: List[A], first: B, f: fn(B, A) B) B` | Combines all items into one value, starting with the second argument. |
| `fn for_each[A](list: List[A], f: fn(A))` | Calls a function for every item. |
| `fn enumerate[A](list: List[A]) List[(Int, A)]` | Pairs of a position and an item. |
| `fn zip[A, B](list: List[A], other: List[B]) List[(A, B)]` | Pairs of what stands at the same position in two lists. The shorter one says how many. |

### log

What a program says about its work while it runs, for people and for other programs.

```swarm
log.info("link added", {"code": code})
log.warn("slow answer", SlowAnswer(url:, took: 1_200))
```

It goes to the error output, as text or, with `LOG_FORMAT=json`, as one line of JSON for each
message. `LOG_LEVEL` says from where on it counts: `debug`, `info` (the usual), `warn` or
`error`. With `OTEL_EXPORTER_OTLP_ENDPOINT` everything also goes to a collector of
OpenTelemetry at that address.

The message is always the same text, and what differs from time to time goes into the values.
So a program can count and search them. They are a map, or a struct where they have different
types.

| Function | What it does |
| --- | --- |
| `fn debug(message: String)`<br>`fn debug[A](message: String, values: A)` | What only helps to find a mistake. Nobody sees it without `LOG_LEVEL=debug`. |
| `fn info(message: String)`<br>`fn info[A](message: String, values: A)` | What happened, as planned. |
| `fn warn(message: String)`<br>`fn warn[A](message: String, values: A)` | What is odd, while the program can go on. |
| `fn error(message: String)`<br>`fn error[A](message: String, values: A)` | What did not work, and somebody should look at. |

### mail

Sends mail through a mail server, as every provider has one.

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

- Nothing goes out without TLS, and the server has to prove who it is. Only a server on the same computer may
  go without.
- A line break in a name or a subject becomes a space, so nobody can add lines of their own to a mail.
- It takes a moment and can fail, so mails for people are a job for the module `jobs`.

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

A mail. An address is `ada@example.com`, or `Ada Lovelace <ada@example.com>` with any name. Nobody sees who is
in `bcc`. With `text` and `html`, whoever reads it sees the one that their program can show.

```swr
pub struct Attachment do
  name: String
  data: Bytes
  kind: Option[String] = None
end
```

A file in a mail. Without a `kind`, like `application/pdf`, its name says what it is.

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

Where mails go. `mail.from_url` makes one. It has `timeout` milliseconds for each answer, and
`certificates` is a file with those to trust instead of those that everybody trusts.

```swr
pub type Security = StartTls | Tls | Unprotected
```

`StartTls` begins without TLS and goes on with it before anything is said, mostly at port 587. `Tls` has it from
the start, at port 465. With `Unprotected` everybody on the way can read the mails and the password.

```swr
pub type Unsent =
  | Refused(reason: String)
  | NotNow(reason: String)
```

Why a mail was not sent. After `Refused` it will not be better the next time, for example because there is no such
address. After `NotNow` it can work later.

| Function | What it does |
| --- | --- |
| `fn from_url(url: String) Result[MailServer, String]` | A mail server from an address: `smtp://user:password@mail.example.com:587`, or with `smtps://` for TLS from the start. Special characters in the password are written like in every address, as `http.encode` does it. With `smtp://localhost` there is no TLS, as for a server that only shows mails while you work on a program. |
| `fn send(mail: Mail, through: MailServer) Result[Void, Unsent]` | Sends a mail. When it is `Ok`, the server has it and takes care of the rest. If it refuses one of the addresses, nobody gets the mail. |
| `fn to_bytes(mail: Mail) Result[Bytes, String]` | A mail as it goes to the server, or into a file that ends with `.eml`. Whoever is in `bcc` is not in there. |

### maps

Values that are found by a key. A map never changes: `put` gives a new one.

| Function | What it does |
| --- | --- |
| `fn from[K, V](pairs: List[(K, V)]) Map[K, V]` | A map made from a list of pairs. |
| `fn length[K, V](map: Map[K, V]) Int` | How many entries there are. |
| `fn is_empty[K, V](map: Map[K, V]) Bool` | Whether there are no entries. |
| `fn get[K, V](map: Map[K, V], key: K) Option[V]` | The value at a key, if there is one. |
| `fn put[K, V](map: Map[K, V], key: K, value: V) Map[K, V]` | A new map with one entry added or replaced. |
| `fn update[K, V](map: Map[K, V], key: K, first: V, f: fn(V) V) Map[K, V]` | A new map in which one entry is worked out from what it was. If the key is not there, it gets the first value. |
| `fn remove[K, V](map: Map[K, V], key: K) Map[K, V]` | A new map without this key. |
| `fn has_key[K, V](map: Map[K, V], key: K) Bool` | Whether the key is there. |
| `fn keys[K, V](map: Map[K, V]) List[K]` | All keys, in the order they were added. |
| `fn values[K, V](map: Map[K, V]) List[V]` | All values, in the same order. |
| `fn entries[K, V](map: Map[K, V]) List[(K, V)]` | All entries as pairs, in the same order. `maps.from` makes a map of them again. |
| `fn merge[K, V](map: Map[K, V], other: Map[K, V]) Map[K, V]` | A new map with all entries of both. If both have a key, the value of the second one counts. |
| `fn map_values[K, V, W](map: Map[K, V], f: fn(V) W) Map[K, W]` | Applies a function to every value. The keys stay. |
| `fn filter[K, V](map: Map[K, V], f: fn(K, V) Bool) Map[K, V]` | Keeps the entries for which the function is true. It gets the key and the value. |

### math

Numbers: converting, rounding and comparing them.

| Function | What it does |
| --- | --- |
| `fn to_float[A: Num](number: A) Float` | The same number with a decimal point. |
| `fn to_int[A: Num](number: A) Int` | Drops everything after the decimal point. |
| `fn round[A: Num](number: A) Int` | The nearest whole number. |
| `fn sqrt(number: Float) Float` | The square root. |
| `fn abs[A: Num](number: A) A` | A number without its sign. |
| `fn min[A: Ord](a: A, b: A) A` | The smaller of two values. |
| `fn max[A: Ord](a: A, b: A) A` | The larger of two values. |

### metrics

Numbers about a program while it runs: how often something happened, how much there is, and how
long it takes.

```swarm
metrics.count("orders")
metrics.count("orders.items", 3, {"shop": "berlin"})
metrics.gauge("temperature", 21.5)
metrics.record("order.price", 12.5)
```

swarm itself counts actors, messages, crashes, memory, and requests to and from other servers.
With `OTEL_EXPORTER_OTLP_ENDPOINT` all of it goes to a collector of OpenTelemetry once a
minute, and `metrics.text` gives it to Prometheus.

The last argument, a map or a struct, sorts a number into groups. Each group takes memory, so
there should be few: the kind of an order, and never its number. After 2,000 of them, the others
are counted together.

| Function | What it does |
| --- | --- |
| `fn count(name: String)` | Counts that something happened. |
| `fn count(name: String, amount: Int)` | Counts several at once. The sum only ever goes up. |
| `fn count[A](name: String, amount: Int, labels: A)` | Counts in a group, like `{"kind": "new"}`. |
| `fn gauge(name: String, value: Float)` | Says how much there is now, which can go up and down. |
| `fn gauge[A](name: String, value: Float, labels: A)` | Says how much there is now in a group. |
| `fn record(name: String, value: Float)` | Keeps how large something was, so it shows what is usual and what is rare: how many of them were below 0.1, 0.2, 0.5, 1 and so on, from 0.001 to 10,000. |
| `fn record[A](name: String, value: Float, labels: A)` | Keeps how large something was in a group. |
| `fn time[A](name: String, work: fn() A) A` | Runs a function, and records how many seconds it took. |
| `fn time[A, B](name: String, labels: B, work: fn() A) A` | Runs a function, and records in a group how many seconds it took. |
| `fn text() String` | All numbers as Prometheus reads them. A program decides itself where they are, and who may see them: `fn route(Request(path: ["metrics"], ..)), do: http.text(metrics.text())`. |

### openapi

Describes what a program answers, for people and for tools that make clients, as OpenAPI 3.1. Every operation has
examples, and these say the rest: which fields there are, their types, their rules from `validations`, and
the `##` texts above them.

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

`openapi.check` asks the route for every operation, with the examples, and says where it does something else. So
a test keeps the description true.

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

All that a program answers. `servers` are the addresses where it runs, and `about` is for people, in Markdown.

```swr
pub type Login =
  | Bearer
  | InCookie(name: String)
  | InHeader(name: String)
```

How whoever asks says who they are: with `authorization: Bearer ...`, or with a secret in a cookie or a header of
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

One thing that somebody can ask for. `does` says it in a few words, and `about` in many. In the path
`{id}` stands for a parameter. The first of the answers is what the examples get. Operations with the same
`group` stand together. Whoever `is_open` needs no login.

```swr
pub struct Parameter do
  place: String
  name: String
  means: String
  example: Json
  schema: Json
end
```

A part of the path, of what stands behind the `?`, or a header. `openapi.in_path`, `openapi.in_query` and
`openapi.in_header` make one.

```swr
pub struct Body do
  kind: String
  text: String
  example: Json
  schema: Json
end
```

What a request brings along, from `openapi.takes_json` or `openapi.takes_form`.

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

A status, what it means, and what comes with it.

| Function | What it does |
| --- | --- |
| `fn in_path[A](name: String, example: A, means: String) Parameter` | A part of the path: `openapi.in_path("id", 7, "the number of the tea")` for `/teas/{id}`. |
| `fn in_query[A](name: String, example: A, means: String) Parameter` | Something behind the `?` of an address, which can be left out. |
| `fn in_header[A](name: String, example: A, means: String) Parameter` | A header of a request, which can be left out. |
| `fn takes_json[A](example: A) Option[Body]` | A body in JSON, like this one. |
| `fn takes_form[A](example: A) Option[Body]` | The form of a page, with fields like these. |
| `fn gives_json[A](status: Int, means: String, example: A) Answer` | An answer in JSON, like this one: `openapi.gives_json(200, "the user", ADA)`. |
| `fn gives_text(status: Int, means: String) Answer` | An answer that is a text. |
| `fn gives_html(status: Int, means: String) Answer` | An answer that is a page. |
| `fn gives_other(status: Int, means: String, kind: String) Answer` | An answer of any other kind, like `image/png`. |
| `fn gives_nothing(status: Int, means: String) Answer` | An answer whose body says nothing that is worth reading, like a 204, or a 404 from `http.status`. |
| `fn document(api: Api) Json` | The description as JSON, for `http.json`. |
| `fn check(api: Api, route: fn(Request) Response) List[String]` | Asks a route for every operation, one after the other, with the examples of its parameters and its body. Each one has to give the first of its answers: the status, the kind, and in JSON exactly the fields of the example. What is not so comes as a text for people, so a test is `assert.equal(openapi.check(API, route), [])`. What the examples need has to be there before, like a user with that number, or a function around the route that logs in. Whatever the route answers and the description leaves out is not found, because nobody but the route knows of it. |

### options

Values that may be missing: `Some(value)` or `None`. `?` leaves a function with `None`.

| Function | What it does |
| --- | --- |
| `fn is_some[A](option: Option[A]) Bool` | Whether there is a value. |
| `fn is_none[A](option: Option[A]) Bool` | Whether there is no value. |
| `fn unwrap[A](option: Option[A]) A` | The value inside. Crashes if there is none. |
| `fn unwrap_or[A](option: Option[A], other: A) A` | The value inside, or another one. |
| `fn ok_or[A, B](option: Option[A], error: B) Result[A, B]` | The value as Ok, or this error if it is None. |
| `fn map[A, B](option: Option[A], f: fn(A) B) Option[B]` | Applies a function to the value, if there is one. |
| `fn then[A, B](option: Option[A], f: fn(A) Option[B]) Option[B]` | The same with a function that may find nothing itself. |
| `fn all[A](list: List[Option[A]]) Option[List[A]]` | All values if none is missing, or else `None`. |

### random

Chance. It all comes from the system and nobody can guess it, so it is good for passwords
and tokens too.

| Function | What it does |
| --- | --- |
| `fn int(from: Int, to: Int) Int` | Any whole number between these two, which can come up themselves: `random.int(1, 6)`. |
| `fn float() Float` | A number from 0.0 up to 1.0, but never 1.0 itself. |
| `fn bytes(length: Int) Bytes` | So many bytes: `random.bytes(16) \|> bytes.to_hex` makes a token. |
| `fn pick[A](list: List[A]) Option[A]` | One of a list, if there is any. |
| `fn shuffle[A](list: List[A]) List[A]` | The same list in any order. |

### reflection

Looks at the types of a program while it runs: their fields, what is noted about them, and
the comments above them. For libraries that work with any type.

```swarm
for field in reflection.fields(User) do
  io.print(field.name, field.kind, reflection.note(field, Column))
end
```

A type goes in by its name. A function that passes one on takes a `Type[A]`. One field on its own is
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

A field of a type. `kind` is its type as it would be written, like `Option[Int]`. `default`
is the value it has if nobody gives one, as a text, unless that is worked out each time.

```swr
pub struct FieldOf[A, B] do
  place: Place
  name: String
  kind: String
  default: Option[String]
  docs: String
end
```

One field of the struct `A`, whose values are a `B`: `User.age`, or `users.User.age` with a module. A
field that is an `Option[Int]` is a `FieldOf[User, Int]` too, and `kind` says that it can be missing. So a
library can take a field and a value for it, and a mix-up is a mistake when the program is
compiled.

```swarm
fn pair[A, B](field: FieldOf[A, B], value: B) String, do: "#{field.name} = #{value}"

fn main() do
  io.print(pair(User.age, 36), User.age.kind)      # => age = 36 Option[Int]
  io.print(pair(User.name, 36))      # error: `value` in `pair` expects String, got Int
end
```

`reflection.note` takes it like a `Field`.

```swr
pub struct Shape do
  place: Place
  name: String
  docs: String
  fields: List[Field]
end
```

One of the shapes of a type. A struct has one.

| Function | What it does |
| --- | --- |
| `fn name[A](of: Type[A]) String` | The name of a type, as it would be written. |
| `fn docs[A](of: Type[A]) String` | The comment with `##` above a type. |
| `fn fields[A](of: Type[A]) List[Field]` | The fields of a struct, in their order. A type with several shapes has them in `shapes`. |
| `fn shapes[A](of: Type[A]) List[Shape]` | The shapes of a type, in their order. |
| `fn note[A, B](of: A, annotation: B) Option[Void]` | What an annotation says about a field, a shape or a type: `reflection.note(field, Column)`. With one parameter it is that value, and with several a tuple of them, so this one is an `Option[(String, Int)]` for `annotation Column(name: String, width: Int)`. It is `None` if the annotation does not stand there. |
| `fn build[A](of: Type[A], fields: Map[String, Json]) Result[A, String]` | Makes a value from its fields by name, and checks each of them, as `json.read` does. The names are those in the program, and not those of `@json.Name`. |

### regex

Patterns for texts, also known as regular expressions. A pattern stands in `r"..."`, where a
backslash needs no other one. One that is written out is checked before the program runs.

```swarm
regex.contains("order 66", r"\d+")                  # => true
regex.replace("2026-12-24", r"(\d+)-(\d+)-(\d+)", "$3.$2.$1")  # => "24.12.2026"
```

| Pattern | fits |
| --- | --- |
| `abc` | these letters |
| `.` | any character but the end of a line |
| `[a-z_]`, `[^a-z]` | one of these, and one that is none of them |
| `\d` `\w` `\s` | a digit, a letter of English with digits and `_`, a space. `\D` `\W` `\S` are all others |
| `\p{L}` `\p{Lu}` `\p{Ll}` `\p{N}` | letters, capitals, small letters and numbers of any language |
| `a*` `a+` `a?` `a{2,5}` | any number of them, at least one, one or none, from 2 to 5 |
| `a*?` | as few as possible, and so for the others |
| `a\|b` | one or the other |
| `(a)`, `(?<name>a)`, `(?:a)` | a group, one with a name, and one that nobody asks for |
| `^` `$` `\b` | the start and the end of the text, and the edge of a word |
| `(?i)` `(?m)` `(?s)` | from here on capitals do not matter, `^` and `$` are those of a line, `.` fits everything |

The time is in proportion to the text, whatever the pattern and whoever wrote it. So there is
nothing that would need more, like `\1` or `(?=...)`. A function crashes with a pattern that
makes no sense, so one from outside goes through `regex.check` first.

```swr
pub struct Match do
  text: String
  groups: List[Option[String]] = []
  names: Map[String, String] = {}
end
```

Where a pattern fits. `groups` are its parts in `(...)`, in the order of their `(`, and `None` if
a part was not needed. Those with a name that were needed are in `names` too.

| Function | What it does |
| --- | --- |
| `fn matches(text: String, pattern: String) Bool` | Whether a pattern fits all of a text. |
| `fn contains(text: String, pattern: String) Bool` | Whether a pattern fits somewhere in a text. |
| `fn find(text: String, pattern: String) Option[Match]` | The first place where a pattern fits. |
| `fn find_all(text: String, pattern: String) List[Match]` | All places where a pattern fits, one after the other. |
| `fn replace(text: String, pattern: String, by: String) String` | Puts something else wherever a pattern fits. In there `$1` is what its first group found, `${name}` a group with a name, `$0` all of it, and `$$` the sign itself. |
| `fn replace_with(text: String, pattern: String, f: fn(Match) String) String` | The same, with a function that says what comes there. |
| `fn split(text: String, pattern: String) List[String]` | The parts of a text between the places where a pattern fits. |
| `fn escape(text: String) String` | A pattern that fits only this text, to put it into another one: `"^" + regex.escape(name)`. |
| `fn check(text: String) Result[Void, String]` | Whether a text is a pattern. An `Err` says what is wrong with it, and where. |

### results

What can fail: `Ok(value)` or `Err(error)`. `?` leaves a function with the error.

| Function | What it does |
| --- | --- |
| `fn is_ok[A, B](result: Result[A, B]) Bool` | Whether it worked. |
| `fn is_err[A, B](result: Result[A, B]) Bool` | Whether it failed. |
| `fn unwrap[A, B](result: Result[A, B]) A` | The value inside. Crashes if there is an error. |
| `fn unwrap_or[A, B](result: Result[A, B], other: A) A` | The value inside, or another one. |
| `fn unwrap_err[A, B](result: Result[A, B]) B` | The error inside. Crashes if there is none. |
| `fn map[A, B, V](result: Result[A, B], f: fn(A) V) Result[V, B]` | Applies a function to the value, if it worked. |
| `fn then[A, B, V](result: Result[A, B], f: fn(A) Result[V, B]) Result[V, B]` | The same with a function that can fail itself. The first error counts. |
| `fn ok[A, B](result: Result[A, B]) Option[A]` | The value inside, if it worked. What went wrong is lost. |
| `fn map_err[A, B, V](result: Result[A, B], f: fn(B) V) Result[A, V]` | Turns the error into another kind of error. |
| `fn all[A, B](list: List[Result[A, B]]) Result[List[A], B]` | All values if every one is an `Ok`, or else the first `Err`. |

### sessions

Who is logged in. The browser keeps a token in a cookie, and a database what belongs to it: who it is, a
cart, anything that can be written as JSON.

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

- Nobody can guess a token, and every log in gets a new one, so nobody can hand somebody a session that they
  know already.
- The database has only a hash of it: whoever reads the database cannot log in with what stands there.
- The cookie only goes over TLS, no script can read it, and other sites cannot send forms with it. For the rest
  there is `http.same_origin`.
- A session that is over is over, also if somebody kept the cookie.

```swr
pub struct Sessions[A] do
  store: Store[String, A]
  lifetime: Int = 2592000000
  cookie: String = "session"
end
```

All sessions of one kind, each with an `A`. `lifetime` is in milliseconds and counts from the log in, and
`cookie` is the name of the cookie. With `__Host-` in front of it, no other host of the same domain can set
it, but then some browsers do not take it from `http://localhost`.

| Function | What it does |
| --- | --- |
| `fn open[A](db: Address[Database], name: String) Result[Sessions[A], String]` | The sessions with this name in a database. They last 30 days, and `with` changes that: `sessions.open(db, "sessions")? with (lifetime: 3_600_000)`. |
| `fn find[A](all: Sessions[A], request: Request) Result[Option[A], String]` | What belongs to whoever asks, if they have a session. |
| `fn start[A](all: Sessions[A], request: Request, value: A) Result[Cookie, String]` | Begins a session, and gives the cookie for `http.with_cookie`. One that the browser had before is over. |
| `fn update[A](all: Sessions[A], request: Request, change: fn(A) A) Result[Option[A], String]` | Changes what belongs to a session, if there is one, and gives the new value. How long it lasts stays the same. |
| `fn finish[A](all: Sessions[A], request: Request) Result[Cookie, String]` | Ends the session of whoever asks, and gives the cookie that makes the browser forget it. |
| `fn finish_all[A](all: Sessions[A], is_meant: fn(A) Bool) Result[Void, String]` | Ends all sessions that are meant, like those of somebody with a new password: `sessions.finish_all(all, user -> user == 7)`. It looks at each one. |

### sqlite

Databases of SQLite: a whole database in one file, and nothing to install.

```swarm
db = sqlite.open("app.db")?
call Run("create table if not exists users (id integer primary key, name text)") on db?
call Run("insert into users (name) values (?)", "ada") on db?
users: List[User] = call Query("select id, name from users") on db?
```

Values never stand in the text of a statement: they go in its places, so nobody can break out
of them. A tuple or a list fills every `?` in its order, one value fills the only one, and a
struct or a map fills places with names, like `:name`.

A row becomes a struct by the names of its columns, a tuple by their order, and where there is
one column, that value. NULL is `None`, a Bool is 0 or 1, and a Decimal is kept as a text.
Columns called `0.id`, `0.name` and `1.id` are the fields of the structs in a tuple, and with
`1?.id` the second one is `None` if all of its columns are NULL.

A database is an actor that does nothing itself. A process of its own does every statement,
with one of its connections: one writes, and a few read at the same time. What one actor sends
is done in its order, so it always sees what it has written.

```swr
pub annotation Name(value: String)
```

What a field is called in tables, or a shape, if it has another name there:
`@sqlite.Name("created_at")` stands before it.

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

A database that is open, for every actor that has its address. It closes along with the actor
that opened it.
- `Run`: Runs statements that give no rows, one or several with `;` between them, and says how many
rows they changed.
- `Run`: Runs a statement with values for its places, and says how many rows it changed.
- `Query`: All rows of a query, each as an `A`. Statements with `returning` give rows too.
- `Query`: All rows of a query with values for its places, each as an `A`.
- `First`: The first row of a query, if there is any.
- `First`: The first row of a query with values for its places, if there is any.
- `Close`: Closes the database, after everything that was sent before. Afterwards every statement is
an `Err`.

| Function | What it does |
| --- | --- |
| `fn open(path: String) Result[Address[Database], String]` | Opens a database, and makes the file if there is none. `:memory:` is one without a file. |
| `fn transaction[A](db: Address[Database], work: fn(Address[Database]) Result[A, String]) Result[A, String]` | Runs a function whose changes count all together or not at all. They count if it gives an `Ok`. If it gives an `Err` or crashes, nothing has happened. What belongs to the transaction is what is sent to the address that the function gets. Others can read meanwhile, and wait with what they write. A transaction in another one can fail on its own. |

### strings

Text. It never changes: every function gives a new one. A character is a code point of Unicode,
and positions count characters from 0.

| Function | What it does |
| --- | --- |
| `fn from[A](value: A) String` | Any value as text. |
| `fn length(text: String) Int` | How many characters there are. |
| `fn is_empty(text: String) Bool` | Whether there are no characters. |
| `fn contains(text: String, part: String) Bool` | Whether a text is part of another. |
| `fn starts_with(text: String, start: String) Bool` | Whether a text begins with another. |
| `fn ends_with(text: String, part: String) Bool` | Whether a text ends with another. |
| `fn find(text: String, part: String) Option[Int]` | Where a part begins for the first time, if it is there. |
| `fn slice(text: String, from: Int, to: Int) String` | The characters from one position up to another, which is not part of it. Positions outside count as the ends. It counts from the beginning each time, so whoever goes through all characters takes `chars`. |
| `fn split_once(text: String, separator: String) Option[(String, String)]` | What stands before a separator and what stands after it, cut at the first one. |
| `fn split(text: String, separator: String) List[String]` | Cuts a text at every separator. |
| `fn lines(text: String) List[String]` | The lines of a text, however they end. An end of the last one adds no empty line. |
| `fn trim(text: String) String` | Without spaces and ends of lines at both ends. |
| `fn trim_start(text: String) String` | Without spaces and ends of lines at the start. |
| `fn trim_end(text: String) String` | Without spaces and ends of lines at the end. |
| `fn pad_start(text: String, width: Int, by: String) String` | As many characters as wanted, with more of them in front if there are too few. Nothing is cut off. |
| `fn pad_end(text: String, width: Int, by: String) String` | The same with more of them at the end. |
| `fn repeat(text: String, times: Int) String` | The same text so many times in a row. More than 4 GB of it is a crash. |
| `fn replace(text: String, old: String, by: String) String` | Replaces every occurrence. |
| `fn upper(text: String) String` | In capital letters. |
| `fn lower(text: String) String` | In small letters. |
| `fn parse_int(text: String) Option[Int]` | The whole number a text spells, if it does and an `Int` can hold it. |
| `fn parse_float(text: String) Option[Float]` | The number a text spells, like `3`, `-0.5` or `1e6`, if it does and a `Float` can hold it. |
| `fn parse_decimal(text: String) Option[Decimal]` | The exact number a text spells, like `3` or `-0.50`, if it does. `Decimal(text)` is for texts of the program itself, and crashes if they are none. |
| `fn chars(text: String) List[String]` | The characters of a text as a list. |
| `fn bytes(text: String) Bytes` | The bytes of a text in UTF-8. |
| `fn from_bytes(data: Bytes) Result[String, String]` | The text in some bytes. An `Err` says where they are no text in UTF-8. |

### system

What a program finds around it, and how it ends.

| Function | What it does |
| --- | --- |
| `fn args() List[String]` | What stands behind the program on the command line: `["add", "milk"]` for `swarm run notes.swr add milk`. |
| `fn env(name: String) Option[String]` | What a name stands for in the environment, like `PORT`, if it is there. |
| `fn exit(code: Int)` | Ends the whole program at once, whatever its actors are at. 0 says that all went well, and anything up to 255 that something did not. What was put off with `defer` does not run. |

### tables

Values that many actors look up without asking anybody. A map belongs to one actor, and the
others send it a message. A table is there for all who have it, at the same time.

```swarm
rates: Table[String, Float] = tables.new()
tables.put(rates, "USD", 16_500.0)
tables.get(rates, "USD")               # => Some(16500.0)
```

Whoever gets a `View` can only look, so it is clear who writes: mostly one server. A table is
there as long as anybody has it, also if the actor that made it is gone. It is only in memory:
what has to stay belongs in a database.

Every call does one thing as a whole. Between two calls others can change the table, so a value
that depends on the one before is a matter for one server, or for `tables.add`.

```swr
pub struct Table[K, V] do

end
```

Values that are found by a key, for many actors at once. `tables.new` makes one, and all
who have it see the same.

```swr
pub struct View[K, V] do

end
```

A table for those who only look. A `Table` can go wherever a `View` is wanted.

| Function | What it does |
| --- | --- |
| `fn new[K, V]() Table[K, V]` | A new table without entries. |
| `fn view[K, V](table: Table[K, V]) View[K, V]` | The same table, for somebody who only looks. |
| `fn get[K, V](table: View[K, V], key: K) Option[V]` | The value at a key, if there is one. It is a copy, so a large value takes its time. |
| `fn has_key[K, V](table: View[K, V], key: K) Bool` | Whether the key is there. |
| `fn length[K, V](table: View[K, V]) Int` | How many entries there are. |
| `fn put[K, V](table: Table[K, V], key: K, value: V)` | Adds an entry, or replaces its value. |
| `fn remove[K, V](table: Table[K, V], key: K)` | Takes an entry out, if it is there. |
| `fn add[K, V: Num](table: Table[K, V], key: K, amount: V) V` | Adds to a number and gives the sum, in one step, so nobody comes between. A key that is not there counts as 0. |

### tasks

Work that is done at the same time, in an actor of its own, and gives a value back.
`tasks.async` starts it, and `tasks.await` waits for what comes out.

```swr
pub struct Task[A] do
  started: Number
end
```

Something that is being worked out, and gives an `A`. Only the actor that started it can
wait for it, and once. When that actor ends, the task ends too.

| Function | What it does |
| --- | --- |
| `fn async[A](work: fn() A) Task[A]` | Runs a function in an actor of its own, and goes on at once. |
| `fn await[A](task: Task[A]) Result[A, String]`<br>`fn await[A](task: Task[A], limit: Int) Result[A, String]` | Waits for a task. If it crashed, or takes longer than the limit, this is an `Err` that says why. Without a limit, it gives up after 5 seconds. A task that is not done yet can be asked again. |
| `fn map[A, B](list: List[A], f: fn(A) B) Result[List[B], String]` | Applies a function to every item, all at the same time, and gives the results in the order of the items, or the `Err` of the first one that crashed. It waits as long as it takes. |

### tcp

Connections to other programs, with bytes going both ways.

```swr
pub protocol Connection do
  on Received(data: Bytes)
end
```

A program has a server for each connection, and it accepts what comes in.
Bytes arrive in pieces of any size, so a line can come in two of them, and so can a letter.

```swr
pub server Listener(port: Int, start: fn(Address[Socket]) Address[Connection])
  on Port Int
  on Close
```

Takes connections at a port. Each one gets a Socket and a server of the program,
which `start` gives for it. Port 0 is any free one, and `Port()` says which.
- `Port`: The port it listens at.
- `Close`: Takes no more connections. Those that are there go on.

```swr
pub server TlsListener(port: Int, start: fn(Address[Socket]) Address[Connection], certificate: Certificate)
  on Port Int
  on Close
```

The same over TLS 1.2 and 1.3. `start` is only asked once a connection is secure, and that has to
happen within 10 seconds. If a file of the certificate is missing or wrong, it crashes and says why.
- `Port`: The port it listens at.
- `Close`: Takes no more connections. Those that are there go on.

```swr
pub struct Certificate do
  chain: String
  key: String
end
```

What proves who this server is: two files in the format PEM. `chain` is the certificate, and behind it
those that lead from there to an authority that others know. `key` is the secret that belongs to it.
When new files take their place, new connections get those, so nothing has to start again.

```swr
pub server Socket(handle: Handle, start: fn(Address[Socket]) Address[Connection])
  on Send(data: Bytes)
  on Close
  on Peer String
```

One connection. It ends when the other side closes it, and when the server of the
program ends. That server ends along with it, unless it has `on Down(who, reason)`:
then it hears about it, and has to `stop` by itself. The reason is "normal" if
nothing went wrong.
- `Send`: Sends some bytes. Whoever sends faster than the other side reads has to wait.
- `Close`: Closes the connection, after everything that was sent before.
- `Peer`: The other side, like `127.0.0.1:50312`.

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

A connection that is read by asking, like an open file: for protocols where one side asks and
the other answers. It closes along with the actor that opened it.

```swarm
connection = tcp.open("example.com", 7)?
call Write(b"hello") on connection?
answer = call Read on connection?      # Some(b"hello"), and None at the end
```
- `Read`: What comes next, in pieces of any size. It waits as long as it takes, so whoever asks says
how long that may be. `None` is the end.
- `Read`: What comes next, or an `Err` if that is nothing for so many milliseconds.
- `Write`: Sends some bytes. When the reply comes, they are on their way.
- `Secure`: Goes on with TLS, for protocols that start without. The other side has to prove with a
certificate that it is `host`. After an `Err` nothing goes over this connection any more.
- `Secure`: The same, and trusts only the certificates in a file.
- `IsQuiet`: Whether the other side is still there, and said nothing that nobody read. So a connection
can be used again after a while.
- `Peer`: The other side, like `127.0.0.1:50312`.
- `Close`: Closes the connection, after everything that was sent before.

| Function | What it does |
| --- | --- |
| `fn limit_connections(all: Int, from_one: Int)` | Sets how many connections may be open that came to the ports of this program: all together, and from one address. Whoever comes when it is full is closed at once. It is the same limit as `http.limit_connections`. |
| `fn connect(host: String, port: Int, start: fn(Address[Socket]) Address[Connection]) Result[Address[Socket], String]` | Connects to a port of another machine, or of this one. When this is done, the server that `start` gives is there. After 10 seconds without a connection it is an `Err`. |
| `fn open(host: String, port: Int) Result[Address[OpenConnection], String]` | Connects to a port of another machine, or of this one, to read by asking. After 10 seconds without a connection it is an `Err`. |

### time

Clocks, dates and waiting. All times are in milliseconds, and a moment is how many of them
have passed since 1970. It is the same everywhere, and only a date depends on the place. Without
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

A day and a time. Months and days begin at 1.

```swr
pub struct Zone do
  name: String
end
```

How the clocks of a place go, and went. `time.zone` gives one.

| Function | What it does |
| --- | --- |
| `fn sleep(ms: Int)` | Waits this many milliseconds, or forever with `time.infinity`. |
| `fn now() Int` | This moment. The clock can be set, so use `time.ticks` to see how long something takes. |
| `fn ticks() Int` | Milliseconds that only go up. One alone says nothing, but the difference of two does. |
| `fn date(moment: Int) Date` | The date of a moment. |
| `fn moment(date: Date) Int` | The moment of a date. What is too much goes on, so the 32nd of January is the first of February: `date with (day: date.day + 30)` is 30 days later. |
| `fn weekday(moment: Int) Int` | The day of the week, from 1 for Monday to 7 for Sunday. |
| `fn to_iso(moment: Int) String` | A moment as other programs write it: `2026-12-24T07:27:35.599Z`. |
| `fn parse_iso(text: String) Option[Int]` | The moment a text like `2026-12-24` or `2026-12-24T07:27:35+07:00` stands for, if it is one. Without a zone it is UTC. |
| `fn zone(name: String) Result[Zone, String]` | The zone with a name like `Asia/Jakarta` or `UTC`. An `Err` says that there is none. The system knows them, and in a small container the package `tzdata` may be missing. |
| `fn local_zone() Zone` | The zone that this computer is set to, or the variable `TZ`. If that says nothing, it is UTC. |
| `fn offset(moment: Int, zone: Zone) Int` | How far the clocks of a zone are ahead of UTC at a moment, in milliseconds. |
| `fn date(moment: Int, zone: Zone) Date` | What clocks and calendars in a zone show at a moment. |
| `fn moment(date: Date, zone: Zone) Int` | The moment when they show this in a zone. If clocks are set back, they show some times twice, and the first one counts. If they are set forward, they skip some, and then it is as much later. |
| `fn weekday(moment: Int, zone: Zone) Int` | The day of the week in a zone, from 1 for Monday to 7 for Sunday. |
| `fn to_iso(moment: Int, zone: Zone) String` | A moment as other programs write it, by the clocks of a zone. |

### topics

News for whoever wants to hear them. Who tells something does not know who listens, and nobody has
to keep a list: a page shows an order as soon as it changes, a cache forgets what is out of date.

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

News are only for those who listen at that moment, and nobody keeps them. What must not get lost is
a matter for `jobs`, and what somebody wants to know later belongs in a database.

```swr
pub struct Topic[T] do
  name: String
  is_across: Bool
end
```

What news are about, each of them a `T`. Everybody who uses the same name means the same topic, so a
constant is a good place for it.

```swr
pub server Watch(owner: Address, begin: fn() Result[Bool, String], work: fn() Bool)
  on Close
```

What `watch` gives.
- `Close`: Listens no more.

| Function | What it does |
| --- | --- |
| `fn topic[T](name: String) Topic[T]` | The topic with this name in this program. Its values can be of any type, but for what only means something where it is, like functions and tables. |
| `fn across_nodes[T](name: String) Topic[T]` | The same for all nodes of a cluster: whoever listens on another node hears it too. Without a cluster it is like `topic`. |
| `fn publish[T](topic: Topic[T], value: T)` | Tells everybody who listens, also an actor that listens to itself. It waits for nobody, and does next to nothing if nobody listens. |
| `fn watch[T](topic: Topic[T], tell: fn(T)) Address[Watch]` | Listens from now on, until the actor that called this ends, or somebody sends `Close` to what this gives. `tell` mostly sends a message, which has the type that the actor likes: `topics.watch(ORDERS, order -> page \|> cast Changed(order))`. - What one actor publishes comes in that order. - `tell` runs in an actor of its own. If it is too slow, up to 1,000 values or 16 MB wait for it. After that it loses the oldest ones, and nobody else notices. The log says so. - Values from another node can get lost with the connection to it. |

### traces

Follows one request through all actors that have a part in it, and into other servers.

```swarm
receipt = traces.span("charge card", {"order": order}, () -> charge(order))
```

It needs a collector of OpenTelemetry: `OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318`.
Without one, these functions do nothing and cost next to nothing.

Most of it comes by itself: a span for each request to an `HttpServer`, for each request to
another server, for each `call` and `cast` that follows from them, and for each task. What the
program writes to its log belongs to the span it is in.

| Function | What it does |
| --- | --- |
| `fn span[A](name: String, work: fn() A) A` | Runs a function as a step of its own, with a name that says what it does. Outside of any request a new trace begins with it. |
| `fn span[A, B](name: String, values: B, work: fn() A) A` | The same, with values that say more about it: a map, or a struct where they have different types. |
| `fn note[A](values: A)` | Adds values to the step that runs now. In a route, that is the request. |
| `fn rename(name: String)` | Gives the step that runs now another name. In a route, that is the request, which is only called `GET` without this: `traces.rename("GET /users/:id")`. |
| `fn id() Option[String]` | The number of the trace, to show it to whoever reports a problem. |

### validations

Rules for the values of a type, noted where the type is declared.

```swarm
struct SignUp do
  @validations.Min(Fixed(3))
  @validations.Max(Config("MAX_NAME_LENGTH"))
  name: String
  @validations.Email
  email: String
end
```

By themselves they are only notes. `validations.json`, `validations.form` and `validations.check` look at them,
and find everything that is wrong, not only the first thing. A rule stands before a field or
before a `newtype`, and then it holds wherever that type does. In an `Option` it only counts
if there is something.

What no annotation can say, a type says with the trait `Rules`, and all of these functions find that too:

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

Where the number of a rule comes from. What has no number of its own here is asked for by its
key each time something is checked.

```swr
pub annotation Min(limit: Limit)
```

The least a number can be, or how many characters, bytes, items or entries there have to be.

```swr
pub annotation Max(limit: Limit)
```

The most a number can be, or how many characters, bytes, items or entries there can be.

```swr
pub annotation Email
```

A text that looks like the address of a mailbox. Only a mail tells whether it is one.

```swr
pub annotation Url
```

A text that is the address of a page, with `http://` or `https://`.

```swr
pub annotation Pattern(pattern: String, message: String)
```

A text that all of a pattern of the module `regex` fits, and what to say if it does not:
`@validations.Pattern(r"[a-z0-9-]+", "only has small letters, digits and `-`")`.

```swr
pub type Rule =
  | Holds(is_true: Bool, message: String)
  | At(field: String, is_true: Bool, message: String)
```

Something that has to be true, and what to say if it is not. The problem of `Holds` stands at the
whole value, and that of `At` at a field of it, or at something in there, like `lines[2]`.

```swr
pub trait Rules do
  fn of(value: Self) List[Rule]
end
```

Rules of a type in the program itself, for a value or between its fields. They hold wherever the
type does. All are asked for each time, also if others are broken already.

```swr
pub struct Problem do
  path: String
  message: String
end
```

One thing that is wrong, and where: `address.lines[2]`. The path of the whole value is empty.

| Function | What it does |
| --- | --- |
| `fn json[A](text: String) Result[A, List[Problem]]` | Reads a text in JSON right into a type, and checks its rules. The rules are looked at once everything has the right type. |
| `fn json[A](text: String, look: fn(String) Option[Int]) Result[A, List[Problem]]` | The same for rules with a `Config`: `look` gives the number for a key, for example by asking an actor. It is asked once for every key. Without a number the rule counts as broken. |
| `fn form[A](text: String) Result[A, List[Problem]]` | The same for the body of an HTML form. A field that was left empty is `None` in an `Option`, a box is a `Bool`, and a `List` has all fields with its name. |
| `fn form[A](text: String, look: fn(String) Option[Int]) Result[A, List[Problem]]` | The same for rules with a `Config`. |
| `fn check[A](value: A) Result[A, List[Problem]]` | Checks the rules of a value that is there already, and gives it back. |
| `fn check[A](value: A, look: fn(String) Option[Int]) Result[A, List[Problem]]` | The same for rules with a `Config`. |

### yaml

Data as text in YAML 1.2. It gives the same `Json` as the module `json`.

```swr
pub annotation Name(value: String)
```

What a field or a shape is called in YAML, if it has another name there.

| Function | What it does |
| --- | --- |
| `fn read[A](text: String) Result[A, String]` | Reads a text in YAML 1.2 right into a type, as `json.read` does. |
| `fn parse(text: String) Result[Json, String]` | Reads a text in YAML 1.2. The error says where the mistake is. |
| `fn parse_all(text: String) Result[List[Json], String]` | Reads a text with several documents, which `---` keeps apart. |
| `fn write[A](value: A) String` | Any value as a text in YAML. |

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
- What does not fit is an `Err` and never a crash. It starts with the place, as in `tags[1]: expected a text, got 2`.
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

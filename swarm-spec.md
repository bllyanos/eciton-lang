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

## 4. Functions, Control Flow & Data

| Decision | Choice | What it means |
| --- | --- | --- |
| Function keyword | fn | Rust, Zig. |
| Different cases | One version per case | Versions have patterns for parameters and are tried from top to bottom. Elixir, Haskell. |
| Functions on one line | Like a block | The usual block, opened and closed on one line. Elixir, Python. |
| Functions without a name | x -\> … | A thin arrow. Java, Haskell, Julia. |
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
| How an actor is addressed | Name in a registry | Registries are global, and each holds its own names. Names are plain strings, so programs can build them. Elixir Registry. |
| Writing the address | users("user:1") | The registry turns a name into an address, so it always shows which actor is meant. |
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
| What comes with the language | Files and network too | Most programs need no packages. Go, Python. |
| Where its functions stand | In modules | io.print(x), lists.map(list, f). Only what makes a value or crashes stands on its own. Elixir, Erlang. |
| Using one of these modules | They are imported | import io at the top, like any other module. The first lines of a file say whether it touches files or the network. Go, Python, Gleam. |
| Calling them on a value | Only as functions | length(list), or list \|\> length(). A dot stands before a field or after a module, and nowhere else. Elixir, Gleam, F#. |
| Calling C | Declared with extern | Then a C function is called like any other. Rust, Zig. |
| Code that writes code | Not possible | Code does what it says. Go, Gleam. |
| When the language changes | Never breaks | Whatever compiles today always will. Go, C. |

### Without a module

| Function | What it does |
| --- | --- |
| `panic(A)` | Crashes with a message |
| `Decimal(String) -> Decimal` | An exact decimal number from a text like "1.10", or from a whole number |
| `U8(Int) -> U8` | The same number in another size. Crashes if it does not fit. There is one for every size |

### io

| Function | What it does |
| --- | --- |
| `io.print(A)` | Writes its arguments on one line, with spaces between them |
| `io.inspect(A) -> A` | Writes a value as it is made, maybe after a label, and gives it back |
| `io.write(String)` | Writes a text without ending the line |
| `io.read_line() -> Option[String]` | The next line somebody types, if there is one |

### lists

| Function | What it does |
| --- | --- |
| `lists.length(List[A]) -> Int` | How many items there are |
| `lists.is_empty(List[A]) -> Bool` | Whether there are no items |
| `lists.get(List[A], Int) -> Option[A]` | The item at a position, if there is one |
| `lists.contains(List[A], A) -> Bool` | Whether an item is in a list |
| `lists.append(List[A], A) -> List[A]` | A new list with one more item |
| `lists.reverse(List[A]) -> List[A]` | The other way round |
| `lists.join(List[A], String) -> String` | One text from a list, with a separator |
| `lists.sum(List[A]) -> A` | All items added up |
| `lists.sort(List[A]) -> List[A]` | From small to large. Equal items keep their order |
| `lists.sort_by(List[A], fn(A) B) -> List[A]` | Sorts by what the function returns for each item |
| `lists.map(List[A], fn(A) B) -> List[B]` | Applies a function to every item |
| `lists.filter(List[A], fn(A) Bool) -> List[A]` | Keeps the items for which the function is true |
| `lists.reduce(List[A], B, fn(B, A) B) -> B` | Combines all items into one value, starting with the second argument |
| `lists.for_each(List[A], fn(A))` | Calls a function for every item |
| `lists.enumerate(List[A]) -> List[(Int, A)]` | Pairs of a position and an item |
| `lists.first(List[A]) -> Option[A]` | The first item, if there is one |
| `lists.last(List[A]) -> Option[A]` | The last item, if there is one |
| `lists.find(List[A], fn(A) Bool) -> Option[A]` | The first item for which the function is true, if there is one |
| `lists.any(List[A], fn(A) Bool) -> Bool` | Whether the function is true for at least one item |
| `lists.all(List[A], fn(A) Bool) -> Bool` | Whether the function is true for every item, which it is if there are none |
| `lists.take(List[A], Int) -> List[A]` | The first items, at most so many |
| `lists.drop(List[A], Int) -> List[A]` | What is left without the first items |

### maps

| Function | What it does |
| --- | --- |
| `maps.from(List[(K, V)]) -> Map[K, V]` | A map made from a list of pairs |
| `maps.length(Map[K, V]) -> Int` | How many entries there are |
| `maps.is_empty(Map[K, V]) -> Bool` | Whether there are no entries |
| `maps.get(Map[K, V], K) -> Option[V]` | The value at a key, if there is one |
| `maps.remove(Map[K, V], K) -> Map[K, V]` | A new map without this key |
| `maps.put(Map[K, V], K, V) -> Map[K, V]` | A new map with one entry added or replaced |
| `maps.has_key(Map[K, V], K) -> Bool` | Whether the key is there |
| `maps.keys(Map[K, V]) -> List[K]` | All keys, in the order they were added |
| `maps.values(Map[K, V]) -> List[V]` | All values, in the same order |

### strings

| Function | What it does |
| --- | --- |
| `strings.from(A) -> String` | Any value as text |
| `strings.length(String) -> Int` | How many characters there are |
| `strings.is_empty(String) -> Bool` | Whether there are no characters |
| `strings.contains(String, String) -> Bool` | Whether a text is part of another |
| `strings.starts_with(String, String) -> Bool` | Whether a text begins with another |
| `strings.split(String, String) -> List[String]` | Cuts a text at every separator |
| `strings.trim(String) -> String` | Without spaces at both ends |
| `strings.replace(String, String, String) -> String` | Replaces every occurrence |
| `strings.upper(String) -> String` | In capital letters |
| `strings.lower(String) -> String` | In small letters |
| `strings.parse_int(String) -> Option[Int]` | The number a text spells, if it does |
| `strings.chars(String) -> List[String]` | The characters of a text as a list |
| `strings.bytes(String) -> Bytes` | The bytes of a text in UTF-8 |
| `strings.from_bytes(Bytes) -> Result[String, String]` | The text in some bytes. Fails if they are no text |

### bytes

| Function | What it does |
| --- | --- |
| `bytes.at(Bytes, Int) -> Option[Int]` | The byte at a position, from 0 to 255, if there is one |
| `bytes.slice(Bytes, Int, Int) -> Bytes` | The bytes from one position up to, but without, another. Positions outside count as the ends |
| `bytes.find(Bytes, Bytes) -> Option[Int]` | Where some bytes are in others for the first time |
| `bytes.starts_with(Bytes, Bytes) -> Bool` | Whether bytes begin with others |
| `bytes.join(List[Bytes]) -> Bytes` | All of them in a row |
| `bytes.from_list(List[U8]) -> Bytes` | Bytes from numbers |
| `bytes.to_list(Bytes) -> List[U8]` | Bytes as numbers |
| `bytes.to_base64(Bytes) -> String` | Bytes as letters and digits, four for three bytes |
| `bytes.from_base64(String) -> Result[Bytes, String]` | The bytes in such a text |
| `bytes.to_hex(Bytes) -> String` | Bytes as two digits each, from 0 to f |
| `bytes.from_hex(String) -> Result[Bytes, String]` | The bytes of such digits |
| `bytes.length(Bytes) -> Int` | How many bytes there are |
| `bytes.is_empty(Bytes) -> Bool` | Whether there are no bytes |

### math

| Function | What it does |
| --- | --- |
| `math.to_float(Int) -> Float` | The same number with a decimal point |
| `math.to_int(Float) -> Int` | Drops everything after the decimal point |
| `math.round(Float) -> Int` | The nearest whole number |
| `math.sqrt(Float) -> Float` | The square root |
| `math.abs(A) -> A` | A number without its sign |
| `math.min(A, A) -> A` | The smaller of two values |
| `math.max(A, A) -> A` | The larger of two values |

### options

| Function | What it does |
| --- | --- |
| `options.is_some(Option[A]) -> Bool` | Whether there is a value |
| `options.is_none(Option[A]) -> Bool` | Whether there is no value |
| `options.unwrap(Option[A]) -> A` | The value inside. Crashes if there is none |
| `options.unwrap_or(Option[A], A) -> A` | The value inside, or another one |
| `options.ok_or(Option[A], B) -> Result[A, B]` | The value as Ok, or this error if it is None |

### results

| Function | What it does |
| --- | --- |
| `results.is_ok(Result[A, B]) -> Bool` | Whether it worked |
| `results.is_err(Result[A, B]) -> Bool` | Whether it failed |
| `results.unwrap(Result[A, B]) -> A` | The value inside. Crashes if there is none |
| `results.unwrap_or(Result[A, B], A) -> A` | The value inside, or another one |
| `results.unwrap_err(Result[A, B]) -> B` | The error inside. Crashes if there is none |
| `results.map_err(Result[A, B], fn(B) V) -> Result[A, V]` | Turns the error into another kind of error |

### files

| Function | What it does |
| --- | --- |
| `files.read(String) -> Result[String, String]` | Everything in a file, by its path |
| `files.read_bytes(String) -> Result[Bytes, String]` | Everything in a file, also if it is no text |
| `files.lines(String) -> Result[List[String], String]` | The lines of a file, by its path |
| `files.write(String, String) -> Result[Void, String]` | Makes a file with this text, or puts it in the place of what was there |
| `files.append(String, String) -> Result[Void, String]` | Adds a text at the end of a file, and makes the file if there is none |
| `files.exists(String) -> Bool` | Whether there is such a file |
| `files.delete(String) -> Result[Void, String]` | Deletes a file |

### http

| Function | What it does |
| --- | --- |
| `http.get(String) -> Result[Response, String]` | Fetches a page |

### json

| Function | What it does |
| --- | --- |
| `json.read(String) -> Result[A, String]` | Reads JSON right into the type that is expected here. The error says where something does not fit |
| `json.write(A) -> String` | Any value as text in JSON, on one line |

### time

| Function | What it does |
| --- | --- |
| `time.sleep(Int)` | Waits this many milliseconds, or forever with infinity |
| `time.infinity` | A time that never ends, wherever a number of milliseconds goes |
| `time.now() -> Int` | This moment, in milliseconds since 1970 |
| `time.ticks() -> Int` | Milliseconds that only go up, to see how long something takes |
| `time.weekday(Int) -> Int` | The day of the week of a moment, from 1 for Monday to 7 for Sunday, in UTC |
| `time.to_iso(Int) -> String` | A moment as other programs write it, like 2026-12-24T07:27:35.599Z |
| `time.parse_iso(String) -> Option[Int]` | The moment a text like 2026-12-24 or 2026-12-24T07:27:35+07:00 stands for, if it is one |

### random

| Function | What it does |
| --- | --- |
| `random.int(Int, Int) -> Int` | Any whole number between these two, which can come up themselves |
| `random.float() -> Float` | A number from 0.0 up to 1.0, but never 1.0 itself |
| `random.bytes(Int) -> Bytes` | So many bytes that nobody can guess |
| `random.pick(List[A]) -> Option[A]` | One of a list, if there is any |
| `random.shuffle(List[A]) -> List[A]` | The same list in any order |

### system

| Function | What it does |
| --- | --- |
| `system.args() -> List[String]` | What stands behind the program on the command line |
| `system.env(String) -> Option[String]` | What a name stands for in the environment, if it is there |
| `system.exit(Int)` | Ends the whole program at once. 0 says that all went well |

### log

| Function | What it does |
| --- | --- |
| `log.debug(String, A)` | Says what only helps to find a mistake. Usually nobody sees it |
| `log.info(String, A)` | Says what happened, with values that have names: a map or a struct |
| `log.warn(String, A)` | Says what is odd, while the program can go on |
| `log.error(String, A)` | Says what did not work, and somebody should look at |

### actors

| Function | What it does |
| --- | --- |
| `actors.cast(Address[A], message) -> Address[A]` | Sends a message, maybe after some milliseconds, and gives the address back |
| `actors.call(Address[A], message) -> reply` | Sends a message and waits for the reply, maybe only for some milliseconds |
| `actors.alive(Address[A]) -> Bool` | Whether an actor still runs |
| `actors.as(Address[A], kind) -> Option[Address[B]]` | The same address with its kind, if it leads to this kind of server, or to one that keeps this protocol |
| `actors.registered(registry) -> List[Address[A]]` | The addresses in a registry |
| `actors.limit_memory(Int)` | How much memory the running actor may have, in bytes. With more it crashes |
| `actors.limit_time(Int)` | How long the running actor may take from now on, in milliseconds. After that it crashes. For a server it counts for the message it is at |
| `actors.reply(Caller[A], A) -> Bool` | Gives a reply to somebody who waits, and says whether anybody still did |
| `actors.address(Caller[A]) -> Address[A]` | The address of whoever waits, to monitor it |

### tasks

| Function | What it does |
| --- | --- |
| `tasks.async(fn() A) -> Task[A]` | Runs a function in an actor of its own, and goes on at once |
| `tasks.await(Task[A]) -> Result[A, String]` | Waits for what comes out of a task, maybe only for some milliseconds. A crash in there is an error here, which says why |
| `tasks.map(List[A], fn(A) B) -> Result[List[B], String]` | Applies a function to every item, all at the same time, and gives the results in the order of the items, or the first error |

### tables

| Function | What it does |
| --- | --- |
| `tables.new() -> Table[K, V]` | A new table without entries. All who have it see the same |
| `tables.view(Table[K, V]) -> View[K, V]` | The same table, for somebody who only looks |
| `tables.get(View[K, V], K) -> Option[V]` | The value at a key, if there is one |
| `tables.has_key(View[K, V], K) -> Bool` | Whether the key is there |
| `tables.length(View[K, V]) -> Int` | How many entries there are |
| `tables.put(Table[K, V], K, V)` | Adds an entry, or replaces its value |
| `tables.remove(Table[K, V], K)` | Takes an entry out, if it is there |
| `tables.add(Table[K, V], K, V) -> V` | Adds to a number and gives the sum, in one step. A key that is not there counts as 0 |

### assert

| Function | What it does |
| --- | --- |
| `assert.is_true(Bool)` | Crashes if it is false |
| `assert.equal(A, A)` | Crashes if the values differ |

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
- The module `reflection` gives the fields of a type with their names, types, comments and annotations, and makes a value from a map with one entry for each. That checks everything a literal would, and gives a Result. It cannot call a function by its name, or change a value.

### Documentation

- A description belongs to the declaration right below it. With an empty line in between it is an ordinary comment.
- A function with several versions is described once, above the first.
- The ordinary comment at the top of a file describes its module, if an empty line follows it.
- The text is CommonMark.
- An example says what it gives behind `# =>`. The tests run it with the names of its module, and compare what comes out.
- The manual has only what is public, module by module, in the order of the file.

## 9. Design Notes

- **Note: An address can lead nowhere.** The checker knows the registries, but not who is in them. Whether "user:7" is there only shows when the message is sent.
- **Note: Full mailboxes can block each other.** Two servers that send to each other while both are full wait forever. The simulator reports it as a deadlock.
- **Note: A goroutine cannot be stopped from outside.** Whoever stops an actor has to wait until it is done with its message.
- **Note: Too deep a call ends everything.** A stack overflow in Go ends the whole program, and no supervisor can help. The output has to count how deep calls go.
- **Note: C goes through cgo.** Such calls are slower, and building for another system needs a C compiler for it.
- **Note: A name can be hidden by mistake.** total = total + n inside a loop makes a new total. The compiler notices because nobody uses the new one, but not if the loop prints it as well.
- **Note: A service needs main to stay.** Everything stops when main is done, supervisors included. End main with sleep(infinity).
- **Note: C code does not take turns.** The compiler adds no checks to a C function, so a slow one holds its core. Run those on threads of their own.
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
extern        = "extern" , signature , terminator ;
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
registry      = "registry" , typed_name , terminator ;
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
loop_variable = identifier | "(" , identifier , "," , identifier , { "," , identifier } ,
                ")" ;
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
lambda        = ( identifier | "(" , [ identifier , { "," , identifier } ] , ")" ) , "->" ,
                ( expression | block ) ;
or            = and , { ( "||" | "or" ) , and } ;
and           = equality , { ( "&&" | "and" ) , equality } ;
equality      = comparison , { ( "==" | "!=" ) , comparison } ;
comparison    = range , { ( "<" | ">" | "<=" | ">=" ) , range } ;
range         = sum , [ ".." , sum ] ;
sum           = product , { ( "+" | "-" ) , product } ;
product       = unary , { ( "*" | "/" | "%" ) , unary } ;
unary         = ( "-" | "!" | "not" ) , unary | postfix | said | "spawn" , unary , [ "as" ,
                address ] , [ "under" , unary ] ;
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
literal       = number | string | raw_string | bytes | boolean | "None" ;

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
| Compiler Build Complexity (lower is easier) | 91 / 100 |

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

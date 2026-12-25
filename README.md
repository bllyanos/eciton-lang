# swarm

A small language with actors built in. `swarm` compiles a program straight to machine
code with Cranelift and runs it. Everything is written in Rust.

```sh
cargo build --release
target/release/swarm run programs/crashes.swr
target/release/swarm run examples/chat
target/release/swarm test examples/chat
target/release/swarm check examples/chat
target/release/swarm format examples/chat
target/release/swarm build examples/users_api   # a file that runs without swarm
cargo test --release
```

`--time`, before the file, shows how long it took and how much memory it used, `--ir` what Cranelift is
given, and `swarm parse --json` the tree of a file.

## The library

Every function stands in a module, and a file imports those it uses, like `import io`:
`actors`, `args`, `assert`, `bytes`, `clib`, `crypto`, `files`, `http`, `io`, `jobs`, `json`, `kv`, `lists`, `log`, `maps`, `math`, `options`,
`random`, `reflection`, `results`, `sqlite`, `strings`, `system`, `tables`, `tasks`, `tcp`, `time`, `validations` and `yaml`. Their files in `src/library/` say what is in them.

```swarm
import io
import lists
import strings

fn main() do
  ["b", "a"] |> lists.sort |> lists.map(strings.upper) |> io.print
end
```

A value has no methods: a dot stands before a field or after a module. `|>` hands a value to
the next function, as its first argument, and `?` after a step leaves with the error or with
`None`: `x |> f(y)?` is `f(x, y)?`.

The types of a module come with it: `Request` needs `import http`. If an import is missing, the
compiler says which, and editors can add it. The other pieces of code here leave the imports out.

Only `panic` and what makes a value need no module: `Some`, `None`, `Ok`, `Err`,
`Decimal` and the sizes of numbers, like `U8`.

### Messages

A server says what it does `on` a message, and with a type, what it replies. Whoever sends it
picks: `cast` moves on, and `call` waits for the reply.

```swarm
cast Add(2) on counter
io.print(call Total on counter)

call Total on counter within 500      # waits for at most 500 milliseconds
cast Add(3) on counter after 1000     # sends it in a second
```

- The compiler knows what every actor accepts, and what it replies. So the message is written
  right there: it is no value of its own.
- What follows is about the reply: `call Total on counter + 1` adds to it, and in
  `call ReadLine on file?` the `?` looks at the line. An address that needs a `?` of its own
  stands in parentheses.
- Any message can be sent both ways. After a `cast`, a reply goes to nobody, also an `Err`. A
  `call` to a message without a reply waits until it was handled.
- A message that carries nothing is only its name. `call Total() on counter` is fine too.
- `counter ! Add(2)` and `counter !? Total()` are short for the same.

In a chain the address comes from `|>`, so there is no `on`. `cast` gives it back for the next step:

```swarm
counter
  |> cast Add(2)
  |> cast Add(3)
  |> call Total within 500
  |> io.print
```

`actors.cast(counter, Add(2))` and `actors.call(counter, Total())` do the same as functions.

### The state of a server

A handler ends by saying how the state changes, together with its reply:

```swarm
on Take(n: Int) Int do
  left = count - n
  reply left with (count: left)
end

on Add(n: Int), do: next with (count: count + n)
```

- `reply value with (...)` is for a message with a reply, and `next with (...)` for one without.
  Both end the handler, like `return`, so nothing after them runs but what was put off with
  `defer`, and that still sees the old state.
- What is not named stays as it is. If nothing changes, a value alone is the reply, as in any
  function: `on Total Int, do: count`. `return value` leaves early without a change.
- `(count:)` is short for `(count: count)`, where a parameter or a variable has that name.
- Everything is worked out with the old state before any of it changes, so
  `next with (a: b, b: a)` swaps the two. If a `?` leaves in there, nothing has changed.
- A crash changes nothing either. A supervisor starts again with the first state.
- They only stand in a handler: not in another function, and not in a lambda or after `defer`.
  In a loop they end the loop too.
- A struct that changes inside of the reply needs parentheses, because `with` belongs to
  `reply`: `reply (user with (age: 3)) with (count: 1)`.

A reply that takes long does not have to hold up the server. `delegate` lets a process of its own
work it out and give it to whoever waits, while the server takes the next message:

```swarm
on Report(id: Int) String, do: delegate build_report(id)
on Report(id: Int) String, do: delegate build_report(id) with (started: started + 1)
```

- That process sees the state as it was, and `with` changes it at once. `delegate` is the end of a
  handler, like `reply`.
- If it crashes, whoever waits hears that, and the server goes on. Replies come in the order in
  which they are done.

A message can leave types open, like a generic function. Whoever sends it settles them:

```swarm
on First[A](of: List[A], other: A) A, do: options.unwrap_or(lists.get(of, 0), other)
```

### Files

```swarm
match files.lines("orders.txt") do
  Ok(lines) -> lines |> lists.for_each(io.print)
  Err(why) -> io.print(why)            # there is no file orders.txt
end
```

`files.read` gives the whole text. Neither leaves anything to close.

`files.write` makes a file or puts a new one in its place, and `files.append` adds to its end.
There are `files.exists`, `files.delete`, `files.list` and `files.make_folder` too. Those that
can fail give a `Result`, so a failure cannot go unnoticed: `files.write(path, text)?`.

`files.open` is for going through a file step by step, and for writing to it again and again. It gives an
actor for the file, and everything goes by messages. So many actors can use one file, and their lines
never mix:

```swarm
log = files.open("app.log", Adding)?      # Address[OpenFile]
call WriteLine("ready") on log?
```

- `Reading` needs the file to be there. `Writing` starts with an empty one, `Adding` writes at
  the end, and `Changing` reads and writes at one position.
- `ReadLine()` and `Read(most)` give a `Result` with an `Option`: `None` is the end of the file.
  There are `Write(bytes)`, `WriteLine(text)`, `Seek(position)`, `Size()` and `Close()` too.
- `?` at the end is about the reply, so `call Size on log? + 1` needs no parentheses.
- The file is closed when the actor that opened it ends. `defer cast Close on file` closes it when a
  function ends. Waiting for a pipe holds up only the
  file, and not the other actors.

### Around a program

```swarm
fn main() do
  match system.args() do
    ["add", text] -> add(text)
    _ -> do
      io.print("usage: swarm run notes.swr add <text>")
      system.exit(2)
    end
  end
end
```

- What stands behind the file on the command line is for the program, so `--time` and
  `--threads=1` stand before it: `swarm run --time notes.swr add milk`.
- `system.env("PORT")` is an `Option`. `io.read_line()` gives the next line somebody types, and
  `None` at the end. `io.write` writes without ending the line.
- `time.now()` is a moment: milliseconds since 1970. `time.date` makes a `Date` of it with
  `year`, `month` and so on, always in UTC, and `time.moment` goes back. `time.to_iso` and
  `time.parse_iso` are for other programs. `time.ticks()` measures how long something takes.
- `random.int(1, 6)`, `random.float()`, `random.pick(list)`, `random.shuffle(list)` and
  `random.bytes(16)`. Nobody can guess them, so they are good for tokens too.

### Logs

What a program says about its work goes to the error output, with the time and the module:

```swarm
log.info("link added", {"code": code})
log.warn("slow answer", SlowAnswer(url:, took: 1_200))

# 2026-12-25T09:30:00.000Z info  link added code=abc [links_http]
# 2026-12-25T09:30:01.200Z warn  slow answer url=https://example.com took=1200 [watcher]
```

- **The message is always the same text**, and what differs goes into the values: a map, or a
  struct where they have different types. So they can be counted and searched later.
- **There are four levels**: `log.debug`, `log.info`, `log.warn` and `log.error`. `LOG_LEVEL`
  says from which on they count, and is `info` if nobody says so.
- **`LOG_FORMAT=json`** writes one line of JSON for each, crashes of actors included.
- **They follow OpenTelemetry.** With `OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318` they also
  go to a collector there, in groups and as JSON. The program goes on if it is slow or gone, and
  a warning says how many were lost. `OTEL_SERVICE_NAME` and the other names of OpenTelemetry work.

### Errors

`programs/errors.swr` shows how to deal with them: errors as a type, `?`, `results.map_err`, and
when to use `panic`.

### Tasks

A task runs a function in an actor of its own, and gives back what comes out:

```swarm
report = tasks.async(() -> summary(orders))
total = count(everything)              # goes on in the meantime
match tasks.await(report) do
  Ok(text) -> io.print(text, total)
  Err(why) -> io.print("no report:", why)
end

urls |> tasks.map(http.get)            # all at once: Ok([Ok(...), Err(...)]) in the same order
```

- `tasks.await` gives a `Result`: a task that crashed, or takes more than 5 seconds, is an `Err` that says why. A second argument is another limit. `tasks.await(page)?` hands the `Err` on.
- `tasks.map` gives the first `Err` if one of them crashed. For each on its own, start and await them with `lists.map`.
- Only the actor that started a task can wait for it, and once. If that actor ends, its tasks end too.
- `spawn work()` is for what nobody waits for. A crash in there ends the program.

`examples/log_report` reads every file in a task of its own, and `programs/tasks.swr` shows all of it.

### Tables

A server has its state for itself, and answers one question after the other. That is right for most
things. What very many actors look up all the time can stand in a table instead:

```swarm
server Rates(table: Table[String, Float]) do
  on Save(code: String, rate: Float), do: tables.put(table, code, rate)
end

fn main() do
  table: Table[String, Float] = tables.new()
  rates = spawn Rates(table)
  view = tables.view(table)

  call Save("USD", 16_500.0) on rates
  io.print(tables.get(view, "USD"))      # Some(16500.0), without a message
end
```

- **A `View` can only be read**, so the types say who writes. A `Table` goes wherever a `View` is
  wanted, and never the other way.
- **What goes in or comes out is a copy**, so actors still share nothing. A large value takes its time.
- **Every call is one step, and nothing holds two of them together.** Leave what depends on the value
  before to one server, or count with `tables.add(table, key, 1)`.
- **A table is there as long as anybody has it.** One that is made in `main` outlives a crash of the
  server that writes to it. It is only in memory: what has to stay belongs in SQLite.

Reads each second, 1,000 keys and 32 actors that look, on a Ryzen 5 5600G:

| | 1 core | 4 cores | 8 threads |
| --- | --- | --- | --- |
| One server with a map | 1.8 million | 1.5 million | 1.2 million |
| A table | 18 million | 53 million | 71 to 83 million |
| A table, with a write for every ten reads | 14 million | 35 million | 52 million |

Everybody at the same key is slower: 18 to 26 million, however many cores there are.

### Making values

A struct always has the names of its fields. A shape of a type can go without them, like a
message to an actor:

```swarm
struct User do
  name: String
  age: Int
end

type Shape =
  | Rect(width: Int, height: Int)
  | Dot

ada = User(name: "ada", age: 36)
wide = Rect(3, 4)
same = Rect(width: 3, height: 4)

fn area(shape: Shape) Int
fn area(Rect(w, h)), do: w * h
fn area(Dot), do: 0
```

With names the order does not matter, and nobody mixes up two fields of the same type.

Modules can have shapes with the same name. A pattern means the one of the value it looks at, and
can say so with the module in front. To make such a value the module is needed:

```swarm
match accounts.add(new) do               # Result[Account, SignUpError]
  Ok(account) -> ...
  Err(Failed(reason:)) -> ...            # the one of SignUpError
end

match sessions.start(account) do         # Result[String, Refused]
  Ok(token) -> ...
  Err(sessions.Failed(reason:)) -> ...   # the same, said outright
end

Err(sessions.Failed(reason: "too late"))
```

The same goes for types: `fn show(row: users.Row) String` and `Address[users.Store]` say which one is
meant where two imported modules have one with that name.

### Tuples

A loop can name the parts of a tuple, and tuples have an order: the first parts that differ
decide. So a tuple sorts by several things at once, here the most visits first, and by name
where they are equal:

```swarm
for (code, url) in links do
  io.print(code, url)
end

pages |> lists.sort_by(page -> (-page.count, page.name))
```

### Nothing to give

A function that says no type gives `Void`. What can fail and has nothing to give is a
`Result[Void, String]`, and `Ok()` says that it worked:

```swarm
fn save(note: Note) Result[Void, String] do
  files.write(note.name, note.text)?
  Ok()
end
```

### Constants

A name at the top of a file is worked out once, before `main`, and never changes. Other modules
see it if it is `pub`: `pub LIMIT = 3`, and then `limits.LIMIT`.

### Texts and bytes in patterns

```swarm
fn route("GET /users/" + id), do: ...            # one part is open, and may be empty
fn kind(b"\x89PNG" + _), do: "png"

message = <<1: U8, bytes.length(name): U16, name: Bytes>>
fn name_in(<<1: U8, size: U16, name: Bytes(size) | _>>), do: name
```

- Parts are `U8` to `U64`, `I8` to `I64`, `Bits(4)`, `Bytes(4)`, and bytes as they are. The first byte of a
  number is the highest one, and `Little(U16)` turns that around.
- A size can use the parts before it, with `+`, `-` and `*`. What is too short or too long does not fit,
  and is no crash. A number that is too large for its part is a crash where bytes are made.
- `programs/packed.swr` tries all of it.

### Looking at values

`io.inspect` writes a value as it is made in a program, and gives it back. So it can stand in
the middle of a chain, and be taken out again without changing anything:

```swarm
[3, 1, 2]
  |> io.inspect("before")    # before: [3, 1, 2]
  |> lists.sort
  |> io.inspect("after")     # after: [1, 2, 3]

io.inspect(tower)          # Tower(dmg: 150, hp: 920)
```

`io.print` is for people who use the program: it writes text without quotes, and no names of
the fields in the shapes of a `type`.

### Names nobody uses

A name that is never used does not compile. If that is meant, the line ends with a comment,
which can have a reason behind it:

```swarm
total = lists.sum(prices) # --ignore: shown in the next version
```

`_` alone is for a value nobody needs, as in `fn route(_)`. Parameters may stay unused. While
there are other mistakes only those are shown, and editors can add the comment.

### Which kind of actor

`Down` can come from any actor that is monitored, so its address is a plain `Address`.
`actors.as` finds out what it is, also when the actor is gone:

```swarm
on Down(who, _) do
  match actors.as(who, Guest) do
    Some(guest) -> next with (guests: maps.remove(guests, guest))   # an Address[Guest]
    None -> io.print("not a guest")
  end
end
```

With a protocol instead of a server, it fits every server that keeps it.

### Protocols

A protocol names messages. Every server that accepts them all has an address that fits,
without saying so, like an interface in TypeScript. It may accept more, but not through
the protocol.

```swarm
protocol Receiver do
  on Received(data: String)
  on Seen Int
end

fn greet(to: Address[Receiver]) Int do
  to |> cast Received("hello") |> call Seen
end
```

A registry can hold a protocol too: `registry receivers: Receiver`. There is a longer
example in `programs/protocols.swr`.

### Traits

A trait names functions that types can have, each in its own way. An `impl` has them for one
type. Where a protocol is about the messages of servers, a trait is about functions on data.

```swarm
trait Shape do
  fn area(shape: Self) Float
end

impl Shape for Circle do
  fn area(circle), do: 3.0 * circle.radius * circle.radius
end

impl Shape for List[T: Shape] do
  fn area(items), do: items |> lists.map(Shape.area) |> lists.sum
end

fn twice[T: Shape](shape: T) Float, do: Shape.area(shape) * 2.0
```

- Its functions are called by the name of the trait: `Shape.area(x)`, or `x |> Shape.area`. In
  another file too, once the module with the trait is imported.
- An impl takes its types from the trait, and stands in the file of the trait or of the type.
- `[T: Num + Ord]` asks for several things at once. `Num` is what one can calculate with, `Ord`
  what has an order.
- A trait is no type of a value. `T: Shape` takes any type that has it. For a list of
  different shapes, make a `type` out of them.
- Which impl runs is known when the program is compiled, so it costs nothing.

There is a longer example in `programs/traits.swr`.

### TCP

A connection is a server like any other, so there is nothing new to learn: a `Listener`
takes connections, and each gets a `Socket` and a server of the program.

```swarm
registry listeners: Listener

server Echo(socket: Address[Socket]) do
  on Received(data: String), do: cast Send(data) on socket
end

supervisor App do
  restart one
  child Listener(8080, socket -> spawn Echo(socket)) as listeners("echo")
end

fn main() do
  spawn App()
  time.sleep(time.infinity)
end
```

- A `Listener` accepts `Port Int` and `Close`. Port 0 is any free one.
- A `Socket` accepts `Send(data: String)`, `Close` and `Peer String`.
- The server of the program has to keep the protocol `Connection`: `on Received(data: String)`.
- If one of the two ends, so does the other. With an `on Down(who, reason)` the server hears that its connection is over, and calls `stop` by itself.
- The next piece is read when `Received` is done, so nobody drowns in data.
- `tcp.connect(host, port, socket -> spawn Client(socket))` goes the other way.
- Text comes in pieces of any size: a line can come in two of them, or two lines in one. Bytes that are no text turn into `\u{fffd}`.
- There is no TLS yet, and a `Listener` listens at all addresses of the machine.

A longer example is in `programs/tcp.swr`.

### HTTP

A web server is one function from a `Request` to a `Response`. There is no router: every
address is a version of that function, and the pattern takes it apart.

```swarm
fn route(request: Request) Response
fn route(Request(method: "GET", path: [], ..)), do: http.html("<h1>Hello</h1>")
fn route(Request(method: "GET", path: ["users", name], ..)), do: http.json([name])
fn route(Request(method: "POST", path: ["users"], body:, ..)), do: http.bytes(body, "text/plain") with (status: 201)
fn route(_), do: http.status(404)

fn main(), do: http.serve(8080, route)
```

- A `Request` has `method`, `path`, `query`, `headers`, `body` and `peer`. A `Response` has `status`, `headers` and `body`.
- `http.text`, `http.html`, `http.json`, `http.status` and `http.redirect` make a response, and `with` changes it.
- `child HttpServer(8080, route)` puts it under a supervisor. It accepts `Port` and `Close`. A server of another file has its module in front there: `child lobby.Lobby(db)`.
- `http.websocket(socket -> spawn Guest(socket))` goes on as a WebSocket. See below.
- Every request runs in an actor of its own. If it crashes, the answer is a 500, and the others do not notice.
- It speaks HTTP/1.1 and 1.0: connections stay open, several requests can come at once, and bodies can come in chunks.
- Headers can have 64 KB and a body 10 MB. Whoever is silent for a minute is cut off.
- Bodies are `Bytes`. `strings.from_bytes(request.body)` makes a text of one, and `http.bytes(picture, "image/png")` answers with any.
- TLS, compression and HTTP/2 are for a proxy in front, like Caddy or nginx.

`examples/users_api` and `examples/links` are small services with JSON.

Forms and cookies are for pages in a browser:

```swarm
body = http.body_text(request)?
new: Result[SignUp, List[Problem]] = validations.form(body)     # name=Ada&news=on

http.redirect("/") |> http.with_cookie(http.Cookie(name: "session", value: token, lifetime: Some(86_400_000)))
maps.get(http.cookies(request), "session")                      # Some(token)
```

- `validations.form` is `validations.json` for a form. An empty field is `None` in an `Option`, a box is a `Bool`, and a `List` has all fields with its name.
- A cookie is `Secure`, `HttpOnly` and `SameSite=Lax` unless it says otherwise, so other sites cannot send forms in the name of a user. Browsers also take it from `http://localhost`.
- `http.encode` makes a text fit for an address, and `http.escape` for a page.

`examples/reminders` has accounts, sessions and pages.

A WebSocket is another answer to a request, at the same port. Every connection gets a server
of the program, which hears `Received` and sends with `Send`:

```swarm
server Guest(socket: Address[WebSocket]) do
  on Received(text: String), do: cast Send("You said #{text}") on socket
end

fn route(request: Request) Response
fn route(Request(path: ["chat"], ..)), do: http.websocket(socket -> spawn Guest(socket))
fn route(_), do: http.status(404)
```

- `cast Close` ends it, and so does the end of `Guest`: a crash is told as code 1011. If the other side goes, `Guest` ends too, unless it has `on Down(who, reason)`.
- `Received` always has a whole text, of up to 10 MB. Binary messages are refused.
- A `ping` every 30 seconds keeps proxies from closing it. Whoever is gone is noticed after a minute or so.
- Every page in the world may connect. If cookies matter, compare `origin` in the headers before the answer.

`examples/chat` is a chat with rooms, and a page to try it.

### Requests to other servers

```swarm
page = http.get("https://example.com/")?
io.print(page.status, strings.from_bytes(page.body)?)

http.post_json("https://example.com/users", User(name: "Ada", age: 36))?

http.send(http.Outgoing(
  method: "DELETE",
  url: "https://example.com/users/7",
  headers: [("authorization", "Bearer #{token}")],
  timeout: 5_000,
))?
```

- **An `Err` means there was no answer**, and says why. A status like 404 is an answer.
- **`timeout` is for all of it together**, and is 30 seconds if nothing else is said.
- **Where an answer leads, the request follows**, up to 10 times, and not with `follow: false`.
  On the way to another server it leaves `authorization` and `cookie` behind.
- **`https` only trusts the certificates of the system**, or those in the file `SSL_CERT_FILE`.
- Only the actor that asked waits. Every request has a connection of its own, and an answer can
  have 100 MB.

### Data right into types

`json.read` and `yaml.read` make a value of a type that is known. What does not fit is an
`Err` that says where.

```swarm
struct User do
  @json.Name("userName")
  name: String
  age: Int
  email: Option[String]
  role: String = "member"
end

fn user_of(text: String) Result[User, String], do: json.read(text)

user_of("{\"userName\": \"Ada\", \"age\": 36}")     # Ok(User(name: "Ada", age: 36, email: None, role: "member"))
user_of("{\"userName\": \"Ada\", \"age\": \"x\"}")  # Err("age: expected a whole number, got \"x\"")
```

- A field that is missing is its default value, or `None` if it is an `Option`. Else it is a mistake. A default for this has to be written out, and cannot call functions.
- What the type does not have is left out.
- A `Decimal` keeps every digit, and a `U8` has to fit.
- `@json.Name` and `@yaml.Name` give a field or a shape another name there, for reading and writing.

### SQLite

```swarm
struct User do
  id: Int
  name: String
  age: Option[Int]
end

fn work() Result[Void, String] do
  db = sqlite.open("app.db")?
  call Run("create table if not exists users (id integer primary key, name text, age integer)") on db?
  call Run("insert into users (name, age) values (?, ?)", ("ada", 36)) on db?

  adults: List[User] = call Query("select * from users where age >= ?", 18) on db?
  count: Option[Int] = call First("select count(*) from users") on db?
  Ok(io.print(adults, count))
end
```

- **Values go in places**, never into the text of a statement. A tuple or a list fills every `?`
  in its order, one value alone fills the only one, and a struct or a map fills places with
  names: `values (:name, :age)`.
- **Rows become types.** A struct takes the columns by name, a tuple by their order, and where
  there is one column a row is that value. An `Option` takes NULL, `Bool` is 0 or 1, `Bytes` is a
  blob, and a `Decimal` is kept as a text with all of its digits. `@sqlite.Name("created_at")`
  gives a field another name in tables.
- **A transaction is a function.** What it changes counts if it gives an `Ok`. After an `Err` or
  a crash nothing has happened, and other actors never see it half done:

  ```swarm
  sqlite.transaction(db, tx -> do
    call Run("update accounts set sum = sum - ? where id = ?", (10, from)) on tx?
    call Run("update accounts set sum = sum + ? where id = ?", (10, to)) on tx
  end)
  ```

  Only what is sent to `tx` belongs to it. A `cast` to `tx` that fails makes the whole
  transaction fail, as nobody else would hear of it. `sqlite.transaction(tx, ...)` is one inside
  of another, which can fail on its own.
- **A database is an actor**, and only hands the work on. A process of its own does every
  statement, so one that crashes or takes long holds up nobody else. Any actor can use the
  address. The database closes when the actor that opened it ends, so a server that opens it in
  its state is a good place. `call Close on db` does it earlier.
- **One connection writes, and up to four read at the same time.** Whoever reads does not wait
  for whoever writes. What one actor sends is done in its order, so it always sees what it has
  written, also with `cast Run(...) on db`.
- **Who waits too long gets an `Err`.** If it is not the turn of a statement a little before its
  `call` would give up, it is not done at all, and the `Err` says so. `call ... on db within 60_000`
  waits longer.
- A file is opened with `journal_mode = wal` and `synchronous = normal`: after a power cut the
  last changes can be missing, but the file is fine. `call Run("pragma synchronous = full") on db`
  waits for the disk each time. While it is open, two more files lie next to it.
- `":memory:"` is a database without a file, with a single connection.

SQLite itself is part of `swarm`, so there is nothing to install. `examples/users_api`
is a small web service with it.

### Keys and values

`kv` is for what needs no tables of its own: settings, sessions, carts, counters. The values stand
in a database of `sqlite`, and are typed:

```swarm
db = sqlite.open("app.db")?
carts: Store[(String, Int), Cart] = kv.store(db, "carts")?

kv.put(carts, ("ada", 1), cart)?
kv.get(carts, ("ada", 1))?            # Some(...)
kv.list(carts, "ada")?                # all carts of ada, in the order of their keys
kv.put_for(sessions, token, user, 3_600_000)?
kv.update(visits, "/home", n -> options.unwrap_or(n, 0) + 1)?
```

- **A key** is a text, a whole number, a Bool, Bytes, or a tuple of them. `kv.list` takes the first
  parts of it, and the compiler knows whether they fit.
- **`kv.update` is one step**: nobody else can change the value between reading and writing.
- **`kv.update_for`** starts a time when the value is new, so it counts how often something happened in a while:
  `kv.update_for(tries, email, 60_000, n -> options.unwrap_or(n, 0) + 1)`.
- **Several changes at once** are a transaction: `sqlite.transaction(db, tx -> ...)`, with
  `kv.within(carts, tx)` as the store in there. SQL and jobs can be a part of it too.
- **A value is JSON.** A type can get another field later if that has a default value or is an Option.
- `tables` is for values in memory, which are gone when the program ends, and this one is for the disk.

### Jobs

`jobs` is for work that must not get lost: mails, invoices, calls to other servers.

```swarm
emails: Queue[Email] = jobs.queue(db, "emails")?
jobs.add(emails, Email(to: "ada@example.com", text: "Welcome"))?
jobs.repeat(reports, "daily", 86_400_000, Report(kind: "sales"))?

supervisor App(work: Work) do
  restart one
  child jobs.Worker(work, 4)          # at most 4 jobs at once
end

spawn App(jobs.work(emails, send))    # fn send(email: Email) Result[Void, String]
```

- **What gives an `Err` or crashes is tried again**, after 1, 2, 4 seconds and so on. After 10 times
  `jobs.failed` shows it, and `jobs.retry` starts it anew.
- **A job can happen twice**, if the program ends in the middle of it. So make it for that, for
  example with a number that the other side knows again.
- **A job and its data go together**: `jobs.add(jobs.within(emails, tx), ...)` in a transaction only
  counts if the rest does.

### Passwords and secrets

```swarm
stored = crypto.hash_password(password)       # another text every time, and slow on purpose
crypto.is_password(password, stored)
session = crypto.token()                      # nobody can guess it
crypto.is_hmac(key, request.body, signature)  # a webhook that really comes from them
sealed = crypto.seal(key, data)?              # only those with the key can read it
```

`crypto.sha256`, `sha512` and `hmac` take and give `Bytes`. All of it comes from the crate `ring`:
passwords use PBKDF2 with SHA-256 and 600,000 rounds, and `seal` AES-256-GCM.

### Annotations

A program can declare its own. They stand before a type, a shape or a field, are checked like
a call, and are only data: by themselves they change nothing.

```swarm
annotation Column(name: String, width: Int)

struct User do
  @Column("name", 20)
  name: String
end
```

The module `reflection` reads them back.

### Validations

A type says what is in a value, and a rule says which of them are fine:

```swarm
@validations.Email
newtype Email = String

struct SignUp do
  @validations.Min(Fixed(3))
  @validations.Max(Config("MAX_NAME_LENGTH"))
  name: String
  email: Email
end

look = key -> call Get(key) on settings
data: Result[SignUp, List[Problem]] = validations.json(body, look)
```

- **An error has everything that is wrong**, each as a `Problem(path:, message:)` with a path like
  `contacts[0].email`. The rules are looked at once every field has the right type.
- `Min` and `Max` are about a number, or how long a text, list, map or `Bytes` is. `Email` and
  `Url` are about texts. A rule before something it cannot look at does not compile.
- **`Config(key)` is a number from elsewhere.** `look` is asked once for every key, each time
  something is checked. It can ask an actor, and in a test it is `_ -> Some(3)`. If it has no
  number, the rule counts as broken, and is not skipped.
- `validations.check(value, look)` looks at a value that is there already. `look` can be left out
  where no rule has a `Config`.
- `json.read` does not look at rules, and neither does making a value.

### Reflection

`reflection` looks at types while the program runs, for libraries that work with any of them.
A type goes in by its name, and a function that passes one on takes a `Type[A]`.

```swarm
annotation Column(name: String, width: Int)

for field in reflection.fields(User) do
  io.print(field.name, field.kind, field.docs)     # age Int How old they are.
  match reflection.note(field, Column) do          # Option[(String, Int)]
    Some((name, width)) -> io.print(name, width)
    None -> io.print("no column")
  end
end

user: Result[User, String] = reflection.build(User, {"name": Text("ada"), "age": Whole(36)})
```

- `reflection.shapes(Form)` has the shapes of a type with several, each with its fields.
  `name` and `docs` are about the type itself: `docs` is its `##` comment.
- `note` also takes a shape or a type. With one parameter it gives that value, and with several
  a tuple.
- `build` checks every field, as `json.read` does, with the names that the program uses.
- Only what a program looks at is kept, so types that nobody looks at cost nothing.

### Arguments

`args` reads the command line into a struct. The type of a field says what fits, and its
comment is the help.

```swarm
## Greets people.
struct Options do
  ## Who to greet.
  @args.Positional
  names: List[String]
  ## How often.
  @args.Short("t")
  @validations.Max(Fixed(5))
  times: Int = 1
  dry_run: Bool
end

options: Options = args.read(Options) |> args.or_exit
```

This takes `ada grace -t 2 --dry-run`, also as `--times=2`. See `examples/log_report`.

- `args.read` gives a `Result` with `Help(text)` or `Wrong(problem)`. `args.or_exit` prints that
  and ends the program, with 0 for help and 2 for a mistake. `args.parse(Options, words)` reads
  any list of words, for tests.
- A field needs a value, unless it has a default or is an `Option`, a `List` or a `Bool`. A `Bool`
  is a switch, and `--no-loud` turns it off. A `List` can be given several times. After `--`,
  everything goes by its place.
- It does no more than this on purpose: commands with options of their own are for a module
  that builds whole programs for the command line.

### Several commands

`clib` is for programs like `git add` and `git log`. Each command has a struct for its options:

```swarm
fn main() do
  clib.run("notes", "Keeps notes in a file.", [
    clib.command("add", Add, add),                     # fn add(options: Add) Result[Void, String]
    clib.simple("list", "Shows all notes.", list),     # fn list() Result[Void, String]
  ])
end
```

`notes --help` shows the commands, with the comments of the structs, and `notes add --help` what one
of them takes. The program ends with 0, with 1 after an `Err`, and with 2 if the words make no sense.

### JSON and YAML as a tree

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
- `examples/`: whole projects, each with tests
  - `users_api`: users in a database, over HTTP. The place to start
  - `reminders`: accounts, sessions and forms in a browser, and jobs that send something at its time, also after a restart
  - `links`: short links. A table for what is looked up all the time, and a server that saves clicks together
  - `chat`: rooms over WebSockets, with a server for each room and each guest, and what was said in a database
  - `uptime`: looks at web sites, with a supervisor for each, settings in YAML, and a status page
  - `log_report`: a tool for the command line that sums up logs, with a task for each file
- `programs/`: programs that try out the language and the runtime, and `programs/project` is one with packages
- `src/syntax/`: lexer and parser, compared with the parser of PL Studio in its tests
- `src/check/`: modules, types, and whether every case is covered.
- `src/bundle.rs`: `swarm build`
- `src/library/`: the library, with a file for each module
- `src/compile/`: one copy of a function for each set of types, last uses, machine code
- `src/rt/`: the runtime
- `src/lsp.rs`, `editors/`: help in editors, see `editors/README.md`
- `tests/`: whole programs and what they have to print
- `experiments/cranelift/`: the first try, kept for reference

## How it runs

- The scheduler is our own (`src/rt/actors.rs`). It shares the actors between all cores, or as many threads as `--threads=4` says. Every actor has its own stack and heap, and is interrupted after 20,000 calls and loop turns, so nobody can keep the others waiting. It may go on in another thread. All mailboxes share one lock, so actors that do nothing but send messages run on few threads, and others get more as soon as they have a few microseconds of work for each message (`bench/messages.swr`). `corosensei` only switches the stacks.
- Messages from one actor to another arrive in the order they were sent. Between different actors there is no order, unless one waits for the other.
- Values are counted, and freed or reused as soon as nobody needs them. There is no garbage collector. A message is copied to the heap of whoever gets it.

## A program as one file

`swarm build examples/users_api` writes `users_api`, a file of about 12 MB that needs neither swarm nor
the sources. `swarm build <program> <file>` gives it another name.

- It is swarm itself with the sources behind it, and compiles them when it starts, which takes about 0.1 s.
  So anybody who has the file can also read the sources.
- It runs on the same system and processor as the swarm that built it.
- All arguments are for the program. `SWARM_THREADS=2` limits its threads.
- Other files of a project, like settings, are not in it.

## What is missing

- A function of the library, like `sort` on a very long list, is not interrupted halfway, and keeps its thread for so long.
- `extern fn`: calling C.
- `http` serves without TLS, and does not keep its connections to other servers for the next request.

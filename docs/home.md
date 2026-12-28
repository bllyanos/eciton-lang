<section class="hero night"><div class="wide">
<div class="pitch">
<p class="pill">An experiment, and still changing</p>

# Actors that talk, crash and carry on

<ul>
<li>Static, strong types, and most of them are inferred</li>
<li>Messages are typed too, so no actor gets one it cannot handle</li>
<li>A crash ends one actor, and the rest carry on</li>
<li>From a single file to a cluster, with the same syntax</li>
</ul>

<div class="go">

[Read the book](guide/index.md)
[Install it](guide/start.md)

</div>
</div>

<div class="tries">
<input type="radio" name="try" id="try-1" checked>
<label for="try-1">Values</label>
<input type="radio" name="try" id="try-2">
<label for="try-2">Types</label>
<input type="radio" name="try" id="try-3">
<label for="try-3">Actors</label>
<input type="radio" name="try" id="try-4">
<label for="try-4">Crashes</label>

<div class="try">

```amerta
"To be, or not to be"
|> strings.lower
|> strings.replace(",", "")
|> strings.split(" ")
|> lists.group_by(word -> word)
|> maps.map_values(lists.length)
|> io.print
```

```output
{"to": 2, "be": 2, "or": 1, "not": 1}
```

</div>
<div class="try">

```amerta
#| actor Counter do
#|   on Add(n: Int), do: io.print(n)
#| end
#| 
#| fn main() do
#|   counter = spawn Counter()
age = 36
"Age: " + age             # error: cannot apply `+`

cast Add("2") on counter  # error: `n` in `Add` expects Int

cast Reset on counter     # error: does not accept Reset

name = lists.first(["Ada", "Bob"])
strings.upper(name)       # error: expects String
#| end
```

</div>
<div class="try">

```amerta
actor Counter do
  state count: Int = 0

  on Add(n: Int), do: next with (count: count + n)
  on Total Int, do: count
end

fn main() do
  counter = spawn Counter()
  cast Add(2) on counter
  cast Add(3) on counter
  io.print(call Total on counter)
end
```

```output
5
```

</div>
<div class="try">

```amerta
#| registry tills: Till
#| 
actor Till do
  state sum: Int = 0

  on Pay(n: Int) do
    if n < 0 do panic("negative amount") end
    next with (sum: sum + n)
  end
end

supervisor Shop do
  restart one
  child Till() as tills("main")
end
#| 
#| fn main() do
#|   spawn Shop()
#|   first = tills("main")
#|   monitor first
#|   cast Pay(-1) on first
#|   receive do
#|     Down(_, reason) -> io.print("till is down:", reason)
#|   end
#|   time.sleep(50)
#|   cast Pay(5) on tills("main")
#|   io.print("till is back")
#| end
```

```output
till is down: negative amount
till is back
```

</div>
</div>
</div></section>

<section class="amerta night"><div class="wide">
<div class="said">

## Go on, crash one

Every dot is an actor with its own memory, and they send each other messages. Click one: its
supervisor restarts it, and the others never notice.

<button type="button" id="crash">Crash one for me</button>
</div>
<canvas id="field" aria-hidden="true"></canvas>
</div></section>

<section class="why"><div class="wide">

## Why Amerta?

<div class="cells">
<div>

### Static typing

Every type is known at compile time, and a string is never converted to a number implicitly. There is no
`null`: a value that can be absent is an `Option`, and an operation that can fail returns a `Result`.

</div>
<div>

### Lightweight actors

An actor is small, and has its own heap. Scheduling is preemptive, on all cores, so a busy one
never holds up the rest.

</div>
<div class="night">

### Let it crash

A crash is isolated to one actor, and its [supervisor](guide/supervision.md) restarts it. So code
says what should happen, and not everything that could go wrong.

</div>
<div>

### Batteries included

Formatter, test runner, documentation generator, a web server, SQLite and background jobs are built in.
`amerta build` makes [a single executable](guide/production.md#building-an-executable) that runs without Amerta.

</div>
</div>
</div></section>

<section class="uses night"><div class="wide">

## Use Amerta for

<div class="use">
<div>

### Web services

Routing is pattern matching, and a request that crashes is a 500 for one client only. HTTP/2, TLS, cookies,
sessions and OpenAPI are there.

[Web servers](guide/web.md) [Web applications](guide/web-apps.md)

</div>
<div>

```amerta
struct User do
  name: String
end

fn route(request: Request) Response
fn route(Request(path: ["users", name], ..)), do: http.json(User(name:))
fn route(_), do: http.status(404)

fn main(), do: http.serve(8080, route)
```

</div>
</div>
<div class="use">
<div>

### Real-time applications

Chats, games, dashboards. Every WebSocket connection is an actor of its own, with its own state.

[WebSockets](guide/web.md#websockets) [A whole chat](examples/chat.md)

</div>
<div>

```amerta
actor Guest(socket: Address[WebSocket]) do
  state heard: Int = 0

  on Received(text: String) do
    cast Send("#{heard + 1}: #{text}") on socket
    next with (heard: heard + 1)
  end
end
```

</div>
</div>
<div class="use">
<div>

### Background jobs

Mails, invoices, reports. The job queue is persistent in SQLite, survives a restart, and retries what fails.

[Databases and background jobs](guide/storage.md) [Reminders](examples/reminders.md)

</div>
<div>

```amerta
#| struct Email do
#|   to: String
#| end
#| 
#| fn send(email: Email) Result[Void, String] do
#|   http.post_json("https://mail.example.com", email)?
#|   Ok()
#| end
#| 
supervisor App(work: Work) do
  restart one
  child jobs.Worker(work, 4)      # at most 4 jobs at once
end

fn start(db: Address[Database]) Result[Void, String] do
  emails: Queue[Email] = jobs.queue(db, "emails")?
  spawn App(jobs.work(emails, send))
  jobs.add(emails, Email(to: "ada@example.com"))?
  Ok()
end
```

</div>
</div>
<div class="use">
<div>

### Clusters

Nodes discover each other, and a distributed registry finds the same actor from all of them. When a node
fails, the others go on.

[Clustering](guide/cluster.md) [A chat on three nodes](examples/chat_cluster.md)

</div>
<div>

```amerta
#| actor Room(name: String) do
#|   on Say(text: String), do: io.print(name, text)
#| end
#| 
registry rooms: Room across nodes

fn say(room: String, text: String) do
  spawn Room(room) as rooms(room) unless taken
  cast Say(text) on rooms(room)      # wherever it runs
end
```

</div>
</div>
</div></section>

<section class="start"><div class="wide">

## Try it

<div class="shell">

```sh
amerta new --web shop
cd shop
amerta run --watch      # http://localhost:8080
```

</div>

<div class="go">

[Install Amerta](guide/start.md)
[See whole programs](examples/users_api.md)

</div>

Every code block on this page was compiled when the page was built, and its output is what the program printed.

</div></section>

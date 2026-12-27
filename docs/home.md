<section class="hero night"><div class="wide">
<div class="pitch">
<p class="pill">An experiment, and still changing</p>

# Servers that talk, crash and carry on

<ul>
<li>Static, strong types, and most of them need not be written</li>
<li>Messages have types too, so nobody gets one it does not know</li>
<li>A crash ends one actor, and the rest carry on</li>
<li>From one file to several machines, in the same words</li>
</ul>

<div class="go">

[Get started](guide/start.md)
[Learn by building](learn/index.md)

</div>
</div>

<div class="tries">
<input type="radio" name="try" id="try-1" checked>
<label for="try-1">Values</label>
<input type="radio" name="try" id="try-2">
<label for="try-2">Types</label>
<input type="radio" name="try" id="try-3">
<label for="try-3">Servers</label>
<input type="radio" name="try" id="try-4">
<label for="try-4">Crashes</label>

<div class="try">

```swarm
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

```swarm
#| server Counter do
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

```swarm
server Counter do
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

```swarm
#| registry tills: Till
#| 
server Till do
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

<section class="swarm night"><div class="wide">
<div class="said">

## Go on, crash one

Every dot is an actor with its own memory, and they send each other messages. Click one: its
supervisor starts it again, and the others never notice.

<button type="button" id="crash">Crash one for me</button>
</div>
<canvas id="field" aria-hidden="true"></canvas>
</div></section>

<section class="why"><div class="wide">

## Why swarm?

<div class="cells">
<div>

### Strict about types

Every type is known before the program runs, and a text never turns into a number by itself. There is no
`null`: what can be absent is an `Option`, and what can fail is a `Result`.

</div>
<div>

### Room for many

An actor is small, and has its own memory. They take turns by themselves on all cores, so a busy one
never holds up the rest.

</div>
<div class="night">

### Crashing is fine

Whoever crashes takes nobody along, and its [supervisor](guide/supervision.md) starts it again. So code
says what should happen, and not everything that could go wrong.

</div>
<div>

### Nothing to put together

Formatter, tests, documentation, a web server, SQLite and jobs are in the box. `swarm build` makes
[one file](guide/production.md#a-program-as-one-file) that runs without swarm.

</div>
</div>
</div></section>

<section class="uses night"><div class="wide">

## Use swarm for

<div class="use">
<div>

### Web services

A route is a pattern, and a request that crashes is a 500 for one person only. HTTP/2, TLS, cookies,
sessions and OpenAPI are there.

[Web servers](guide/web.md) [Web applications](guide/web-apps.md)

</div>
<div>

```swarm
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

### Things that happen live

Chats, games, dashboards. Every WebSocket is a server of its own, with its own state.

[WebSockets](guide/web.md#websockets) [A whole chat](examples/chat.md)

</div>
<div>

```swarm
server Guest(socket: Address[WebSocket]) do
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

### Work that must not get lost

Mails, invoices, reports. Jobs stand in SQLite, survive a restart, and are tried again when they fail.

[Databases and jobs](guide/storage.md) [Reminders](examples/reminders.md)

</div>
<div>

```swarm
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

### Several machines

Nodes find each other, and a name leads to the same actor on all of them. When a machine is gone, the
others go on.

[Several machines](guide/cluster.md) [A chat on three nodes](examples/chat_cluster.md)

</div>
<div>

```swarm
#| server Room(name: String) do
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
swarm new --web shop
cd shop
swarm run --watch      # http://localhost:8080
```

</div>

<div class="go">

[Install swarm](guide/start.md)
[See whole programs](examples/users_api.md)

</div>

Every piece of code on this page was compiled when the page was made, and what it prints is what came out.

</div></section>

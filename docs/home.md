<section class="sky"><canvas id="ants" aria-hidden="true"></canvas><div class="wide">

# A programming language for servers that stay up

Eciton is statically typed and compiled, with actors, supervisors and clustering built in. When a part of your
program crashes, that part is restarted, and everything else keeps running.

<p class="next"><a href="guide/index.html">Read the book</a> <a href="guide/start.html">Install 0.11</a> <a href="https://github.com/bllyanos/eciton-lang">GitHub</a></p>

<p class="count">Each ant is an actor. Together they move what is too big for one.</p>
</div></section>

<section class="word"><div class="wide">

**Eciton** /ˈɛsɪtɒn/ *noun.* Say *ESS-ih-ton*. A genus of army ants that build their nest out of themselves: they hold on to each other, and become a bridge where there is a gap. No ant is in command. Actors are like that too: each does its small part, and together they are the program.

</div></section>

<section><div class="wide">

## What it looks like

An *actor* is a small process with memory of its own. Others can only send it messages: `cast` sends one and goes on,
`call` waits for the answer. So there are no locks, and no data races.

```eciton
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

[Actors and message passing](guide/actors.md)

</div></section>

<section><div class="wide">

## Crashes are isolated, and repaired

A *supervisor* starts actors, and starts them again when they crash. Here a till crashes on a negative amount.
It gets a payment of -1, and then one of 5:

```eciton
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

The second payment went to a new till, with the same name and a clean state. No other actor was affected.

[Supervision and fault tolerance](guide/supervision.md)

</div></section>

<section class="app"><div class="wide">

## See it happen

Colony is a desktop app, written in Eciton. Each of its 64 ants is an actor. Here all of them are crushed at once. Their supervisor starts
every one again in about a millisecond, and they go back to work. The leaves that they have brought home are still there, as another actor keeps them.

</div>
<video src="media/colony.mp4" poster="media/colony.png" width="1280" height="800" muted loop playsinline controls preload="none" aria-label="The window of Colony. Ants carry pieces of leaves to their nest. Then all of them crash, and new ones come out of the nest."></video>
<div class="wide">

[The source of Colony](https://github.com/bllyanos/eciton-colony), and [the package for 3D graphics](https://github.com/bllyanos/eciton-graphics) that it uses

</div></section>

<section><div class="wide">

## Everything is typed, messages too

The compiler knows every type, and infers most of them. It rejects a message that an actor does not handle.
There is no `null`: a value that can be absent is an `Option`, and an operation that can fail returns a `Result`.

```eciton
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

[The type system](guide/types.md)

</div></section>

<section><div class="wide">

## From one machine to a cluster

Nodes discover each other, and a registry `across nodes` finds an actor by its name on any of them. The code that
sends the message stays the same.

```eciton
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

[Clustering](guide/cluster.md), and [a chat on three nodes](examples/chat_cluster.md) as a whole program

</div></section>

<section><div class="wide">

## What is included

All of this comes with `eciton`, which is a single file. Nothing else has to be installed.

| | |
|---|---|
| Web | [HTTP/1.1 and HTTP/2](guide/web.md), [TLS](guide/web.md#https), [WebSockets](guide/web.md#websockets), [templates](guide/web.md#html-templates), [sessions](guide/web-apps.md) |
| Data | [SQLite](guide/storage.md#sql), [a key-value store](guide/storage.md#key-value-store), [persistent jobs](guide/storage.md#jobs), [JSON, YAML, CSV](guide/data.md) |
| Production | [a single executable](guide/production.md#building-an-executable), [logs](guide/production.md#logs), [metrics and traces](guide/production.md#observability), [rolling upgrades](guide/cluster.md#rolling-upgrades) |
| Tools | [formatter, tests, documentation, language server](guide/tools.md), [packages](guide/packages.md) |

</div></section>

<section><div class="wide">

## Getting started

**Eciton is experimental.** The language still changes with every version. It runs on Linux, on x86-64 and ARM64.

This creates a web server, and restarts it whenever you save a file:

```sh
eciton new --web shop
cd shop
eciton run --watch      # http://localhost:8080
```

<p class="next"><a href="guide/start.html">Install it</a> <a href="guide/index.html">Read the book</a> <a href="examples/users_api.html">Look at a whole program</a></p>

</div></section>

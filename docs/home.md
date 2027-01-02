<section class="hero"><div class="lead">

# A programming language for servers that stay up

<div>

Eciton is statically typed and compiled, with actors, supervisors and clustering built in. When a part of your
program crashes, that part is restarted, and everything else keeps running.

<p class="next"><a href="guide/index.html">Read the book</a> <a href="guide/start.html">Install 0.13</a> <a href="https://github.com/bllyanos/eciton-lang">GitHub</a></p>
</div>
</div>
<div class="stage" data-shape="word" aria-hidden="true"><noscript><style>.hero .stage { position: static; } .try, .shows { display: none; }</style><pre class="still">
       ..................,,,.,,,,...     .....,,,,,,,,.................     ....
..................,,,,,,,,,,,,,.............,,,,,..,,,,,,,,,,,,,,,.... .........
..............,,,,,,,,::::,,,,......,,,,,,,,,,..,,,,,,::::::::,,,............,,,
,,,,,...+++***##%;::=#@%%%#*:,,;###,;####***+++,,;*#%%@@%=:::*##+,,,,##*,,,,,,,.
,,,....,+**::::::::*##+,,:#%%::~%%%:::,,*++~,,,,+##*:::=%%#,,~###%*::#%%::,,,...
.......~********,.;***,,,,:::::+%%*,,,..+++:.,,,*##;,,,,+**=,:#%%%%%*+%#~,,.....
......,+**~::::, .~++*,,,,===::=**=.....+**~,,,,+++~....~+*+,,#%%;=###**+.......
......,++=~:::::,.,+**=;~+**=..=++~,,,,,***=,....~~~;::~++*:,:*##:,,~++++,,,,,,,
......:~~;;;~~~~....;=+++=~,...=++~,,,,,+==;.    .,;~=++=;,,,,;==;,,,,~=+;,,::,,
...     ...................,,,,,,,,,,,,,...........,,,,,,,,,,,,,,,:::::::::::,,,
.......................,,,,,,,,:::,,,,........,,,,,,,,,,,,,,,,::::::::::::::,,..
..................,,,,,,,,:::::::,,,.....,,,,,,,,,,,,,,,,,,,:::::::;;;::::,,....
.,,,,,,,......,,,,,,,,:::::::::,,,....,,,,,,,,,,,,,,,,,,,,:::::::;;::::,,,......
,,,,,,.....,,,,,,,::::::::::,,,,...,,,,,,,,,,,,....,,,,,,,:::::::::,,,..........
,,.......,,,,,,:::::::::,,,,,...,,,,,,,,,,,.......,,,,,,:::::::,,,,.............
</pre></noscript></div>
<p class="note"><span><b>Eciton</b> /ˈɛsɪtɒn/, a genus of army ants that build their nest out of themselves.</span> <span class="try">Click the water.</span></p>
</section>

<section><div class="pair"><div class="says">

## Actors share nothing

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

</div><div class="shows"><div class="stage" data-shape="count" role="img" aria-label="The count is 5"></div>
<div class="adds"><button type="button" data-add="1">cast Add(1)</button><button type="button" data-add="10">cast Add(10)</button></div>
</div></div></section>

<section><div class="pair turned"><div class="says">

## A crash stays where it is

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

</div><div class="shows"><div class="stage" data-shape="tree">
<span class="boss" style="left: 50%; top: 20%">Shop</span>
<button type="button" data-till="1" style="left: 17%; top: 76%">Till 1<small>life 1</small></button>
<button type="button" data-till="2" style="left: 50%; top: 76%">Till 2<small>life 1</small></button>
<button type="button" data-till="3" style="left: 83%; top: 76%">Till 3<small>life 1</small></button>
</div>
<p class="hint">Click a till to crash it. Shop starts a new one.</p>
</div></div></section>

<section class="errors"><div class="wide"><div class="head">

## Everything is typed, messages too

<div>

The compiler knows every type, and infers most of them. It rejects a message that an actor does not handle.
There is no `null`: a value that can be absent is an `Option`, and an operation that can fail returns a `Result`.

[The type system](guide/types.md)

</div>
</div>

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

</div></section>

<section><div class="pair"><div class="says">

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

</div><div class="shows"><div class="stage wide" data-shape="cluster">
<button type="button" data-node="0" aria-pressed="false" style="left: 50%; top: 23%">Node 1<small>lobby, garden</small></button>
<button type="button" data-node="1" aria-pressed="false" style="left: 20%; top: 76%">Node 2<small>kitchen, library</small></button>
<button type="button" data-node="2" aria-pressed="false" style="left: 80%; top: 76%">Node 3<small>attic, cellar</small></button>
</div>
<p class="hint">Click a node to switch it off. Its rooms open again on the others, with the next message.</p>
</div></div></section>

<section class="all"><div class="wide">

## One file has all of it

All of this comes with `eciton`, which is a single file. Nothing else has to be installed.

| | |
|---|---|
| Web | [HTTP/1.1 and HTTP/2](guide/web.md), [TLS](guide/web.md#https), [WebSockets](guide/web.md#websockets), [templates](guide/web.md#html-templates), [sessions](guide/web-apps.md) |
| Data | [SQLite](guide/storage.md#sql), [a key-value store](guide/storage.md#key-value-store), [persistent jobs](guide/storage.md#jobs), [JSON, YAML, CSV](guide/data.md) |
| Production | [a single executable](guide/production.md#building-an-executable), [logs](guide/production.md#logs), [metrics and traces](guide/production.md#observability), [rolling upgrades](guide/cluster.md#rolling-upgrades) |
| Tools | [formatter, tests, documentation, language server](guide/tools.md), [packages](guide/packages.md) |

</div></section>

<section class="begin"><div class="pair turned"><div class="says">

## Start here

**Eciton is experimental.** The language still changes with every version. It runs on Linux, on x86-64 and ARM64.

This creates a web server on `http://localhost:8080`, and restarts it whenever you save a file:

```sh
eciton new --web shop
cd shop
eciton run --watch
```

<p class="next"><a href="guide/start.html">Install it</a> <a href="guide/index.html">Read the book</a> <a href="examples/users_api.html">Look at a whole program</a></p>

</div><div class="shows"><div class="stage" data-shape="mark" aria-hidden="true"></div></div></div></section>

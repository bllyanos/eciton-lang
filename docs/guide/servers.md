# Servers and messages

Two people click on the last ticket in the same moment. Who gets it? Somewhere there has to be one who decides, and does one
thing after the other. In swarm that is a server. ([The whole story](../learn/one-seat.md) of the ticket is a page of its own.)

Nothing in swarm changes, but for the state of a server. A server is an actor: it runs by itself, has
its own memory, and does one thing after the other. The only way to it is a message.

```swarm
server Counter do
  state count: Int = 0

  on Add(n: Int), do: next with (count: count + n)
  on Total Int, do: count
end

fn main() do
  counter = spawn Counter()
  cast Add(2) on counter
  io.print(call Total on counter)      # => 2
end
```

- `spawn` starts it and gives its address, an `Address[Counter]`.
- A server says what it does `on` a message, and with a type, what it replies.
- Whoever sends it picks: `cast` moves on, and `call` waits for the reply.

The compiler knows what every server accepts, so a message that nobody handles does not compile:

```swarm
#| server Counter do
#|   state count: Int = 0
#|   on Total Int, do: count
#| end
#| fn main() do
#|   counter = spawn Counter()
cast Reset on counter      # error: Counter does not accept Reset
#| end
```

## Changing the state

A handler ends by saying how the state changes, together with its reply:

```swarm
server Stock(name: String) do
  state left: Int = 10

  on Take(n: Int) Result[Int, String] do
    if n > left do
      return Err("only #{left} of #{name}")
    end
    reply Ok(n) with (left: left - n)
  end

  on Refill(n: Int), do: next with (left: left + n)
end

fn main() do
  tea = spawn Stock("tea")
  io.print(call Take(8) on tea, call Take(5) on tea)      # => Ok(8) Err("only 2 of tea")
end
```

- `reply value with (...)` is for a message with a reply, and `next with (...)` for one without.
- What is not named stays as it is. If nothing changes, a value alone is the reply.
- Everything is worked out with the old state before any of it changes, so
  `next with (a: b, b: a)` swaps the two. If a `?` leaves in there, nothing has changed.
- `(count:)` is short for `(count: count)`, where a parameter or a variable has that name.

## When it starts

`on Start` runs once, before the first message. There a server plans what it does by itself, tells others
that it is there, or loads what takes a while:

```swarm
server Clock do
  state ticks: Int = 0

  on Start, do: cast Tick on self after 10

  on Tick do
    cast Tick on self after 10
    next with (ticks: ticks + 1)
  end

  on Ticks Int, do: ticks
end

fn main() do
  clock = spawn Clock()
  time.sleep(100)
  io.print(call Ticks on clock > 0)      # => true
end
```

Nobody sends `Start`, and `spawn` does not wait for it. A server that a supervisor starts again runs it again.

## Time

```swarm
#| server Counter do
#|   state count: Int = 0
#|   on Add(n: Int), do: next with (count: count + n)
#|   on Total Int, do: count
#| end
#| fn main() do
#|   counter = spawn Counter()
call Total on counter within 500      # waits for at most 500 milliseconds
cast Add(3) on counter after 1_000    # sends it in a second
#| end
```

A `call` waits for 5 seconds if nothing else is said. If no reply comes, whoever asked crashes.

What follows a message is about its reply: `call Total on counter + 1` adds to it, and in
`call ReadLine on file?` the `?` looks at the line.

In a chain the address comes from `|>`, so there is no `on`. `cast` gives it back for the next step:

```swarm
#| server Counter do
#|   state count: Int = 0
#|   on Add(n: Int), do: next with (count: count + n)
#|   on Total Int, do: count
#| end
#| fn main() do
#|   counter = spawn Counter()
counter
  |> cast Add(2)
  |> cast Add(3)
  |> call Total within 500
  |> io.print                         # => 5
#| end
```

## Replies that take long

While a server works, everybody else waits. `delegate` lets a process of its own work out the reply
and give it to whoever waits, while the server takes the next message:

```swarm
fn build_report(id: Int) String do
  time.sleep(20)
  "report #{id}"
end

server Reports do
  state started: Int = 0

  on Report(id: Int) String, do: delegate build_report(id) with (started: started + 1)
  on Started Int, do: started
end

fn main() do
  reports = spawn Reports()
  io.print(call Report(7) on reports, call Started on reports)      # => report 7 1
end
```

If that process crashes, whoever waits hears it, and the server goes on.

## Replies that wait for something

Sometimes a server cannot reply yet, as something else has to happen first. Here three rooms are lent
to many guests, and whoever comes when all are taken waits in a row. `from caller` names whoever waits
for the reply. The server keeps that in its state, and `actors.reply` replies later:

```swarm
server Hotel(rooms: List[Int]) do
  state free: List[Int] = rooms
  state waiting: List[Caller[Int]] = []

  on Take Int from caller do
    match free do
      [room | rest] -> reply room with (free: rest)
      [] -> next with (waiting: waiting + [caller])      # no reply yet
    end
  end

  on Give(room: Int) do
    match hand_over(room, waiting) do
      Some(rest) -> next with (waiting: rest)
      None -> next with (waiting: [], free: free + [room])
    end
  end
end

# To the first who still waits. Somebody whose time was over gets nothing, so the next one does.
fn hand_over(room: Int, waiting: List[Caller[Int]]) Option[List[Caller[Int]]]
fn hand_over(_, []), do: None
fn hand_over(room, [first | rest]), do: if actors.reply(first, room) do Some(rest) else hand_over(room, rest) end

fn stay(hotel: Address[Hotel], guest: String) String do
  room = call Take on hotel
  time.sleep(5)
  cast Give(room) on hotel
  "#{guest} slept"
end

fn main() do
  hotel = spawn Hotel([101, 102, 103])
  guests = ["ada", "bob", "eve", "joe", "kim"]
  io.print(tasks.map(guests, g -> stay(hotel, g)))
  # => Ok(["ada slept", "bob slept", "eve slept", "joe slept", "kim slept"])
end
```

A guest notices nothing of all this: it is a plain `call Take on hotel`. If the hotel crashes, everybody
in the row hears that at once.

Use `delegate` when the work itself takes long, and `from` when the reply depends on somebody else. The
[reference](../reference/actors.md#replying-later) has all the rules.

## Finding a server by its name

A `registry` gives servers names, so nobody has to hand their addresses around:

```swarm
registry rooms: Room

server Room do
  state said: List[String] = []

  on Say(text: String), do: next with (said: said + [text])
  on Said List[String], do: said
end

fn main() do
  spawn Room() as rooms("lobby")
  cast Say("hello") on rooms("lobby")
  io.print(call Said on rooms("lobby"))      # => ["hello"]
end
```

`spawn Room() as rooms("lobby") unless taken` does nothing if there is a lobby already. The names can also be the same
on [several machines](cluster.md).

An actor knows its own address as `self`, and `rooms("lobby").name` gives the name back.

## When a server is the right thing

- **For what changes, and has one owner**: a room, a shopping cart, a connection.
- **To put things in order**: whoever asks two servers at once gets two answers in any order, and one
  server does everything one after the other.
- **Not for calculating.** A function is enough, and a [task](tasks.md) if it should run on the side.
- **Not for what everybody reads all the time.** That is what [tables](tasks.md#tables) are for.

[Do you need a server?](../learn/need-a-server.md) shows five programs where the answer was no, and what they became.

# Actors

An actor runs by itself, with a memory of its own. Actors share nothing: what goes from one to another
is copied, which no program can tell, because nothing ever changes. `main` is an actor too, and the
program ends with it.

## Servers

```swarm
server Counter(first: Int) do
  state count: Int = first

  on Add(n: Int) do
    next with (count: count + n)
  end

  on Total Int, do: count
end

fn main() do
  counter = spawn Counter(10)
  cast Add(1) on counter
  io.print(call Total on counter)      # => 11
end
```

- What stands in the parentheses after the name is given when it starts, and every handler can use it.
- Every `state` has a first value, which can use these.
- `on Start` runs once in the new actor, before its first message, and [again after a restart](#starting-and-stopping).
- `on Name(values) Reply` handles a message. Without a type there is no reply.
- Messages are handled one after the other, in the order they come.
- A handler can have versions, like a function. The same name with another number of values is another
  message.
- A message can leave types open: `on First[A](of: List[A]) Option[A]`. Whoever sends it settles them.

## How a handler ends

| End | What it does |
| --- | --- |
| a value | is the reply, and nothing changes |
| `return value` | the same, from anywhere in the handler |
| `reply value with (count: 1)` | replies and changes the state |
| `next with (count: 1)` | changes the state, for a message without a reply |
| `delegate work(n)` | lets a process of its own work out the reply, while the server goes on |
| `delegate work(n) with (count: 1)` | the same, and changes the state at once |
| `next` | replies later, in a handler with [`from`](#replying-later) |
| `stop` | ends the server |

The reply and all changes are worked out with the old state, and only then does it change. A crash or a
`?` in there changes nothing. What is not named stays as it is.

They only stand in the handler itself: not in another function, not in a function without a name, and
not after `defer`. A reply with a struct that changes needs parentheses:
`reply (user with (age: 3)) with (count: 1)`.

## Replying later

`from caller`, after the reply, names whoever waits for it. The handler can keep that and end with
`next`, and `actors.reply` replies when the time has come:

```swarm
server Door do
  state waiting: List[Caller[String]] = []

  on Enter String from caller, do: next with (waiting: waiting + [caller])

  on Open(word: String) do
    for who in waiting do
      actors.reply(who, word)
    end
    next with (waiting: [])
  end
end

fn main() do
  door = spawn Door()
  guest = tasks.async(() -> call Enter on door)
  cast Open("come in") on door after 20
  io.print(tasks.await(guest))      # => Ok("come in")
end
```

- The name is free: `from borrower` is as good. The word `from` only means this here, and is a name like
  any other elsewhere.
- For a reply of type `Item` it is a `Caller[Item]`. For a message without a reply it is a
  `Caller[Void]`, and `actors.reply(caller)` takes no value.
- A handler with `from` ends in one of two ways. A value and `reply` reply at once, as always. `next`,
  with or without changes, leaves the reply for later. So does the end of a handler whose message has no
  reply.
- `actors.reply` gives `true` if somebody still waited. It is `false` after another reply, when the time
  of the `call` was over, when whoever waited is gone, and after a `cast`. The first reply counts.
- `actors.address(caller)` is the address of whoever waits, to `monitor` it.
- A `Caller` is a value: it can go to another actor, which then replies.
- Nobody waits in vain. If the server ends, or nobody has the `Caller` any more, whoever waits hears it
  at once, as with every `call` that fails.
- A `call` still gives up after 5 seconds. For a longer wait, whoever asks says so: `within 60_000`.
- It does not go with `delegate`, which hands over whoever waits, and not with a message that leaves
  types open.

With several versions, `from` stands in the line with the types:

```swarm
#| server Prices do
on Price(id: Int) Float from caller
on Price(0), do: 0.0
on Price(id) do
  spawn look_up(id, caller)
  next
end
#| end
#| fn look_up(id: Int, caller: Caller[Float]) do
#|   actors.reply(caller, id * 1.5)
#| end
#| fn main() do
#|   prices = spawn Prices()
#|   io.print(call Price(0) on prices, call Price(2) on prices)      # => 0.0 3.0
#| end
```

## Sending

| Form | Short | What it does |
| --- | --- | --- |
| `cast Add(1) on counter` | `counter ! Add(1)` | sends, and goes on |
| `cast Add(1) on counter after 500` | `counter ! Add(1) after 500` | sends it later |
| `call Total on counter` | `counter !? Total()` | waits for the reply |
| `call Total on counter within 500` | `counter !? Total() within 500` | for at most so many milliseconds |

- A message that carries nothing is only its name.
- Any message can be sent both ways. After a `cast`, a reply goes to nobody. A `call` to a message
  without a reply waits until it was handled.
- A `call` waits for 5 seconds. If no reply comes, whoever asked crashes, and so does one whose server
  crashed in the meantime. `within time.infinity` waits as long as it takes.
- Messages from one actor to another arrive in the order they were sent. Between different senders there
  is no order.
- A mailbox holds 16 messages, and 1,024 if they are calls. Whoever sends to a full one waits. What a server sends to itself always
  fits, as it could never make room meanwhile.
- A message to an actor that is gone disappears.
- A message is no value: it is written where it is sent. `actors.cast` and `actors.call` do the same as
  functions.

## Addresses

An `Address[Counter]` leads to a `Counter`, and only takes what that accepts. `self` is the address of
the actor itself. A plain `Address` can be anybody's: it can be compared and monitored, and `actors.as`
finds out what it is.

## Starting and stopping

- `spawn Counter(1)` starts a server and gives its address. `spawn work()` starts a function.
- `on Start` of a server takes nothing and replies nothing. It can do what other handlers can, like
  `next with (...)` or `cast Tick on self after 500`. `spawn` does not wait for it, and messages that come
  meanwhile wait until it is done. A crash in there is a crash of the server. Nobody can send `Start`, and no
  protocol lists it.
- `spawn Counter(1) as counters("main")` gives it a name. Taking one that is in use is a crash.
- `spawn Counter(1) under supervisor` hands it to a supervisor.
- `stop` ends an actor in good order. A crash ends it too: with `panic`, or with a mistake like an index
  that is not there. A crash cannot be caught.
- A crash in an actor that nobody looks after ends the program with the code 1.

## Registries

```swarm
registry rooms: Room

server Room do
  on Name String, do: self.name
end

fn main() do
  spawn Room() as rooms("lobby")
  io.print(call Name on rooms("lobby"), rooms("lobby") == rooms("lobby"))      # => lobby true
end
```

A registry is a function from names to addresses, for one kind of server or one protocol. Its names are
texts, so a program can build them. An address made by name leads to whoever has the name when a message
is sent, so it survives a restart. `actors.registered(rooms)` lists all of them.

`spawn Room() as rooms("lobby") unless taken` only starts an actor if the name is free, and gives the address of
whoever has it. Arguments are worked out either way.

`registry rooms: Room across nodes` has the same names on all nodes [of a cluster](../guide/cluster.md). Without a
cluster it is like any other.

All files of a project know a registry, without an import. Those of a package stay inside of it, so its names
never get in the way of yours.

## Supervisors

```swarm
#| server Worker(id: Int) do
#|   on Id Int, do: id
#| end
#| registry workers: Worker
supervisor Team(size: Int) do
  restart one
  limit 3 per 5000
  child Worker(1) as workers("one")
  child Worker(size) as workers("two") on_crash
end
```

- The children start in the order they are listed, and stop in reverse.
- `restart` says who starts again after an end: only that `one`, `all`, or the `rest`: that one and those
  after it.
- `limit` says how many restarts are too many, in how many milliseconds. Then the supervisor gives up,
  which is a crash of its own. It is 3 in 5 seconds if nothing is said.
- After a child, `always` starts it again however it ended, `on_crash` only after a crash, and `never`
  not at all. `always` is what counts if nothing is said.
- An actor that starts again has its first state, and runs `on Start` again. The message that crashed it is gone, and the others
  still wait.
- A child can be a supervisor.

## Monitors and links

- `monitor address` asks for news. When that actor ends, a `Down(who, reason)` comes.
- A server that monitors has to have `on Down(who, reason)`, without types.
- A function hears of it with `receive`:

```swarm
#| fn work() do
#|   time.sleep(5)
#| end
worker = spawn work()
monitor worker
receive do
  Down(_, _) -> io.print("it is done")      # => it is done
  after 1000 -> io.print("it still works")
end
```

- `link address` ties two actors together: if one crashes, so does the other.

## Protocols

```swarm
protocol Named do
  on Name String
end
```

- Every server that accepts all of these messages keeps the protocol, without saying so. Its address goes
  wherever an `Address[Named]` is wanted.
- Through that, only the messages of the protocol can be sent.
- A protocol starts nothing, and is no type of a value.

## When nothing goes on

If every actor waits for another one, the program ends and says who waits for whom. A service keeps
`main` asleep with `time.sleep(time.infinity)`.

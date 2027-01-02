# Actors

An actor runs concurrently with all others and has its own heap. Actors share no memory: a message is
copied, which is not observable, because all values are immutable. `main` is an actor too, and the
program ends with it. So is a function started with `spawn work()`: an actor without state or messages.

## Declaring an actor

```eciton
actor Counter(first: Int) do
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

- The parameters after the name are passed to `spawn`, and are in scope in every handler.
- Every `state` variable has an initial value, which can use the parameters.
- `on Start` runs once in the new actor, before its first message, and [again after a restart](#lifecycle).
- `on Name(parameters) Reply` declares a message and its handler. Without a reply type there is no reply.
- Messages are handled sequentially, in the order in which they arrive.
- A handler can have several clauses, like a function. The same name with a different arity is a
  different message.
- A message can be generic: `on First[A](of: List[A]) Option[A]`. The type parameters are inferred at the
  call site.

## Handler results

| Result | Effect |
| --- | --- |
| a value | is the reply, and the state stays the same |
| `return value` | the same, from anywhere in the handler |
| `reply value with (count: 1)` | replies and updates the state |
| `next with (count: 1)` | updates the state, for a message without a reply |
| `delegate work(n)` | spawns another actor that computes the reply, while this one goes on |
| `delegate work(n) with (count: 1)` | the same, and updates the state at once |
| `next` | defers the reply, in a handler with [`from`](#deferred-replies) |
| `stop` | ends the actor |

The reply and all new values are evaluated with the old state, and only then is the state updated. A crash
or a `?` during that leaves the state unchanged, and so does a variable that is not listed.

These forms are only allowed in the body of the handler: not in another function, not in an anonymous
function, and not after `defer`. A reply that is itself an update with `with` needs parentheses:
`reply (user with (age: 3)) with (count: 1)`.

## Deferred replies

`from caller`, after the reply type, binds the caller. The handler can store it and end with `next`, and
`actors.reply` sends the reply later:

```eciton
actor Door do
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

- The variable can have any name: `from borrower` is as good. `from` is a contextual keyword, and an ordinary
  identifier elsewhere.
- For a reply of type `Item` its type is `Caller[Item]`. For a message without a reply it is
  `Caller[Void]`, and `actors.reply(caller)` takes no value.
- A handler with `from` ends in one of two ways. A value and `reply` reply at once, as always. `next`,
  with or without new state, defers the reply. So does reaching the end of a handler whose message has no
  reply.
- `actors.reply` returns `true` if the caller was still waiting. It returns `false` after another reply,
  after the timeout of the `call`, when the caller is gone, and after a `cast`. Only the first reply counts.
- `actors.address(caller)` is the address of the caller, to `monitor` it.
- A `Caller` is a value: it can be sent to another actor, which then replies.
- If the actor ends, or the last reference to the `Caller` is dropped, the `call` fails at once, like every
  `call` that fails.
- The timeout of a `call` is still 5 seconds. For a longer one, the caller says so: `within 60_000`.
- It cannot be combined with `delegate`, which hands over the caller, nor with a generic message.

With several clauses, `from` belongs to the signature:

```eciton
#| actor Prices do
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

## Sending messages

| Form | Operator | What it does |
| --- | --- | --- |
| `cast Add(1) on counter` | `counter ! Add(1)` | sends asynchronously, without waiting |
| `cast Add(1) on counter after 500` | `counter ! Add(1) after 500` | sends it after a delay in milliseconds |
| `call Total on counter` | `counter !? Total()` | sends, and blocks until the reply comes |
| `call Total on counter within 500` | `counter !? Total() within 500` | the same, with a timeout in milliseconds |

- A message without arguments needs no parentheses.
- Any message can be sent both ways. After a `cast`, the reply is discarded. A `call` to a message
  without a reply returns when it was handled.
- The default timeout of a `call` is 5 seconds. If no reply comes in time, or the actor crashes in the
  meantime, the caller crashes. `within time.infinity` disables the timeout.
- Messages from one actor to another arrive in the order they were sent. Between different senders the
  order is not defined.
- A mailbox is bounded: it holds 16 messages, and 1,024 if they are calls. Sending to a full mailbox blocks the
  sender (backpressure). What an actor sends to itself always fits, as it could never make room meanwhile.
- A message to an actor that has ended is dropped.
- A message is not a first-class value: it is only written where it is sent. `actors.cast` and `actors.call`
  do the same as functions.

## Addresses

An `Address[Counter]` refers to a `Counter`, and only accepts its messages. `self` is the address of
the current actor. A plain `Address` is untyped: it can be compared and monitored, and `actors.as`
converts it to a typed one at runtime.

## Lifecycle

- `spawn Counter(1)` starts an actor and returns its address. `spawn work()` runs a function in an actor of its own.
- `on Start` of an actor has no parameters and no reply. It can do what other handlers can, like
  `next with (...)` or `cast Tick on self after 500`. `spawn` does not wait for it, and messages that arrive
  meanwhile stay in the mailbox until it is done. A crash in it is a crash of the actor. `Start` cannot be
  sent, and cannot be part of a protocol.
- `spawn Counter(1) as counters("main")` registers it under a name. Registering a name that is taken is a crash.
- `spawn Counter(1) under supervisor` starts it as a child of a supervisor.
- `stop` ends an actor normally. A crash ends it too: with `panic`, or with a runtime error like an index
  out of bounds. A crash cannot be caught.
- A crash in `main`, or in a function that was started with `spawn`, ends the program with exit code 1. The crash
  of an actor without a supervisor is logged, and the program goes on.

## Registries

```eciton
registry rooms: Room

actor Room do
  on Name String, do: self.name
end

fn main() do
  spawn Room() as rooms("lobby")
  io.print(call Name on rooms("lobby"), rooms("lobby") == rooms("lobby"))      # => lobby true
end
```

A registry is a function from names to addresses, for one kind of actor or one protocol. Its names are
strings, so they can be computed at runtime. An address from a registry is resolved when a message is sent, so
it survives a restart. `actors.registered(rooms)` lists all names.

`spawn Room() as rooms("lobby") unless taken` only starts an actor if the name is free, and returns the address of
the actor that has it. The arguments are evaluated either way.

`registry rooms: Room across nodes` is distributed: it has the same names on all nodes [of a cluster](../guide/cluster.md).
Without a cluster it is like any other.

A registry is visible in all files of its project, without an import. One of a package is private to the package,
so its names never clash with yours.

## Supervisors

```eciton
#| actor Worker(id: Int) do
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

- The children start in the order in which they are listed, and stop in reverse order.
- `restart` is the restart strategy, which decides what restarts when a child ends: `one` is only that child,
  `all` is every child, and `rest` is that child and those after it.
- `limit` is the restart limit: the number of restarts that are allowed within so many milliseconds. Beyond it
  the supervisor crashes itself. The default is 3 in 5 seconds.
- A child can have a restart policy: `always` restarts it however it ended, `on_crash` only after a crash, and
  `never` not at all. The default is `always`.
- A restarted actor has its initial state, and runs `on Start` again. The message that crashed it is gone, and so is
  everything that it has sent to itself, also with `after`. The messages of others stay in the mailbox.
- The log says which actor crashed, with its key in a registry, in which handler, and the call chain. It never has the values of the message.
- A child can be a supervisor, which makes a supervision tree.

## Monitors and links

- `monitor address` watches an actor. When it ends, the monitoring actor gets a `Down(who, reason)`.
  If it has ended already, or nobody has that name in a registry, the `Down` comes at once.
- An actor that uses `monitor` must have a handler `on Down(who, reason)`, without types.
- A function gets it with `receive`:

```eciton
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

- `link address` links two actors in both directions: if one crashes, so does the other.

## Protocols

```eciton
protocol Named do
  on Name String
end
```

- Protocols are structural: every actor that accepts all of these messages conforms, without declaring it. Its
  address can be used wherever an `Address[Named]` is expected.
- Through such an address, only the messages of the protocol can be sent.
- A protocol cannot be spawned, and is not the type of a value.

## Deadlocks

If every actor waits for another one, the program ends and reports who waits for whom. A service keeps
`main` asleep with `time.sleep(time.infinity)`, after a `link` to its topmost supervisor. So the program ends with exit code 1
if that one gives up, and does not go on without its actors.

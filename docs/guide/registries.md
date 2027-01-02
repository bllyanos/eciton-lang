# Registries

To send a message, you need an address. In small programs `main` starts all actors, and passes their addresses around. In a chat with a thousand rooms that does not work any more. A guest does not want to
know *an address*. They want to go into *the lobby*.

## Registering by key

A `registry` maps keys to the addresses of actors, so that you can find one by name:

```eciton rooms.etn "Rooms with a name"
registry rooms: Room

actor Room do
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

`registry rooms: Room` defines a registry for actors of the type `Room`, like a phone book in which only rooms can stand. `spawn ... as rooms("lobby")` starts one and registers it, and `rooms("lobby")` looks it up from
anywhere in the program. As the registry is typed, the compiler still checks every message.

When an actor ends, it is unregistered, and its name is free again. When a supervisor restarts it, the name refers to the new one. That is why names are better than addresses for everything that lives long: an address
is one actor, and a name is *whoever does this job right now*.

## Unique names

The first guest who comes to a room should open it, and the second should find it open. What if both come at the same moment?

```eciton
#| registry rooms: Room
#| actor Room do
#|   state said: List[String] = []
#|   on Say(text: String), do: next with (said: said + [text])
#|   on Said List[String], do: said
#| end
fn say(room: String, text: String) do
  spawn Room() as rooms(room) unless taken
  cast Say(text) on rooms(room)
end

fn main() do
  say("lobby", "hello")
  say("lobby", "anybody here?")
  io.print(call Said on rooms("lobby"))      # => ["hello", "anybody here?"]
end
```

`unless taken` starts a room only if the name is free. The lookup and the registration are one atomic step, so there is no race condition, and there are never two lobbies. This one line is a pattern that you will use often: *start it if it is not
there, then talk to it*.

## Actors that stop by themselves

Some actors are only there while somebody needs them, and `stop` after a while. `unless taken` starts a new one, but between the `spawn` and the `call` the old one can still stop. Then the `call` crashes with `Seat stopped before it
answered`, or with `nobody is registered as seats("7")`. A `cast` at that moment is lost, and nobody hears of it.

If that matters, use a `call`, and try again when it fails. In a [task](tasks.md), the crash becomes an `Err`:

```eciton
import tasks

registry seats: Seat

actor Seat(number: Int) do
  on Start, do: cast Leave on self after 10_000
  on Number() Int, do: number
  on Leave, do: stop
end

fn ask(number: Int, tries: Int) Result[Int, String] do
  answer = tasks.await(tasks.async(() -> do
    spawn Seat(number) as seats("#{number}") unless taken
    call Number on seats("#{number}")
  end))
  match answer do
    Err(_) when tries > 1 -> ask(number, tries - 1)
    _ -> answer
  end
end

fn main() do
  io.print(ask(7, 3))      # => Ok(7)
end
```

The first try may have arrived, for example if only the reply was late. So this is for messages that may be processed twice. And if memory is not short, let the actor stay: an idle one needs a few kilobytes, and has no such moment.

## Names and addresses

An actor knows its own address as `self`, and `rooms("lobby").name` gives the name back. The names can even be the same on [several machines](cluster.md).

## Do I need an actor at all?

Now that you have actors, everything looks like one. Before you write the next, think about this:

- **Yes, for mutable state with one owner**: a room, a shopping cart, a connection.
- **Yes, to serialize access.** Two concurrent requests are processed one after the other.
- **Not for computation.** A function does that, and a [task](tasks.md) if it should run concurrently. An actor would only become a bottleneck.
- **Not for data that many actors read all the time.** That is what [tables](tasks.md#tables) are for.

There is a whole page about [actors that should not be there](../learn/need-an-actor.md), and what became of them.

## Summary

This was the most important chapter of the book, so once more:

- Only the state of an actor is mutable, and only the actor itself can update it.
- `spawn` starts one and returns its address. `cast` sends asynchronously. `call` sends and waits for the reply.
- An actor processes one message after the other. So there are no race conditions within its state, and long-running work belongs elsewhere.
- State updates are atomic, and take effect at the end of a message.
- For a timer, an actor sends itself a message with `after`.
- `delegate` lets another actor compute the reply, and `from caller` defers it until the reply is known.
- A `registry` finds actors by name.

We said that a crash ends one actor, and nothing else. In the counter, that would be the end of the count. What then? [The next chapter](supervision.md) is about falling, and getting up again.

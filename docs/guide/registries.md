# Names for servers

To send a message, you need an address. In small programs `main` starts everything, and hands the addresses around. In a chat with a thousand rooms that does not work any more. A guest does not want to
know *an address*. They want to go into *the lobby*.

## A phone book

A `registry` gives servers names:

```swarm rooms.swr "Rooms with a name"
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

`registry rooms: Room` makes a phone book in which only rooms can stand. `spawn ... as rooms("lobby")` starts one and enters it, and `rooms("lobby")` finds it from anywhere in the program. As the registry knows
that these are rooms, the compiler still checks every message.

When a server ends, its name is free again. When a supervisor starts it once more, the name leads to the new one. That is why names are better than addresses for everything that lives long: an address
is one server, and a name is *whoever does this job right now*.

## Only one of each

The first guest who comes to a room should open it, and the second should find it open. What if both come at the same moment?

```swarm
#| registry rooms: Room
#| server Room do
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

`unless taken` starts a room only if the name is free. It looks and enters in one step, so there are never two lobbies. This one line is a pattern that you will use often: *start it if it is not
there, then talk to it*.

An actor knows its own address as `self`, and `rooms("lobby").name` gives the name back. The names can even be the same on [several machines](cluster.md).

## Do I need a server at all?

Now that you have servers, everything looks like one. Before you write the next, think about this:

- **Yes, for what changes and has one owner**: a room, a shopping cart, a connection.
- **Yes, to put things in order.** Two who ask at once are served one after the other.
- **Not for calculating.** A function does that, and a [task](tasks.md) if it should run on the side. A server would only make everybody queue.
- **Not for what everybody reads all the time.** That is what [tables](tasks.md#tables) are for.

There is a whole page about [servers that should not be there](../learn/need-a-server.md), and what became of them.

## Summary

This was the most important chapter of the book, so once more:

- Only the state of a server changes, and only the server itself can change it.
- `spawn` starts one and gives its address. `cast` sends and goes on. `call` sends and waits.
- A server takes one message after the other. So nothing comes in between, and long work belongs elsewhere.
- The new state takes its place all at once, at the end of a message.
- A server does something by itself by sending itself a message with `after`.
- `delegate` hands work on, and `from caller` keeps somebody waiting on purpose.
- A `registry` finds servers by name.

We said that a crash ends one actor, and nothing else. In the counter, that would be the end of the count. What then? [The next chapter](supervision.md) is about falling, and getting up again.

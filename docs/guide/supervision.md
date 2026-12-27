# When something crashes

Every program has a mistake that nobody has found yet. One can try to catch it everywhere, or see to it that it does little harm
when it comes. swarm is made for the second.

A crash ends one actor, and nothing else. What comes next is the business of a supervisor.

## Supervisors

```swarm
registry counters: Counter

server Counter do
  state count: Int = 0

  on Add(n: Int) do
    if n < 0 do
      panic("negative amount")
    end
    next with (count: count + n)
  end

  on Total Int, do: count
end

supervisor App do
  restart one
  child Counter() as counters("main")
end

fn main() do
  spawn App()
  counter = counters("main")
  cast Add(5) on counter
  io.print(call Total on counter)      # => 5
  monitor counter
  cast Add(-1) on counter
  receive do
    Down(_, reason) -> io.print("down:", reason)      # => down: negative amount
  end
  io.print(call Total on counter)      # => 0
end
```

The supervisor starts its children in order, and starts one again when it crashes. It has its first
state then, and runs [`on Start`](servers.md#when-it-starts) again: what must not get lost belongs into a [database](storage.md). The name in the registry
leads to the new one.

| Line | What it says |
| --- | --- |
| `restart one` | only the one that crashed starts again |
| `restart all` | all of them do |
| `restart rest` | that one, and those listed after it |
| `limit 3 per 5000` | after more restarts than this in so many milliseconds the supervisor gives up |
| `child Counter() on_crash` | not again after it has ended by itself. There are `always` and `never` too |

A supervisor can be the child of another one, so a program becomes a tree. If one gives up, that is a
crash for the one above it.

## Hearing that somebody is gone

`monitor` asks to be told when an actor ends. A server hears it as a message, `Down`:

```swarm
server Guest do
  on Hello String, do: "hello"
  on Leave do
    stop
  end
end

server Room do
  state guests: List[Address[Guest]] = []

  on Enter(guest: Address[Guest]) do
    monitor guest
    next with (guests: guests + [guest])
  end

  on Down(who, _) do
    match actors.as(who, Guest) do
      Some(guest) -> next with (guests: guests |> lists.filter(g -> g != guest))
      None -> io.print("not a guest")
    end
  end

  on Count Int, do: lists.length(guests)
end

fn main() do
  room = spawn Room()
  guest = spawn Guest()
  cast Enter(guest) on room
  io.print(call Count on room)      # => 1
  cast Leave on guest
  time.sleep(20)
  io.print(call Count on room)      # => 0
end
```

`Down` can come from any actor that is monitored, so its address is a plain `Address`. `actors.as`
finds out what it was.

`stop` ends an actor in good order. `link` ties two of them together, so when one ends, the other does
too.

What a restart forgets, and what to do about it, is the story of [the night it crashed](../learn/the-crash.md).

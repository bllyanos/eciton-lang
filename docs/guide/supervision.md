# When something crashes

Every program has a mistake that nobody has found yet. You can try to catch it everywhere, in advance, without knowing what it is. Or you can see to it that it does little harm when it comes.

swarm is made for the second way. In this chapter, things break. You will see what a crash takes along, how a *supervisor* starts something again, and how one actor hears that another is gone.

## What a crash takes along

Here is the till of a shop. It does not like negative amounts, and crashes:

```swarm till.swr "A till that crashes"
server Till do
  state sum: Int = 0

  on Pay(n: Int) do
    if n < 0 do
      panic("negative amount")
    end
    next with (sum: sum + n)
  end

  on Sum Int, do: sum
end

fn main() do
  till = spawn Till()
  cast Pay(5) on till
  cast Pay(-1) on till
  time.sleep(20)
  io.print("main goes on")      # => main goes on
end
```

```sh
$ swarm run till.swr
[Till crashed: negative amount. Stopped] till.swr:9
main goes on
```

The till is gone, and `main` does not even notice. That is because every actor has its own memory. When one crashes, its memory is thrown away with it, and there was never anything in there that somebody else depends on. No
half of a change is left behind.

So a crash is small. But a shop without a till is still a problem. We need somebody who puts up a new one.

## A supervisor

A supervisor is an actor with one job: it starts others, and starts them again when they crash.

```swarm shop.swr "Somebody who puts up a new till"
registry tills: Till

#| server Till do
#|   state sum: Int = 0
#|
#|   on Pay(n: Int) do
#|     if n < 0 do
#|       panic("negative amount")
#|     end
#|     next with (sum: sum + n)
#|   end
#|
#|   on Sum Int, do: sum
#| end
#|
supervisor Shop do
  restart one
  child Till() as tills("main")
end

fn main() do
  spawn Shop()
  cast Pay(5) on tills("main")
  io.print(call Sum on tills("main"))      # => 5
  cast Pay(-1) on tills("main")
  time.sleep(20)
  io.print(call Sum on tills("main"))      # => 0
end
```

After the crash there is a till again, under the same name. That is what the registry is good for here: the address of the old till leads nowhere now, but `tills("main")` leads to the new one.

And there is a 0. The new till starts from the beginning. This is no accident. Something in the old state may have been the very reason for the crash, so it is not kept. It also means that **what must not get lost cannot live only in a
state**. The money of a shop belongs into a [database](storage.md), and the till reads it when it starts. How that looks in practice is the story of [the night it crashed](../learn/the-crash.md).

> Why does starting again help at all? The mistake is still there. But most mistakes that get through your tests are rare: a strange order of messages, a connection that broke off at a bad moment. The next try mostly works. If it does
> not, the supervisor gives up, as we will see.

## Which ones start again

A supervisor can have many children, and they may need each other. Say, one server has a connection, and another one uses it. If the first gets a new connection, the second still has the old one. So it has to start again as well:

| Line | What it says |
| --- | --- |
| `restart one` | only the one that crashed starts again |
| `restart all` | all of them do |
| `restart rest` | that one, and those listed after it |

Children start in the order in which they are listed. So put what is needed by others first, and `restart rest` does the right thing.

`child Counter() on_crash` is for one that may end by itself. It is only started again after a crash. There are `always`, which is what you get if you say nothing, and `never`.

## Giving up

What if the till crashes again at once, and again, a thousand times in a second? Then starting it again does not help, and somebody else should know. `limit 3 per 5000` says: *after more than three restarts in five seconds, give up*.

A supervisor that gives up crashes itself. And as a supervisor can be the child of another one, that one hears it, and can start a larger part again. So a program becomes a tree:

```text
App
├── Shop
│   ├── Stock
│   └── Till
└── Web server
```

A crash goes up only as far as it has to. Mostly, it ends one step above. In your own programs, you begin with one supervisor for all, and split it when you notice that some things belong together.

## Hearing that somebody is gone

Not everybody who cares about an actor is its supervisor. A chat room wants to know when a guest leaves, whether they said goodbye or fell off the network. `monitor` asks to be told:

```swarm guests.swr "A room that knows who has left"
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

When the guest ends, for whatever reason, the room gets a `Down` with the address and the reason. A server can monitor all kinds of actors, so it is a plain `Address` at first, and `actors.as` finds out what it was.

`stop` ends an actor in good order. It is not a crash, and nobody has to worry.

There is also `link`. It ties two actors together: when one ends, the other does too. It is for two that make no sense without each other. Take `monitor` if one only wants to *know*.

## Let it crash

People who write Erlang have a saying: *let it crash*. It does not mean that errors do not matter. It means that you do not have to write code for things that you cannot imagine.

So a handler says what should happen. What you expect to fail is a [`Result`](errors.md), and has an answer. And for all the rest there is somebody above who starts again from a state that is known to be good. Compare that with
the usual way, where every function begins with five lines that check whether the world is still in order.

## Summary

- A crash ends one actor. Its memory goes with it, and the others go on.
- A supervisor starts its children again, from their first state, under the same name.
- What must not get lost has to be somewhere else than in a state.
- `restart one`, `all` or `rest` says who else has to start again. `limit` says when to give up.
- `monitor` tells you that somebody is gone. `link` takes you along.

You have the two large ideas of swarm now. The next chapter has [three smaller tools](tasks.md) that go with them.

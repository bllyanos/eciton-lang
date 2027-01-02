# Supervision and fault tolerance

Every program has a bug that nobody has found yet. You can try to catch it everywhere, in advance, without knowing what it is. Or you can see to it that it does little harm when it comes.

Eciton is made for the second way, which is called *fault tolerance*. In this chapter, things break. You will see what a crash affects, how a *supervisor* restarts an actor, and how one actor *monitors* another.

## Crash isolation

Here is the till of a shop. It does not like negative amounts, and crashes:

```eciton till.etn "A till that crashes"
actor Till do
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
$ eciton run till.etn
[Till crashed in Pay: negative amount. Stopped] till.etn:9
main goes on
```

The till is gone, and `main` does not even notice. That is because actors are *isolated*: each one has its own memory. When one crashes, its memory is freed with it, and no other actor ever had access to it. No
half-finished change is left behind.

So a crash is small. But a shop without a till is still a problem. We need somebody who puts up a new one.

## Supervisors

A supervisor is an actor with one job: it starts other actors, its *children*, and restarts them when they crash.

```eciton shop.etn "Somebody who puts up a new till"
registry tills: Till

#| actor Till do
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

After the crash there is a till again, under the same name. That is what the registry is good for here: the address of the old till is dead now, but `tills("main")` refers to the new one.

And there is a 0. The new till starts with its initial state. This is no accident. Something in the old state may have been the very reason for the crash, so it is not kept. It also means that **what must not get lost cannot live only in the
state of an actor**. The money of a shop belongs in a [database](storage.md), and the till reads it when it starts. How that looks in practice is the story of [the night it crashed](../learn/the-crash.md).

> Why does a restart help at all? The bug is still there. But most bugs that get through your tests only show up rarely: a race condition between messages, a connection that broke off at a bad moment. The next try mostly works. If it does
> not, the supervisor gives up, as we will see.

## Reading a crash

Mostly it is not the handler itself that crashes, but a function that it calls. Then the *call chain* stands below the message:

```eciton rooms.etn "A room that shows its first tag"
registry rooms: Room

actor Room do
  state size: Int = 1

  on Look(tags: List[String]) String do
    shown = render(tags)
    "#{shown} (#{size})"
  end
end

fn render(tags: List[String]) String do
  first = first_tag(tags)
  "tagged #{first}"
end

fn first_tag(tags: List[String]) String, do: tags[0]

supervisor App do
  restart one
  child Room() as rooms("attic")
end

fn main() do
  spawn App()
  cast Look([]) on rooms("attic")
  time.sleep(20)
end
```

```sh
$ eciton run rooms.etn
[Room rooms("attic") crashed in Look: index 0 is out of range (length 0). App restarted it] rooms.etn:17
  at first_tag rooms.etn:17
  by render rooms.etn:13
  by on Look rooms.etn:7
```

- **Which actor**: its name, and the key if it is in a [registry](registries.md). So **keys end up in the log**. Take the number of a customer
  as the key, and not an email address.
- **In which handler**: `Look`. The values in the message are never shown, as they can be private.
- **How it got there**: `at` is the function that crashed, and each `by` is the one that called it, with the line of the call. After 12 of them only the number of
  the others follows.

A function whose last step is the call of another one is missing there: the other one [took its place](../reference/functions.md#recursion-and-tail-calls). Functions of the library are
left out too, as the mistake is seldom in there.

## Restart strategies

A supervisor can have many children, and they may depend on each other. Say, one actor has a connection, and another one uses it. If the first gets a new connection, the second still has the old one. So it has to restart as well. The *restart strategy* says which children restart after a crash:

| Strategy | What it does |
| --- | --- |
| `restart one` | only the child that crashed restarts |
| `restart all` | all children restart |
| `restart rest` | that child restarts, and those listed after it |

Children start in the order in which they are listed. So list dependencies first, and `restart rest` does the right thing.

`child Counter() on_crash` is for a child that may end by itself. It is only restarted after a crash. There are also `always`, which is the default, and `never`.

## Restart limits

What if the till crashes again at once, and again, a thousand times in a second? Then restarting it does not help, and somebody else should know. `limit 3 per 5000` sets a restart limit: *after more than three restarts in five seconds, give up*.

A supervisor that gives up crashes itself. And as a supervisor can be the child of another one, that one can restart a larger part. So a program becomes a *supervision tree*:

```text
App
├── Shop
│   ├── Stock
│   └── Till
└── Web server
```

A crash propagates up only as far as it has to. Mostly, it stops one level above. In your own programs, you begin with one supervisor for all, and split it when you notice that some things belong together.

Above the topmost supervisor there is only `main`. It should `link` to it, or the program stays alive when everything in it has given up:

```eciton
#| actor Till do
#|   on Ready Bool, do: true
#| end
#| supervisor App do
#|   restart one
#|   child Till()
#| end
#| 
fn main() do
  app = spawn App()
  link app                        # if App gives up, the program ends with exit code 1
  time.sleep(time.infinity)
end
```

## Monitors

Not every actor that depends on another is its supervisor. A chat room wants to know when a guest leaves, whether they said goodbye or fell off the network. With `monitor`, it is notified when the other actor ends:

```eciton guests.etn "A room that knows who has left"
actor Guest do
  on Hello String, do: "hello"
  on Leave do
    stop
  end
end

actor Room do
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

When the guest ends, for whatever reason, the room gets a `Down` with the address and the reason. An actor can monitor actors of every kind, so `who` is an untyped `Address` at first, and `actors.as` checks at runtime what it was.

`stop` ends an actor normally. It is not a crash, and nobody has to worry.

There is also `link`, which works in both directions: when one of the two actors ends, the other does too. It is for actors that make no sense without each other. Use `monitor` if one only wants to *know*.

## Let it crash

People who write Erlang have a saying: *let it crash*. It does not mean that errors do not matter. It means that you do not have to write error handling for things that you cannot imagine.

So a handler says what should happen. What you expect to fail is a [`Result`](errors.md), and has an answer. And for all the rest there is a supervisor, which restarts the actor from a state that is known to be good. Compare that with
*defensive programming*, where every function begins with five lines that check whether the world is still in order.

## Summary

- A crash ends one actor. Its memory goes with it, and the others go on.
- A supervisor restarts its children with their initial state, under the same name.
- What must not get lost has to be stored outside of the state.
- `restart one`, `all` or `rest` is the restart strategy. `limit` says when to give up.
- `monitor` notifies you when an actor ends. `link` ends you with it.

You have the two large ideas of Eciton now. The next chapter has [three smaller tools](tasks.md) that go with them.

# Actors and message passing

This is the chapter that makes Tetramorium different. Take your time with it. Everything that comes later stands on it.

So far, everything was immutable. But the world changes: somebody sits down on a chair, money moves from one account to another, a message arrives in a chat. A program
has to keep this *mutable state* somewhere. In Tetramorium, that place is a *actor*.

## Why not just a variable?

Two people click on the last ticket in the same moment. In many languages, the number of tickets is a shared variable that every thread can access:

1. Ada's click looks: 1 ticket left. Good.
2. Bob's click looks: 1 ticket left. Good.
3. Ada's click writes 0, and sells her a ticket.
4. Bob's click writes 0, and sells him the same one.

Both did everything right. The trouble is a *race condition*: the result depends on who does what first, because two threads use *one* variable *at the same
time*. The usual cure is a lock, that everybody has to remember, everywhere, always.

Tetramorium does it like a real ticket office. There is one person behind the counter who has the tickets. Nobody else can reach them. Everybody who wants one stands in the queue,
and it is one after the other.

## The first actor

```terium counter.terium "An actor that counts"
actor Counter do
  state count: Int = 0

  on Add(n: Int), do: next with (count: count + n)
  on Total Int, do: count
end

fn main() do
  counter = spawn Counter()
  cast Add(2) on counter
  cast Add(3) on counter
  io.print(call Total on counter)      # => 5
end
```

The upper half says what a `Counter` is:

- `state count: Int = 0` is its state, with an initial value. It is private: only the actor itself can access it.
- `on Add(n: Int)` is a *message handler*. It runs when the actor receives an `Add`. `next with (count: count + n)` means: *for the next message, count is this.*
- `on Total Int` has a return type behind its name, so it is a request, and the reply is an `Int`.

The lower half uses it:

- `spawn Counter()` starts one. It runs concurrently with `main` from now on. The result is its *address*, an `Address[Counter]`.
- `cast` sends a message asynchronously: it goes on at once, like after posting a letter.
- `call` sends one synchronously: it waits for the reply, like in a phone call.

You cannot write `counter.count`. An address is good for one thing only, and that is sending messages. This is called *encapsulation*, and it is the whole trick: what nobody can reach,
nobody can break.

> `main` is an actor too, one without state or messages. Every actor runs concurrently with the others, has its own memory, and does one thing at a time. A program can have
> hundreds of thousands of them. Scheduling is *preemptive*, which means that a busy actor is interrupted to let others run, on all cores of the computer.

## Typed messages

What if you send something that the actor has never heard of?

```terium
#| actor Counter do
#|   state count: Int = 0
#|   on Add(n: Int), do: next with (count: count + n)
#|   on Total Int, do: count
#| end
#| fn main() do
#|   counter = spawn Counter()
cast Reset on counter      # error: Counter does not accept Reset
#| end
```

Or the right message with an argument of the wrong type?

```terium
#| actor Counter do
#|   state count: Int = 0
#|   on Add(n: Int), do: next with (count: count + n)
#|   on Total Int, do: count
#| end
#| fn main() do
#|   counter = spawn Counter()
cast Add("2") on counter      # error: `n` in `Add` expects Int, got String
#| end
```

If you come from Erlang or Elixir, this is new. There, such a message would lie in the *mailbox*, the queue of messages of an actor, for ever, or crash the actor at night. Here the address is typed, so
the compiler knows which messages the actor accepts.

## Replying and updating state

The ticket office has to do both: reply whether there is something left, and update the state. That is one *atomic* step, which means that no other message can come in between,
and it is written as one:

```terium stock.terium "Takes something, and says how that went"
actor Stock(name: String) do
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
  io.print(call Take(8) on tea)      # => Ok(8)
  io.print(call Take(5) on tea)      # => Err("only 2 of tea")
end
```

`Stock(name: String)` has a parameter, like a function, and `spawn` passes the argument. And a handler ends in one of these ways:

| | |
| --- | --- |
| `reply value with (left: 2)` | replies, and updates the state |
| a value alone | replies, and the state stays the same |
| `next with (left: 2)` | updates the state. For a message without a reply |
| nothing | the state stays the same |

The state does not change in the middle of a handler. All of the new values are computed from the old ones, and then they replace them, all together. So `next with (a: b, b: a)`
swaps the two, and if a `?` returns early before that, nothing has changed at all. The update is atomic: there is no partial one.

## Messages are processed one at a time

Let us see whether it really holds. A hundred actors take one each, all at once, and there are only ten:

```terium "A hundred at once"
#| actor Stock(name: String) do
#|   state left: Int = 10
#|
#|   on Take(n: Int) Result[Int, String] do
#|     if n > left do
#|       return Err("only #{left} of #{name}")
#|     end
#|     reply Ok(n) with (left: left - n)
#|   end
#| end
#|
fn main() do
  tea = spawn Stock("tea")
  answers = tasks.map(1..100, _ -> call Take(1) on tea) |> results.unwrap
  io.print(lists.count(answers, results.is_ok))      # => 10
end
```

It is ten, every time. `tasks.map` runs a function for every item, each in an actor of its own, and we will come back to it in [chapter 8](tasks.md). There is no lock in this
program. The messages wait in the mailbox of the actor, and it processes one after the other. The mailbox *is* the lock.

That is also the price. While the actor works on one message, all others wait. So a handler should be quick, and long-running work belongs somewhere else. How that is done is
part of [Deferred replies](later-replies.md).

## Calls in a pipeline

If you have several messages for the same actor, `|>` works here too. The address comes from the left, so there is no `on`, and `cast` returns the address for the next step:

```terium
#| actor Counter do
#|   state count: Int = 0
#|   on Add(n: Int), do: next with (count: count + n)
#|   on Total Int, do: count
#| end
#| fn main() do
#|   counter = spawn Counter()
counter
  |> cast Add(2)
  |> cast Add(3)
  |> call Total
  |> io.print                         # => 5
#| end
```

## Try it yourself

- Add a message `Reset` to the counter that sets it to 0, and replies with the old value.
- Two actors, `Kitchen` and `Guest`: how does the kitchen tell the guest that the food is ready? What does it need for that?

You know the main thing now. Three pages go with it: [timers and timeouts](timers.md), [deferred replies](later-replies.md), and
[registries](registries.md).

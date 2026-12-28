# Servers and messages

This is the chapter that makes swarm different. Take your time with it. Everything that comes later stands on it.

So far, nothing ever changed. But the world does: somebody sits down on a chair, money moves from one account to another, a message arrives in a chat. A program
has to keep track of that somewhere. In swarm, that place is a *server*.

## Why not just a variable?

Two people click on the last ticket in the same moment. In many languages, the number of tickets is a variable that everybody can get at:

1. Ada's click looks: 1 ticket left. Good.
2. Bob's click looks: 1 ticket left. Good.
3. Ada's click writes 0, and sells her a ticket.
4. Bob's click writes 0, and sells him the same one.

Both did everything right. The trouble is that two did something *at the same time* with *one* thing. The usual cure is a lock, that everybody has to
remember, everywhere, always.

swarm does it like a real ticket office. There is one person behind the counter who has the tickets. Nobody else can reach them. Everybody who wants one stands in the row,
and it is one after the other.

## The first server

```swarm counter.swr "A server that counts"
server Counter do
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

- `state count: Int = 0` is what it remembers. Only the server itself can see it.
- `on Add(n: Int)` says what it does when somebody sends it `Add`. `next with (count: count + n)` means: *for the next message, count is this.*
- `on Total Int` has a type behind its name, so it is a question, and the answer is an `Int`.

The lower half uses it:

- `spawn Counter()` starts one. It runs by itself from now on, next to `main`. What you get is its *address*, an `Address[Counter]`.
- `cast` sends a message and goes on at once, like a letter.
- `call` sends one and waits for the reply, like a phone call.

You cannot write `counter.count`. An address is good for one thing only, and that is sending messages. This is the whole trick: what nobody can reach,
nobody can break.

> A server is a kind of *actor*, and `main` is one too. An actor runs by itself, has its own memory, and does one thing at a time. A program can have hundreds
> of thousands of them, and they take turns on all cores of the computer.

## Only messages that it knows

What if you send something that the server has never heard of?

```swarm
#| server Counter do
#|   state count: Int = 0
#|   on Add(n: Int), do: next with (count: count + n)
#|   on Total Int, do: count
#| end
#| fn main() do
#|   counter = spawn Counter()
cast Reset on counter      # error: Counter does not accept Reset
#| end
```

Or the right message with the wrong thing in it?

```swarm
#| server Counter do
#|   state count: Int = 0
#|   on Add(n: Int), do: next with (count: count + n)
#|   on Total Int, do: count
#| end
#| fn main() do
#|   counter = spawn Counter()
cast Add("2") on counter      # error: `n` in `Add` expects Int, got String
#| end
```

If you come from Erlang or Elixir, this is new. There, such a message would lie in the mailbox for ever, or crash the server at night. Here the address knows what it
leads to.

## Replying and changing at once

The ticket office has to do both: say whether there is something left, and take it away. That is one step, and it is written as one:

```swarm stock.swr "Takes something, and says how that went"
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
  io.print(call Take(8) on tea)      # => Ok(8)
  io.print(call Take(5) on tea)      # => Err("only 2 of tea")
end
```

`Stock(name: String)` takes something when it is started, like a function. And a handler ends in one of these ways:

| | |
| --- | --- |
| `reply value with (left: 2)` | answers, and changes the state |
| a value alone | answers, and everything stays as it is |
| `next with (left: 2)` | changes the state. For a message without an answer |
| nothing | everything stays as it is |

The state does not change in the middle of a handler. All of the new values are worked out with the old ones, and then they take their place, all together. So `next with (a: b, b:
a)` swaps the two, and if a `?` leaves before that, nothing has changed at all. There is no half of a change.

## One after the other

Let us see whether it really holds. A hundred actors take one each, all at once, and there are only ten:

```swarm "A hundred at once"
#| server Stock(name: String) do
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
program. The messages wait in a row in front of the server, and it takes one after the other. The row *is* the lock.

That is also the price. While the server works on one message, all others wait. So a handler should be quick, and what takes long belongs somewhere else. How that is done is
part of [Replies that come later](later-replies.md).

## In a chain

If you have several messages for the same server, `|>` works here too. The address comes from the left, so there is no `on`, and `cast` hands it on:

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
  |> call Total
  |> io.print                         # => 5
#| end
```

## Try it yourself

- Add a message `Reset` to the counter that sets it to 0, and gives back what it was before.
- Two servers, `Kitchen` and `Guest`: how does the kitchen tell the guest that the food is ready? What does it need for that?

You know the main thing now. Three pages go with it: [a server and time](server-time.md), [replies that come later](later-replies.md), and [names for
servers](registries.md).

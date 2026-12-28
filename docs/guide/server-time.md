# A server and time

A server does something when a message comes. But a clock ticks, a session runs out, and a game moves on, even if nobody sends anything. How does a server do something by itself?

It sends a message to itself.

## A letter to the future

`cast ... after` sends a message later, after so many milliseconds. And `self` is the server's own address:

```swarm clock.swr "Ticks by itself"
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

Every `Tick` orders the next one. Between two of them the server is free, and answers others.

Why not a loop with `time.sleep` in it? Because then the server would never be done with that one message. Everybody who asks for `Ticks` would wait for ever. That is a mistake that
nearly everybody makes once.

## When it starts

You have seen a new message there: `on Start`. Nobody sends it. It runs once, before the first message, and it is the place to plan what comes later, to tell others that the server is
there, or to load what takes a while.

`spawn` does not wait for it, so starting ten servers that each load something takes as long as the slowest one, and not all of them together. A server that a supervisor
starts again [after a crash](supervision.md) runs `on Start` again.

## How long to wait for an answer

A `call` waits. What if nothing ever comes back?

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

If you say nothing, it is 5 seconds. When the time is over, whoever asked *crashes*. That may surprise you. But if an answer is needed, and does not come, then there is nothing good to go
on with. If you can go on without one, ask in a [task](tasks.md): there it is a `Result`.

> What follows a message is about its reply: `call Total on counter + 1` adds one to the total. And in `call ReadLine on file?` the `?` looks at the line.

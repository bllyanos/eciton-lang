# Timers and timeouts

A server reacts to messages. But a clock ticks, a session expires, and a game moves on, even if nobody sends anything. How does a server do something by itself?

It sends a message to itself.

## Delayed messages

`cast ... after` sends a message with a delay, in milliseconds. And `self` is the server's own address:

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

Every `Tick` schedules the next one, which makes a periodic timer. Between two of them the server is idle, and can process other messages.

Why not a loop with `time.sleep` in it? Because then the handler would never return, and block the server. A caller that asks for `Ticks` would never get a reply. That is a mistake that
nearly everybody makes once.

## Initialization

You have seen a new message there: `on Start`. Nobody sends it. It is the *initialization* of the server: it runs once, before the first message, and it is the place to start timers, to tell others that the server is
there, or to load data that takes a while.

`spawn` does not wait for it, so ten servers that each load something are initialized concurrently. That takes as long as the slowest one, and not all of them together. A server that a
supervisor restarts [after a crash](supervision.md) runs `on Start` again.

## Call timeouts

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

`within` sets the *timeout*. The default is 5 seconds. When it expires, the caller *crashes*. That may surprise you. But if a reply is needed, and does not come, then there is nothing good to go
on with. If you can go on without one, make the call in a [task](tasks.md): there it is a `Result`.

> An operator behind a message applies to its reply: `call Total on counter + 1` adds one to the total. And in `call ReadLine on file?` the `?` applies to the reply, not to `file`.

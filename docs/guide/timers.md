# Timers and timeouts

An actor reacts to messages. But a clock ticks, a session expires, and a game moves on, even if nobody sends anything. How does an actor do something by itself?

It sends a message to itself.

## Delayed messages

`cast ... after` sends a message with a delay, in milliseconds. And `self` is the actor's own address:

```eciton clock.etn "Ticks by itself"
actor Clock do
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

Every `Tick` schedules the next one, which makes a periodic timer. Between two of them the actor is idle, and can process other messages.

Why not a loop with `time.sleep` in it? Because then the handler would never return, and block the actor. A caller that asks for `Ticks` would never get a reply. That is a mistake that
nearly everybody makes once.

A test does not have to wait for any of this: after [`time.pause()`](projects.md#testing-with-time) the clock jumps from timer to timer.

## Schedules

"Every night at three" is no interval, as some days have 23 hours. The module `cron` knows calendars and time zones, with the
expressions that cron has:

```eciton
supervisor App do
  restart one
  child Cron(nightly(), time.local_zone(), () -> io.print("cleaning up"))
end

fn nightly() Schedule, do: cron.parse("0 3 * * *") |> results.unwrap
```

- The five fields are minute, hour, day of the month, month and day of the week: `*/15 9-17 * * mon-fri` is every quarter
  of an hour, while people work.
- Each run has its own actor, so a crash does not affect the next one. If a run is still going when the next one is due,
  that one is skipped.
- `cron.next_after(schedule, moment, zone)` only computes when it is due.
- Times that pass while the program is down are lost. A job that must not be missed belongs into a
  [queue](storage.md#jobs), with `jobs.schedule`.

## Initialization

You have seen a new message there: `on Start`. Nobody sends it. It is the *initialization* of the actor: it runs once, before the first message, and it is the place to start timers, to tell others that the actor is
there, or to load data that takes a while.

`spawn` does not wait for it, so ten actors that each load something are initialized concurrently. That takes as long as the slowest one, and not all of them together. An actor that a
supervisor restarts [after a crash](supervision.md) runs `on Start` again. The timers of its last life are gone by then, so it does not have them twice.

## Call timeouts

A `call` waits. What if nothing ever comes back?

```eciton
#| actor Counter do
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

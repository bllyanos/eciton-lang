# Two people, one seat

It is Friday, ten o'clock. Ada and Bob both look at seat A1, front row, right in the middle. Both click.

Exactly one of them may get it. That is all we want here, and it is harder than it sounds.

## A first try

Nothing changes in swarm but the state of a [server](../guide/servers.md), and who sits where does change. So the hall is a
server. It keeps a map from seats to people, says whether a seat is free, and writes down who takes one:

```swarm "A hall that asks first"
server Hall do
  state taken: Map[String, String] = {}

  on IsFree(seat: String) Bool, do: not maps.has_key(taken, seat)

  on Take(seat: String, who: String) do
    next with (taken: maps.put(taken, seat, who))
  end
end

fn buy(hall: Address[Hall], seat: String, who: String) String do
  if call IsFree(seat) on hall do
    cast Take(seat, who) on hall
    "#{who} has #{seat}"
  else
    "#{who} is too late"
  end
end

fn main() do
  hall = spawn Hall()
  io.print(buy(hall, "A1", "ada"))      # => ada has A1
  io.print(buy(hall, "A1", "bob"))      # => bob is too late
end
```

It compiles, it runs, and it says the right thing. Many shops went online with exactly this.

## Friday, ten o'clock

But Ada and Bob do not come one after the other. Each of them is a browser of their own, and people take a moment
between looking and clicking. Let us give them ten milliseconds, and let both come at once with `tasks.map`:

```swarm "Two people at once"
#| server Hall do
#|   state taken: Map[String, String] = {}
#| 
#|   on IsFree(seat: String) Bool, do: not maps.has_key(taken, seat)
#|   on Take(seat: String, who: String), do: next with (taken: maps.put(taken, seat, who))
#| end
#| 
fn buy(hall: Address[Hall], seat: String, who: String) String do
  if call IsFree(seat) on hall do
    time.sleep(10)                      # "Hm. Front row?"
    cast Take(seat, who) on hall
    "#{who} has #{seat}"
  else
    "#{who} is too late"
  end
end

fn main() do
  hall = spawn Hall()
  io.print(tasks.map(["ada", "bob"], who -> buy(hall, "A1", who)))
  # => Ok(["ada has A1", "bob has A1"])
end
```

Two tickets, one chair. Here is what the hall heard, in its order:

1. Ada: is A1 free? *Yes.*
2. Bob: is A1 free? *Yes.*
3. Ada takes A1.
4. Bob takes A1, and Ada is gone from the map.

The hall made no mistake. It answered every question truthfully. But an answer is about the moment when it was given, and
by the time Ada acts on hers, it is old.

> Without the `sleep` it would go well nearly every time. That is worse, not better: the mistake waits for the one Friday
> with many people.

## Ask and act at once

A server does one message after the other, and nothing comes in between. So whatever has to be decided together belongs into
**one** message. Nobody asks whether the seat is free any more. They ask *for the seat*, and hear how that went:

```swarm "One message instead of two"
server Hall do
  state taken: Map[String, String] = {}

  on Take(seat: String, who: String) Result[String, String] do
    if maps.has_key(taken, seat) do
      return Err("#{seat} is taken")
    end
    reply Ok(seat) with (taken: maps.put(taken, seat, who))
  end
end

fn main() do
  hall = spawn Hall()
  sold = tasks.map(["ada", "bob", "eve", "joe"], who -> call Take("A1", who) on hall)
    |> results.unwrap
    |> lists.filter(results.is_ok)
  io.print(lists.length(sold))      # => 1
end
```

Four people, one seat, one ticket. It does not matter who comes first, or how many cores the computer has: whichever
`Take` arrives first is done to its end, and the next one sees a seat that is taken.

There is no lock in this program, and nobody could forget one. The row of messages in front of the server *is* the lock.

`IsFree` can still be there, to draw a map of the hall. It just must not decide anything.

## What to take along

- **What changes has one owner.** Here that is `Hall`, and nobody else can touch the map.
- **An answer is old when it arrives.** If you do something because of it, let the owner do both.
- **Name messages after what people want**: `Take`, and not `IsFree` and then `SetOwner`.

## Try it yourself

Let `Take` get a list of seats, for a family that only wants to sit together: all of them, or none. Can it go wrong if you
send one `Take` for each seat instead? What would the hall look like in between?

Ada has her seat now. She still has to pay, and she cannot find her card. [Ten minutes to pay](ten-minutes.md)

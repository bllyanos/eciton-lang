# Ten minutes to pay

Ada has seat A1, but she has not paid. If she closes the browser now, the best seat of the evening stays empty. So the
Blue Room makes a rule: a seat is held for ten minutes, and then it is free again.

## Three kinds of seat

So far a seat was taken or not. Now there are three cases, and each knows something else. That is what a sum type is for, a type
with several [variants](../guide/variants.md):

```eciton "Three kinds of seat"
type Seat =
  | Free
  | Held(by: String)
  | Sold(to: String)

fn describe(seat: Seat) String
fn describe(Free), do: "free"
fn describe(Held(who)), do: "held for #{who}"
fn describe(Sold(_)), do: "sold"

fn main() do
  io.print(lists.map([Free, Held("ada"), Sold("bob")], describe))
  # => ["free", "held for ada", "sold"]
end
```

We could have used a `Bool` for held, another one for sold and a name that may be empty. Then there would also be a seat that is
sold and held, for nobody. With variants, such an illegal state cannot be represented, so nobody has to think about it.

And if somebody adds a fourth variant next year, *exhaustiveness checking* helps: the compiler reports every `match` that does
not cover it.

```eciton
#| type Seat =
#|   | Free
#|   | Held(by: String)
#|   | Sold(to: String)
#| 
#| fn main(), do: io.print(describe(Free))
#| 
fn describe(seat: Seat) String do
  match seat do      # error: `Sold(..)` not covered
    Free -> "free"
    Held(who) -> "held for #{who}"
  end
end
```

## A clock for each seat

An actor can send itself a delayed message, which makes a timer: `cast ... on self after`. So the hall sets an alarm for every
seat that it holds. Ten minutes are a long time for an example, so here they are 50 milliseconds:

```eciton "An alarm for every seat"
#| type Seat =
#|   | Free
#|   | Held(by: String)
#|   | Sold(to: String)
#| 
HOLD = 50      # 600_000 on Friday

actor Hall do
  state seats: Map[String, Seat] = {}

  on Hold(seat: String, who: String) Result[String, String] do
    match find(seats, seat) do
      Free -> do
        cast Release(seat) on self after HOLD
        reply Ok(seat) with (seats: maps.put(seats, seat, Held(who)))
      end
      _ -> Err("#{seat} is taken")
    end
  end

  on Release(seat: String) do
    match find(seats, seat) do
      Held(_) -> next with (seats: maps.put(seats, seat, Free))
      _ -> None                          # sold meanwhile, so it stays
    end
  end

  on Look(seat: String) Seat, do: find(seats, seat)
end

fn find(seats: Map[String, Seat], seat: String) Seat do
  options.unwrap_or(maps.get(seats, seat), Free)
end

fn main() do
  hall = spawn Hall()
  io.print(call Hold("A1", "ada") on hall)      # => Ok("A1")
  io.print(call Look("A1") on hall)             # => Held("ada")
  time.sleep(100)
  io.print(call Look("A1") on hall)             # => Free
end
```

The alarm does not block the hall. It goes on selling, and at some point there is a `Release` in its mailbox, the queue of its
messages.

## The wrong alarm

Then the Blue Room gets a letter from Bob. He had held A1 for *two* minutes when it was taken from him.

What happened? Ada had held A1 before. After eight minutes she changed her mind and gave it back, and Bob got it at once. But
nobody told her alarm. Two minutes later it rang, and the hall did what it always does. We only need one more message to see it:

```eciton "The wrong alarm"
#| type Seat =
#|   | Free
#|   | Held(by: String)
#| 
#| HOLD = 50
#| 
#| actor Hall do
#|   state seats: Map[String, Seat] = {}
#| 
#|   on Hold(seat: String, who: String) Result[String, String] do
#|     match find(seats, seat) do
#|       Free -> do
#|         cast Release(seat) on self after HOLD
#|         reply Ok(seat) with (seats: maps.put(seats, seat, Held(who)))
#|       end
#|       _ -> Err("#{seat} is taken")
#|     end
#|   end
#| 
#|   on Release(seat: String), do: next with (seats: maps.put(seats, seat, Free))
#|   on GiveBack(seat: String), do: next with (seats: maps.put(seats, seat, Free))
#|   on Look(seat: String) Seat, do: find(seats, seat)
#| end
#| 
#| fn find(seats: Map[String, Seat], seat: String) Seat, do: options.unwrap_or(maps.get(seats, seat), Free)
#| 
#| fn main() do
#|   hall = spawn Hall()
_ = call Hold("A1", "ada") on hall
time.sleep(40)
cast GiveBack("A1") on hall
_ = call Hold("A1", "bob") on hall
time.sleep(30)                                # Ada's 50 are over, Bob's are not
io.print(call Look("A1") on hall)             # => Free
#| end
```

This is the race condition of the first part in other clothes. The alarm is stale: it carries a decision, "this seat should be
free", from a time when it was right.

## Which hold do you mean?

The alarm says which *seat* it is about, but it is really about one *hold*. So each hold gets a unique number, and the hall
ignores an alarm with an old one:

```eciton "An alarm that knows its hold"
type Seat =
  | Free
  | Held(by: String, number: Int)
  | Sold(to: String)

#| HOLD = 50
#| 
actor Hall do
  state seats: Map[String, Seat] = {}
  state count: Int = 0

  on Hold(seat: String, who: String) Result[Int, String] do
    match find(seats, seat) do
      Free -> do
        number = count + 1
        cast Release(seat, number) on self after HOLD
        held = maps.put(seats, seat, Held(who, number))
        reply Ok(number) with (seats: held, count: number)
      end
      _ -> Err("#{seat} is taken")
    end
  end

  # For the alarm, and for whoever gives a seat back.
  on Release(seat: String, number: Int) do
    match find(seats, seat) do
      Held(_, now) when now == number -> do
        next with (seats: maps.put(seats, seat, Free))
      end
      _ -> None
    end
  end

  on Look(seat: String) Seat, do: find(seats, seat)
end

#| fn find(seats: Map[String, Seat], seat: String) Seat, do: options.unwrap_or(maps.get(seats, seat), Free)
#| 
fn main() do
  hall = spawn Hall()
  ada = results.unwrap(call Hold("A1", "ada") on hall)
  time.sleep(40)
  cast Release("A1", ada) on hall
  _ = call Hold("A1", "bob") on hall
  time.sleep(30)
  io.print(call Look("A1") on hall)             # => Held("bob", 2)
end
```

Ada's alarm still rings. It asks for hold 1, the hall has hold 2, and nothing happens. We never had to cancel a timer, and so we
could not forget to.

There is a bonus. The number is also a receipt: only who has it can give the seat back.

## What to take along

- **Give each case its own variant**, with only what that case knows.
- **A message to yourself is a letter to the future.** Write into it what it is about, so that you can tell when it is
  no longer true.
- **Do not cancel timers, outdate them.** The actor decides when the message arrives, and by then it knows more.

## Try it yourself

People want to see how much time they have left. What has to be in `Held` for that, and who should compute the rest: the hall,
or the client?

Next, Ada finds her card. Unfortunately, that is when the hall begins to talk to a bank. [The bank is slow](slow-bank.md)

# The night it crashed

Saturday morning. The Blue Room has sold every seat. Then somebody opens the shop, and the front row is free again.

## What a restart forgets

Somewhere in the hall there was a mistake. There always is one. This hall does not like a seat without a number, and crashes:

```swarm "A hall that forgets"
registry halls: Hall

server Hall do
  state sold: Map[String, String] = {}

  on Sell(seat: String, who: String) do
    if seat == "" do
      panic("a seat without a number")
    end
    next with (sold: maps.put(sold, seat, who))
  end

  on Sold Map[String, String], do: sold
end

supervisor Shop do
  restart one
  child Hall() as halls("blue room")
end

fn main() do
  spawn Shop()
  cast Sell("A1", "ada") on halls("blue room")
  io.print(call Sold on halls("blue room"))      # => {"A1": "ada"}

  cast Sell("", "bob") on halls("blue room")     # crashes the hall
  time.sleep(50)
  io.print(call Sold on halls("blue room"))      # => {}
end
```

Look at what went *right* first. The crash took down the hall and nobody else. The [supervisor](../guide/supervision.md)
started a new one at once, under the same name, and the shop goes on without anybody getting up at night. The new hall is in
a state that is known to be good: the first one.

And that is the trouble. The first state is an empty hall.

> A restart fixes what is wrong with the memory of an actor by throwing that memory away. So ask of everything in a `state`:
> *would I miss it?*

## What would you miss?

| In the hall | After a crash |
| --- | --- |
| Which seats are sold | Must be there. People paid for this |
| Which seats are held | A pity. Whoever pays now has to choose again, and hears that at once |
| The number of the last hold | More than it seems. We come back to it |

Not everything has to be saved. That is worth saying, because the table makes the work small: sold seats go to a
[database](../guide/storage.md), holds stay in the memory, and the numbers get a look at the end.

## First written, then said

SQLite is in the box, and a database is one file. The hall reads what is sold when it starts, and writes before it answers:

```swarm "A hall that writes it down"
registry halls: Hall

TABLE = "create table if not exists sold (seat text primary key, who text not null)"

server Hall(db: Address[Database]) do
  state sold: Map[String, String] = load(db)

  on Sell(seat: String, who: String) Result[Void, String] do
    if seat == "" do
      panic("a seat without a number")
    end
    call Run("insert into sold (seat, who) values (?, ?)", (seat, who)) on db?
    reply Ok() with (sold: maps.put(sold, seat, who))
  end

  on Sold Map[String, String], do: sold
end

fn load(db: Address[Database]) Map[String, String] do
  found = call Query("select seat, who from sold") on db
  rows: List[(String, String)] = results.unwrap(found)
  maps.from(rows)
end

supervisor Shop(db: Address[Database]) do
  restart one
  child Hall(db) as halls("blue room")
end

fn main() do
  db = results.unwrap(sqlite.open(":memory:"))   # on Friday, "shop.db"
  _ = results.unwrap(call Run(TABLE) on db)
  spawn Shop(db)

  io.print(call Sell("A1", "ada") on halls("blue room"))      # => Ok()
  cast Sell("", "bob") on halls("blue room")                  # crashes the hall
  time.sleep(50)
  io.print(call Sold on halls("blue room"))                   # => {"A1": "ada"}
end
```

The same crash, and the same restart. But this time the new hall knows what the old one knew.

The order of three lines matters here, so let us try to break them:

- **The hall crashes before the `insert`.** Nothing is sold, and whoever asked hears that it failed. Good.
- **It crashes after the `insert`, before the `reply`.** The seat is sold, and Ada does not know. Annoying, but her name stands
  in the table, so the shop can tell her.
- **If it replied first, and crashed then**, Ada would have a ticket that nobody knows of. That is the one that must not
  happen, and it cannot, as the reply comes last.

The `?` after the `call` does its part. If the disk is full, the handler ends there with an `Err`, and the state stays as it
was.

## A second pair of eyes

`seat text primary key` says that a seat can only stand in the table once. The hall makes sure of that already. Why say it
twice?

```swarm
#| fn main() do
#|   db = results.unwrap(sqlite.open(":memory:"))
#|   _ = results.unwrap(call Run("create table if not exists sold (seat text primary key, who text not null)") on db)
sell = who -> do
  call Run("insert into sold (seat, who) values (?, ?)", ("A1", who)) on db
end
io.print(sell("ada"))                    # => Ok(1)
io.print(results.is_err(sell("bob")))    # => true
#| end
```

Because next year somebody writes a small program that puts in the guest list of the band, and forgets to ask the hall. What
must never happen is worth a rule in the place that everybody has to pass.

## The numbers of the holds

The third line of the table is easy to miss. After the crash the hall counts from 1 again. Who still has an old number?

- **The alarms.** They were messages to `self`, and *that* actor is gone. The new hall has another address, so they reach nobody.
- **The buyers.** Ada held A1 with the number 1. The hall crashes, and now Bob holds A1, also with the number 1. Ada pays, shows
  her number, and it fits. She gets the seat that is Bob's.

The first is luck, and the second is a hole. What leaves the server lives longer than the server. So a number that somebody takes
home must not come a second time, not even after a restart. `crypto.token()` gives a long text that never does, and that nobody
can guess either.

## What to take along

- **Restarts are for what you did not think of.** They only work if the first state is a good one.
- **Go through the state and ask what you would miss.** Mostly it is less than you feared.
- **First write, then say so.** Whoever hears "yes" must be able to rely on it.
- **Let the database have rules too**, for the day when somebody goes around your server.

## Try it yourself

The hall has all sold seats in its memory *and* in the database. Is the memory needed at all? What gets simpler without it, and
what gets slower? There is no right answer without knowing how many people look at the map of the hall.

Now it is a shop that can be trusted. It would be nice if somebody could reach it. [Opening the doors](opening.md)

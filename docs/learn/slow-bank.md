# The bank is slow

Ada types in the number of her card. The shop asks the bank, the bank thinks about it, and says yes. On most days that takes
a tenth of a second. On this Friday, it does not.

## The hall that stopped

The hall knows which seats are held, so it seems natural that it also takes the money:

```amerta "The hall talks to the bank"
fn charge(who: String) Result[Void, String] do
  time.sleep(100)                       # the bank
  if who == "eve" do Err("the card of #{who} is refused") else Ok() end
end

actor Hall do
  state sold: List[String] = []

  on Pay(who: String) Result[Void, String] do
    charge(who)?
    reply Ok() with (sold: sold + [who])
  end

  on Sold Int, do: lists.length(sold)
end

fn main() do
  hall = spawn Hall()
  start = time.ticks()
  _ = tasks.map(["ada", "bob", "joe", "kim", "sue"], who -> call Pay(who) on hall)
  io.print("five people took", (time.ticks() - start) / 100, "times as long as one")
  # => five people took 5 times as long as one
end
```

An actor handles one message at a time. That saved us in the first part, and here it hurts. The call to the bank is *blocking*:
the handler cannot go on until the answer is there. While the bank thinks about Ada, nobody else can pay. Nobody can even *look*
at a seat. With 200 people and a slow bank, the last one waits for 20 seconds, or rather does not, as a `call` has a timeout of
five.

> The question is never "is this slow?" but "who has to stand still for it?"

## Whose work is it?

Only two things really concern the hall: that the seat is held, and that it is sold. The bank is Ada's business. And Ada has
an actor of her own already, the one that asked, which has nothing better to do than to wait.

So it does the slow part itself, and the hall only hears how it went:

```amerta "Whoever buys talks to the bank"
#| fn charge(who: String) Result[Void, String] do
#|   time.sleep(100)
#|   if who == "eve" do Err("the card of #{who} is refused") else Ok() end
#| end
#| 
actor Hall do
  state sold: List[String] = []

  on Paid(who: String), do: next with (sold: sold + [who])
  on Sold Int, do: lists.length(sold)
end

fn pay(hall: Address[Hall], who: String) Result[Void, String] do
  charge(who)?                          # only this buyer waits
  cast Paid(who) on hall
  Ok()
end

fn main() do
  hall = spawn Hall()
  start = time.ticks()
  answers = tasks.map(["ada", "bob", "eve", "joe", "kim"], who -> pay(hall, who))
  io.print("five people took", (time.ticks() - start) / 100, "times as long as one")
  # => five people took 1 times as long as one
  io.print(call Sold on hall)           # => 4
  io.print(results.map(answers, all -> lists.filter(all, results.is_err)))
  # => Ok([Err("the card of eve is refused")])
end
```

The function `pay` looks like something that belongs to the hall, but it runs where it is called. That is the whole trick: **a
function runs in the actor that calls it, and a handler in the actor that declares it.**

If the caller should not do the work, an actor can also hand it to another actor with
[`delegate`](../guide/later-replies.md#delegating-a-call).

## When the buyer is gone

There is a gap now. Ada holds a seat, talks to the bank, and in the middle of it her actor crashes. Nobody will ever say `Paid`.
Her alarm from the last part frees the seat after ten minutes, so nothing is lost for good. But the hall can know sooner. It can
`monitor` her actor, which means that it gets a message when that one ends:

```amerta "The hall hears when a buyer is gone"
actor Hall do
  state holds: Map[String, Address] = {}

  on Hold(seat: String) from caller do
    who = actors.address(caller)
    monitor who
    next with (holds: maps.put(holds, seat, who))
  end

  # An actor that has ended holds nothing any more.
  on Down(who, _), do: next with (holds: maps.filter(holds, (_, by) -> by != who))

  on Held List[String], do: maps.keys(holds)
end

fn main() do
  hall = spawn Hall()
  buyer = tasks.async(() -> do
    cast Hold("A1") on hall
    time.sleep(20)
    panic("the browser is closed")
  end)
  time.sleep(10)
  io.print(call Held on hall)           # => ["A1"]
  _ = tasks.await(buyer)
  time.sleep(10)
  io.print(call Held on hall)           # => []
end
```

`from caller` binds the sender of the message, and `Down` comes when that actor ends, however it ends: done, crashed, or on a
machine whose plug was pulled.

Keep the alarm as well. `Down` is for somebody who is gone, and the alarm for somebody who is there and does nothing. And it
only fits if the actor lives as long as the buyer is there, like one with an open WebSocket. One for a single request ends with its
answer, so there the alarm has to do it alone.

## What to take along

- **An actor that blocks makes everybody wait.** Blocking work like networks, disks and sleeping belongs somewhere else.
- **Look for the actor that has to wait anyway**, and let it do the slow part.
- **An actor that hands out something monitors who got it.** A `monitor` costs one line.

## Try it yourself

Ada pays, the bank says yes, and exactly then her ten minutes are over and Bob holds the seat. What should `Paid` do? The
number of the last part tells you *that* it happened. What to do about Ada's money, no language can tell you.

All of this lives in the memory of one actor, by the way. You may have seen that coming.
[The night it crashed](the-crash.md)

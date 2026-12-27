# Do you need a server?

Whoever has a new hammer sees nails. After a week with actors, everything looks like a server: the settings, the prices, the
function that adds VAT.

All programs on this page compile, and give the right result. They still are not a good idea, and each one shows another
reason. None of them is always wrong, so it also says when it would be right.

## A server that only calculates

### What it looks like

```swarm
server Prices do
  on WithTax(cents: Int) Int, do: cents * 119 / 100
end

fn main() do
  prices = spawn Prices()
  io.print(call WithTax(1_000) on prices)      # => 1190
end
```

### What is wrong with it

It has no state. So there is nothing to protect, and still everybody has to queue: with eight cores, seven wait for the one
that multiplies.

### Better

```swarm
fn with_tax(cents: Int) Int, do: cents * 119 / 100

fn main() do
  io.print(with_tax(1_000))                                  # => 1190
  io.print(tasks.map([1_000, 2_000, 3_000], with_tax))
  # => Ok([1190, 2380, 3570])
end
```

A function runs in whoever calls it. If it should run on the side, give it to a [task](../guide/tasks.md).

**When a server is right:** as soon as there is something to remember, or if only a few may do it at a time.

## A server that everybody asks

### What it looks like

The settings of the shop are read once. After that, every request wants to know them:

```swarm
server Settings do
  state all: Map[String, String] = {"currency": "EUR", "hall": "Blue Room"}

  on Get(name: String) Option[String], do: maps.get(all, name)
  on Set(name: String, value: String) do
    next with (all: maps.put(all, name, value))
  end
end

fn main() do
  settings = spawn Settings()
  io.print(call Get("currency") on settings)      # => Some("EUR")
end
```

### What is wrong with it

It has a state, and one that changes. But it changes twice a year, and is read 10,000 times in a second. All those readers stand
in one row, for the case that somebody might write.

### Better

If it never changes while the program runs, it is a value. Read it in `main`, and pass it on. If it does change, a
[table](../guide/tasks.md#tables) can be read by everybody at the same time.

**When a server is right:** if whoever reads does something because of it. Think of the [seat](one-seat.md) that was free a moment
ago.

## Two servers that ask each other

### What it looks like

The kitchen asks the storeroom for eggs. The storeroom has none left, and wants to know from the kitchen how many it will need:

```swarm
registry kitchens: Kitchen
registry stores: Store

server Kitchen do
  on Cook String, do: "omelette with #{call Eggs on stores("main") within 200} eggs"
  on Plan Int, do: 12
end

server Store do
  on Eggs Int, do: call Plan on kitchens("main") within 100
end

fn main() do
  spawn Kitchen() as kitchens("main")
  spawn Store() as stores("main")
  answer = tasks.await(tasks.async(() -> call Cook on kitchens("main")))
  io.print(results.is_err(answer))      # => true
end
```

### What is wrong with it

The kitchen waits for the store, and does nothing else meanwhile. The store waits for the kitchen, which does nothing else. They
would wait until the end of time if a `call` did not give up.

Here both stand next to each other, and one sees it. In real programs there are three or four in the circle, and it only closes
on some days.

### Better

Draw an arrow for each `call`, from the one who asks to the one who is asked. **The arrows must only go down.** Who is further
down never asks up, but is told what it needs:

```swarm
server Store do
  on Eggs(planned: Int) Int, do: planned
end

server Kitchen(store: Address[Store]) do
  on Cook String, do: "omelette with #{call Eggs(12) on store} eggs"
end

fn main() do
  kitchen = spawn Kitchen(spawn Store())
  io.print(call Cook on kitchen)      # => omelette with 12 eggs
end
```

If something has to go up, `cast` it. Nobody waits for a `cast`, so it cannot close a circle.

## A server that gets everything

### What it looks like

Whoever orders is written into a log. It is only one line, so the order goes there as it is:

```swarm
struct Order do
  who: String
  items: List[String]
end

server Log do
  state lines: List[String] = []

  on Ordered(order: Order), do: next with (lines: lines + [order.who])
  on Lines List[String], do: lines
end

fn main() do
  log = spawn Log()
  order = Order(who: "ada", items: lists.map(1..10_000, n -> "item #{n}"))
  cast Ordered(order) on log
  io.print(call Lines on log)      # => ["ada"]
end
```

### What is wrong with it

Every actor has its own memory, so a message is a copy. Here 10,000 items are copied, for one name.

### Better

Send what the other one needs, and call the message after that: `cast Ordered(order.who) on log`. As a bonus, the log
cannot come to depend on how an order looks inside.

**When it is right to send all of it:** if the other side really uses it, or if it is small. Do not count bytes for an
address and three numbers.

## A server that nobody looks after

### What it looks like

```swarm
server Newsletter do
  state sent: Int = 0

  on Send(to: String) do
    if not strings.contains(to, "@") do panic("no address: #{to}") end
    next with (sent: sent + 1)
  end

  on Sent Int, do: sent
end

fn main() do
  letters = spawn Newsletter()
  cast Send("ada@example.com") on letters
  cast Send("bob") on letters                  # crashes it
  cast Send("eve@example.com") on letters      # and nobody hears this
  time.sleep(20)
  io.print(actors.alive(letters))      # => false
end
```

### What is wrong with it

Two things. Nobody starts it again, so after Bob there is no newsletter, for everybody, and only the log knows. And Bob's
address is nothing to crash for: one has to expect that people type nonsense.

### Better

Put it under a [supervisor](../guide/supervision.md), for the mistakes that you do not know yet. And for those that you do
know, make them a part of the answer: `on Send(to: String) Result[Void, String]`.

**When `spawn` alone is right:** for something short that may fail, when whoever started it is watching, or does not care.

## A short test

Before you write `server`, try to finish this sentence:

> *This one looks after* ____ *, and while it is busy,* ____ *has to wait.*

If nothing comes to mind for the first gap, it is a function. If the second one says "everybody", cut it into smaller ones: one
for each seat, each room, each guest.

How that goes is the next page. [Designing a chat](designing-a-chat.md)

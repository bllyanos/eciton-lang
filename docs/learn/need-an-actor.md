# Do you need an actor?

Whoever has a new hammer sees nails. After a week with actors, everything looks like an actor: the settings, the prices, the
function that adds VAT.

All programs on this page compile, and give the right result. They still are not a good idea, and each one shows another
reason. None of them is always wrong, so it also says when it would be right.

## An actor that only calculates

### What it looks like

```eciton
actor Prices do
  on WithTax(cents: Int) Int, do: cents * 119 / 100
end

fn main() do
  prices = spawn Prices()
  io.print(call WithTax(1_000) on prices)      # => 1190
end
```

### What is wrong with it

It is stateless. So there is nothing to protect, and still every call is serialized in its mailbox: with eight cores, seven wait
for the one that multiplies.

### Better

```eciton
fn with_tax(cents: Int) Int, do: cents * 119 / 100

fn main() do
  io.print(with_tax(1_000))                                  # => 1190
  io.print(tasks.map([1_000, 2_000, 3_000], with_tax))
  # => Ok([1190, 2380, 3570])
end
```

A pure function, one whose result only depends on its arguments, runs in the actor that calls it, and many can run in parallel.
If it should run in the background, give it to a [task](../guide/tasks.md).

**When an actor is right:** as soon as there is state to keep, or if the number of concurrent calls has to be limited.

## An actor that everybody asks

### What it looks like

The settings of the shop are loaded once. After that, every request reads them:

```eciton
actor Settings do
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

It has a state, and one that changes. But it changes twice a year, and is read 10,000 times in a second. All those readers wait
in one mailbox, for the case that somebody might write. The actor is a bottleneck.

### Better

If it never changes at runtime, it is a value. Read it in `main`, and pass it on. If it does change, a
[table](../guide/tasks.md#tables) allows concurrent reads.

**When an actor is right:** if the reader acts on what it read, so that reading and writing have to be atomic. Think of the
[seat](one-seat.md) that was free a moment ago.

## Two actors that ask each other

### What it looks like

The kitchen asks the storeroom for eggs. The storeroom has none left, and wants to know from the kitchen how many it will need:

```eciton
registry kitchens: Kitchen
registry stores: Store

actor Kitchen do
  on Cook String, do: "omelette with #{call Eggs on stores("main") within 200} eggs"
  on Plan Int, do: 12
end

actor Store do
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

The kitchen waits for the store, and does nothing else meanwhile. The store waits for the kitchen, which does nothing else. This
is a *deadlock*: they would wait for each other for ever if a `call` had no timeout.

Here both are next to each other, and one sees it. In real programs there are three or four in the cycle, and it only closes on
some days.

### Better

Draw an arrow for each `call`, from the caller to the actor. **The arrows must only go down**, so that the graph has no cycle.
An actor further down never calls up, but gets what it needs as an argument:

```eciton
actor Store do
  on Eggs(planned: Int) Int, do: planned
end

actor Kitchen(store: Address[Store]) do
  on Cook String, do: "omelette with #{call Eggs(12) on store} eggs"
end

fn main() do
  kitchen = spawn Kitchen(spawn Store())
  io.print(call Cook on kitchen)      # => omelette with 12 eggs
end
```

If something has to go up, `cast` it. A `cast` is asynchronous, nobody waits for it, so it cannot close a cycle.

## An actor that gets everything

### What it looks like

Every order is written to a log. It is only one line, so the order goes there as it is:

```eciton
struct Order do
  who: String
  items: List[String]
end

actor Log do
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

Every actor has its own heap, so a message is a deep copy. Here 10,000 items are copied, for one name.

### Better

Send only what the receiver needs, and name the message after that: `cast Ordered(order.who) on log`. As a bonus, the log is not
coupled to the structure of an order.

**When it is right to send all of it:** if the receiver really uses it, or if it is small. Do not count bytes for an address and
three numbers.

## An actor that nobody looks after

### What it looks like

```eciton
actor Newsletter do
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

Two things. It has no supervisor that restarts it, so after Bob there is no newsletter, for everybody, and only the log knows.
And Bob's address is nothing to crash for: invalid input is an expected error.

### Better

Put it under a [supervisor](../guide/supervision.md), for the bugs that you do not know yet. And return the errors that you do
expect as a value: `on Send(to: String) Result[Void, String]`.

**When `spawn` alone is right:** for something short that may fail, when the actor that started it monitors it, or does not
care.

## A short test

Before you write `actor`, try to finish this sentence:

> *This one looks after* ____ *, and while it is busy,* ____ *has to wait.*

If nothing comes to mind for the first gap, it is a function. If the second one says "everybody", cut it into smaller ones: one
for each seat, each room, each guest.

How that goes is the next page. [From an idea to a design](from-idea-to-design.md)

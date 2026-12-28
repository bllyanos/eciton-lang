# Tasks, tables and topics

Not everything is a server. Sometimes you only want an answer, or a place to look something up, or somebody to tell. In this chapter there are three smaller tools for three questions:

- How do I do several things at once? With a **task**.
- How can very many actors read the same thing? In a **table**.
- How do I tell something to whoever wants to know? Over a **topic**.

## Tasks

Your program has to ask three other servers for a price, and each takes a second. One after the other, that is three seconds. But most of that time is waiting, and one can wait for three things at once.

A task runs a function in an actor of its own, and gives back what comes out:

```swarm
fn count_words(text: String) Int, do: text |> strings.split(" ") |> lists.length

fn main() do
  words = tasks.async(() -> count_words("one two three"))
  io.print("goes on in the meantime")      # => goes on in the meantime
  match tasks.await(words) do
    Ok(n) -> io.print(n, "words")          # => 3 words
    Err(why) -> io.print("no answer:", why)
  end
end
```

`tasks.async` starts it and goes on. You get something like a ticket for the answer, and `tasks.await` hands in the ticket.

- `tasks.await` gives a `Result`. A task that crashed, or takes more than 5 seconds, is an `Err` that
  says why. A second argument is another limit.
- Only the actor that started a task can wait for it, and once. If that actor ends, its tasks end too.
- `spawn work()` is for what nobody waits for.

The three prices are a list, and for lists there is a shorter way. `tasks.map` is like `lists.map`, only that it does everything at once. The answers still come in the order of the list:

```swarm
fn slow_double(n: Int) Int do
  time.sleep(20)
  n * 2
end

fn main() do
  io.print([1, 2, 3] |> tasks.map(slow_double))      # => Ok([2, 4, 6])
end
```

## Tables

Now think of a list of exchange rates. It changes once an hour, and every request looks something up in it. If a server had it, all of them would queue, only to *read* something that is not even changing. That is
the wrong place to wait.

A table can be read by everybody at once, and still only one actor writes to it:

```swarm
server Rates(table: Table[String, Float]) do
  on Save(code: String, rate: Float), do: tables.put(table, code, rate)
end

fn main() do
  table: Table[String, Float] = tables.new()
  rates = spawn Rates(table)
  view = tables.view(table)

  call Save("USD", 16_500.0) on rates
  io.print(tables.get(view, "USD"))      # => Some(16500.0)
end
```

- **A `View` can only be read**, so the types say who writes. A `Table` goes wherever a `View` is
  wanted, and never the other way.
- **What goes in or comes out is a copy**, so actors still share nothing. A large value takes its time.
- **Every call is one step, and nothing holds two of them together.** Leave what depends on the value
  before to one server, or count with `tables.add`.
- **A table is there as long as anybody has it.** One that is made in `main` outlives a crash of the
  server that writes to it. It is only in memory: what has to stay belongs in a
  [database](storage.md).

Reads each second, 1,000 keys and 32 actors that look, on a Ryzen 5 5600G:

| | 1 core | 4 cores | 8 threads |
| --- | --- | --- | --- |
| One server with a map | 1.8 million | 1.5 million | 1.2 million |
| A table | 18 million | 53 million | 71 to 83 million |
| A table, with a write for every ten reads | 14 million | 35 million | 52 million |

Everybody at the same key is slower: 18 to 26 million, however many cores there are.

## Topics

The last one is about news. An order was paid. A page wants to show that, a cache has to forget the old one, and a dashboard counts it. Should the order know all of them? Then it would have to be changed whenever
somebody new is interested.

With a topic, it tells the topic, and that is all it knows. Whoever wants to hear about it listens:

```swarm
struct Order do
  id: Int
  is_paid: Bool = false
end

ORDERS: Topic[Order] = topics.topic("orders")

server Page do
  on Start, do: follow(self)
  on Changed(order: Order), do: io.print("order #{order.id} is paid: #{order.is_paid}")
end

fn follow(page: Address[Page]) do
  topics.watch(ORDERS, order -> page |> cast Changed(order))
end

fn main() do
  spawn Page()
  time.sleep(10)
  topics.publish(ORDERS, Order(id: 7, is_paid: true))
  time.sleep(10)      # => order 7 is paid: true
end
```

- **A topic has one type.** `ORDERS` only takes an `Order`, and whoever listens gets one. It can be anything
  but what only means something where it is, like functions and tables.
- **Nobody has to say goodbye.** Whoever listens is forgotten when its actor ends. `cast Close on watch` with
  what `watch` gave ends it before.
- **`publish` waits for nobody.** Up to 1,000 values or 16 MB wait for a listener that is slow. Then it loses the
  oldest, the log says so, and nobody else notices.
- **`topics.across_nodes("orders")` is for all nodes** of a [cluster](cluster.md#topics-on-all-nodes).

News are for those who listen at that moment. This is what to take for something else:

| | |
| --- | --- |
| It must not get lost, or has to be done once | [`jobs`](storage.md#jobs) |
| Everybody wants to know the last value, whenever they come | a table, or a server |
| Values that change on the disk | `kv.watch` |
| One actor that is known | `cast` |

Someone who has to know how things stand and then what changes listens first, and reads after that. The
other way around, what happens in between is missed.

One listener takes about 1.3 million small values each second, and 200 values reach 10,000 listeners in less
than half a second, on a Ryzen 5 5600G.

## Summary

- `tasks.map` does the same thing for many, all at once. `tasks.async` and `tasks.await` are for one thing on the side.
- A table is for what everybody reads and one actor writes.
- A topic is for news, when whoever tells them should not know who listens.
- For everything that has an owner, a server is still the right thing.

You have all the parts for programs that do many things at once. One more idea is missing before we build something large: how to say that different things [have something in common](protocols-and-traits.md).

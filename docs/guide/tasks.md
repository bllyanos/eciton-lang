# Tasks, tables and topics

Not everything is a server. Three smaller tools are for three questions: how do I do several things at once? How can very many read the
same? And how do I tell something to whoever wants to know?

## Tasks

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

- `tasks.await` gives a `Result`. A task that crashed, or takes more than 5 seconds, is an `Err` that
  says why. A second argument is another limit.
- Only the actor that started a task can wait for it, and once. If that actor ends, its tasks end too.
- `spawn work()` is for what nobody waits for.

`tasks.map` does something for every item of a list, all at once, and keeps the order:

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

A server answers one question after the other. That is right for most things. What very many actors
look up all the time can stand in a table instead:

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

One actor has news, and it does not know who wants them: a page that shows an order, a cache that holds an
old one, a dashboard. They all listen to a topic:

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

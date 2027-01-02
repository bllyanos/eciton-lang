# Tasks, tables and topics

Not everything is an actor. Sometimes you only want a result, or a place to look something up, or to announce an event. In this chapter there are three smaller tools for three questions:

- How do I do several things concurrently? With a **task**.
- How can very many actors read the same data? In a **table**.
- How do I publish an event to everybody who is interested? Over a **topic**.

## Tasks

Your program has to ask three other servers for a price, and each takes a second. One after the other, that is three seconds. But most of that time is waiting, and one can wait for three things at once.

A task runs a function in an actor of its own, and returns its result:

```eciton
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

`tasks.async` starts it and returns at once. You get a `Task`, which is a *future*: a handle for a result that is not there yet, like a ticket. `tasks.await` hands in the ticket, and waits for the result.

- `tasks.await` returns a `Result`. A task that crashed, or takes more than 5 seconds, is an `Err` that
  says why. A second argument sets another timeout.
- Only the actor that started a task can wait for it, and once. If that actor ends, its tasks end too.
- `spawn work()` is for work whose result nobody needs (*fire and forget*).

The three prices are a list, and for lists there is a shorter way. `tasks.map` is like `lists.map`, only that it runs all calls concurrently. The results still come in the order of the list:

```eciton
fn slow_double(n: Int) Int do
  time.sleep(20)
  n * 2
end

fn main() do
  io.print([1, 2, 3] |> tasks.map(slow_double))      # => Ok([2, 4, 6])
end
```

### Trying again

Another server can be busy for a moment. `tasks.retry` calls a function until it returns an `Ok`, and waits a little
longer each time:

```eciton
fn price() Result[String, String] do
  answer = http.get("https://prices.example.com/tea")?
  if answer.status >= 500 do Err("status #{answer.status}") else strings.from_bytes(answer.body) end
end

fn price_of_tea() Result[String, String], do: tasks.retry(4, price)
#| fn main() do
#|   _ = price_of_tea
#| end
```

Only repeat what may happen twice. A payment that timed out can still have been made.

## Tables

Now think of a list of exchange rates. It changes once an hour, and every request looks something up in it. If an actor had it, all of them would queue, only to *read* something that is not even changing. That is
the wrong place to wait.

A table is a key-value table in memory. All actors can read it concurrently, and still only one writes to it:

```eciton
actor Rates(table: Table[String, Float]) do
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
- **What goes in or comes out is a copy**, so actors still share nothing. Copying a large value takes its time.
- **Every call is atomic, but two calls together are not.** If a new value depends on the old one,
  leave that to one actor, or count with `tables.add`.
- **A table lives as long as any actor has it.** One that is created in `main` outlives a crash of the
  actor that writes to it. It is only in memory: persistent data belongs in a
  [database](storage.md).

Reads per second, with 1,000 keys and 32 actors that read, on a Ryzen 5 5600G:

| | 1 core | 4 cores | 8 threads |
| --- | --- | --- | --- |
| One actor with a map | 1.8 million | 1.5 million | 1.2 million |
| A table | 18 million | 53 million | 71 to 83 million |
| A table, with a write for every ten reads | 14 million | 35 million | 52 million |

If all of them read the same key, contention makes it slower: 18 to 26 million, however many cores there are.

## Topics

The last one is about events. An order was paid. A page wants to show that, a cache has to drop the old one, and a dashboard counts it. Should the order know all of them? Then it would have to be changed whenever
somebody new is interested.

A topic is for *publish/subscribe*: the order publishes the event to the topic, and that is all it knows. Everybody who is interested subscribes to the topic:

```eciton
struct Order do
  id: Int
  is_paid: Bool = false
end

ORDERS: Topic[Order] = topics.topic("orders")

actor Page do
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

- **A topic has one type.** `ORDERS` only takes an `Order`, and every subscriber gets one. It can be any type
  except those that only mean something on their own node, like functions and tables.
- **Nobody has to unsubscribe.** A subscription ends with its actor. `cast Close on watch` with
  what `watch` returned ends it before.
- **`publish` does not block.** Up to 1,000 values or 16 MB are buffered for a slow subscriber. Then it loses the
  oldest, the log says so, and nobody else notices.
- **`topics.across_nodes("orders")` is for all nodes** of a [cluster](cluster.md#distributed-topics).

An event only reaches those who are subscribed at that moment. For other needs there are other tools:

| | |
| --- | --- |
| It must not get lost, or has to be done once | [`jobs`](storage.md#jobs) |
| Everybody needs the latest value, whenever they ask | a table, or an actor |
| Changes of persistent values | `kv.watch` |
| One receiver that is known | `cast` |

If you need the current state and then every change, subscribe first, and read after that. The
other way around, you miss what changes in between. And let one actor pass both on: the
function in `topics.watch` runs in an actor of its own, so it could overtake the state that you read.
[Watching the seats](../learn/watching.md#from-the-hall-to-the-browser) shows it.

One subscriber receives about 1.3 million small values per second, and 200 values reach 10,000 subscribers in less
than half a second, on a Ryzen 5 5600G.

## Summary

- `tasks.map` runs a function for many items concurrently. `tasks.async` and `tasks.await` are for one thing in the background.
- A table is for data that many actors read and one writes.
- A topic is for events, when the publisher should not know its subscribers.
- For all state that has an owner, an actor is still the right thing.

You have all the parts of a concurrent program. One more idea is missing before we build something large: interfaces, which say that different types [have something in common](protocols-and-traits.md).

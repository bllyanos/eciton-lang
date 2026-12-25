# Tasks and tables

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

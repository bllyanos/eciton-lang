# The built-in types

To use a type well, it helps to know what it *is*. If somebody tells you that lists in Elixir are linked lists, you know at once why adding at the
front is cheap there and why the last item is far away. These pages do that for every type of swarm: what it looks like in memory, how you
write it and take it apart, what is cheap and what is not, and what has turned out to be a good habit.

| Type | In one sentence | Written | Taken apart |
| --- | --- | --- | --- |
| [`Int`](numbers.md) | a whole number with 64 bits, that crashes and never wraps around | `42` | `match n do 0 -> ...` |
| [`Float`](numbers.md#float) | fast, and nearly right | `2.5` | |
| [`Decimal`](numbers.md#decimal) | exact, for money | `Decimal("2.50")` | |
| [`U8`, `I32`, …](numbers.md#numbers-of-a-fixed-size) | whole numbers of a fixed size | `U8(200)` | `<<n: U8>>` |
| [`Bool`](bool.md) | `true` or `false`, and nothing that is like them | `true` | `if`, `match` |
| [`String`](strings.md) | a text in UTF-8, in one piece | `"tea"` | `"/users/" + id` |
| [`Bytes`](bytes.md) | bytes, and a window to them | `b"\x01"` | `<<size: U16 \| rest>>` |
| [`List`](lists.md) | a window to a row of items, and no linked list | `[1, 2]` | `[first \| rest]` |
| [`Map`](maps.md) | a hash table that remembers the order | `{"tea": 3}` | `for key, value in map` |
| [tuple](tuples.md) | a few values, by their place | `(1, "a")` | `a, b = pair` |
| [`Option`](options-and-results.md) | a value, or none | `Some(1)` | `Some(x)` |
| [`Result`](options-and-results.md#result) | a value, or why not | `Ok(1)` | `Ok(x)` |
| [functions](function-values.md) | code that can be handed over | `n -> n + 1` | |
| [`Address`](addresses.md) | the way to an actor | `spawn Room()` | |

## What they have in common

**Nothing changes them.** Every function gives a new value. When nobody else has the old one any more, swarm quietly reuses its memory. So you write as if everything were copied, and most of
the time nothing is.

**A name holds one word.** A small value, like a number, *is* that word. For everything else it is the way to an object in memory. So handing a list with a million items to a function costs as much as
handing over a number.

**They are counted.** Each object knows how many hold it, and goes when nobody does. There is no garbage collector, and no pause because of one.

**Actors share none of them.** A message is copied into the memory of whoever gets it. *That* is where a large value costs something.

**`==` compares what is in them**, however deep, and never where they are. An order, as for `<`, only numbers, texts and tuples of them have.

> The numbers on these pages were measured on a Ryzen 5 5600G with one actor. Yours will be others. What counts is which one is a hundred times another.

# Built-in types

To use a type well, it helps to know its representation. Once you know that lists in Elixir are singly linked lists, it is clear why prepending is O(1)
there and access by index is O(n). These pages do that for every built-in type of Tetramorium: its representation in memory, its literals, how to destructure it, the
complexity of its operations, and best practices.

| Type | Representation | Literal | Pattern |
| --- | --- | --- | --- |
| [`Int`](numbers.md) | a signed 64-bit integer; overflow is a crash | `42` | `0` |
| [`Float`](numbers.md#float) | a 64-bit floating-point number (IEEE 754) | `2.5` | |
| [`Decimal`](numbers.md#decimal) | an arbitrary-precision decimal | `Decimal("2.50")` | |
| [`U8`, `I32`, …](numbers.md#sized-integers) | sized integers, signed and unsigned | `U8(200)` | `<<n: U8>>` |
| [`Bool`](bool.md) | a boolean; there are no truthy values | `true` | `true` |
| [`String`](strings.md) | an immutable UTF-8 string | `"tea"` | `"/users/" + id` |
| [`Bytes`](bytes.md) | a binary: a slice of a byte buffer | `b"\x01"` | `<<size: U16 \| rest>>` |
| [`List`](lists.md) | a slice of a dynamic array, not a linked list | `[1, 2]` | `[first \| rest]` |
| [`Map`](maps.md) | an insertion-ordered hash table | `{"tea": 3}` |  |
| [tuple](tuples.md) | a fixed number of values of different types | `(1, "a")` | `a, b = pair` |
| [`Option`](options-and-results.md) | an optional value | `Some(1)` | `Some(x)` |
| [`Result`](options-and-results.md#result) | a value or an error | `Ok(1)` | `Ok(x)` |
| [functions](function-values.md) | first-class functions and closures | `n -> n + 1` | |
| [`Address`](addresses.md) | a typed reference to an actor (a pid) | `spawn Room()` | |

## Common properties

**They are immutable.** Every "update" returns a new value. If the old value is uniquely referenced, Tetramorium mutates it in place instead of copying it. You cannot observe the difference, only measure
it.

**A variable holds one machine word.** Numbers and booleans are stored in it directly, everything else is a pointer to an object on the heap. So passing a list with a million elements to a function costs as much as
passing a number.

**They are reference counted.** An object is freed as soon as its last reference is gone. There is no tracing garbage collector, and so there are no GC pauses. As values are immutable, there can be no reference cycles.

**Actors share no memory.** Each has its own heap, and a message is deep-copied to the heap of the receiver. *That* is where a large value costs something.

**Equality is structural.** `==` compares contents, however deep, and never identity. Only numbers, strings and tuples of them are ordered, as `<` and `lists.sort` need it.

> The numbers on these pages were measured on a Ryzen 5 5600G with one actor. Yours will be others. What counts is the order of magnitude.

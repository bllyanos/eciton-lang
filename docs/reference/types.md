# Types

Every value has a type, which is known before the program runs. It is written for parameters, for what
a function gives back, for fields and for messages. Everywhere else it is found out, and can be written
as `name: Type = value`.

## Types of the language

This is the short list. What each of them is like, and how to use it well, stands in [The built-in types](../types/index.md).

| Type | What it is |
| --- | --- |
| `Int` | a whole number with 64 bits |
| `Float` | a number with a decimal point, with 64 bits (IEEE 754) |
| `Decimal` | a number with exact decimals |
| `I8` to `I64`, `U8` to `U64` | whole numbers with exactly so many bits, with and without a sign |
| `Bool` | `true` or `false` |
| `String` | a text in UTF-8 |
| `Bytes` | bytes as they are |
| `Void` | nothing at all. A function that says no type gives it |
| `List[A]` | values of one type in a row |
| `Map[K, V]` | values that are found by a key |
| `(A, B)` | a tuple: a fixed number of values |
| `Option[A]` | a value that may be missing |
| `Result[A, E]` | what came out, or why it failed |
| `fn(A, B) C` | a function |
| `Address[S]` | what leads to a server, or to any that keeps a protocol |
| `Type[A]` | a type itself, for `reflection` |

## Numbers

- A result of `Int` that needs more than 64 bits is a crash, and so is dividing by zero.
- `/` drops the rest of whole numbers, towards zero. `%` takes the sign of the left side.
- `Int` turns into `Float` or `Decimal` by itself where they meet. Every other change is written out,
  like `math.to_int(2.7)` or `U8(200)`.
- The sizes mix neither with `Int` nor with each other. A number that does not fit is a crash.
- A `Decimal` is made from a text or a whole number. Only a division that never ends is cut off, after
  28 digits.

```swarm
-7 / 2                      # => -3
-7 % 2                      # => -1
1 + 0.5                     # => 1.5
Decimal("1.10") == Decimal("1.1")      # => true
U8(200) + 5                 # => 205
```

## Texts

A `String` never changes. One character is a code point, and positions start at 0, as in
`strings.slice`, `strings.find` and `strings.length`. All of them count from the beginning of the text. There is no
type for a single character: `strings.chars` gives a list of texts.

## Equal and smaller

- `==` compares what is in two values, never where they are. Values of two types that can never be
  equal do not compile. Maps are equal without looking at their order.
- `<` and the others work for numbers, texts, and tuples of them. For a tuple, the first parts that
  differ decide. Lists and structs have no order.
- Any value can be the key of a map.

## Struct

A type with one shape. Its fields are always given by name, in any order:

```swarm
struct Point do
  x: Int
  y: Int = 0
end

fn main() do
  io.print(Point(x: 1), Point(y: 2, x: 1) == Point(x: 1, y: 2))      # => Point { x: 1, y: 0 } true
end
```

- A default is worked out again for every value that needs it. It can use constants and functions, but
  not the other fields.
- `Point(x:)` is short for `Point(x: x)`.
- A field is read with a dot: `point.x`.
- The type instead of a value gives the field itself: `Point.x` is a `FieldOf[Point, Int]` of `reflection`,
  which knows its name and its notes. See [Looking at types yourself](../guide/data.md#looking-at-types-yourself).
  That works for structs and aliases of them, also with a module in front, as in `shapes.Point.x`. If a
  constant or a trait has that name, it is meant instead.

## Type

A type with several shapes. Each has a name, and may have fields:

```swarm
type Payment =
  | Cash(amount: Int)
  | Card(amount: Int, number: String)

fn main() do
  paid = Card(5, "1234")
  io.print(paid.amount)
  io.print(paid.number)      # error: only Card has `number`
end
```

- The fields can be given by name, or in their order without names. Those at the end that have a default
  can be left out.
- A field that every shape has can be read directly. For the others a [pattern](patterns.md) has to
  find out which shape it is.
- A type can contain itself, like a tree.

## Alias

`alias Seats = Int` is another name for the same type. Both mean the same everywhere.

## Newtype

`newtype UserId = Int` is a type of its own. `UserId(5)` makes one, and `id.value` or the pattern
`UserId(n)` takes the value out. It can do nothing that an `Int` can: no adding, and no mixing. It costs
nothing while the program runs.

## Option and Result

They are types with two shapes, which every program has:

```swarm
type Maybe[A] = Just(value: A) | Nothing            # what Option looks like
type Outcome[A, E] = Good(value: A) | Bad(why: E)   # what Result looks like
```

- `Some(1)` and `None` make an `Option`. `Ok(1)` and `Err("why")` make a `Result`.
- `Ok()` has no value, and is a `Result[Void, E]`.
- `?` takes the value out, or [leaves the function](expressions.md#leaving-with).
- A `Result` that nobody looks at does not compile. `_ = save()` ignores it on purpose.

## Types with the same name

A type of the program goes before one of the library. Where two imported modules have a type with the
same name, the module stands in front: `row: users.Row`, `Address[users.Store]`.

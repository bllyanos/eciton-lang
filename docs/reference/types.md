# Types

Eciton is statically typed: the type of every value is known at compile time. Type annotations are mandatory for
parameters, return values, fields and messages. Everywhere else types are inferred, and can be annotated
as `name: Type = value`.

## Built-in types

Semantics, performance and best practices of each are in [Built-in types](../types/index.md).

| Type | Values |
| --- | --- |
| `Int` | a signed 64-bit integer |
| `Float` | a 64-bit floating-point number (IEEE 754) |
| `Decimal` | an exact decimal number |
| `I8` to `I64`, `U8` to `U64` | fixed-size integers, signed and unsigned |
| `Bool` | `true` or `false` |
| `String` | a UTF-8 string |
| `Bytes` | a sequence of raw bytes |
| `Void` | no value. The return type of a function that declares none |
| `List[A]` | a sequence of values of one type |
| `Map[K, V]` | key-value pairs |
| `(A, B)` | a tuple: a fixed number of values |
| `Option[A]` | a value that may be absent |
| `Result[A, E]` | a success value or an error |
| `fn(A, B) C` | a function |
| `Address[S]` | the address of an actor, or of any that conforms to a protocol |
| `Type[A]` | a type as a value, for `reflection` |

## Numbers

- Integer overflow is a crash, and so is division by zero.
- Integer division with `/` truncates towards zero. `%` takes the sign of the dividend.
- `Int` is implicitly converted to `Float` or `Decimal` where one of them is expected. Every other type conversion is explicit,
  like `math.to_int(2.7)` or `U8(200)`.
- Fixed-size integers mix neither with `Int` nor with each other. Overflow is a crash.
- A `Decimal` is constructed from a string or an integer. Only the result of a non-terminating division is
  truncated, after 28 digits.

```eciton
-7 / 2                      # => -3
-7 % 2                      # => -1
1 + 0.5                     # => 1.5
Decimal("1.10") == Decimal("1.1")      # => true
U8(200) + 5                 # => 205
```

## Strings

A `String` is immutable. A character is a Unicode code point, and indices are zero-based, as in
`strings.slice`, `strings.find` and `strings.length`. All of them take O(n), as they count from the start of the
string. There is no character type: `strings.chars` returns a list of strings.

## Equality and ordering

- `==` is structural equality, never identity. Comparing two types that can never be equal does not compile. The
  order of a map does not matter for its equality.
- `<` and the other comparison operators work for numbers, strings, and tuples of them. Tuples are ordered
  lexicographically. Lists and structs have no order.
- Any value can be the key of a map.

## Struct

A product type with named fields. The constructor takes them by name, in any order:

```eciton
struct Point do
  x: Int
  y: Int = 0
end

fn main() do
  io.print(Point(x: 1), Point(y: 2, x: 1) == Point(x: 1, y: 2))      # => Point { x: 1, y: 0 } true
end
```

- A default is evaluated for every value that needs it. It can use constants and functions, but not the
  other fields.
- `Point(x:)` is shorthand for `Point(x: x)`.
- Fields are accessed with a dot: `point.x`.
- On the type instead of a value, the same syntax gives the field itself: `Point.x` is a `FieldOf[Point, Int]` of `reflection`,
  with its name and its annotations. See [Reflection](../guide/data.md#reflection).
  That works for structs and aliases of them, also with a qualified name, as in `shapes.Point.x`. A constant or a
  trait with that name takes precedence.

## Type (sum types)

A sum type (tagged union) with several variants. Each has a name, and may have fields:

```eciton
type Payment =
  | Cash(amount: Int)
  | Card(amount: Int, number: String)

fn main() do
  paid = Card(5, "1234")
  io.print(paid.amount)
  io.print(paid.number)      # error: only Card has `number`
end
```

- The arguments of a constructor are named or positional. Trailing fields with a default can be omitted.
- A field that every variant has can be accessed directly. The others need [pattern matching](patterns.md), and `Rect(..) as r` gives access to all fields of one variant.
- A type can be recursive, like a tree.

## Alias

`alias Seats = Int` is another name for the same type. Both are interchangeable everywhere.

## Newtype

`newtype UserId = Int` is a distinct, nominal type that wraps an `Int`. `UserId(5)` constructs one, and `id.value`
or the pattern `UserId(n)` unwraps it. It does not inherit the operations of `Int`: no arithmetic, and no mixing. It
has no cost at runtime.

## Option and Result

They are predefined generic sum types with two variants each:

```eciton
type Maybe[A] = Just(value: A) | Nothing            # what Option looks like
type Outcome[A, E] = Good(value: A) | Bad(why: E)   # what Result looks like
```

- `Some(1)` and `None` construct an `Option`. `Ok(1)` and `Err("why")` construct a `Result`.
- `Ok()` has no value, and is a `Result[Void, E]`.
- `?` unwraps the value, or [returns early](expressions.md#the-operator).
- An unused `Result` does not compile. `_ = save()` discards it explicitly.
- Neither does a value that nobody uses, like `lists.append(items, 1)` or `n == 1` alone on a line. Values never
  change, so such a line has no effect. Calls of your own functions and of actors can stand alone, as they may do
  something.

## Name resolution

A type of the program shadows one of the library. If two imported modules have a type with the same name, it must be
qualified: `row: users.Row`, `Address[users.Store]`.

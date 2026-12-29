# Generics, aliases and newtypes

You have used `List[Int]` and `Option[String]`. These are *generic types*: they have a *type parameter*, in brackets, so a list can have elements of any type.
Your own types and functions can be generic too.

## Generic structs

A web page often shows ten things at once, and a link to the next ten. The type of these things does not matter much:

```terium
struct Page[A] do
  items: List[A]
  more: Option[Int]
end

fn main() do
  names = Page(items: ["ada", "bob"], more: Some(2))
  prices = Page(items: [3, 5], more: None)
  io.print(lists.length(names.items), prices.more)      # => 2 None
end
```

`A` is the type parameter. It stands for a type that is not known yet. When you make a `Page` with strings, it is inferred to be a `Page[String]`, and nobody can
put a number into it.

## Trait bounds

Which of two values is larger? A generic function for that should work for numbers, and for strings too:

```terium
fn larger[T](a: T, b: T) T do
  if a > b do a else b end      # error: `T` can be any type
end
```

`T` could be anything, says the compiler, so `>` may not work on it. It could be a function, and who can say which of two functions is larger? So we have to *constrain* the type parameter to types that
have an order:

```terium
fn larger[T: Ord](a: T, b: T) T do
  if a > b do a else b end
end

fn main() do
  io.print(larger(3, 5), larger("a", "b"))      # => 5 b
end
```

`[T: Ord]` is a *trait bound*, and it is a contract in both directions. The caller has to pass a type with an order, and the function may use `>` in return.
`Num` is the trait of types with arithmetic, and `T: Num + Ord` requires both. You can define [traits](protocols-and-traits.md#traits) yourself, and they have
their own chapter.

All of this is resolved at compile time. Generics have no runtime cost.

## Alias or newtype

Here is a mistake that types should catch, and do not:

```terium
fn refund(ticket: Int, amount: Int) String, do: "ticket #{ticket} gets back #{amount}"

fn main() do
  io.print(refund(25, 1042))      # => ticket 25 gets back 1042
end
```

It should have been ticket 1042, and 25 back. Both are an `Int`, so the compiler is happy, and somebody gets a lot of money. A `newtype` wraps an existing type in a new, distinct
one:

```terium
newtype TicketId = Int

fn refund(ticket: TicketId, amount: Int) String, do: "ticket #{ticket.value} gets back #{amount}"

fn main() do
  io.print(refund(TicketId(1042), 25))      # => ticket 1042 gets back 25
end
```

Now nobody can mix them up. At runtime a `TicketId` is just the number, so the wrapper costs nothing.

### Unwrapping a newtype

A `newtype` does not inherit the operations of the type that it wraps. That makes sense for a ticket: what would ticket 7 plus ticket 8 be? But take the level of a player in a game. There you do need
arithmetic:

```terium
newtype Level = Int

fn main() do
  io.print(Level(9) + 1)      # error: cannot apply `+` to Level and Int
end
```

There are two ways to unwrap the number, `.value` and a pattern. The name of the type is the constructor, which wraps it again:

```terium levels.terium "Out of a newtype, and into it again"
newtype Level = Int

fn up(level: Level) Level, do: Level(level.value + 1)

fn title(level: Level) String
fn title(Level(n)) when n >= 10, do: "boss"
fn title(_), do: "rookie"

fn main() do
  level = up(Level(9))
  io.print(level.value, title(level))      # => 10 boss
end
```

Keep such steps in a few functions like `up`, next to the type. Then the rest of the program says `up(level)`, and nobody adds a price to a level by mistake.

If you only want a shorter name for a long type, that is an `alias`: `alias Stock = Map[String, Int]`. It is the same type with another name, and gives you
no extra type safety.

## Summary

- A struct is for what belongs together, and its fields are always named.
- A `type` is a sum type: a value is one of several variants, and exhaustiveness checking finds every `match` that forgot one.
- A value that may be absent is an `Option`. There is no `null`.
- Design types so that illegal states are unrepresentable. Then nobody has to check for them.
- A type parameter, like `[A]`, makes a type or a function generic, and a trait bound, like `[T: Ord]`, says what its types have to support.

To practice: how would you write down a playing card? Then a poker hand, and a function that says whether all cards are of the same suit.

Orders can be refused, and files can be missing. We have used `Result` for that without much ado. Now let us [look at it properly](errors.md).

# Types with open parts

You have used `List[Int]` and `Option[String]`. The part in brackets is open: a list can be one of anything. Your own types and functions can do that
too.

## A struct for anything

A web page often shows ten things at once, and a link to the next ten. It does not matter much what these things are:

```swarm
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

`A` stands for a type that is not known yet. When you make a `Page` with texts, it is a `Page[String]`, and nobody can put a number into it.

## A function that needs something

Which of two values is larger? A function for that should work for numbers, and for texts too:

```swarm
fn larger[T](a: T, b: T) T do
  if a > b do a else b end      # error: `T` can be any type
end
```

`T` could be anything, says the compiler, so `>` may not work on it. It could be a function, and who can say which of two functions is larger? So we have to ask for a type that
*has* an order:

```swarm
fn larger[T: Ord](a: T, b: T) T do
  if a > b do a else b end
end

fn main() do
  io.print(larger(3, 5), larger("a", "b"))      # => 5 b
end
```

`[T: Ord]` is a promise in both directions. Whoever calls it has to bring a type with an order, and the function may use `>` in return. `Num` is
what one can calculate with, and `T: Num + Ord` asks for both. You can make such promises yourself: they are called
[traits](protocols-and-traits.md#traits), and have their own chapter.

All of this is worked out when the program is compiled. There is no price to pay while it runs.

## Another name, or a type of its own

Here is a mistake that types should catch, and do not:

```swarm
fn refund(ticket: Int, amount: Int) String, do: "ticket #{ticket} gets back #{amount}"

fn main() do
  io.print(refund(25, 1042))      # => ticket 25 gets back 1042
end
```

It should have been ticket 1042, and 25 back. Both are an `Int`, so the compiler is happy, and somebody gets a lot of money. A `newtype` makes the two
different:

```swarm
newtype TicketId = Int

fn refund(ticket: TicketId, amount: Int) String, do: "ticket #{ticket.value} gets back #{amount}"

fn main() do
  io.print(refund(TicketId(1042), 25))      # => ticket 1042 gets back 25
end
```

Now nobody can mix them up. A `TicketId` is a number while the program runs, so this costs nothing.

### Getting the number back

A `newtype` can do nothing that the type inside of it can. That makes sense for a ticket: what would ticket 7 plus ticket 8 be? But take the level of a player in a game. That is something to
calculate with:

```swarm
newtype Level = Int

fn main() do
  io.print(Level(9) + 1)      # error: cannot apply `+` to Level and Int
end
```

There are two ways to the number inside, `.value` and a pattern. The name of the type puts it back in:

```swarm levels.swr "Out of a newtype, and into it again"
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

If you only want a shorter word for a long type, that is an `alias`: `alias Stock = Map[String, Int]`. It is the same type with another name, and protects
from nothing.

## Summary

- A struct is for what belongs together, and its fields are always named.
- A `type` is for one of several shapes, and the compiler finds every place that forgot one.
- What may be missing is an `Option`. There is no `null`.
- Design types so that nonsense cannot be written down. Then nobody has to check for it.
- An open part, like `[A]`, makes something work for many types, and `[T: Ord]` says what these have to be able to do.

To practice: how would you write down a playing card? Then a poker hand, and a function that says whether all cards are of the same suit.

Orders can be refused, and files can be missing. We have used `Result` for that without much ado. Now let us [look at it properly](errors.md).

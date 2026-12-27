# Data types

## A struct

```swarm
struct User do
  name: String
  age: Int
  role: String = "member"
end

fn main() do
  ada = User(name: "Ada", age: 36)
  older = ada with (age: 37)
  io.print(older.name, older.age, older.role)      # => Ada 37 member
end
```

- The names of the fields are always written, so nobody mixes up two of the same type.
- `with` gives a new value with some fields changed. The old one stays as it was.
- `User(name:)` is short for `User(name: name)`.
- Two values are equal if all of their fields are.

## One of several shapes

A `type` lists every shape that a value can have:

```swarm
type Shape =
  | Rect(width: Int, height: Int)
  | Square(side: Int)
  | Dot

fn area(shape: Shape) Int
fn area(Rect(w, h)), do: w * h
fn area(Square(side:)), do: side * side
fn area(Dot), do: 0

fn main() do
  io.print(area(Rect(3, 4)), area(Rect(height: 4, width: 3)), area(Dot))      # => 12 12 0
end
```

A shape can go without the names of its fields, like a message to a server. If a shape is added later,
the compiler shows every place that does not know it yet:

```swarm
type Payment =
  | Cash
  | Card(number: String)

fn name_of(payment: Payment) String do
  match payment do      # error: `Card(..)` not covered
    Cash -> "cash"
  end
end
```

## Something that may be missing

There is no `null`. An `Option` is `Some(value)` or `None`, and has to be looked at before the value
can be used:

```swarm
struct User do
  name: String
  email: Option[String] = None
end

fn contact(user: User) String do
  match user.email do
    Some(email) -> email
    None -> "nobody knows"
  end
end

fn main() do
  io.print(contact(User(name: "Ada", email: Some("ada@example.com"))))      # => ada@example.com
  io.print(contact(User(name: "Linus")))                                    # => nobody knows
  io.print(options.unwrap_or(None, 3))                                      # => 3
end
```

## Another name, or a type of its own

```swarm
alias Seats = Int
newtype TicketId = Int

fn show(id: TicketId, seats: Seats) String, do: "#{id.value}: #{seats}"

fn main() do
  io.print(show(TicketId(7), 2))      # => 7: 2
end
```

An `alias` is only another word for the same type. A `newtype` is a type of its own, so nobody can
hand over the wrong number by mistake. It costs nothing while the program runs.

## Types with open parts

```swarm
struct Page[A] do
  items: List[A]
  more: Option[Int]
end

fn larger[T: Ord](a: T, b: T) T do
  if a > b do a else b end
end

fn main() do
  page = Page(items: ["a", "b"], more: Some(2))
  io.print(lists.length(page.items), larger(3, 5), larger("a", "b"))      # => 2 5 b
end
```

`[T: Ord]` says what the function needs: something with an order. `Num` is what one can calculate
with, and `T: Num + Ord` asks for both. [Traits](protocols-and-traits.md#traits) add more of them.

## An example: an order that cannot be wrong

An order is new, then paid, then sent. A first try has a field for all that might be known:

```swarm
struct Order do
  is_paid: Bool = false
  is_sent: Bool = false
  parcel: String = ""
end

fn main() do
  strange = Order(is_sent: true)      # sent, not paid, and nobody knows the parcel
  io.print(strange.parcel == "")      # => true
end
```

That compiles, so one day it will happen. With shapes there is no way to write it down:

```swarm
type Order =
  | New
  | Paid(at: String)
  | Sent(paid_at: String, parcel: String)

fn send(order: Order, parcel: String) Result[Order, String]
fn send(Paid(at), parcel), do: Ok(Sent(paid_at: at, parcel:))
fn send(New, _), do: Err("it is not paid")
fn send(Sent(_, old), _), do: Err("it is on its way already, as #{old}")

fn main() do
  io.print(send(New, "P7"))                                   # => Err("it is not paid")
  io.print(send(Paid("monday"), "P7"))                        # => Ok(Sent("monday", "P7"))
end
```

Only a paid order can become a sent one, and a sent one always has its parcel. Nobody has to check that anywhere else. If you
find yourself writing "this field is only set if that one is `true`", it is time for a `type`.

The seats of [the ticket shop](../learn/ten-minutes.md) go the same way.

# One of several shapes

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
  io.print(area(Rect(3, 4)), area(Square(5)), area(Dot))      # => 12 25 0
end
```

A `Shape` is a `Rect`, a `Square` or a `Dot`. Each of them has its own parts, and a `Dot` has none at all. Other languages call this an enum with
data, a sum type or a tagged union.

You get at the parts with a pattern, and only there. There is no `shape.width`, because a `Dot` does not have one. To ask for the width, you first
have to find out what it is.

## The compiler makes a list for you

Shapes really shine when a program changes. Your shop took only cash. Now it takes cards too, and so somebody adds a line to the type:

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

Every place in the program that has not heard of cards yet is now a mistake, with a file and a line. You go through them one by one, and when
the compiler has nothing more to say, you are done. Nobody has to remember where payments were used.

> For this to work, avoid `_ ->` in a `match` on your own types. It says *everything else*, and that includes the shapes that nobody has thought
> of yet.

## Option is one of these

You have met `Some` and `None` a few times. There is no magic behind them. `Option` is a type of the library, with two shapes: `Some(value)` and `None`.

What makes it useful is what is *not* there. swarm has no `null`, so a `String` is always a text. If it can be missing, the type says so, and only then
do you have to look:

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
end
```

What if you do forget?

```swarm
stock = {"tea": 3}
io.print(maps.get(stock, "tea") + 1)      # error: cannot apply `+` to Option[Int] and Int
```

The compiler does not say that something *is* missing. It says that something *could* be. That is the difference between a message on your screen
today, and one from a customer next month.

Often there is a good value to go on with, and then it is shorter:

```swarm
stock = {"tea": 3}
maps.get(stock, "jam") |> options.unwrap_or(0)      # => 0
```

## An order that cannot be wrong

Now let us use it to design something. An order is new, then it gets paid, then it is sent. A first try has a field for everything that one might
want to know:

```swarm "An order with many flags"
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

This compiles, and that is the trouble. An order that was sent, but not paid, and has no parcel, makes no sense. But the type allows it, so one day it will
happen. Then every function that gets an order has to ask itself whether it is one of the strange ones.

With shapes, there is no way to write down a strange one:

```swarm "An order with three shapes"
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

Only a paid order can become a sent one, and a sent one always has its parcel. Nobody has to check that anywhere else.

You can use this as a rule of thumb. When you find yourself writing *this field is only set if that one is `true`*, it is time for a `type`.

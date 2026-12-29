# Protocols and traits

A shop tells people when their parcel is on the way. Some want a mail, some a message on their phone, and in a test it should only be written down somewhere. The part that says *your parcel is on the way* does
not want to know which one it is.

Tetramorium has two kinds of interfaces for that. A *protocol* is an interface for the messages of actors, and a *trait* is one for functions on data.

## Protocols

A protocol declares messages. Every actor that accepts all of them implements it. It does not have to say so, or even know that the protocol exists. This is called *structural typing*, and it works like an interface in TypeScript:

```terium
protocol Receiver do
  on Received(data: String)
  on Seen Int
end

actor Printer do
  state seen: Int = 0

  on Received(data: String) do
    io.print("got", data)
    next with (seen: seen + 1)
  end

  on Seen Int, do: seen
  on Clear, do: next with (seen: 0)
end

fn greet(to: Address[Receiver]) Int do
  to |> cast Received("hello") |> call Seen
end

fn main() do
  io.print(greet(spawn Printer()))
end
```

```output
got hello
1
```

`greet` takes the address of any actor that implements `Receiver`. The printer can do more than that, but not through the protocol: `greet` cannot send `Clear`. A registry can hold a protocol too, as in `registry receivers: Receiver`.

This is most useful for tests. Give the shop a *mock*, an actor that only records the messages it gets, and then ask it what there was. No mail has to be sent for that.

## Traits

Data has no messages, but functions. A trait declares functions that many types can implement, each in its own way. An `impl` is the implementation for one type:

```terium
trait Shape do
  fn area(shape: Self) Float
end

struct Circle do
  radius: Float
end

impl Shape for Circle do
  fn area(circle), do: 3.0 * circle.radius * circle.radius
end

impl Shape for List[T: Shape] do
  fn area(items), do: items |> lists.map(Shape.area) |> lists.sum
end

fn twice[T: Shape](shape: T) Float, do: Shape.area(shape) * 2.0

fn main() do
  circle = Circle(radius: 2.0)
  io.print(Shape.area(circle), twice([circle, circle]))      # => 12.0 48.0
end
```

Look at the second `impl`. A list of shapes has an area too, namely that of all of them together. And as the list in it is a shape again, this works for lists of lists as well.

- Its functions are qualified with the name of the trait: `Shape.area(x)`, or `x |> Shape.area`.
- An impl takes its signatures from the trait, and stands in the file of the trait or of the type.
- `[T: Shape]` is a *trait bound*: `T` can be any type that implements `Shape`. `[T: Shape + Ord]` asks for
  several traits at once.
- A trait is not the type of a value. For a list of different shapes, make a sum type (`type`) out of them.
- Which impl runs is known at compile time (*static dispatch*), so it costs nothing at runtime.

There are longer examples in `programs/protocols.terium` and `programs/traits.terium`.

## Which one do I need?

If the things that you want to abstract over are actors, and you send them messages, it is a protocol. If they are values, and you call functions on them, it is a trait.

And often it is neither. If you know all the cases, and they are your own, a [`type` with variants](variants.md) is simpler, and the exhaustiveness check of the compiler tells you when you forget one. A trait is for when *others* should be able
to add more.

## Summary

- A protocol declares messages, and every actor that accepts them all implements it by itself.
- A trait declares functions, and an `impl` implements them for a type.
- `[T: Shape]` is a bound: it asks for a type that implements the trait.
- If you know all cases, use a sum type.

These were the chapters about the language. It is time to put it to work. In the next one, we [open a shop](../learn/index.md).

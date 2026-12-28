# Protocols and traits

A shop tells people when their parcel is on the way. Some want a mail, some a message on their phone, and in a test it should only be written down somewhere. The part that says *your parcel is on the way* does
not want to know which one it is.

swarm has two ways to say what different things have in common. A *protocol* is about the messages of servers, and a *trait* about functions on data.

## Protocols

A protocol names messages. Every server that accepts all of them fits. It does not have to say so, or even know that the protocol exists, just like an interface in TypeScript:

```swarm
protocol Receiver do
  on Received(data: String)
  on Seen Int
end

server Printer do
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

`greet` takes the address of anybody who can receive something. The printer can do more than that, but not through the protocol: `greet` cannot send `Clear`. A registry can hold a protocol too, as in `registry receivers: Receiver`.

This is most useful for tests. Give the shop a server that only collects what it gets, and then ask it what there was. No mail has to be sent for that.

## Traits

Data has no messages, but functions. A trait names functions that types can have, each in its own way. An `impl` has them for one type:

```swarm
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

- Its functions are called by the name of the trait: `Shape.area(x)`, or `x |> Shape.area`.
- An impl takes its types from the trait, and stands in the file of the trait or of the type.
- `[T: Shape + Ord]` asks for several things at once.
- A trait is no type of a value. For a list of different shapes, make a `type` out of them.
- Which impl runs is known when the program is compiled, so it costs nothing.

There are longer examples in `programs/protocols.swr` and `programs/traits.swr`.

## Which one do I need?

If the things that you want to treat alike *do* something by themselves, and you send them messages, it is a protocol. If they are values, and you want to know something about them, it is a trait.

And often it is neither. If you know all the cases, and they are your own, a [`type` with shapes](variants.md) is simpler, and the compiler tells you when you forget one. A trait is for when *others* should be able
to add more.

## Summary

- A protocol names messages, and every server that accepts them all fits by itself.
- A trait names functions, and an `impl` has them for a type.
- `[T: Shape]` asks for a type that has them.
- If you know all cases, use a `type`.

These were the chapters about the language. It is time to put it to work. In the next one, we [open a shop](../learn/index.md).

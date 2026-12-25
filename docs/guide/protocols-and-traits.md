# Protocols and traits

Both say what different things have in common. A protocol is about the messages of servers, and a
trait about functions on data.

## Protocols

A protocol names messages. Every server that accepts them all has an address that fits, without
saying so, like an interface in TypeScript:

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

The server may accept more, but not through the protocol: `greet` cannot send `Clear`. A registry can
hold a protocol too: `registry receivers: Receiver`.

## Traits

A trait names functions that types can have, each in its own way. An `impl` has them for one type:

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

- Its functions are called by the name of the trait: `Shape.area(x)`, or `x |> Shape.area`.
- An impl takes its types from the trait, and stands in the file of the trait or of the type.
- `[T: Shape + Ord]` asks for several things at once.
- A trait is no type of a value. For a list of different shapes, make a `type` out of them.
- Which impl runs is known when the program is compiled, so it costs nothing.

There are longer examples in `programs/protocols.swr` and `programs/traits.swr`.

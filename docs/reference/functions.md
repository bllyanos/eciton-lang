# Functions and generics

## Declaration

```swarm
fn area(width: Int, height: Int) Int do
  width * height
end

fn hello(name: String), do: io.print("hello", name)
```

- Every parameter has a type. What comes out has one too, or the function gives nothing (`Void`).
- Arguments go by their place.
- The same name with another number of parameters is another function.
- `pub fn` can be used by other modules.

## Versions

A function can have a version for each case. A line without a body says the types, and the versions
stand right below it, with [patterns](patterns.md) in place of the parameters:

```swarm
fn fact(n: Int) Int
fn fact(0), do: 1
fn fact(n) when n > 0, do: n * fact(n - 1)
fn fact(_), do: panic("no such number")

fn main(), do: io.print(fact(5))      # => 120
```

They are tried from top to bottom. A case that is missing does not compile, and neither does a version
that can never run.

## Functions without a name

```swarm
add = [1, 2, 3] |> lists.reduce(0, (sum, n) -> sum + n)
io.print(add)      # => 6

[3, 4] |> lists.for_each(n -> do
  double = n * 2
  io.print(double)
end)
```

```output
6
6
8
```

- Their types follow from where they are used, and cannot be written.
- Where a function of one value is wanted, one with several names takes a tuple with as many parts:
  `lists.map(pairs, (key, value) -> value)` is `lists.map(pairs, pair -> pair[1])`. `_` stands for a part that
  is not needed. Where several values come, each name is one of them, as always.
- Any of these can be taken apart itself, as deep as wanted: `(sum, (key, value)) -> sum + value`. A name for a part
  that nobody uses is a mistake.
- They can use every name around them.
- `return` and `?` leave them, and not the function around them.
- The name of a function is a value too: `lists.map(names, strings.upper)`.
- Written as a type, a function is `fn(Int, Int) Int`.

## A function that calls itself

A call at the very end takes no room, so it can go on forever. That also holds for
`[x | itself(...)]` and `text + itself(...)`. Others can go very deep, until the stack of 16 MB is full,
which is a crash.

## Generic functions

```swarm
fn swap[A, B](pair: (A, B)) (B, A) do
  match pair do
    (a, b) -> (b, a)
  end
end

fn largest[T: Ord](list: List[T]) Option[T], do: lists.sort(list) |> lists.last

fn main() do
  io.print(swap((1, "a")), largest([3, 9, 4]))      # => ("a", 1) Some(9)
end
```

- The types in `[ ]` are found out from the arguments, and never written in a call.
- Nothing is known about a value of such a type, so it can only be handed on, compared with `==`, and
  written.
- A bound says what it can do. `Ord` has an order, `Num` is a number that one can calculate with, and any
  trait can stand there. `T: Num + Ord` asks for several.
- There is one copy of the machine code for every set of types, so this costs nothing while it runs.
- `List[Int]` is no `List[Float]`.

## Traits

```swarm
trait Titled do
  fn title(item: Self) String
end

struct Book do
  name: String
end

impl Titled for Book do
  fn title(book), do: book.name
end

fn shout[T: Titled](item: T) String, do: strings.upper(Titled.title(item))

fn main(), do: io.print(shout(Book(name: "Emma")))      # => EMMA
```

- `Self` is the type that has the trait. Every function takes at least one value of it, which decides
  which impl runs.
- An impl has all functions of the trait and no others, and can leave out their types. There is one for
  every pair of trait and type.
- It stands in the module of the trait, or in that of the type. Types of the language, like `Int`, get
  theirs next to the trait.
- A type that holds others can ask something of them: `impl Titled for List[T: Titled]`.
- Functions of a trait are called by its name, `Titled.title(x)`. A module that imports the one with the
  trait can use it without the name of the module.
- A trait is no type of a value, so no list can hold different types that have it.

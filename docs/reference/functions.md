# Functions and generics

## Declaration

```eciton
fn area(width: Int, height: Int) Int do
  width * height
end

fn hello(name: String), do: io.print("hello", name)
```

- Parameter types are mandatory. Without a return type, the function returns `Void`.
- Arguments are positional.
- Functions are distinguished by name and arity: the same name with a different number of parameters is a different
  function.
- `pub fn` is visible to other modules.

## Clauses

A function can have several clauses. A signature without a body declares the types, and the clauses follow
directly below it, with [patterns](patterns.md) in place of the parameters:

```eciton
fn fact(n: Int) Int
fn fact(0), do: 1
fn fact(n) when n > 0, do: n * fact(n - 1)
fn fact(_), do: panic("no such number")

fn main(), do: io.print(fact(5))      # => 120
```

They are tried from top to bottom. The clauses must be exhaustive, and an unreachable clause does not compile.

## Anonymous functions

```eciton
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

- Their types are inferred from the context, and cannot be annotated.
- Where a function with one parameter is expected, a lambda with several parameters destructures a tuple:
  `lists.map(pairs, (key, value) -> value)` is `lists.map(pairs, pair -> pair[1])`. `_` ignores an
  element. Where a function with several parameters is expected, each one is an ordinary parameter.
- Parameters can be tuple patterns, nested as deep as needed: `(sum, (key, value)) -> sum + value`. An unused
  variable in such a pattern is an error.
- The body can also send a message: `() -> cast Add(1) on counter`.
- They are closures, and can capture every variable in scope.
- `return` and `?` return from them, and not from the enclosing function.
- Named functions are first-class values too: `lists.map(names, strings.upper)`.
- A function type is written `fn(Int, Int) Int`.

## Recursion and tail calls

Tail calls are optimized: they use no stack, so the recursion can go on forever. That also holds for
`[x | itself(...)]` and `text + itself(...)`. Other recursion can go very deep, until the stack of 16 MB
overflows, which is a crash.

## Generic functions

```eciton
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

- The type parameters in `[ ]` are inferred from the arguments, and never written in a call.
- A value of an unbounded type parameter can only be passed on, compared with `==`, and printed.
- A bound adds operations. `Ord` allows ordering, `Num` allows arithmetic, and any trait can be a bound.
  `T: Num + Ord` combines several.
- Generics are monomorphized: every set of types gets its own machine code, so there is no cost at runtime.
- `List[Int]` is no `List[Float]`.

## Traits

```eciton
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

- `Self` is the implementing type. Every function has at least one parameter of it, which selects the impl.
- An impl defines all functions of the trait and no others, and can omit their types. There is one impl for
  every pair of trait and type.
- An impl belongs in the module of the trait, or in that of the type (the orphan rule). For built-in types, like
  `Int`, it belongs next to the trait.
- An impl for a generic type can have bounds: `impl Titled for List[T: Titled]`.
- Trait functions are qualified with the trait, `Titled.title(x)`. A module that imports the one with the trait can
  use it without the name of the module.
- A trait is not the type of a value (there are no trait objects), so no list can hold different types that
  implement it.

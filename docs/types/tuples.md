# Tuples

**Representation:** a fixed-size, heterogeneous group of values, identified by their position. The type of `(1, "a")` is `(Int, String)`. It is one heap object with its elements stored contiguously.

## Construction and destructuring

```terium
pair = (3, "tea")
count, name = pair
io.print(count, name)          # => 3 tea
```

The arity is part of the type, so a tuple pattern is irrefutable and needs no `match`. It also works in `for` and in the parameters of an anonymous function, and patterns can be nested:

```terium
stock = [("tea", 3), ("jam", 0)]
for (name, count) in stock do
  io.print(name, count)
end
places = [(1, (2, 3))]
places |> lists.map((a, (b, c)) -> a + b + c) |> io.print
```

```output
tea 3
jam 0
[6]
```

There is no access by index like `pair.0`. To ignore an element, use the wildcard `_`: `count, _ = pair`.

## Semantics

**Tuples are ordered lexicographically.** That is the shortest way to sort by several criteria. Negate a number for descending order:

```terium
people = [("ada", 36), ("bob", 36), ("eve", 20)]
people |> lists.sort_by((name, age) -> (-age, name))      # => [("ada", 36), ("bob", 36), ("eve", 20)]
```

**They work as composite keys** of a map, as in `{(x, y): "a rook"}`.

**To match on several values at once**, match on a tuple. The compiler checks that the combinations are exhaustive:

```terium
fn meet(a: Option[Int], b: Option[Int]) Int do
  match (a, b) do
    (Some(x), Some(y)) -> x + y
    (Some(x), None) -> x
    (None, Some(y)) -> y
    (None, None) -> 0
  end
end

fn main(), do: io.print(meet(Some(3), None))      # => 3
```

## Best practices

- **Keep them small**: two elements, at most three. Beyond that, positions are hard to remember.
- **Avoid them in public APIs.** A [struct](../guide/data-types.md) has named fields: `Size(width:, height:)` documents itself, and `(Int, Int)` does not.
- **Use them for intermediate values**: in a pipeline, for two return values of a private function, for the entries of a map.

Where Elixir uses the tagged tuple `{:ok, value}`, Tetramorium has [`Result`](options-and-results.md#result), and the compiler checks that the error case is handled.

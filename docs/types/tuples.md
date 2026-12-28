# Tuples

**What it is:** a fixed number of values, each with a type of its own, known by their place. `(1, "a")` is an `(Int, String)`. In memory it is one object with its parts side by side.

## Writing it, and taking it apart

```swarm
pair = (3, "tea")
count, name = pair
io.print(count, name)          # => 3 tea
```

As the compiler knows how many parts there are, this needs no `match`. It works wherever a value arrives: in `for`, in the parameters of a function without a name, and also when they stand in each other:

```swarm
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

There is no `pair.0`. If you want only one part, leave out the other with `_`: `count, _ = pair`.

## What is special

**They have an order**: the first parts that differ decide. That is the shortest way to sort by several things. A minus turns a number around:

```swarm
people = [("ada", 36), ("bob", 36), ("eve", 20)]
people |> lists.sort_by((name, age) -> (-age, name))      # => [("ada", 36), ("bob", 36), ("eve", 20)]
```

**They are good keys**, as in `{(x, y): "a rook"}`.

**A `match` on two values** is a match on a tuple, and the compiler checks that no pair is missing:

```swarm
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

## Good habits

- **Two, at most three parts.** After that nobody knows any more what the second one was.
- **Not for what others see.** What a module gives to others deserves the names of a [struct](../guide/data-types.md). `(Int, Int)` says nothing, and `Size(width:, height:)` does.
- **Good for the way in between**: a pair in a chain, two results of a small function, the entries of a map.

In Elixir one writes `{:ok, value}`. In swarm that is no tuple, but a [`Result`](options-and-results.md#result), and the compiler sees to it that nobody forgets the other case.

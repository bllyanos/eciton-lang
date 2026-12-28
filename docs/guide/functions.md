# Functions

You have seen `main` many times now. Here are two functions that take something, and give something back:

```swarm
fn total(price: Int, count: Int) Int do
  price * count
end

fn half(n: Int) Int, do: n / 2

fn main() do
  io.print(total(4, 3), half(9))      # => 12 4
end
```

The types of the parameters have to be written, and so does the type of what comes out, right behind the parentheses. Inside of a function
the compiler finds out everything by itself. Why not everywhere? Because the first line of a function is a promise to those who call it, and
they should be able to read it without the rest.

There is no `return` in `total`. The last expression of a function is what comes out. `return` is there for leaving earlier. And if a function
has only one line, `, do:` saves you the `end`.

A function that has no type behind its parentheses gives nothing. That is how `main` works.

## A version for each case

Imagine the price list of a small shop. Tea costs 4 and jam 7, but whoever takes more than ten jars pays 6. With `if` you could write that. But
you can also write it down as it hangs on the wall:

```swarm
fn price(item: String, count: Int) Int
fn price("tea", count), do: count * 4
fn price("jam", count) when count > 10, do: count * 6
fn price("jam", count), do: count * 7
fn price(_, _), do: 0

fn main() do
  io.print(price("tea", 2), price("jam", 20), price("soap", 1))      # => 8 120 0
end
```

`price` has four versions. The types stand once, in the line above them. When somebody calls it, the versions are tried from top to bottom,
and the first that fits is taken. So the order matters: if the two lines of the jam changed places, nobody would ever get the 6.

What if the last line were missing? Then there would be no answer for soap:

```swarm
fn price(item: String, count: Int) Int      # error: `price` is not exhaustive
fn price("tea", count), do: count * 4
fn price("jam", count), do: count * 7
```

That is the same check as for a `match`. Every value that can come has to have a place to go. What can stand between the parentheses is
called a *pattern*, and there are [many of them](../reference/patterns.md).

## Functions as values

A function is a value like any other. You can give it to another function:

```swarm
fn twice(n: Int, f: fn(Int) Int) Int, do: f(f(n))

fn main() do
  io.print(twice(3, n -> n * 10))                               # => 300
  io.print([1, 2, 3] |> lists.filter(n -> n != 2))              # => [1, 3]
  io.print(["a", "b"] |> lists.map(strings.upper))              # => ["A", "B"]
end
```

`fn(Int) Int` is the type of a function that takes an `Int` and gives one. `n -> n * 10` *is* such a function, without a name, because it is only
needed once. If there is a function with a name already, like `strings.upper`, just hand that over.

When what arrives is a tuple, you can take it apart right there, and `_` leaves a part out:

```swarm
stock = [("tea", 3), ("jam", 0), ("milk", 1)]
there = stock |> lists.filter((_, count) -> count > 0)
io.print(there |> lists.map((name, count) -> "#{count} #{name}"))      # => ["3 tea", "1 milk"]
```

Next to other values, the tuple keeps parentheses of its own:

```swarm
#| stock = [("tea", 3), ("jam", 0), ("milk", 1)]
io.print(stock |> lists.reduce(0, (sum, (_, count)) -> sum + count))      # => 4
```

## Later, but surely

Sometimes a function starts with something that has to be undone at the end: a file is opened, a light is switched on. It is easy to forget, most
of all if there are several ways out. `defer` puts it off until the function ends, however it ends:

```swarm
fn work() do
  defer io.print("cleaned up")
  io.print("working")
end

fn main() do
  work()
end
```

```output
working
cleaned up
```

It even runs if the function crashes. So write it right below what it belongs to, and forget about it.

## What does the parcel cost?

Here are the rules of a post office. Letters cost 1. Parcels up to 2 kg cost 5, up to 10 kg they cost 9, and heavier ones are not taken. Whoever sends
more than ten things pays a tenth less.

```swarm parcels.swr "Every rule is a line"
fn price(kind: String, kilos: Int) Option[Int]
fn price("letter", _), do: Some(1)
fn price("parcel", kilos) when kilos <= 2, do: Some(5)
fn price("parcel", kilos) when kilos <= 10, do: Some(9)
fn price(_, _), do: None

fn total(prices: List[Int]) Int do
  sum = lists.sum(prices)
  if lists.length(prices) > 10 do sum * 9 / 10 else sum end
end

fn main() do
  things = [("letter", 0), ("parcel", 2), ("parcel", 7), ("parcel", 40)]
  prices = lists.filter_map(things, (kind, kilos) -> price(kind, kilos))
  io.print(prices, total(prices))      # => [1, 5, 9] 15
end
```

Compare the program with the sentences above it. Each rule is one line, in the same order. When the post office changes a rule, you change one
line, and you find it at once.

Most of the time you want `if`, `match` and versions side by side. So let us look at [the first two](control-flow.md).

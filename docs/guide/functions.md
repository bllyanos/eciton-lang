# Functions

```swarm
fn total(price: Int, count: Int) Int do
  price * count
end

fn half(n: Int) Int, do: n / 2

fn main() do
  io.print(total(4, 3), half(9))      # => 12 4
end
```

- The types of parameters and of what comes out are written down. Inside, they are found out.
- The last expression is what comes out. `return` leaves earlier.
- A function on one line has `, do:` and one statement.
- Without a type after the parentheses, nothing comes out: that is `Void`.

## A version for each case

A function can have several versions. The types stand once, in a line above them, and the first
version that fits is taken:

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

If no version fits some value, the program does not compile. What can stand there is in
[Patterns](../reference/patterns.md).

## Functions as values

A function without a name has an arrow. Another function can take it, as `fn(Int) Int`:

```swarm
fn twice(n: Int, f: fn(Int) Int) Int, do: f(f(n))

fn main() do
  io.print(twice(3, n -> n * 10))                               # => 300
  io.print([1, 2, 3] |> lists.filter(n -> n != 2))              # => [1, 3]
  io.print(["a", "b"] |> lists.map(strings.upper))              # => ["A", "B"]
end
```

Where one tuple comes, several names take it apart, and `_` leaves a part out:

```swarm
stock = [("tea", 3), ("jam", 0), ("milk", 1)]
there = stock |> lists.filter((_, count) -> count > 0)
io.print(there |> lists.map((name, count) -> "#{count} #{name}"))      # => ["3 tea", "1 milk"]
```

Next to other values the tuple has parentheses of its own:

```swarm
#| stock = [("tea", 3), ("jam", 0), ("milk", 1)]
io.print(stock |> lists.reduce(0, (sum, (_, count)) -> sum + count))      # => 4
```

## Choosing

`if` and `match` have a value, so they can stand wherever one is needed:

```swarm
score = 80
grade = if score >= 90 do "A" elsif score >= 75 do "B" else "C" end
text = match grade do
  "A" -> "well done"
  _ -> "try again"
end
io.print(text)
```

A `match` has to cover everything that can come.

## Repeating

```swarm
for i in 1..3 do
  io.print(i)
end

for i, name in ["Ada", "Linus"] do
  io.print(i, name)
end
```

```output
1
2
3
0 Ada
1 Linus
```

As nothing can change, a loop cannot count something up. Functions of the library do that, like
`lists.map`, `lists.sum` and `lists.reduce`, or a function that calls itself:

```swarm
fn doublings(size: Int, times: Int) Int do
  if size > 100 do times else doublings(size * 2, times + 1) end
end

fn main() do
  io.print(doublings(3, 0))                                      # => 6
  io.print([1, 2, 3] |> lists.reduce(10, (sum, n) -> sum + n))   # => 16
end
```

A call at the very end of a function takes no room on the stack, so it can go on as long as it likes.

## Later, but surely

`defer` puts something off until the function ends, however it ends:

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

## An example: what does the parcel cost?

The rules of a post office, as they hang on the wall: letters cost 1. Parcels up to 2 kg cost 5, up to 10 kg they cost 9, and
heavier ones are not taken. Whoever sends more than ten things pays a tenth less.

```swarm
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

Each rule on the wall is one line in the program, in the same order. If a rule changes, one line changes. That is what versions of a
function are good for.

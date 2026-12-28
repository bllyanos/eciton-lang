# Option and Result

Both are types with two shapes, and both are there so that nobody forgets a case. An `Option` says that something may be missing, and a `Result` says why.

## Option

**What it is:** `Some(value)` or `None`. An `Option[String]` is not a `String`, and you cannot use it as one before you have looked.

```swarm
strings.parse_int("36")        # => Some(36)
strings.parse_int("many")      # => None
```

**Taking it apart**, from the most explicit way to the shortest:

```swarm
stock = {"tea": 3}
match maps.get(stock, "tea") do
  Some(n) -> io.print(n, "left")                             # => 3 left
  None -> io.print("we do not have that")
end
maps.get(stock, "jam") |> options.unwrap_or(0)               # => 0
maps.get(stock, "tea") |> options.map(n -> n * 2)            # => Some(6)
```

In a function that gives an `Option` itself, `?` takes the value out, or leaves with `None`.

**What is special:** they can stand in each other. `Some(None)` is something else than `None`, for example *the field was sent, and it is empty*. With `null` one cannot say that.

## Result

**What it is:** `Ok(value)` or `Err(reason)`. The reason can be of any type. A text is enough if a person reads it, and a [type of your own](../guide/errors.md#errors-that-say-more) is better if the program decides something by it.

```swarm
fn half(n: Int) Result[Int, String] do
  if n % 2 == 0 do Ok(n / 2) else Err("#{n} is odd") end
end

fn quarter(n: Int) Result[Int, String] do
  Ok(half(half(n)?)?)
end

fn main() do
  io.print(quarter(12))                            # => Ok(3)
  io.print(quarter(6))                             # => Err("3 is odd")
  io.print(quarter(6) |> results.unwrap_or(0))     # => 0
end
```

**What is special:** you cannot overlook it. A `Result` that nobody looks at does not compile. `Ok()` is for what has nothing to give, a `Result[Void, String]`.

## From one to the other

```swarm
options.ok_or(None, "nobody is there")          # => Err("nobody is there")
results.ok(Ok(3))                               # => Some(3)
results.all([Ok(1), Ok(2)])                     # => Ok([1, 2])
options.all([Some(1), None])                    # => None
```

## Good habits

- **`Option` if there is only one reason why nothing is there**, as in *there is no such key*. `Result` as soon as somebody will ask why.
- **Do not unpack too early.** Leave it closed with `map`, `then` and `?`, and look at it once, where you know what to do about it.
- **`unwrap` means: this cannot happen.** It crashes if it does. That is fine in tests, in small programs, and if you know something that the compiler cannot know.
- **Do not use `Err` for mistakes in the program.** Those are for a [crash](../guide/errors.md#to-crash-or-not-to-crash).

All functions are in [`options`](../library/options.md) and [`results`](../library/results.md).

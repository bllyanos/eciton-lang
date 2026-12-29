# Option and Result

Both are generic sum types with two variants. `Option` represents a value that may be absent, and `Result` an operation that may fail. They replace `null` and exceptions, and the compiler enforces that both cases are handled.

## Option

**Variants:** `Some(value)` or `None`. An `Option[String]` is not a `String`, and has to be unwrapped before you can use it as one.

```terium
strings.parse_int("36")        # => Some(36)
strings.parse_int("many")      # => None
```

**Unwrapping it**, with a `match` or with a combinator:

```terium
stock = {"tea": 3}
match maps.get(stock, "tea") do
  Some(n) -> io.print(n, "left")                             # => 3 left
  None -> io.print("we do not have that")
end
maps.get(stock, "jam") |> options.unwrap_or(0)               # => 0
maps.get(stock, "tea") |> options.map(n -> n * 2)            # => Some(6)
```

In a function that returns an `Option` itself, `?` unwraps the value, or returns early with `None`.

**Nesting:** unlike nullable types, options can be nested. `Some(None)` is distinct from `None`, for example to tell a field that was sent as empty from one that was not sent at all.

## Result

**Variants:** `Ok(value)` or `Err(error)`. The error can be of any type. A string is enough for a message to a person, and a [custom error type](../guide/errors.md#custom-error-types) is better if the caller handles different errors differently.

```terium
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

**It must be used:** ignoring a returned `Result` is a compile error. For an operation without a return value, `Ok()` is a `Result[Void, String]`.

## Converting between them

```terium
options.ok_or(None, "nobody is there")          # => Err("nobody is there")
results.ok(Ok(3))                               # => Some(3)
results.all([Ok(1), Ok(2)])                     # => Ok([1, 2])
options.all([Some(1), None])                    # => None
```

## Best practices

- **Return an `Option` if absence has one obvious reason**, like a missing key, and a `Result` if the caller needs to know what went wrong.
- **Unwrap late.** Transform it with `map` and `then`, propagate it with `?`, and handle the error once, where you can do something about it.
- **`unwrap` is an assertion.** It crashes on `None` and `Err`. That is fine in tests, in scripts, and for invariants that the compiler cannot see.
- **Use `Err` for expected failures, and not for bugs.** Bugs should [crash](../guide/errors.md#to-crash-or-not-to-crash).

All functions are in [`options`](../library/options.md) and [`results`](../library/results.md).

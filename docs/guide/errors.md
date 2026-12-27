# Errors

What can fail gives a `Result`: `Ok(value)` if it worked, or `Err(reason)`. Nobody can overlook it,
because a `Result` that is not looked at does not compile.

```swarm
fn half(n: Int) Result[Int, String] do
  if n % 2 == 0 do Ok(n / 2) else Err("#{n} is odd") end
end

fn main() do
  match half(7) do
    Ok(n) -> io.print("half is", n)
    Err(why) -> io.print("sorry:", why)      # => sorry: 7 is odd
  end
end
```

## Handing an error on

`?` takes the value out of an `Ok`. If it is an `Err`, the function ends with it. So the way where
everything works reads from top to bottom:

```swarm
#| fn half(n: Int) Result[Int, String] do
#|   if n % 2 == 0 do Ok(n / 2) else Err("#{n} is odd") end
#| end
fn quarter(n: Int) Result[Int, String] do
  once = half(n)?
  twice = half(once)?
  Ok(twice)
end

fn main() do
  io.print(quarter(12), quarter(6))      # => Ok(3) Err("3 is odd")
end
```

It works for an `Option` too, where it leaves with `None`. After a step of `|>` it is about the whole
step: `x |> f(y)?` is `f(x, y)?`.

## Working on what is inside

`map` applies a function to the value if there is one, and `then` one that can fail itself. Both are in
`options` and in `results`:

```swarm
fn half(n: Int) Option[Int], do: if n % 2 == 0 do Some(n / 2) else None end

fn main() do
  io.print(strings.parse_int("8") |> options.map(n -> n + 1))      # => Some(9)
  io.print(strings.parse_int("8") |> options.then(half))           # => Some(4)
  io.print(strings.parse_int("x") |> options.then(half))           # => None
end
```

`options.all` and `results.all` turn a list of them into one with a list. `options.ok_or` makes a `Result` of an
`Option`, and `results.ok` the other way round.

## Your own errors

An error that is a type says exactly what can go wrong. `results.map_err` and `options.ok_or` turn
what others say into it:

```swarm
type OrderError =
  | BadAmount(text: String)
  | Unknown(item: String)

fn amount_of(text: String) Result[Int, OrderError] do
  strings.parse_int(text) |> options.ok_or(BadAmount(text))
end

fn price_of(item: String) Result[Int, OrderError]
fn price_of("tea"), do: Ok(4)
fn price_of(item), do: Err(Unknown(item))

fn pay(amount: String, item: String) Result[Int, OrderError] do
  Ok(amount_of(amount)? * price_of(item)?)
end

fn explain(error: OrderError) String
fn explain(BadAmount(text)), do: "#{text} is no amount"
fn explain(Unknown(item)), do: "we do not sell #{item}"

fn main() do
  match pay("2", "gold") do
    Ok(sum) -> io.print("that is", sum)
    Err(error) -> io.print(explain(error))      # => we do not sell gold
  end
end
```

`programs/errors.swr` is a longer example of the same.

## Nothing to give

What can fail and has nothing to give is a `Result[Void, String]`, and `Ok()` says that it worked:

```swarm
fn save(name: String, text: String) Result[Void, String] do
  files.make_folder("notes")?
  files.write("notes/#{name}", text)?
  Ok()
end
```

## When to crash

`panic` is for a mistake in the program, never for something that can be expected:

```swarm
fn share(total: Int, people: Int) Int do
  if people == 0 do
    panic("share needs somebody to pay")
  end
  total / people
end
```

A crash cannot be caught. It ends the actor it happens in, and whoever is
[responsible for that](supervision.md) decides what comes next.

## An example: reading what people type

A booking comes as a text, like `ada, 2026-05-01, 3`. Much can be wrong with it, and whoever typed it wants to know what:

```swarm
struct Booking do
  name: String
  day: String
  people: Int
end

fn read(line: String) Result[Booking, String] do
  match lists.map(strings.split(line, ","), strings.trim) do
    [name, day, people] -> do
      count = people_in(people)?
      if name == "" do
        return Err("the name is missing")
      end
      Ok(Booking(name:, day:, people: count))
    end
    parts -> Err("I need 3 things, and not #{lists.length(parts)}")
  end
end

fn people_in(text: String) Result[Int, String] do
  match strings.parse_int(text) do
    Some(n) when n > 0 -> Ok(n)
    Some(n) -> Err("a table for #{n}?")
    None -> Err("`#{text}` is not a number")
  end
end

fn main() do
  lines = ["ada, 2026-05-01, 3", "bob, 2026-05-01", "eve, 2026-05-01, two", ", 2026-05-01, 2"]
  for line in lines do
    match read(line) do
      Ok(booking) -> io.print("a table for", booking.people)
      Err(why) -> io.print("sorry:", why)
    end
  end
end
```

```output
a table for 3
sorry: I need 3 things, and not 2
sorry: `two` is not a number
sorry: the name is missing
```

Nothing in here crashes, because nothing in here is a surprise. People make typing mistakes every day. A
[crash](supervision.md) is for what *you* did not expect.

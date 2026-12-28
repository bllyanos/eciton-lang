# What can fail

Files are missing, networks go down, people type *twelve* where you asked for a number. A large part of every program is about what happens then.

swarm knows two kinds of trouble, and keeps them apart:

- **What you can expect.** The file is not there. That is no mistake in the program, and it has to go on. For this there is `Result`.
- **What should never happen.** A list has fewer items than you were sure it had. Then the program is wrong, and nobody can say what would be the right way
  to go on. For this there is a crash.

There are no exceptions. Nothing jumps out of a function that you call, unless its type says so.

## Result

A `Result` is a type with two shapes, just like `Option`. It is `Ok(value)` if it worked, or `Err(reason)`:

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

Read `Result[Int, String]` as *an `Int`, or a `String` that says why not*.

Now for the most common mistake of all. You save something, and do not look at whether it worked:

```swarm
files.write("notes.txt", "tea")      # error: this can fail, and nobody looks at the result
```

This does not compile. If you really do not care, say so with `_ = files.write(...)`, and everybody who reads it knows that you thought about it.

## Handing an error on

Often a function cannot do anything about an error, and only wants to tell whoever called it. With `match` that gets long quickly:

```swarm "A lot of text for a simple thing"
#| fn half(n: Int) Result[Int, String] do
#|   if n % 2 == 0 do Ok(n / 2) else Err("#{n} is odd") end
#| end
#| fn main(), do: io.print(quarter(12))
fn quarter(n: Int) Result[Int, String] do
  match half(n) do
    Ok(once) -> half(once)
    Err(why) -> Err(why)
  end
end
```

And that is with two steps. Imagine ten. As everybody needs this all the time, there is a short way to write it, a `?`:

```swarm "The same with a question mark"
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

`half(n)?` says: *if it is an `Ok`, give me what is inside. If it is an `Err`, leave this function with it.* So the way where everything works reads
from top to bottom, and you can still see every place where it may end.

It works for an `Option` too, and leaves with `None`. In a chain, it is about the whole step: `x |> f(y)?` is `f(x, y)?`.

## Working on what is inside

Sometimes you want to do something with a value that may not be there, without unpacking it first. `map` does that, and `then` is for a function that
can fail itself:

```swarm
fn half(n: Int) Option[Int], do: if n % 2 == 0 do Some(n / 2) else None end

fn main() do
  io.print(strings.parse_int("8") |> options.map(n -> n + 1))      # => Some(9)
  io.print(strings.parse_int("8") |> options.then(half))           # => Some(4)
  io.print(strings.parse_int("x") |> options.then(half))           # => None
end
```

[`options`](../library/options.md) and [`results`](../library/results.md) both have them. `options.ok_or` makes a `Result` of an `Option`, `results.ok` goes the other way,
and `results.all` turns a list of results into one result with a list.

## Errors that say more

A text is fine as an error if a person reads it. It is bad if a *program* has to decide something. Did the payment fail because the number was wrong, or
because the thing is sold out? You do not want to search in a text for that. So make a type for it:

```swarm orders.swr "Errors with a type of their own"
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

`pay` is one line, and handles two ways to fail. What the errors *mean* stands in `pay`'s type, and how they *sound* stands in `explain`, once. If the
functions that you call have errors of another type, `results.map_err` turns them into yours.

What if a function can fail, but has nothing to give when it works? Then it is a `Result[Void, String]`, and `Ok()` says that all went well:

```swarm
fn save(name: String, text: String) Result[Void, String] do
  files.make_folder("notes")?
  files.write("notes/#{name}", text)?
  Ok()
end
```

## When to crash

`panic` ends the actor that it happens in, with a reason:

```swarm
fn share(total: Int, people: Int) Int do
  if people == 0 do
    panic("share needs somebody to pay")
  end
  total / people
end
```

Dividing by zero, or taking `list[9]` from three items, does the same. In your first programs that is the end of `main`, and so of everything.

It sounds harsh. Other languages would have you catch it. But think about what you would do then. Somewhere a value is not what it has to be, and you do
not know why, or what else is wrong. Going on from there is how data gets ruined.

So nobody can catch a crash in swarm. Instead, a crash is kept *small*: it ends one actor, and the others go on. That only pays off once you have more than
one actor, so you will see the point of it in [chapter 7](supervision.md).

## To crash or not to crash?

| | |
| --- | --- |
| Somebody typed it, sent it, or it came from a file | `Result`. It *will* be wrong one day |
| It may be there or not, and both are fine | `Option` |
| It cannot happen, unless there is a mistake in the program | let it crash |
| You write a small program for yourself | `results.unwrap` crashes with the error, and that is all right |

## Reading what people type

Here is all of it in one program. A booking comes as a text, like `ada, 2026-05-01, 3`. Much can be wrong with it, and whoever typed it wants to know what:

```swarm bookings.swr "Three ways to be wrong"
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

Nothing in here crashes, because nothing in here is a surprise.

## Summary

- `Result` is for trouble that you can expect, and a crash for mistakes in the program.
- A result that nobody looks at does not compile.
- `?` takes the value out, or leaves the function with the error.
- If a program has to decide something because of an error, give the error a type.

That was the last chapter about things that other languages have as well. You can write useful programs now. But they do one thing after the other, and they
forget everything when they end. Now for what swarm was made for: [servers](servers.md).

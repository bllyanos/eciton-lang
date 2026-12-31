# Error handling

Files are missing, networks go down, people type *twelve* where you asked for a number. A large part of every program is error handling.

Eciton has two kinds of errors, and keeps them apart:

- **Recoverable errors**, which you can expect. The file is not there. That is no bug in the program, and it has to go on. For this there is `Result`.
- **Unrecoverable errors**, which should never happen. A list has fewer items than you were sure it had. Then the program has a bug, and nobody can say what
  would be the right way to go on. For this there is a crash.

There are no exceptions. If a function that you call can fail in an expected way, its return type says so.

## Result

A `Result` is a sum type with two variants, just like `Option`. It is `Ok(value)` for a success, or `Err(reason)` for a failure:

```eciton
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

Now for the most common mistake of all. You save something, and ignore whether it worked:

```eciton
files.write("notes.txt", "tea")      # error: this can fail, and nobody looks at the result
```

This does not compile. If you really do not care, say so with `_ = files.write(...)`, and everybody who reads it knows that you thought about it.

## Propagating errors

Often a function cannot handle an error itself, and only wants to *propagate* it, which means to return it to its caller. With `match` that gets long quickly:

```eciton "A lot of text for a simple thing"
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

And that is with two steps. Imagine ten. As everybody needs this all the time, there is an operator for it, `?`:

```eciton "The same with a question mark"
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

`half(n)?` says: *if it is an `Ok`, unwrap the value. If it is an `Err`, return early with it.* So the happy path reads
from top to bottom, and you can still see every place where the function may return early.

It works for an `Option` too, and returns `None` early. In a pipeline, it applies to the whole step: `x |> f(y)?` is `f(x, y)?`.

## Transforming results

Sometimes you want to transform a value that may be absent, without unwrapping it first. `map` does that, and `then` is for a function that
can fail itself (other languages call it `flatMap` or `and_then`):

```eciton
fn half(n: Int) Option[Int], do: if n % 2 == 0 do Some(n / 2) else None end

fn main() do
  io.print(strings.parse_int("8") |> options.map(n -> n + 1))      # => Some(9)
  io.print(strings.parse_int("8") |> options.then(half))           # => Some(4)
  io.print(strings.parse_int("x") |> options.then(half))           # => None
end
```

[`options`](../library/options.md) and [`results`](../library/results.md) both have them. `options.ok_or` converts an `Option` to a `Result`, `results.ok` converts it back,
and `results.all` turns a list of results into one result with a list.

## Errors of the library

The functions of the library return a `String` as their error, which says what went wrong. Often that is all you need, for a log
or for a person. For the few cases where a program goes on in another way, the module has a function that recognizes the error:

```eciton
fn settings() Result[String, String] do
  match files.read("settings.toml") do
    # Without a file, the defaults are fine. With one that cannot be read, they are not.
    Err(why) when files.is_missing(why) -> Ok("")
    other -> other
  end
end

fn sign_up(db: Address[Database], email: String) Result[Void, String] do
  match call Run("insert into users (email) values (?)", [email]) on db do
    Ok(_) -> Ok()
    Err(why) when sqlite.is_conflict(why) -> Err("#{email} has an account already")
    Err(why) -> Err(why)
  end
end
```

| | |
| --- | --- |
| `files.is_missing` | the file does not exist, or the folder that it should go into |
| `files.is_denied` | the program does not have the permission |
| `sqlite.is_conflict` | a `unique` or `primary key` constraint: another row has this value already |
| `sqlite.is_busy` | others kept the database busy for too long, so it can be tried again later |
| `http.is_timeout` | the server did not answer in time |
| `http.is_unreachable` | there was no connection, so no server has seen the request. Even a `POST` can be sent again |

Use them, and not `strings.contains`: the wording of an error can change with a new version, and it can contain anything, like the name of a file
that a user has chosen. Pass the error as you got it. After `"cannot load: #{why}"` it is not recognized any more.

## Custom error types

In your own functions, a string is fine as an error if a person reads it. It is bad if a *program* has to decide something. Did the payment fail because the number was wrong, or
because the thing is sold out? You do not want to search in a string for that. So define an error type, with a variant for each case:

```eciton orders.etn "Errors with a type of their own"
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

`pay` is one line, and propagates two kinds of errors. What the errors *mean* stands in the return type of `pay`, and how they *sound* stands in `explain`, once. If the
functions that you call have another error type, `results.map_err` converts their errors into yours.

What if a function can fail, but has nothing to return on success? Then its return type is `Result[Void, String]`, and `Ok()` is the success:

```eciton
fn save(name: String, text: String) Result[Void, String] do
  files.make_folder("notes")?
  files.write("notes/#{name}", text)?
  Ok()
end
```

`main` can fail in the same way. Then `?` works there too, and an error is printed to standard error, with the exit code 1:

```eciton
fn main() Result[Void, String] do
  text = files.read("notes.txt")?
  io.print(text)
  Ok()
end
```

In a [test](projects.md#tests), `?` needs no `Ok()` at the end: an `Err` or a `None` fails the test.

## Unrecoverable errors

`panic` crashes the actor that it is called in, with a reason:

```eciton
fn share(total: Int, people: Int) Int do
  if people == 0 do
    panic("share needs somebody to pay")
  end
  total / people
end
```

Dividing by zero, or accessing `list[9]` of three elements, does the same. In your first programs the only actor is `main`, so a crash ends the whole program.

It sounds harsh. Other languages would have you catch it. But think about what you would do then. The program is in an invalid state, and you do
not know why, or what else is wrong. Going on from there is how data gets corrupted.

So nobody can catch a crash in Eciton. Instead, a crash is *isolated*: it ends one actor, and the others go on. That only pays off once you have more than
one actor, so you will see the point of it in [chapter 7](supervision.md).

## To crash or not to crash?

| | |
| --- | --- |
| It is input: somebody typed it, sent it, or it came from a file | `Result`. It *will* be invalid one day |
| It may be absent, and that is fine | `Option` |
| It cannot happen, unless there is a bug in the program | let it crash |
| You write a small script for yourself | `results.unwrap` crashes with the error, and that is all right |

## Parsing user input

Here is all of it in one program. A booking comes as a string, like `ada, 2026-05-01, 3`. Much can be wrong with it, and the user who typed it wants to know what:

```eciton bookings.etn "Three ways to be wrong"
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

Nothing in here crashes, because invalid input is an expected error.

## Summary

- `Result` is for recoverable errors, and a crash for bugs in the program.
- An unused `Result` does not compile.
- `?` unwraps the value, or propagates the error to the caller.
- If a program has to decide something because of an error, define an error type. For errors of the library there are functions like `files.is_missing`.

That was the last chapter about things that other languages have as well. You can write useful programs now. But they are sequential, doing one thing after the other, and they
forget everything when they end. Now for what Eciton was made for: [actors](actors.md).

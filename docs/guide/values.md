# Names and values

## Names do not change

A name gets its value with `=`. From then on it stands for that value, and nothing can change that:

```swarm
price = 4
price = price * 2
io.print(price)      # => 8
```

Wait, did we not just change `price`? It looks like it, but no. The second line makes a *new* name that happens to be called the same. The
old value is still a 4, we just cannot reach it by that name any more. The difference sounds like splitting hairs. You see it as soon as
a function has kept the old one:

```swarm
price = 4
show = () -> "it costs #{price}"
price = 100
io.print(show())     # => it costs 4
io.print(price)      # => 100
```

In a language where names are boxes that can be filled again, `show` could say 100, and it would depend on what happened in between.
Here you can read a function, and know that its values stay what they were when it got them.

That is not a small thing. Many programs do several things at once, and most of the worst mistakes in them come from two parts that change
the same value. In swarm there is no such value. So then, how does anything ever change? That is the business of
[servers](servers.md), and it is worth a chapter of its own.

## Everything has a type

Every value has a type, and the compiler knows it before the program runs. Mostly it finds it out by itself. You can write it too, where
that helps whoever reads it:

```swarm
price: Int = 4
name = "Ada"             # a String, of course
io.print(name, price)
```

Types do not turn into each other behind your back. Think of an age that was read from a form, and so is a text:

```swarm
age = "36"
io.print(age + 1)      # error: cannot apply `+` to String and Int; convert with strings.from(...)
```

Should that be 37, or `"361"`? Different languages have different opinions. swarm asks you.

## Numbers

```swarm
7 / 2                              # => 3
7 % 2                              # => 1
7.0 / 2                            # => 3.5
1_000_000                          # => 1000000
```

An `Int` is a whole number with 64 bits. Two of them divide into a whole number, and `%` is what is left. An `Int` next to a `Float`
becomes a `Float`, as nothing can go wrong there.

What if a number gets too large? In many languages it silently starts over at the other end, and a bank balance is suddenly negative. In
swarm that is a crash. A program that stops is bad, but one that goes on with a wrong number is worse.

And then there is the famous sum:

```swarm
0.1 + 0.2                          # => 0.30000000000000004
Decimal("0.1") + Decimal("0.2")    # => 0.3
```

A `Float` is fast and nearly right, which is fine for measuring. For money there is `Decimal`, which is exact. Then there are `U8`, `I32`
and others, for files and networks, where the size matters. The [reference](../reference/types.md) lists them all.

## Texts

A text stands between double quotes, and `#{...}` puts any value into it:

```swarm
name = "Zoë"
"Hello, #{name}"                   # => "Hello, Zoë"
strings.length(name)               # => 3
strings.upper(name) + "!"          # => "ZOË!"
strings.split("a,b,c", ",")        # => ["a", "b", "c"]
strings.split_once("a=b=c", "=")   # => Some(("a", "b=c"))
strings.slice("teapot", 0, 3)      # => "tea"
strings.find("teapot", "pot")      # => Some(3)
strings.parse_float("2.5")         # => Some(2.5)
```

A value has no methods, so it is `strings.upper(name)` and not `name.upper()`. Everything about texts is in the module `strings`. Two of
these lines give an `Option`, because there may be no `=` in the text, or no `pot` in the teapot.

Positions count characters from 0, and a character is a code point of Unicode. What people see as one can be several of them: 👍🏽 is a thumb and a
color.

A text over several lines stands between `"""`, and loses its indentation. In `'single quotes'`, `#{` means nothing.

### Patterns in texts

To look for *something like a date*, there is the module `regex`. Its patterns, also known as regular expressions, stand in `r"..."`,
where a backslash is only a backslash:

```swarm
regex.matches("2026-12-24", r"\d+-\d+-\d+")                      # => true
regex.find_all("tea 3, jam 12", r"\d+") |> lists.map(m -> m.text)  # => ["3", "12"]
regex.replace("2026-12-24", r"(\d+)-(\d+)-(\d+)", "$3.$2.$1")    # => "24.12.2026"
```

`matches` wants all of the text, and `contains` any part of it. A pattern with a mistake in it does not compile. And no pattern can hang on a
clever text, so they are safe on what strangers send.

## From one type to another

As types never turn into each other behind your back, you do it yourself. There is no general *cast*. Each way has a function whose name says what happens:

```swarm
math.to_float(3)                   # => 3.0
math.to_int(2.7)                   # => 2
math.round(2.7)                    # => 3
strings.parse_int("36")            # => Some(36)
strings.from(36)                   # => "36"
U8(200)                            # => 200
math.to_int(U8(200))               # => 200
```

Look at the two ways from 2.7 to a whole number. One cuts off, the other rounds, and you have to say which one you mean. A text may not be a number at all, so
`strings.parse_int` gives an `Option`. And `U8(300)` is a crash, as a `U8` only goes up to 255.

The one thing that happens by itself is `1 + 0.5`, where nothing can get lost.

## One step after the other

Programs often do several things to one value. Written as calls, that reads from the inside to the outside:

```swarm
lists.join(lists.map(lists.sort(["b", "a"]), strings.upper), "-")      # => "A-B"
```

Which comes first? You have to look for it. `|>` turns it around. It hands the value on its left to the function on its right, as the
first argument, so `x |> f(y)` is `f(x, y)`:

```swarm
["b", "a"]
  |> lists.sort
  |> lists.map(strings.upper)
  |> lists.join("-")               # => "A-B"
```

*Take the list, sort it, make it loud, join it.* You will see this everywhere in swarm.

## Looking at values

When something is not what you expect, look at it. `io.print` is for people who use the program: it writes texts without quotes. `io.inspect`
is for you. It writes a value as it stands in a program, and gives it back, so it can sit in the middle of a chain:

```swarm
sorted = [3, 1, 2]
  |> io.inspect("before")
  |> lists.sort
io.print("sorted:", sorted)
```

```output
before: [3, 1, 2]
sorted: [1, 2, 3]
```

When you have found it, take the line out again. Nothing else changes.

You have seen a few types by now. Before we go on, let us look at [what a type is](types.md).

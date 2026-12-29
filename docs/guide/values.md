# Variables and values

## Immutability and shadowing

`=` binds a value to a variable. From then on the variable stands for that value, and nothing can change that. Variables and values are
*immutable*:

```terium
price = 4
price = price * 2
io.print(price)      # => 8
```

Wait, did we not just change `price`? It looks like it, but no. The second line makes a *new* variable with the same name, which *shadows* the first one. The
old value is still a 4, we just cannot reach it by that name any more. The difference sounds like splitting hairs. You see it as soon as
a closure, a function that captures variables from around it, has kept the old one:

```terium
price = 4
show = () -> "it costs #{price}"
price = 100
io.print(show())     # => it costs 4
io.print(price)      # => 100
```

In a language with mutable variables, `show` could say 100, and it would depend on what happened in between.
Here you can read a function, and know that its values stay what they were when it got them.

That is not a small thing. In concurrent programs, which do several things at once, most of the worst bugs are *data races*: two parts
change the same value at the same time. In Tetramorium there is no shared mutable value. So then, how does anything ever change? That is the business of
[actors](actors.md), and it is worth a chapter of its own.

## Type inference

Every value has a type, and it is known at compile time. Mostly the compiler *infers* it from the value. You can annotate it too, where
that helps the reader:

```terium
price: Int = 4
name = "Ada"             # a String, of course
io.print(name, price)
```

There are no implicit conversions between types that could surprise you. Think of an age that was read from a form, and so is a string:

```terium
age = "36"
io.print(age + 1)      # error: cannot apply `+` to String and Int; convert with strings.from(...)
```

Should that be 37, or `"361"`? Different languages have different opinions. Tetramorium asks you.

## Numbers

```terium
7 / 2                              # => 3
7 % 2                              # => 1
7.0 / 2                            # => 3.5
1_000_000                          # => 1000000
```

An `Int` is a 64-bit integer. Dividing two of them is integer division: it truncates, and `%` is the remainder. An `Int` next to a `Float`,
a floating-point number, is converted to a `Float`.

What if a number gets too large? In many languages an integer overflow silently wraps around, and a bank balance is suddenly negative. In
Tetramorium an overflow is a crash. A program that stops is bad, but one that goes on with a wrong number is worse.

And then there is the famous sum:

```terium
0.1 + 0.2                          # => 0.30000000000000004
Decimal("0.1") + Decimal("0.2")    # => 0.3
```

A `Float` is fast, but has rounding errors, which is fine for measurements. For money there is `Decimal`, which is exact. Then there are
fixed-size integers like `U8` and `I32`, for file formats and network protocols, where the size matters. The [reference](../reference/types.md) lists them all.

## Strings

A string stands between double quotes, and `#{...}` inserts any value into it, which is called *string interpolation*:

```terium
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

Values have no methods, so it is `strings.upper(name)` and not `name.upper()`. The functions for strings are in the module `strings`. Some of
these lines return an `Option`, because there may be no `=` in the string, or no `pot` in the teapot.

Indices count characters from 0, and a character is a Unicode code point. What people see as one character can be several code points: 👍🏽 is a
thumb and a color.

A multi-line string stands between `"""`, and its indentation is removed. In `'single quotes'` there is no interpolation.

### Regular expressions

To look for *something like a date*, there are regular expressions, in the module `regex`. They are written as raw strings, `r"..."`,
where a backslash is only a backslash:

```terium
regex.matches("2026-12-24", r"\d+-\d+-\d+")                      # => true
regex.find_all("tea 3, jam 12", r"\d+") |> lists.map(m -> m.text)  # => ["3", "12"]
regex.replace("2026-12-24", r"(\d+)-(\d+)-(\d+)", "$3.$2.$1")    # => "24.12.2026"
```

`matches` has to match the whole string, and `contains` any part of it. An invalid regular expression does not compile. And there is no
catastrophic backtracking, where a crafted string makes a pattern hang, so they are safe on untrusted input.

## Type conversion

As there are no implicit conversions, you convert explicitly. There is no general *type cast*. Each conversion is a function whose name says what
happens:

```terium
math.to_float(3)                   # => 3.0
math.to_int(2.7)                   # => 2
math.round(2.7)                    # => 3
strings.parse_int("36")            # => Some(36)
strings.from(36)                   # => "36"
U8(200)                            # => 200
math.to_int(U8(200))               # => 200
```

Look at the two ways from 2.7 to an integer. `math.to_int` truncates, `math.round` rounds, and you have to say which one you mean. A string may not
be a number at all, so `strings.parse_int` returns an `Option`. And `U8(300)` is a crash, as it overflows: a `U8` only goes up to 255.

The one implicit conversion is the one in `1 + 0.5`, from `Int` to `Float`.

## The pipe operator

Programs often apply several functions to one value. Written as nested calls, that reads from the inside to the outside:

```terium
lists.join(lists.map(lists.sort(["b", "a"]), strings.upper), "-")      # => "A-B"
```

Which comes first? You have to look for it. The pipe operator `|>` turns it around. It passes the value on its left to the function on its right, as the
first argument, so `x |> f(y)` is `f(x, y)`:

```terium
["b", "a"]
  |> lists.sort
  |> lists.map(strings.upper)
  |> lists.join("-")               # => "A-B"
```

*Take the list, sort it, make it loud, join it.* Such a *pipeline* is everywhere in Tetramorium.

## Inspecting values

When something is not what you expect, look at it. `io.print` is for the users of the program: it writes strings without quotes. `io.inspect`
is for debugging. It writes a value as a literal, as it would stand in the source code, and returns it, so it can sit in the middle of a pipeline:

```terium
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

# Numbers

There are three kinds of numbers, and the question that decides is: *what may never happen?* An [`Int`](#int) is never silently wrong, a [`Float`](#float) is never slow, and a
[`Decimal`](#decimal) is never rounded behind your back.

## Int

**What it is:** a whole number with 64 bits and a sign, from -9,223,372,036,854,775,808 to 9,223,372,036,854,775,807. It is one word, so it needs no memory of its own.

```swarm
1_000_000           # => 1000000
0xff                # => 255
0b101               # => 5
7 / 2               # => 3
-7 / 2              # => -3
-7 % 2              # => -1
```

`/` drops the rest, towards zero, and `%` is that rest, with the sign of the left side. C, Go and Rust do it this way too, and Python does not.

**What is special:** it never wraps around. In many languages, the largest number plus one is suddenly the smallest. In Elixir and Python, numbers grow as large as they like. In swarm it is a
crash:

```sh
$ swarm run big.swr
main crashed: 9223372036854775808 does not fit in an Int, which has 64 bits
  at big.swr:3
```

Dividing by zero is one too.

**Taking it apart:** in a pattern you write the number, and `when` is for ranges:

```swarm
fn size(n: Int) String
fn size(0), do: "none"
fn size(n) when n < 10, do: "few"
fn size(_), do: "many"

fn main(), do: io.print(size(0), size(7), size(70))      # => none few many
```

**Good habits:** count money in cents as an `Int`, or take a `Decimal`. Keep durations in milliseconds, as the library does. If two numbers mean different things, like a price and an id,
give one of them a [`newtype`](../guide/generics.md#getting-the-number-back).

## Float

**What it is:** a number with a decimal point, with 64 bits, as nearly every language has it (IEEE 754). It has about 15 digits that are right. It is one word too.

```swarm
7.0 / 2             # => 3.5
1e3                 # => 1000.0
0.1 + 0.2 == 0.3    # => false
```

The last line is no mistake of swarm. 0.1 cannot be written down exactly with binary digits, just as 1/3 cannot with decimal ones.

**With an `Int`:** where they meet, the `Int` becomes a `Float` by itself, as in `7.0 / 2`. The other way loses something, so you say how:

```swarm
math.to_int(-2.7)   # => -2
math.round(2.5)     # => 3
math.round(-2.5)    # => -2
```

`to_int` cuts off, and `round` goes to the nearest whole number. In the middle it goes up.

**What is special:** `1.0 / 0.0` is a crash, and not infinity. There is still a value that is no number, `nan`, for example from `math.sqrt(-1.0)`. It is not equal to anything, not even to itself.

**Good habits:** use it for what is measured: temperatures, positions, shares. Do not compare two of them with `==`. Ask whether they are close: `math.abs(a - b) < 0.001`. And never use it for money.

## Decimal

**What it is:** a whole number of any length, and where its point stands. So `Decimal("0.10")` is 10, with two places. It is an object in memory, and calculating with it takes longer than with the two
others.

```swarm
Decimal("0.1") + Decimal("0.2")        # => 0.3
Decimal("2.50") * 2                    # => 5.00
Decimal("1") / Decimal("3")            # => 0.3333333333333333333333333333
Decimal("1.10") == Decimal("1.1")      # => true
```

It keeps the places that it was written with, so prices look like prices. It is made from a *text* or a whole number, and not from a `Float`, for a reason: that would already be wrong. Only a division that never ends is cut off,
after 28 digits.

**With others:** an `Int` can stand next to it. A `Float` cannot, and does not compile. Otherwise exact and nearly exact would be mixed without anybody noticing.

**Good habits:** for money, and for everything that somebody checks with a pocket calculator. When it comes from outside, read it with `strings.parse_decimal`, or have
[JSON](../guide/data.md) make a field of this type.

## Numbers of a fixed size

**What they are:** `U8`, `U16`, `U32` and `U64` have no sign, and `I8`, `I16`, `I32` and `I64` have one. The number behind the letter says how many bits.

```swarm
U8(200) + 5                 # => 205
math.to_int(U8(200)) * 2    # => 400
```

In a program, each of them is one word, like an `Int`. They save no memory. They are for *what comes from outside*: a format of a file, a protocol, or a [function of C](../guide/c.md), where
the size matters.

**What is special:** what does not fit is a crash, as with an `Int`. So `U8(255) + U8(1)` never becomes 0. They do not mix with each other, and a variable of the type `Int` does not mix with them:

```swarm
a = U8(1)
b = I32(1)
io.print(a + b)      # error: U8 and I32 do not mix by themselves
```

**Good habits:** take an `Int` everywhere in your program, and these only at its edge. The best way to read and write them is with [bytes in parts](bytes.md#taking-it-apart).

## Which one?

| | |
| --- | --- |
| counting, ids, cents, milliseconds | `Int` |
| measuring, statistics, graphics | `Float` |
| money, taxes, whatever has to be right to the last digit | `Decimal` |
| a file format, a protocol, C | the one with the right size |

All functions for them are in [`math`](../library/math.md).

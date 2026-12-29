# Numbers

There are three kinds of numbers: [`Int`](#int) for integers, [`Float`](#float) for floating-point arithmetic, and [`Decimal`](#decimal) for exact decimal arithmetic. For binary formats and FFI, there are also
[sized integers](#sized-integers).

## Int

**Representation:** a signed 64-bit integer, from -9,223,372,036,854,775,808 to 9,223,372,036,854,775,807. It is stored in the variable itself, without an allocation.

```terium
1_000_000           # => 1000000
0xff                # => 255
0b101               # => 5
7 / 2               # => 3
-7 / 2              # => -3
-7 % 2              # => -1
```

`/` on two integers is an integer division: the result is an `Int`, truncated towards zero. For the fraction, one of the two has to be a `Float`:

```terium
total = 7
total / 2                       # => 3
7.0 / 2                         # => 3.5
math.to_float(total) / 2        # => 3.5
```

The type on the left does not change how it is divided. `half: Float = 1 / 2` divides first, and converts the 0 afterwards, so the compiler warns about it. `%` is the remainder, with the sign of the dividend. That is as in C, Go and Rust. Python rounds down instead.

For a value that goes around, like an hour or an index, `math.mod` has the sign of the divisor: `math.mod(-1, 24)` is 23.

`math.pow(2, 10)` is a power. There are no operators for bits, but functions: `math.bit_and`, `bit_or`, `bit_xor`, `bit_not`, `shift_left` and `shift_right`.

```terium
READ = 0b001
WRITE = 0b010
rights = math.bit_or(READ, WRITE)
math.bit_and(rights, WRITE) != 0          # => true
```

**Overflow** is checked. C and Java wrap around, and Elixir and Python switch to arbitrary precision. In Tetramorium, an overflow is a
crash:

```sh
$ terium run big.terium
main crashed: 9223372036854775808 does not fit in an Int, which has 64 bits
  at big.terium:3
```

So is a division by zero.

**Pattern matching:** a literal matches that value, and a guard with `when` covers ranges:

```terium
fn size(n: Int) String
fn size(0), do: "none"
fn size(n) when n < 10, do: "few"
fn size(_), do: "many"

fn main(), do: io.print(size(0), size(7), size(70))      # => none few many
```

**Best practices:** represent money in cents as an `Int`, or use a `Decimal`. Keep durations in milliseconds, as the library does. If two integers mean different things, like a price and an id,
give one of them a [`newtype`](../guide/generics.md#unwrapping-a-newtype).

## Float

**Representation:** a double-precision floating-point number (IEEE 754, 64 bits), with about 15 significant decimal digits. It needs no allocation either.

```terium
7.0 / 2             # => 3.5
1e3                 # => 1000.0
0.1 + 0.2 == 0.3    # => false
```

The last line is the usual rounding error: 0.1 has no exact binary representation, just as 1/3 has no exact decimal one.

**Conversion:** in mixed arithmetic, an `Int` is implicitly converted to a `Float`, as in `7.0 / 2`. That is exact up to 2^53, about 9 quadrillion, and rounded beyond. The other direction loses the fraction, so it is explicit:

```terium
math.to_int(-2.7)   # => -2
math.round(2.5)     # => 3
math.round(-2.5)    # => -2
```

`to_int` truncates, `floor` and `ceil` round down and up, and `round` rounds to the nearest integer. A tie is rounded up.

For display, `math.format` writes a fixed number of decimals, and separators if they are wanted. `math.round` with a number of decimals gives a number again:

```terium
math.format(2.5, 2)                       # => "2.50"
math.format(1234567.891, 2, ",", ".")     # => "1,234,567.89"
math.round(2.675, 2)                      # => 2.68
```

**Special values:** `1.0 / 0.0` is a crash, and not infinity. `NaN` does exist, for example as the result of `math.sqrt(-1.0)`, and is printed as `nan`. As in every language, it is not equal to anything, not even to itself.

**Best practices:** use it for measurements: temperatures, coordinates, ratios. Do not compare floats with `==`, but with a tolerance: `math.abs(a - b) < 0.001`. And never use it for money.

## Decimal

**Representation:** an arbitrary-precision integer and a scale. So `Decimal("0.10")` is 10 with a scale of 2. It is allocated on the heap, and its arithmetic is slower than that of the two
others.

```terium
Decimal("0.1") + Decimal("0.2")        # => 0.3
Decimal("2.50") * 2                    # => 5.00
Decimal("1") / Decimal("3")            # => 0.3333333333333333333333333333
Decimal("1.10") == Decimal("1.1")      # => true
```

`math.round(price, 2)` rounds to cents, and `math.pow(Decimal("1.05"), 10)` is exact.

It preserves its scale, so prices look like prices. It is constructed from a *string* or an integer, but not from a `Float`, which would already carry a rounding error. Only a non-terminating division is rounded,
to 28 significant digits.

**Conversion:** an `Int` is implicitly converted. Mixing it with a `Float` is a type error, as the result would silently lose its exactness.

**Best practices:** use it for money, taxes and invoices. Parse external input with `strings.parse_decimal`, or have
[JSON](../guide/data.md) make a field of this type.

## Sized integers

**Representation:** `U8`, `U16`, `U32` and `U64` are unsigned, and `I8`, `I16`, `I32` and `I64` are signed. The number is the width in bits.

```terium
U8(200) + 5                 # => 205
math.to_int(U8(200)) * 2    # => 400
```

In memory, each of them takes a full machine word, like an `Int`, so they save no space. They are for the *boundary* of a program: file formats, network protocols and [FFI](../guide/c.md), where
the width matters.

**Overflow** is a crash, as with an `Int`: `U8(255) + U8(1)` never wraps around to 0. There is no implicit conversion between different sizes:

```terium
a = U8(1)
b = I32(1)
io.print(a + b)      # error: U8 and I32 do not mix by themselves
```

**Best practices:** use `Int` inside of your program, and sized integers only at the boundary. The best way to read and write them are [binary patterns](bytes.md#binary-pattern-matching).

## Choosing a number type

| | |
| --- | --- |
| counters, ids, cents, milliseconds | `Int` |
| measurements, statistics, graphics | `Float` |
| money, taxes, exact arithmetic | `Decimal` |
| binary formats, protocols, FFI | the sized integer of that width |

All functions for them are in [`math`](../library/math.md).

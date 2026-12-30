# Expressions

## Operators

By precedence, from lowest to highest:

| Operator | What it does |
| --- | --- |
| `x -> ...` | an [anonymous function](functions.md#anonymous-functions) |
| `\|>` | the pipe operator: passes a value to the next function |
| `!?` | sends a message and waits, like `call` |
| `or`, `\|\|` | logical or, short-circuiting: the right side is only evaluated if the left one is false |
| `and`, `&&` | logical and, short-circuiting: the right side is only evaluated if the left one is true |
| `==`, `!=` | equality |
| `<`, `>`, `<=`, `>=` | comparison |
| `..` | an inclusive range |
| `+`, `-` | `+` also concatenates two strings, lists or `Bytes` |
| `*`, `/`, `%` | multiplication, division, remainder |
| `-x`, `not x`, `!x` | negation |
| `f(x)`, `x.field`, `x[i]`, `x?`, `x with (...)` | postfix operators |

Operators of the same precedence are left-associative. Arguments and operands are evaluated from left to right
too.

```eciton
2 + 3 * 4                   # => 14
"tea" + "pot"               # => "teapot"
not true or 1 < 2           # => true
```

## Pipelines

`x |> f(y)` is `f(x, y)`, and `x |> f` is `f(x)`. Each step can be on its own line.

A message can be a step too. The piped value is the address then: `counter |> cast Add(1) |> call Total`.

## The ? operator

`value?` unwraps an `Ok` or a `Some`. If it is an `Err` or `None`, the function returns early with
it, and so propagates the error. The function must return a `Result` with the same error type, or an `Option`:

```eciton
fn first_word(text: String) Option[String] do
  word = strings.split(text, " ") |> lists.first?
  Ok(word)      # error: Option[String]
end
```

- After a step of `|>` it applies to the whole step: `x |> f(y)?` is `f(x, y)?`.
- After a message it applies to the reply: `call ReadLine on file?`. An address that needs its own `?`
  goes in parentheses.
- In an anonymous function it returns from that one, and not from the enclosing function.

## With

`value with (field: other)` is an update expression: it returns a copy with some fields changed. The original is
immutable:

```eciton
#| struct Point do
#|   x: Int
#|   y: Int
#| end
point = Point(x: 1, y: 2)
io.print(point with (y: 5), point)      # => Point { x: 1, y: 5 } Point { x: 1, y: 2 }
```

## Lists and maps

- `[a, b]` is a list literal, and `[first | rest]` prepends an item to a list.
- `{key: value}` is a map literal. The keys are expressions, so a string needs its quotes.
- `list[i]` and `map[key]` crash if the index is out of bounds or the key is missing. `lists.get` and `maps.get`
  return an `Option`.

## String interpolation

`#{...}` in a string holds any expression. Its value is formatted as `io.print` does it, and `strings.from`
converts a single value in the same way.

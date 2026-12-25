# Expressions

## Operators

From the one that binds the loosest to the tightest:

| Operator | What it does |
| --- | --- |
| `x -> ...` | a [function without a name](functions.md#functions-without-a-name) |
| `\|>` | hands a value to the next function |
| `!?` | sends a message and waits, like `call` |
| `or`, `\|\|` | true if one side is. The right side only counts if the left one is false |
| `and`, `&&` | true if both are. The right side only counts if the left one is true |
| `==`, `!=` | equal, or not |
| `<`, `>`, `<=`, `>=` | smaller, larger |
| `..` | a range. Both ends belong to it |
| `+`, `-` | also joins two texts, lists or `Bytes` |
| `*`, `/`, `%` | |
| `-x`, `not x`, `!x` | |
| `f(x)`, `x.field`, `x[i]`, `x?`, `x with (...)` | |

Those of the same strength go from left to right. Arguments and both sides of an operator are worked
out from left to right too.

```swarm
2 + 3 * 4                   # => 14
"tea" + "pot"               # => "teapot"
not true or 1 < 2           # => true
```

## Chains

`x |> f(y)` is `f(x, y)`, and `x |> f` is `f(x)`. A step can stand on a line of its own.

A message can be a step too. The value is the address then: `counter |> cast Add(1) |> call Total`.

## Leaving with ?

`value?` takes the value out of an `Ok` or a `Some`. If it is an `Err` or `None`, the function ends and
gives that back. So the function has to give a `Result` with the same kind of error, or an `Option`:

```swarm
fn first_word(text: String) Option[String] do
  word = strings.split(text, " ") |> lists.first?
  Ok(word)      # error: Option[String]
end
```

- After a step of `|>` it is about the whole step: `x |> f(y)?` is `f(x, y)?`.
- After a message it is about the reply: `call ReadLine on file?`. An address that needs a `?` of its own
  stands in parentheses.
- In a function without a name it leaves that one, and not the one around it.

## With

`value with (field: other)` gives the same value with some fields changed. The value itself stays as it
is:

```swarm
#| struct Point do
#|   x: Int
#|   y: Int
#| end
point = Point(x: 1, y: 2)
io.print(point with (y: 5), point)      # => Point { x: 1, y: 5 } Point { x: 1, y: 2 }
```

## Lists and maps

- `[a, b]` is a list, and `[first | rest]` puts something in front of one.
- `{key: value}` is a map. The keys are ordinary values, so a text needs its quotes.
- `list[i]` and `map[key]` crash if there is nothing. `lists.get` and `maps.get` give an `Option`.

## Values in a text

`#{...}` holds any expression. What it gives is written as `io.print` would, and `strings.from` does the
same for a value alone.

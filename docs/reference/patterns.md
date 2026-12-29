# Patterns

Patterns are used in the branches of a [match](control-flow.md#match), in the
[clauses](functions.md#clauses) of a function or a handler, in a `receive`, and on the left side of a
binding.

| Pattern | Matches |
| --- | --- |
| `_` | anything (wildcard) |
| `name` | anything, and binds it to the variable |
| `42`, `"GET"`, `true`, `None` | that value (literal) |
| `Some(x)`, `Ok(x)`, `Err(x)` | an `Option` or a `Result` |
| `Rect(w, h)` | a variant, with positional fields |
| `Rect(width: 3, height:)` | a variant or a struct, with named fields. `height:` binds the variable `height` |
| `Request(path:, ..)` | the same, ignoring the other fields |
| `users.Failed(x)` | a variant from that module |
| `(a, b)` | a tuple |
| `[]`, `[a, b]` | a list of exactly that length |
| `[first \| rest]` | a list with at least one item |
| `"/users/" + id` | a string with this prefix |
| `id + ".json"` | a string with this suffix |
| `b"\x89PNG" + rest` | the same for `Bytes` |
| `<<size: U16, data: Bytes(size)>>` | bytes with this layout, see [Binary patterns](packed.md) |

Patterns can be nested as deep as needed:

```terium
fn route(path: String, user: Option[String]) String
fn route("/", _), do: "home"
fn route("/users/" + name, Some(me)) when name == me, do: "your page"
fn route("/users/" + name, Some(_)), do: "the page of #{name}"
fn route(_, None), do: "please log in"
fn route(_, Some(_)), do: "not found"

fn main() do
  io.print(route("/users/ada", Some("ada")))      # => your page
  io.print(route("/users/bob", Some("ada")))      # => the page of bob
  io.print(route("/users/bob", None))             # => please log in
end
```

## Guards

`when` adds a guard, a condition that can use the variables of the pattern. As the guard may be false, such a branch
does not count towards exhaustiveness.

## as patterns

`pattern as name` also binds the whole value:

```terium
fn first_two(list: List[Int]) String
fn first_two([a, b | _] as all), do: "#{a} and #{b} of #{lists.length(all)}"
fn first_two(all), do: "only #{lists.length(all)}"

fn main(), do: io.print(first_two([1, 2, 3]))      # => 1 and 2 of 3
```

## Variant resolution

The name of a variant is resolved in the type of the matched value. So two modules can have variants with the same
name, and a pattern seldom needs a qualified name.

## Destructuring assignment

A binding can destructure a value if the pattern is irrefutable, as for structs and tuples:

```terium
#| struct Point do
#|   x: Int
#|   y: Int
#| end
Point(x:, ..) = Point(x: 1, y: 2)
a, b = (3, 4)
io.print(x, a, b)      # => 1 3 4
```

## String patterns

A string pattern has one variable part, which may be empty, with a literal prefix, a literal suffix, or both:
`"/users/" + id + ".json"`.

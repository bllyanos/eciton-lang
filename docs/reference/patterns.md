# Patterns

Patterns stand in the branches of a [match](control-flow.md#match), in the
[versions](functions.md#versions) of a function or a handler, in a `receive`, and before the `=` of a
binding.

| Pattern | What it fits |
| --- | --- |
| `_` | anything |
| `name` | anything, and names it |
| `42`, `"GET"`, `true`, `None` | that value |
| `Some(x)`, `Ok(x)`, `Err(x)` | an `Option` or a `Result` |
| `Rect(w, h)` | a shape, with its fields in order |
| `Rect(width: 3, height:)` | a shape, with its fields by name. `height:` names the value `height` |
| `Request(path:, ..)` | the same, without looking at the other fields |
| `users.Failed(x)` | a shape of that module |
| `(a, b)` | a tuple |
| `[]`, `[a, b]` | a list with exactly so many items |
| `[first \| rest]` | a list with at least one item |
| `"/users/" + id` | a text that starts like this |
| `id + ".json"` | a text that ends like this |
| `b"\x89PNG" + rest` | the same for `Bytes` |
| `<<size: U16, data: Bytes(size)>>` | bytes with [parts of a known size](packed.md) |

They can stand in each other, as deep as needed:

```swarm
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

## Conditions

`when` adds a condition, which can use the names of the pattern. Such a branch may not be taken, so it
covers nothing by itself.

## A name for the whole

`pattern as name` names the whole value too:

```swarm
fn first_two(list: List[Int]) String
fn first_two([a, b | _] as all), do: "#{a} and #{b} of #{lists.length(all)}"
fn first_two(all), do: "only #{lists.length(all)}"

fn main(), do: io.print(first_two([1, 2, 3]))      # => 1 and 2 of 3
```

## Which shape is meant

The name of a shape is looked for in the type of the value. So two modules can have shapes with the same
name, and a pattern seldom has to say which one is meant.

## Taking a value apart

If a type has only one shape, a binding can take it apart:

```swarm
#| struct Point do
#|   x: Int
#|   y: Int
#| end
Point(x:, ..) = Point(x: 1, y: 2)
a, b = (3, 4)
io.print(x, a, b)      # => 1 3 4
```

## Texts

One part of a text is open, and may be empty. There can be known text before it, after it, or both:
`"/users/" + id + ".json"`.

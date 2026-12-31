# String

**Representation:** an immutable UTF-8 string in one contiguous, length-prefixed buffer. It is neither a list of characters (a charlist, in Erlang) nor a rope.

## Literals and interpolation

```eciton
name = "Zoë"
letter = """
  Dear #{name},
    how are you?
  """
io.print("Hello, #{name}!")
io.print('no #{name} in here')
io.print(letter)
```

```output
Hello, Zoë!
no #{name} in here
Dear Zoë,
  how are you?
```

Double quotes support interpolation with `#{...}`, single quotes are raw, without interpolation, and triple quotes are for multi-line strings. The indentation of the closing quotes is stripped from every line.

## Pattern matching

A pattern can match a literal prefix, a literal suffix, or both, and binds the rest to a variable:

```eciton
fn page(path: String) String
fn page("/"), do: "home"
fn page("/users/" + name), do: "the page of #{name}"
fn page(name + ".png"), do: "a picture called #{name}"
fn page(_), do: "not found"

fn main() do
  io.print(page("/users/ada"))      # => the page of ada
  io.print(page("/logo.png"))       # => a picture called /logo
end
```

For everything else, there is the [`strings`](../library/strings.md) module:

```eciton
strings.split_once("key=a=b", "=")       # => Some(("key", "a=b"))
strings.split("a,b,c", ",")              # => ["a", "b", "c"]
strings.trim("  tea ")                   # => "tea"
strings.slice("teapot", 0, 3)            # => "tea"
strings.words(" green   tea ")           # => ["green", "tea"]
strings.split_last("a/b.txt", "/")       # => Some(("a", "b.txt"))
strings.distance("chamomile", "camomile")  # => 1
```

## Unicode and length

`strings.length` counts Unicode code points. That is neither the number of bytes nor that of grapheme clusters, which are what people perceive as one character:

| | `strings.length` | bytes |
| --- | --- | --- |
| `"tea"` | 3 | 3 |
| `"é"` | 1 | 2 |
| `"👍🏽"` | 2: a thumb, and a skin tone modifier | 8 |

There is no character type. A character is a string of length 1, and `strings.chars` returns a list of them. `strings.code_points` returns their numbers, and `strings.from_code_points` is the way back.

Strings cannot be indexed: `text[0]` does not compile. UTF-8 is a variable-width encoding, so finding the n-th character is O(n), and a loop over all indices would be accidentally quadratic. Use a
pattern, or call `strings.chars` once.

Strings are not normalized. An é can also be encoded as an e followed by a combining accent. It looks the same, but `==` compares bytes, so the two are not equal. `strings.normalize` turns the second into the first: use it on names before you compare or store them.

In a terminal, a character can take two columns, or none. `strings.width` counts those, and `strings.take_width` cuts a text to fit:

```eciton
strings.width("お茶")               # => 4
strings.take_width("お茶です", 5)   # => "お茶"
```

## Performance

| | |
| --- | --- |
| passing it, binding it | O(1), by reference |
| `text + "x"` | amortized O(1) if `text` is uniquely referenced, as it is appended in place. Otherwise O(n), a copy |
| `==` | O(n), and stops at the first difference |
| `strings.length`, `strings.slice`, `strings.find` | O(n). A million ASCII characters take about 0.04 ms |
| sending it to another actor | O(n), a copy |

Appending one character a million times takes 6 ms. With a copy for each append, this would be quadratic, which is why other languages have a *string builder*. Here you do not need one.

## Best practices

- **Prefer interpolation and `lists.join`** to a chain of `+`. It is not faster, but easier to read.
- **Do not parse standard formats by hand.** For JSON, URLs, dates and HTML there are modules, which handle the edge cases.
- **Parse at the boundary.** Inside of a program, a sum type `Role` is better than a string that is hopefully `"admin"` ("stringly typed" code).
- **Use [`Bytes`](bytes.md) for binary data**, like an image or raw network input. `strings.from_bytes` returns a `Result`, as not every byte sequence is valid UTF-8.

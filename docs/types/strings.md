# String

**What it is:** a text in UTF-8. Its bytes stand one after the other in one piece of memory, with the length in front. It is not a list of characters, and not a chain of pieces.

## Writing it

```swarm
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

Double quotes put values in, single quotes take everything as it is, and three of them are for several lines. The indentation of the last line is taken off all of them.

## Taking it apart

A pattern can have known text at the start, at the end, or both, and a name for what is in between:

```swarm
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

For everything else there are functions. [`strings`](../library/strings.md) has them all:

```swarm
strings.split_once("key=a=b", "=")       # => Some(("key", "a=b"))
strings.split("a,b,c", ",")              # => ["a", "b", "c"]
strings.trim("  tea ")                   # => "tea"
strings.slice("teapot", 0, 3)            # => "tea"
```

## What a character is

`strings.length` counts code points of Unicode, and not bytes. And people see something else again:

| | `strings.length` | bytes |
| --- | --- | --- |
| `"tea"` | 3 | 3 |
| `"é"` | 1 | 2 |
| `"👍🏽"` | 2: a thumb, and a color | 8 |

There is no type for a single character. It is a text with length 1, and `strings.chars` gives a list of them.

There is no `text[0]` either, and that is on purpose. As characters have different sizes, the program would have to count from the beginning each time, and a loop over all positions gets slow without looking slow. Use a
pattern, or `strings.chars` once.

An é can also be written as an e with an accent behind it. It looks the same, and is another text: `==` says so.

## What it costs

| | |
| --- | --- |
| handing it over, giving it a name | nothing. Nobody copies it |
| `text + "x"` | cheap, if nobody else holds the old text: then it grows in place. Otherwise all of it is copied |
| `==` | looks at the bytes, until they differ |
| `strings.length`, `strings.slice`, `strings.find` | go through the text from the start. That is fast, a million characters in about 0.04 ms, but not free |
| sending it to another actor | copies it |

Growing a text one character at a time, a million times, takes 6 ms. In a language that copies it each time, you could go and make tea. So there is no *string builder* here, because you need none.

## Good habits

- **Build long texts with `lists.join`**, or with `#{...}`. That is not faster, but easier to read.
- **Do not take apart by hand what has a format.** For JSON, addresses, dates and HTML there are modules, and they know the cases that you do not think of.
- **Turn it into a type at the edge.** Inside of a program, `Role` is better than a text that is hopefully `"admin"`.
- **What is no text is no `String`.** A picture, or what comes from a network, is [`Bytes`](bytes.md). `strings.from_bytes` gives a `Result`, as not all bytes are a text.

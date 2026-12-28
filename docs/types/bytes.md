# Bytes

**What it is:** a row of bytes that need not mean anything: a picture, a packed file, what comes over a network. In memory it is a *window*: it says which bytes it looks at, where it begins, and how long it is. Several windows can look at the
same bytes.

## Writing it

```swarm
b"PNG\x00\xff"                          # => b"PNG\x00\xff"
strings.bytes("é") |> bytes.length      # => 2
bytes.to_hex(b"tea")                    # => "746561"
```

`strings.bytes` makes bytes of a text, and that costs nothing, as the window just looks at the text. `strings.from_bytes` goes back, and gives a `Result`, because not all bytes are a text.

## Taking it apart

Here swarm has something that few languages have, and that Erlang is loved for. You write down what a message looks like, and get its parts:

```swarm
fn read(message: Bytes) String
fn read(<<1: U8, size: U16, name: Bytes(size) | _>>), do: "a name of #{size} bytes, #{bytes.to_hex(name)}"
fn read(<<2: U8, x: I32, y: I32>>), do: "a point at #{x}, #{y}"
fn read(_), do: "something else"

fn main() do
  io.print(read(<<1: U8, 3: U16, b"ada">>))        # => a name of 3 bytes, 616461
  io.print(read(<<2: U8, 10: I32, -5: I32>>))      # => a point at 10, -5
  io.print(read(b"?"))                             # => something else
end
```

The size of a part can depend on one before it, as `size` does here. What is too short does not fit, and is no crash. And the same thing written as a value *makes* the bytes. [Bytes in
parts](../reference/packed.md) has everything that can stand there.

If you only want to know how they begin, it is as with a text: `b"\x89PNG" + rest`.

## What it costs

| | |
| --- | --- |
| `bytes.slice`, `\| rest`, a part in a pattern | nothing but a new window |
| `bytes.at` | one step, wherever it is |
| `a + b` | grows in place if nobody else holds `a`, or else copies |
| sending them to another actor | copies what the window shows |

So a parser that goes on with `rest` never copies anything. There is one catch: a small window keeps *all* bytes alive that are behind it. If you cut 20 bytes out of a file with 100 MB, and keep them in a state for days, the 100 MB
stay as well. Sending the piece to another actor copies only the 20.

## Good habits

- **Read with patterns, and not with positions.** The pattern *is* the description of the format.
- **For what is large, do not have all of it at once.** `files.open` and `http.fold_body` go through it in pieces.
- **To show them or put them into a text**, there are `bytes.to_hex` and `bytes.to_base64`.

All functions are in [`bytes`](../library/bytes.md).

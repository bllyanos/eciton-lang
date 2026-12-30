# Bytes

**Representation:** an immutable sequence of bytes, for binary data like images, compressed files and network packets. It is a *slice*: a reference to a buffer, an offset and a length. Several slices can share one
buffer. In Elixir, this is a binary, with its sub-binaries.

## Literals

```eciton
b"PNG\x00\xff"                          # => b"PNG\x00\xff"
strings.bytes("é") |> bytes.length      # => 2
bytes.to_hex(b"tea")                    # => "746561"
```

`strings.bytes` converts a string in O(1), as the slice shares the buffer of the string. `strings.from_bytes` is the inverse, and returns a `Result`, because not every byte sequence is valid UTF-8.

## Binary pattern matching

Like the bit syntax of Erlang and Elixir, a binary pattern describes the layout of a message, and binds its fields:

```eciton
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

The size of a segment can depend on an earlier one, as `size` does here. Input that is too short does not match, and does not crash. Used as an expression, the same syntax *constructs* bytes. [Binary
patterns](../reference/packed.md) in the reference lists all segment types, with signedness and endianness.

To match only a prefix, use the same pattern as for strings: `b"\x89PNG" + rest`.

## Performance

| | |
| --- | --- |
| `bytes.slice`, `\| rest`, a segment in a pattern | O(1), a new slice |
| `bytes.at` | O(1) |
| `a + b` | appended in place if `a` is uniquely referenced, otherwise a copy |
| sending them to another actor | copies the bytes of the slice, not the whole buffer |

So a recursive parser that continues with `rest` is zero-copy. There is one pitfall, which Erlang has too: a small slice keeps the *whole* buffer alive. If you slice 20 bytes out of a 100 MB file, and keep them in the state of an actor, the 100 MB
are retained. Sending the slice to another actor copies only the 20 bytes.

## Best practices

- **Parse with binary patterns, and not with offsets.** The pattern documents the format.
- **Stream large data** instead of loading it into memory, with `files.open` and `http.fold_body`.
- **To encode binary data as a string**, use `bytes.to_hex` or `bytes.to_base64`.

All functions are in [`bytes`](../library/bytes.md).

# Bytes in parts

`<<...>>` makes `Bytes` out of parts with a known size, and as a pattern it takes them apart again:

```swarm
fn packed(name: Bytes) Bytes, do: <<1: U8, bytes.length(name): U16, name: Bytes>>

fn name_in(message: Bytes) Option[Bytes]
fn name_in(<<1: U8, size: U16, name: Bytes(size) | _>>), do: Some(name)
fn name_in(_), do: None

fn main() do
  io.inspect(packed(b"ada"))                  # => b"\x01\x00\x03ada"
  io.inspect(name_in(packed(b"ada") + b"!"))  # => Some(b"ada")
  io.inspect(name_in(b"\x01\0\x09ada"))       # => None
end
```

| Part | What it holds |
| --- | --- |
| `n: U8` to `n: U64` | a number without a sign |
| `n: I8` to `n: I64` | a number with one |
| `n: Little(U16)` | a number that starts with its lowest byte. Without it, the highest comes first |
| `n: Bits(4)` | a number with so many bits. Together they have to fill whole bytes |
| `data: Bytes(size)` | so many bytes |
| `data: Bytes` | all of some bytes, where bytes are made |
| `b"PNG"` | these bytes |
| `\| rest` | whatever follows. Without it, nothing may be left |

- A size can use the parts before it, with `+`, `-` and `*`.
- What is too short or too long does not fit, and is no crash.
- Where bytes are made, a number that is too large for its part is a crash.

Known bytes at the start or the end are simpler as `b"\x89PNG" + rest`. `programs/packed.swr` tries all
of this.

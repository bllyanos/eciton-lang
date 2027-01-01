# Binary patterns

`<<...>>` (bit syntax) constructs `Bytes` from segments of a known size, and as a pattern it destructures them:

```eciton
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

| Segment | Meaning |
| --- | --- |
| `n: U8` to `n: U64` | an unsigned integer |
| `n: I8` to `n: I64` | a signed integer |
| `x: F32`, `x: F64` | a `Float`, in 4 or 8 bytes (IEEE 754) |
| `n: Little(U16)`, `x: Little(F32)` | a little-endian number. The default is big-endian |
| `n: Bits(4)` | an integer of so many bits. Together, bit fields must fill whole bytes |
| `data: Bytes(size)` | `size` bytes |
| `data: Bytes` | all bytes of a value, only in construction |
| `b"PNG"` | literal bytes |
| `\| rest` | the remaining bytes. Without it, the pattern must match to the end |

- A size can use the variables of earlier segments, with `+`, `-` and `*`.
- Input that is too short or too long does not match, and is no crash.
- In construction, an integer that overflows its segment is a crash. `F32` rounds to single precision, and a number
  that is too large becomes infinity.
- A pattern takes a float out with a name, and cannot compare it with a literal.

A fixed prefix or suffix is simpler as `b"\x89PNG" + rest`. `programs/packed.etn` shows all of this.

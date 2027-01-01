# Foreign functions (C)

```eciton
extern "libm.so.6" do
  fn cos(x: Float) Float
  fn split(x: Float, exponent: Out[I32]) Float as "frexp"
end

fn main() do
  io.print(cos(0.0))        # => 1.0
  io.print(split(10.0))     # => (0.625, 4)
end
```

The [guide](../guide/c.md) says how to use it, and what can go wrong.

```
extern "<library>" [on other threads | on one thread] do
  [pub] type <Name>
  fn <name>(<name>: <type>, ...) [<type>] [as "<name in C>"]
end
```

- An `extern` block is a top-level declaration. A file can have several, and each has at least one function.
- The library is a name that the dynamic linker finds, like `libz.so.1`, or an absolute path. Any other path with a
  `/`, like `native/libx.so`, is a file of the project or package, relative to its `eciton.toml`. `eciton build` embeds it.
- A foreign function is used like any other in its file: it is a first-class value, and can follow `|>` or
  `defer`. It has no type parameters, no body and no clauses, and is never `pub`.
- A `type` in the block is an opaque pointer type: its values only come from C. They can be compared with `==`, be
  keys of a map, be sent and be stored. They have no order, and cannot be serialized. With `pub`, other
  modules can name the type.

## Types

| Eciton | C, on 64-bit Linux |
| --- | --- |
| `I8`, `I16`, `I32`, `I64` | `int8_t`, `int16_t`, `int32_t` or `int`, `int64_t` or `long` |
| `U8`, `U16`, `U32`, `U64` | `uint8_t`, `uint16_t`, `uint32_t` or `unsigned`, `uint64_t` or `size_t` |
| `Int` | the same as `I64`. Also for a `size_t`, which is never that large |
| `Float` | `double` |
| `F32` | `float`. It only has this name in an `extern` and in [binary patterns](packed.md), and is a `Float` everywhere else |
| `Bool` | `bool`, and not an `int` |
| `String` | `const char *`, null-terminated |
| `Bytes` | `const void *`, not null-terminated |
| a `type` of an `extern` | an opaque pointer |
| `Option` of one of the last three | the same, where NULL is `None` |
| no return type | `void` |

A `newtype` or an `alias` of one of them is allowed as well.

- A `String` that contains a `\0` is a crash, as C would see it truncated.
- A returned `String` is copied up to its terminator, and is a crash if it is not valid UTF-8. Returned `Bytes`
  are copied up to the first 0 too, and can be anything.
- NULL is a crash if the return type is not an `Option`.
- `F32` rounds its argument to single precision.

## Out and InOut

`Out[T]` and `InOut[T]` are output parameters, and only allowed as the whole type of a parameter. C gets a pointer
to memory for a `T`, and its content after the call is returned.

| | Argument of the call | |
| --- | --- | --- |
| `Out[T]` | none | the memory is zeroed before the call |
| `Out[Bytes]` | an `Int`: the size of the buffer in bytes | it is zeroed before, and returned as a whole |
| `InOut[T]` | a `T` | |
| `InOut[Bytes]` | `Bytes` | C gets a copy, and the same number of bytes is returned |

- The call returns the result, if there is one, and then each `Out` and `InOut` in their order. That is
  a tuple if it is more than one value, and `Void` if it is none.
- T is a number, a `Bool`, `Bytes`, or an `Option` of an opaque `type`. That has to be an `Option`, because C
  leaves NULL there on failure. It cannot be a `String`: its ownership, and so who frees it, would be unknown.
- A negative buffer size is a crash, and so is one above the memory limit of the actor.

## Threads

| | |
| --- | --- |
| `extern "..." do` | The call runs directly on the scheduler thread of the actor. It is not preempted, and has a stack of 8 MB |
| `on other threads` | The call runs on a thread pool, with a stack of 8 MB per thread. The pool has up to 256 threads for the whole program, and further calls wait for one of them |
| `on one thread` | One dedicated thread for each library runs all of its calls in the order they come, until the program ends |

While the call runs on another thread, the actor is suspended as if it waited for a message. C works on copies of
the arguments then. If the actor ends before that, the call still completes, and its result is discarded.

## Symbol resolution

Every library with a reachable function is loaded at startup, before the constants are evaluated. A library or a
symbol that is missing ends the program with exit code 1, before any of its code has run. `eciton check` does not
look for them, and `eciton build` only for libraries of the project and its packages.

## Rejected signatures

- Variadic functions: `...` in the parameters, and functions that are known to be variadic in C, like `printf`, `open`, `ioctl` and
  `curl_easy_setopt`.
- Every type that is not listed above, among them structs, lists and functions (callbacks).
- An `extern` in a package whose name is not in `calls_c` of the project's `eciton.toml`.

Not checked: whether the declared signature matches the one in C, whether a buffer is large enough, and whether a
pointer is still valid.

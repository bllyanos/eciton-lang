# Functions of C

```swarm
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

- It stands at the top level of a file, as often as you like, and has at least one function.
- The library is a name that the system finds, like `libz.so.1`, or a path that begins with `/`.
- A function is one like any other in its file: it can be handed on as a value, and stand after `|>` or
  `defer`. It has no type parameters, no body and no versions, and is never `pub`.
- A `type` in there has no values but those that C gives. They can be compared with `==`, be keys of a
  map, be sent and be stored. They have no order, and cannot be written as data. With `pub`, other
  modules can name the type.

## Types

| In swarm | In C, on Linux with 64 bits |
| --- | --- |
| `I8`, `I16`, `I32`, `I64` | `int8_t`, `int16_t`, `int32_t` or `int`, `int64_t` or `long` |
| `U8`, `U16`, `U32`, `U64` | `uint8_t`, `uint16_t`, `uint32_t` or `unsigned`, `uint64_t` or `size_t` |
| `Int` | the same as `I64`. Also for a `size_t`, which is never that large |
| `Float` | `double` |
| `F32` | `float`. It only has this name in an `extern`, and is a `Float` everywhere else |
| `Bool` | `bool`, and not an `int` |
| `String` | `const char *`, with a 0 at its end |
| `Bytes` | `const void *`, and nothing at the end |
| a `type` of an `extern` | a pointer to something |
| `Option` of one of the last three | the same, where NULL is `None` |
| no result | `void` |

A `newtype` around one of them does as well, and so does an `alias`.

- A `String` with a `\0` in it is a crash, as C would only see a part.
- A `String` that comes back is copied up to its end, and is a crash if it is no UTF-8. `Bytes` as a
  result are copied up to the first 0 too, and can be anything.
- NULL where the result is no `Option` is a crash.
- `F32` rounds what it is given.

## Out and InOut

`Out[T]` and `InOut[T]` only stand around the whole type of a parameter. C gets a pointer to a place for
a `T`, and what is there afterwards comes back.

| | What a call gives for it | |
| --- | --- | --- |
| `Out[T]` | nothing | the place holds 0 before |
| `Out[Bytes]` | an `Int`: so many bytes of room | they are 0 before, and all of them come back |
| `InOut[T]` | a `T` | |
| `InOut[Bytes]` | `Bytes` | C gets a copy, and just as many come back |

- What comes back is the result, if there is one, and then each `Out` and `InOut` in their order. That is
  a tuple if it is more than one value, and `Void` if it is none.
- T is a number, a `Bool`, `Bytes`, or an `Option` of a `type`. That has to be an `Option`, because C
  leaves NULL there if something goes wrong. It cannot be a `String`: nobody could say who frees it.
- Less than no room is a crash, and so is more than the memory that the actor may have.

## Threads

| | |
| --- | --- |
| `extern "..." do` | The call runs at once, on the thread that the actor is on. It is not interrupted, and has a stack of 8 MB |
| `on other threads` | A thread of its own does it, with a stack of 8 MB. There are up to 256 for the whole program, and more calls wait for one of them |
| `on one thread` | One thread for each library does all of its calls in the order they come, until the program ends |

While another thread has the call, the actor waits as it does for a message. C works on copies of what it
was given then. If the actor ends before that, the call goes on, and nobody hears what came out.

## When things are looked for

Every library with a function that the program can reach is loaded before the first constant is worked
out. A library or a function that is not there ends the program with the code 1, before anything of it has
run. `swarm check` and `swarm build` do not look for them.

## What is refused

- `...` in the parameters, and functions that are known to have it in C, like `printf`, `open`, `ioctl` and
  `curl_easy_setopt`.
- Every type that is not listed above, among them structs, lists and functions.
- An `extern` in a package whose name is not in `calls_c` of the project's `swarm.toml`.

What cannot be found out: whether a function takes and gives what is declared, whether there is enough
room, and whether a pointer is still good.

# Calling C

There is a good library for nearly everything, and most of the old and good ones are written in C: to pack files, to draw pictures, to talk to devices. This last chapter shows how to use one of them.

It is also the only chapter with a warning. In swarm, a mistake is a message of the compiler or a crash of one actor. C knows neither. If you tell it something wrong, it can take the whole program down. So keep that part small,
and put a module around it that cannot be used wrongly.

Most of what is there for other languages is a library of C. `extern` names one, and the functions that
you use of it:

```swarm
extern "libc.so.6" do
  fn strlen(text: String) Int
  fn getpid() I32
end

fn main() do
  io.print(strlen("hello"))      # => 5
  io.print(getpid() > 0)         # => true
end
```

**`extern` is where the guarantees of swarm end.** C can write anywhere, and a mistake in there takes the
whole program along, with all of its actors: no supervisor gets to hear of it. swarm checks that you call
a function the way you declared it. Whether the library has it that way, nobody can check, as a library
does not say so. So read its documentation, and keep what stands in an `extern` small.

- The functions belong to their file, and cannot be `pub`. Around them you write a module that cannot be
  used in a wrong way, and that is what others see.
- Whoever looks for what can go wrong only has to look into files with an `extern`.

## A small module

This one packs bytes with zlib:

```swarm
extern "libz.so.1" do
  fn crc32(before: U64, data: Bytes, size: U32) U64
  fn compress_bound(size: Int) Int as "compressBound"
end

extern "libz.so.1" on other threads do
  fn compress(packed: Out[Bytes], length: InOut[Int], data: Bytes, size: Int) I32
end

pub fn checksum(data: Bytes) U64, do: crc32(0, data, U32(bytes.length(data)))

pub fn pack(data: Bytes) Result[Bytes, String] do
  size = bytes.length(data)
  room = compress_bound(size)
  match compress(room, room, data, size) do
    (0, packed, length) -> Ok(bytes.slice(packed, 0, length))
    (code, _, _) -> Err("zlib gave #{code}")
  end
end
```

- `as "compressBound"` is the name in C, if you want another one here.
- `on other threads` is for functions that [take long](#what-takes-long).
- `Out` and `InOut` are what C writes. That comes next.

## What C writes

A function of C has one result. If it has more to say, it takes pointers and writes there. In swarm
nothing changes, so all of that comes back, as a tuple:

| In C | In swarm | What you give | What comes back |
| --- | --- | --- | --- |
| `int *n`, only written | `n: Out[I32]` | nothing | an `I32` |
| `int *n`, read and written | `n: InOut[I32]` | an `I32` | an `I32` |
| `char *buffer` that gets filled | `buffer: Out[Bytes]` | how many bytes there is room for | all of that room |
| `char *data` that gets changed | `data: InOut[Bytes]` | `Bytes` | as many `Bytes` |

The result comes first, if there is one, and then the others in their order. So `compress` above takes
four values, the first of which is the room, and gives three.

**The room has to be enough.** C believes what you tell it, and writes over something else if the room is
smaller than the size that you hand over. The room is full of zeros before.

A struct that C takes a pointer to is only some bytes too. A [pattern](../reference/packed.md) takes it
apart, and it says where everything stands:

```swarm
extern "libc.so.6" do
  fn clock_gettime(clock: I32, time: Out[Bytes]) I32
end

pub fn seconds() Option[I64] do
  match clock_gettime(0, 16) do
    (0, <<seconds: Little(I64), _: Little(I64)>>) -> Some(seconds)
    _ -> None
  end
end
```

## What C hands out

Many libraries give a pointer to something that only they can look into. That is a `type` without
anything behind it:

```swarm
extern "libc.so.6" do
  type Stream

  fn tmpfile() Option[Stream]
  fn fputs(text: String, to: Stream) I32
  fn fclose(stream: Stream) I32
end

fn write_it() Option[Bool] do
  stream = tmpfile()?
  defer fclose(stream)
  Some(fputs("hello", stream) >= 0)
end

fn main(), do: io.print(write_it())      # => Some(true)
```

- Only C makes a `Stream`. A program can hand it on and compare it, and nothing else: there is no way
  into it, and none to calculate with it.
- **NULL is `None`.** A function that says `Stream` instead of `Option[Stream]` promises that NULL never
  comes, and crashes its actor if it does.
- **`defer` closes it**, also after a crash. Nothing gets closed by itself, and swarm does not know if
  something is closed already. Using it then can end the program.

### One that stays open

What stays open for longer belongs to a server, so only one actor uses it at a time. If that server
crashes, somebody else has to close it, who does nothing but wait for that:

```swarm
extern "libc.so.6" do
  type Stream

  fn tmpfile() Option[Stream]
  fn fputs(text: String, to: Stream) I32
  fn fclose(stream: Stream) I32
end

pub server Notes(stream: Stream) do
  on Write(text: String) Bool, do: fputs(text, stream) >= 0
  on Close do
    stop
  end
end

server Keeper(stream: Stream) do
  on Watch(notes: Address[Notes]) do
    monitor notes
  end

  on Down(_, _) do
    _ = fclose(stream)
    stop
  end
end

pub fn open() Option[Address[Notes]] do
  stream = tmpfile()?
  notes = spawn Notes(stream)
  call Watch(notes) on (spawn Keeper(stream))
  Some(notes)
end

fn main() do
  match open() do
    Some(notes) -> io.print(call Write("hello") on notes)      # => true
    None -> io.print("no file")
  end
end
```

`Stream` is not `pub`, so nobody outside can take it away from its server.

## What takes long

A function of C is not interrupted. While it runs, the thread does nothing else, and with
`--threads=1` nobody does. So where it runs is said behind the name of the library:

| | Which thread | For |
| --- | --- | --- |
| `extern "libz.so.1" do` | the one of the actor | what is done within a millisecond |
| `extern "libz.so.1" on other threads do` | any of up to 256 others | what computes for long, or waits for something |
| `extern "libz.so.1" on one thread do` | always the same one, one call after the other | libraries that want that, or cannot do two things at once |

- The actor waits in the last two, and all others go on. A call takes about 0.01 ms longer, and what is
  handed over gets copied.
- One library can stand in several `extern`, each with some of its functions.
- An actor goes from thread to thread. So what a library remembers for a thread, like `errno`, is only
  there in the next call with `on one thread`, and only if no other actor calls something in between.
- An actor that is told to end, or whose time is up, does not wait for C any more. The function still
  runs to its end. If somebody closes what it works with in the meantime, the program can crash. `on one
  thread` cannot get into that, as closing has to wait there too.

## Memory of C

A `String` or `Bytes` that comes back is a copy, and what C has stays as it was. If C wants to have it
back, take a type instead, and copy it with functions that C has for that:

```swarm
extern "libc.so.6" do
  type Text

  fn realpath(path: String, to: Option[Bytes]) Option[Text]
  fn length(text: Text) Int as "strlen"
  fn copy(to: Out[Bytes], from: Text, size: Int) as "memcpy"
  fn free(text: Text)
end

fn full(path: String) Option[Bytes] do
  text = realpath(path, None)?
  defer free(text)
  size = length(text)
  Some(copy(size, text, size))
end

fn main(), do: io.print(full("/usr/../"))      # => Some(b"/")
```

The other way, C only has what you hand over until the function comes back. It must not keep the
pointer, and must not write into a `String` or `Bytes` without `InOut`.

## If something is missing

A library is looked for when the program starts, and not in the middle of the night. Only what the
program really uses has to be there:

```
zlib.swr:4: cannot load the C library `libz.so.1`, which `crc32` is in. The system says: libz.so.1: cannot open shared object file: No such file or directory
zlib.swr:5: the C library `libz.so.1` has no function `crc33`
```

The name is the one of the file, with its version: `libz.so.1`, and not `libz.so`, which is often only
there for people who write in C. The system knows where to look, and `LD_LIBRARY_PATH` can say more. A
whole path like `/opt/x/libx.so` works too. `swarm check` and `swarm build` do not load anything.

## Packages

A package that calls C can do everything that your program may do, and take it along. So a project says
which ones it trusts with that, also those that only another package needs:

```toml
[package]
name = "hello"
calls_c = ["zlib"]
```

Without it the program does not compile, and the mistake names the package. `swarm add` and
`swarm update` say which packages call C, and which libraries they want.

## What does not work

- **Functions with `...`** at their end, like `printf` and `open`. They take values in another way.
  swarm refuses those it knows by name. Never declare another one as if it had a fixed number of values:
  on some computers that even works.
- **Structs as values**, and not as pointers, as a parameter or a result.
- **Callbacks**: C cannot call swarm.
- **`errno`** has no way to you, except for the one above.
- **Macros and `static inline`**. They are not in the library.

For all of these, a small library of your own in C helps, with functions that swarm can call. The exact
rules are in the [reference](../reference/c.md).

## The end, and where to go now

This was the last chapter. You began with a program that says hello, and you now know how to build one that sells tickets, gets up again when it falls, and runs on several machines.

The best way to go on is to build something of your own. If you would rather read first:

- [The examples](../examples/chat.md) are whole programs with tests. The chat is a good one to begin with.
- [The library](../library/index.md) has more in it than fits into a book.
- [The reference](../reference/lexical.md) says exactly what happens, in every case.

And if something in this book was unclear, that is a mistake of the book, and not yours.

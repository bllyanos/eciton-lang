# Calling C (FFI)

There is a good library for nearly everything, and most of the old and good ones are written in C: to compress files, to draw images, to talk to devices. This last chapter shows how to call one of them, through a *foreign function interface* (FFI).

It is also the only chapter with a warning. In Eciton, a bug is a compile error or a crash of one actor. C has no such safety. If you pass it something wrong, it can take the whole program down. So keep that part small,
and wrap it in a module with a safe API.

`extern` names a shared library, and declares the functions that
you use of it:

```eciton
extern "libc.so.6" do
  fn strlen(text: String) Int
  fn getpid() I32
end

fn main() do
  io.print(strlen("hello"))      # => 5
  io.print(getpid() > 0)         # => true
end
```

**`extern` is where the guarantees of Eciton end.** C can write to any memory, and a bug in there takes down the
whole program, with all of its actors: no supervisor can help. Eciton checks that you call
a function the way you declared it. Whether the declaration matches the library, nobody can check, as a library
does not contain its signatures. So read its documentation, and keep what stands in an `extern` small.

- The functions are private to their file, and cannot be `pub`. Around them you write a *safe wrapper*, a module that
  cannot be used in a wrong way, and that is the public API.
- To audit a program for unsafe code, you only have to look into files with an `extern`.

## A minimal binding

This one compresses bytes with zlib:

```eciton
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
- `on other threads` is for functions that [block or take long](#blocking-calls).
- `Out` and `InOut` are output parameters, which C writes to. They come next.

## Output parameters

A function in C has one return value. If it has more results, it takes pointers and writes there. In Eciton
values are immutable, so all of the results are returned, as a tuple:

| In C | In Eciton | What you pass | What is returned |
| --- | --- | --- | --- |
| `int *n`, only written | `n: Out[I32]` | nothing | an `I32` |
| `int *n`, read and written | `n: InOut[I32]` | an `I32` | an `I32` |
| `char *buffer` that gets filled | `buffer: Out[Bytes]` | the size of the buffer in bytes | the whole buffer |
| `char *data` that gets changed | `data: InOut[Bytes]` | `Bytes` | as many `Bytes` |

The return value comes first, if there is one, and then the output parameters in their order. So `compress` above
takes four arguments, the first of which is the size of the buffer, and returns three values.

**The buffer has to be large enough.** C trusts the size that you pass, and if the buffer is smaller, it writes over
other memory (a *buffer overflow*). The buffer is filled with zeros before.

A struct that C takes a pointer to is only some bytes too. A [binary pattern](../reference/packed.md) destructures
it, and describes its memory layout:

```eciton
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

## Pointers and ownership

Many libraries return a pointer to something that only they can look into, an *opaque pointer*. In Eciton that is a
`type` without a definition:

```eciton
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

- Only C creates a `Stream`. A program can pass it on and compare it, and nothing else: it cannot be
  dereferenced, and there is no pointer arithmetic.
- **NULL is `None`.** A function that declares `Stream` instead of `Option[Stream]` promises that it never returns
  NULL, and crashes its actor if it does.
- **`defer` closes it**, also after a crash. Nothing is freed automatically, and Eciton does not know if
  something is closed already. Using it after that (*use after free*) can crash the whole program.

### Long-lived handles

A handle that stays open for longer belongs in the state of an actor, so only one actor uses it at a time. If that
actor crashes, another one has to close it, which monitors the first and does nothing else:

```eciton
extern "libc.so.6" do
  type Stream

  fn tmpfile() Option[Stream]
  fn fputs(text: String, to: Stream) I32
  fn fclose(stream: Stream) I32
end

pub actor Notes(stream: Stream) do
  on Write(text: String) Bool, do: fputs(text, stream) >= 0
  on Close do
    stop
  end
end

actor Keeper(stream: Stream) do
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

`Stream` is not `pub`, so no other module can get it out of its actor.

## Blocking calls

A C function cannot be preempted. While it runs, it blocks its thread, and with
`--threads=1` the whole program. So the thread is declared after the name of the library:

| | Which thread | For |
| --- | --- | --- |
| `extern "libz.so.1" do` | the one of the actor | functions that return within a millisecond |
| `extern "libz.so.1" on other threads do` | any of up to 256 others | long computations, and blocking calls |
| `extern "libz.so.1" on one thread do` | always the same one, one call after the other | libraries that require that, or are not thread-safe |

- The actor waits in the last two, and all others go on. A call takes about 0.01 ms longer, and its arguments
  are copied.
- One library can stand in several `extern`, each with some of its functions.
- An actor moves between threads. So the thread-local state of a library, like `errno`, is only
  there in the next call with `on one thread`, and only if no other actor calls something in between.
- An actor that is told to end, or that exceeds its time limit, does not wait for C any more. The function still
  runs to its end. If another call frees what it works with in the meantime, the program can crash. `on one
  thread` does not have this race condition, as closing has to wait there too.

## Memory management

A `String` or `Bytes` that is returned is a copy, and the memory of C is not freed. If the caller has to free it,
declare an opaque type instead, and copy the contents with functions of C:

```eciton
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

In the other direction, C only borrows an argument until the function returns. It must not keep the
pointer, and must not write into a `String` or `Bytes` without `InOut`.

## Missing libraries

Libraries are loaded when the program starts, so a missing one is not found out in the middle of the night. Only
what the program really uses has to be there:

```
zlib.etn:4: cannot load the C library `libz.so.1`, which `crc32` is in. The system says: libz.so.1: cannot open shared object file: No such file or directory
zlib.etn:5: the C library `libz.so.1` has no function `crc33`
```

The name is that of the file, with its version: `libz.so.1`, and not `libz.so`, which is often only
installed for C development. The system has a search path, and `LD_LIBRARY_PATH` adds to it. An
absolute path like `/opt/x/libx.so` works too. `eciton check` and `eciton build` do not load anything.

### Shipping your own library

A project can also bring its library along, for example a small wrapper. Write its path from the folder with the `eciton.toml`:

```eciton
extern "native/libwrapper.so" do
  fn start() I32
end
```

`eciton build` embeds the file, so the executable needs nothing else. Eciton does not compile C: run your C compiler
first, and put the finished library into a package that others use. It only works on systems like the one it was made for.

## Packages

A package that calls C can do everything that your program may do, and crash all of it. So a project lists
the packages that it trusts with that, including transitive dependencies:

```toml
[package]
name = "hello"
calls_c = ["zlib"]
```

Without it the program does not compile, and the error names the package. `eciton add` and
`eciton update` say which packages call C, and which libraries they need.

## Limitations

These are not supported:

- **Variadic functions**, with `...` at their end, like `printf` and `open`. They have another calling convention.
  Eciton refuses those it knows by name. Never declare another one as if it had a fixed number of parameters:
  on some computers that even works.
- **Structs by value**, and not by pointer, as a parameter or a result.
- **Callbacks**: C cannot call Eciton.
- **`errno`** is not accessible, except for the way above.
- **Macros and `static inline` functions**. They are not in the library.

For all of these, write a small wrapper library in C, with functions that Eciton can call. The exact
rules are in the [reference](../reference/c.md).

## The end, and where to go now

This was the last chapter. You began with a program that says hello, and you now know how to build one that sells tickets, gets up again when it falls, and runs on several machines.

The best way to go on is to build something of your own. If you would rather read first:

- [The examples](../examples/chat.md) are whole programs with tests. The chat is a good one to begin with.
- [The library](../library/index.md) has more in it than fits into a book.
- [The reference](../reference/lexical.md) says exactly what happens, in every case.

And if something in this book was unclear, that is a mistake of the book, and not yours.

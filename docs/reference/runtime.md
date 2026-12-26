# How it runs

`swarm run` reads and checks all files of a program, makes machine code of them in memory with
[Cranelift](https://cranelift.dev), and starts it. That takes less than 0.1 s for most programs.

## Memory

- Values are counted, and freed or reused as soon as nobody needs them. There is no garbage collector,
  and so no pause.
- A list or a map that only one name leads to is changed in place, so `lists.append` in a loop is quick.
  Programs cannot tell.
- Every actor has its own heap. A message is copied to the heap of whoever gets it.

| | Memory |
| --- | --- |
| a server that waits, with an `Int` as its state | 0.7 KB |
| a server after some messages, with a struct and a list | about 2 KB |
| a function that waits in the middle | 5.5 KB, and 2.8 KB after a second or two |

## Taking turns

- Actors run on all cores, or on as many threads as `--threads=4` says. An actor can go on in another
  thread.
- Each is interrupted after 20,000 calls and turns of loops, so nobody can keep the others waiting. Only a
  function of the library, like `lists.sort` on a very long list, or [one of C](c.md#threads) is not
  interrupted halfway.
- Actors that wait for a time, a message or a connection cost nothing in the meantime.
- Every thread has a queue of its own. An actor runs next where the one runs that sent it something, and
  threads without work take some from those that have too much.
- One server is one actor, so it never uses more than one core. If very many ask it at once, more of
  them, each for a part, are the way out, or a [table](../guide/tasks.md).

## Limits

| What | Limit |
| --- | --- |
| messages that wait for one actor | 16, then whoever sends waits. 1,024 for a `call`, which waits anyway |
| a `call` | 5 seconds, unless it says otherwise |
| the stack of an actor | 16 MB. More is a crash |
| a request to `HttpServer` | 64 KB of headers. `http.body` takes 10 MB, or what it is told, and `http.save_body` any size |
| an answer to `http.send` | 100 MB |
| functions of C `on other threads` | 256 at the same time, then the next one waits |
| what `http.upload` and `http.with_pieces` send | any size |
| `tcp.connect` and `tcp.open` | 10 seconds until there is a connection |
| names of hosts that are looked up at once | 256. More wait for their turn, as part of their time |

## How a program ends

| Code | When |
| --- | --- |
| 0 | `main` has ended |
| 1 | it did not compile, something crashed that nobody looked after, or every actor waited for another |
| 2 | the command line made no sense |
| any | `system.exit(code)` |

Whatever still runs when `main` ends is cut off.

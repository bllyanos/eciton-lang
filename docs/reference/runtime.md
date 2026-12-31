# Runtime

`eciton run` parses and type-checks all files of a program, compiles them to machine code in memory with
[Cranelift](https://cranelift.dev), and starts it. That takes less than 0.1 s for most programs.

## Memory

- Values are reference counted, and freed or reused as soon as the last reference is gone. There is no garbage
  collector, and so there are no GC pauses.
- A list or a map that is uniquely referenced is mutated in place, and copied on write otherwise. So `lists.append`
  in a loop is fast. Programs cannot observe the difference.
- Every actor has its own heap. A message is copied to the heap of the receiver.

| | Memory |
| --- | --- |
| an idle actor, with an `Int` as its state | 0.7 KB |
| an actor after some messages, with a struct and a list | about 2 KB |
| a function that is suspended halfway | 5.5 KB, and 2.8 KB after a second or two |

## Scheduling

- Actors are scheduled on one thread per core, or on the number of threads in `--threads=4`. An actor can move to
  another thread.
- Scheduling is preemptive: an actor is preempted after 20,000 function calls and loop iterations, so none can
  starve the others. Only a library function, like `strings.replace` on a very long text, or [one of C](c.md#threads)
  is not preempted halfway.
- Actors that wait for a timer, a message or a connection use no CPU time.
- Every thread has its own run queue. The receiver of a message is queued on the thread of the sender, and idle
  threads steal work from busy ones (work stealing).
- An actor never uses more than one core. If it becomes a bottleneck, shard it into several
  actors, or use a [table](../guide/tasks.md#tables).

## Limits

| What | Limit |
| --- | --- |
| mailbox of an actor | 16 messages, then the sender blocks. 1,024 for a `call`, which blocks anyway |
| timeout of a `call` | 5 seconds by default |
| stack of an actor | 16 MB. An overflow is a crash |
| a request to `HttpServer` | 64 KB of headers. `http.body` accepts 10 MB, or the limit it is given, and `http.save_body` any size |
| a response to `http.send` | 100 MB |
| C functions `on other threads` | 256 concurrent calls, then the next one waits |
| request bodies of `http.upload` and `http.with_pieces` | any size |
| `tcp.connect` and `tcp.open` | connection timeout of 10 seconds |
| concurrent DNS lookups | 256. Further ones are queued, which counts towards their timeout |

## Exit codes

| Code | When |
| --- | --- |
| 0 | `main` has returned |
| 1 | a compile error, an `Err` that `main` returns, a crash in `main` or in a [spawned function](actors.md#lifecycle), or a [deadlock](actors.md#deadlocks) |
| 2 | invalid command-line arguments |
| any | `system.exit(code)` |

Actors that still run when `main` returns are terminated.

`main` returns nothing, or `Result[Void, E]` with any type for the error. An `Err` is printed to standard error.

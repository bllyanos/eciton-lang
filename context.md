# Progress

Last updated: 2026-12-23

## Now

The basics of the language work from source to machine code. Nothing is half done.
Several threads work too, but have not been tried on several real cores yet (see Next).

## Done

- [x] Language design in PL Studio, exported to `swarm-spec.md` and `swarm-blueprint.json`
- [x] Lexer and parser, compared with those of PL Studio
- [x] Type checker: generics, exhaustive matches, typed messages and registries, modules
- [x] Machine code with Cranelift, compiled in memory
- [x] Memory: counted values, reuse in place, a heap for each actor
- [x] Actors: preemptive scheduler, servers, supervisors, registries, links, monitors, timers, bounded mailboxes, deadlock reports
- [x] Library: numbers, Decimal, text, lists, maps, bytes, files, `http_get`
- [x] `swarm run`, `test`, `check`, `parse`
- [x] All Go code removed (`19734e9`)
- [x] Several threads: actors move freely between cores, `--threads=N`
- [x] Stacks no longer take 2 MB each (huge pages are off for them)

27 tests pass. About 5,000 programs with random mistakes did not crash the compiler.

## Next

To choose from:

- [ ] Measure several threads on several real cores (`programs/parallel.swr`). So far everything ran on one core only, also with `--threads=8`
- [ ] `swarm build`: a program as a file of its own
- [ ] `extern fn`: calling C

## Later

- [ ] Packages from Git repositories, with a lockfile
- [ ] Formatter
- [ ] Language server
- [ ] Documentation generator

## Known limits

- All mailboxes share one lock. Programs that mostly send messages gain little from more cores.
- A function of the library, like `sort` on a very long list, is not interrupted halfway.
- What different actors print at the same time can come in any order. `--threads=1` always gives the same.
- `http_get` needs the `curl` program and full addresses.
- One expression with 100,000 terms takes about 5 s and 1.1 GB to compile.
- The script that made `tests/oracle.json` is not in this repository, so the file cannot be made again without writing it anew.

## Decisions

- **Cranelift, not Go.** The spec was exported while Go was the target and still says so. It should be changed in PL Studio and exported again.
- **Own scheduler**, preemptive, so one busy actor cannot stop the others.
- **One lock for what actors share**, and none for what they own. Simple first: split it when measurements ask for it.
- **Ends that take others along wait until nobody runs**, so an actor is never stopped in the middle of something. That is at most one turn away.
- **One Rust program.** No JSON between the stages, and no second process.
- **Constants cannot be declared twice** at the top level, though the PL Studio simulator allows it. Inside a function a name can get a new value in the same block.

## Numbers

One core, `--time`, 2026-12-23:

| Program | Time | Memory |
| --- | --- | --- |
| `programs/fib.swr` | 0.26 s | 7 MB |
| `programs/messages.swr` (3M casts, 1M calls) | 0.58 s | 7 MB |
| `programs/memory.swr` | 0.54 s | 68 MB |
| `programs/parallel.swr` | 0.90 s | 8 MB |
| 10,000 actors that sleep | 0.55 s, 0.5 s of it asleep | 83 MB |

With `--threads=4` on that one core the times are within 5 %, but `programs/chaos.swr` goes from 26 to 39 ms.

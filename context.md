# Progress

Last updated: 2026-12-23

## Now

The basics of the language work from source to machine code. Nothing is half done.
The next big step has not been chosen yet (see Next).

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

25 tests pass. About 5,000 programs with random mistakes did not crash the compiler.

## Next

To choose from. The first is suggested, because it changes the runtime the most and
gets more expensive as the code grows.

- [ ] Several threads: share actors between cores, as Erlang does. The `static mut` state in `src/rt/` has to go first
- [ ] `swarm build`: a program as a file of its own
- [ ] `extern fn`: calling C

## Later

- [ ] Packages from Git repositories, with a lockfile
- [ ] Formatter
- [ ] Language server
- [ ] Documentation generator

## Known limits

- All actors share one thread.
- A function of the library, like `sort` on a very long list, is not interrupted halfway.
- `http_get` needs the `curl` program and full addresses.
- One expression with 100,000 terms takes about 5 s and 1.1 GB to compile.
- The script that made `tests/oracle.json` is not in this repository, so the file cannot be made again without writing it anew.

## Decisions

- **Cranelift, not Go.** The spec was exported while Go was the target and still says so. It should be changed in PL Studio and exported again.
- **Own scheduler**, preemptive, so one busy actor cannot stop the others.
- **One Rust program.** No JSON between the stages, and no second process.
- **Constants cannot be declared twice** at the top level, though the PL Studio simulator allows it. Inside a function a name can get a new value in the same block.

## Numbers

One core, `--time`, 2026-12-23:

| Program | Time | Memory |
| --- | --- | --- |
| `programs/fib.swr` | 0.33 s | 9 MB |
| `programs/messages.swr` (3M casts, 1M calls) | 0.68 s | 11 MB |
| `programs/memory.swr` | 0.73 s | 38 MB |

# swarm

A small language with actors built in. This prototype compiles to Go.

- `swarm-spec.md`: the language, exported from PL Studio
- `examples/*.swr`: sample programs, and `examples/project` is one with several files
- `syntax/`: lexer and parser, compared with the parser of PL Studio in its tests
- `cmd/swarm`: the command line tool
- `rt/`: the runtime every compiled program uses (actors, supervisors, registries, lists, maps)
- `examples/crashes/main.go`: `crashes.swr` in Go, written by hand the way the compiler will write it

Programs can be parsed, but not yet checked, compiled or run.

```sh
go run ./cmd/swarm parse examples/crashes.swr
go run ./examples/crashes
go test ./...
```

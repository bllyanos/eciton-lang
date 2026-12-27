# Introduction

A small language where programs are made of servers that talk to each other. It is compiled when it
starts, checks every type and every message before that, and comes with what most programs need: a
web server, SQLite, JSON, jobs, logs and a formatter.

```swarm
server Counter do
  state count: Int = 0

  on Add(n: Int), do: next with (count: count + n)
  on Total Int, do: count
end

fn main() do
  counter = spawn Counter()
  cast Add(2) on counter
  cast Add(3) on counter
  io.print(call Total on counter)      # => 5
end
```

- **Nothing changes.** A value stays what it is, and only a server has a state, which changes at the
  end of a message.
- **Nothing is missing by surprise.** There is no `null`: what can be absent is an `Option`, and what
  can fail is a `Result`.
- **One crash is not the end.** Every actor has its own memory. When one crashes, its supervisor
  starts it again, and the others never notice.
- **Nobody has to wait for a busy actor.** Actors take turns by themselves, on all cores.

swarm is an experiment, and still changes. What works today can be written in another way tomorrow.

## Where to go

- **[Getting started](start.md)** New here? Install it, write a first program, and read on from there.
- **[Learn by building](../learn/index.md)** Rather a story than rules? A ticket shop in six chapters, with everything that goes wrong on
  the way.
- **[The library](../library/index.md)** Looking for a function? Every module, by what you want to do.
- **[The reference](../reference/lexical.md)** What exactly does it do? Every rule of the language.
- **[Examples](../examples/users_api.md)** Whole programs with tests, to read from top to bottom.

The imports of the library are left out in most pieces of code here. If one is missing, the compiler
says which, and editors add it.

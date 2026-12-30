# Introduction

Welcome! This book teaches Eciton, a small language for programs that have to stay up. It starts with one line on a screen, and
ends with a web server that sells tickets, survives its own crashes, and runs on several machines.

Here is a whole Eciton program. Do not worry about the details yet, only look at the structure:

```eciton
actor Counter do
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

There is an *actor* that holds a number as its state, and a `main` that sends it messages. Nearly everything you will build is made like this:
small actors that own something, and talk to each other. If one of them crashes, the others go on.

> **About the name:** *Eciton*, say *ESS-ih-ton*, is a genus of army ants. Their nest is made of the ants themselves, which hold on to each other. No ant is in command, and the colony carries on when some are lost. Actors are like that too. The command is `eciton`, and files end in `.etn`.

## What Eciton is about

Four ideas come back in every chapter:

- **Values are immutable.** Once made, a value never changes. Only an actor has mutable state, and that is updated at the end of a
  message. So when you read a function, you never have to ask who else is changing its data.
- **Nothing is missing by surprise.** There is no `null`. What can be absent is an `Option`, what can fail is a `Result`, and the
  compiler does not let you forget either.
- **One crash is not the end.** Actors are isolated: every one has its own memory. When one crashes, its supervisor restarts it.
- **Nobody has to wait for a busy actor.** Scheduling is preemptive: a busy actor is interrupted so that others can run, on all cores.

The idea of actors and supervisors comes from Erlang and Elixir. What Eciton adds to it is static typing: every type is known at
compile time.

## Who this book is for

You should have written programs before, in any language. We do not explain what a function is, but we do explain everything that
is different here. If you know Elixir, the actors will look familiar and the types will be new. If you know Rust or TypeScript, it
is the other way round.

## How to use it

Read it from front to back: each chapter builds on those before it. There are two kinds of chapters. Most of them are about an
idea, with small programs that show it. In two of them we build something together: a [deploy pipeline](deploy-pipeline.md) in
chapter 2, and a [ticket shop](../learn/index.md) in chapter 10.

- **Chapter 1** installs Eciton and runs a first program.
- **Chapter 2** jumps right in. If you would rather learn each part before you use it, skip it and come back.
- **Chapters 3 to 5** are about values, functions, types and errors. That is the part that other languages have too.
- **Chapters 6 to 9** are the heart of the book: actors, message passing, crashes and supervisors.
- **Chapter 10** uses all of it for one real program.
- **Chapters 11 to 14** cover what programs need around that: tests, packages, files, databases, the web.
- **Chapter 15** asks which actors there should be at all.
- **Chapters 16 and 17** deploy it, and call C libraries.

Mistakes are a part of learning a language, so this book makes many of them on purpose. When a program does not compile, we
show it together with the compiler error. A red comment marks such a line.

> Every program in this book is compiled and run whenever the book is made. What stands behind `# =>` is the actual output.
> The button in the corner of a listing copies it. Imports of the library are left out in most of them, and `eciton check` says which
> ones it wants.

If you want to look something up, there are faster places: [the library](../library/index.md) has every function, and [the
reference](../reference/lexical.md) every rule.

## A word of warning

Eciton is an experiment, and still changes. What works today can be written in another way tomorrow. The `CHANGELOG.md` lists the changes,
and a project says [which Eciton it is made for](projects.md#pinning-the-eciton-version).

Ready? Then let us [get started](start.md).

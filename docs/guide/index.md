# Introduction

Welcome! This book teaches swarm, a small language for programs that have to stay up. It starts with one line on a screen, and
ends with a web server that sells tickets, survives its own crashes, and runs on several machines.

Here is a whole swarm program. Do not worry about the words yet, only about the shape of it:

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

There is a *server* that keeps a number, and a `main` that sends it messages. Nearly everything you will build is made like this:
small servers that own something, and talk to each other. If one of them crashes, the others go on.

## What swarm is about

Four ideas come back in every chapter:

- **Nothing changes.** A value stays what it is. Only a server has a state, and that changes at the end of a message. So when you
  read a function, you never have to ask who else is changing its data.
- **Nothing is missing by surprise.** There is no `null`. What can be absent is an `Option`, what can fail is a `Result`, and the
  compiler does not let you forget either.
- **One crash is not the end.** Every actor has its own memory. When one crashes, its supervisor starts it again.
- **Nobody has to wait for a busy actor.** Actors take turns by themselves, on all cores.

The idea of actors and supervisors comes from Erlang and Elixir. That everything has a type, known before the program runs, is what swarm
adds to it.

## Who this book is for

You should have written programs before, in any language. We do not explain what a function is, but we do explain everything that
is different here. If you know Elixir, the servers will look familiar and the types will be new. If you know Rust or TypeScript, it
is the other way round.

## How to use it

Read it from front to back: each chapter builds on those before it. There are two kinds of chapters. Most of them are about an
idea, with small programs that show it. In two of them we build something together: a [guessing game](guessing-game.md) in
chapter 2, and a [ticket shop](../learn/index.md) in chapter 10.

- **Chapter 1** installs swarm and runs a first program.
- **Chapter 2** jumps right in. If you would rather learn each part before you use it, skip it and come back.
- **Chapters 3 to 5** are about values, functions, types and errors. That is the part that other languages have too.
- **Chapters 6 to 9** are the heart of the book: servers, messages, crashes and supervisors.
- **Chapter 10** uses all of it for one real program.
- **Chapters 11 to 14** are what programs need around that: tests, packages, files, databases, the web.
- **Chapter 15** asks which servers there should be at all.
- **Chapters 16 and 17** put it online, and call libraries of C.

Mistakes are a part of learning a language, so this book makes many of them on purpose. When a program does not compile, we
show it, and what the compiler has to say. A red comment marks such a line.

> Every program in this book is compiled and run whenever the book is made. What stands behind `# =>` is what really came out.
> The button in the corner of a listing copies it. Imports of the library are left out in most of them, and `swarm check` says which
> ones it wants.

Whoever looks for one thing finds it faster elsewhere: [the library](../library/index.md) has every function, and [the
reference](../reference/lexical.md) every rule.

## A word of warning

swarm is an experiment, and still changes. What works today can be written in another way tomorrow. The `CHANGELOG.md` says what,
and a project says [which swarm it is made for](projects.md#versions-of-swarm).

Ready? Then let us [get started](start.md).

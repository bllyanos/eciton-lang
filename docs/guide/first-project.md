# Hello, project!

A project is a folder with a `swarm.toml` in it. You could make one by hand, but there is a command for that:

```sh
$ swarm new hello
hello is ready:

  cd hello
  swarm test
  swarm run
```

Let us do what it says, and look into the folder:

```text
hello/
  swarm.toml               its name, and what it needs
  src/main.swr             where it starts
  src/greetings.swr        a module
  tests/greetings_test.swr its test
  Dockerfile
```

There are also a `.gitignore` and a `.dockerignore`. The interesting part is `src`, so start there.

## Two files

`src/main.swr` is where the program begins:

```shown src/main.swr "The program that swarm new makes"
import hello.greetings
import io
import lists
import options
import system

fn main() do
  name = lists.first(system.args()) |> options.unwrap_or("world")
  greetings.hello(name) |> io.print
end
```

The first import is new. `hello.greetings` is the file `src/greetings.swr` of the project `hello`. The others are modules of the library.

There are some things in `main` that we have not talked about, and that is fine. It takes the first word behind the command, or
`world` if there is none, and hands it to `greetings.hello`. Try it:

```sh
$ swarm run
Hello, world!
$ swarm run . Ada
Hello, Ada!
```

## A test from the start

The project comes with a test, because a test that has to be set up first never gets written:

```shown tests/greetings_test.swr "A test"
import assert
import hello.greetings

test "says hello" do
  assert.equal(greetings.hello("Ada"), "Hello, Ada!")
end
```

It reads like a sentence. `swarm test` runs all files in `tests/` that end in `_test.swr`:

```sh
$ swarm test
tests/greetings_test.swr
  ok      says hello
1 passed, 0 failed
```

## Checking without running

While you write, you often only want to know whether it still fits together. `swarm check` looks for mistakes and runs nothing. If it
says nothing, all is well.

Even better is to have it done for you. `swarm run --watch` starts the program again [whenever you save a file](tools.md#start-again-by-itself).

## Summary

You are already off to a great start! In this chapter you

- installed swarm,
- wrote a program in one file, and ran it with `swarm run`,
- read your first messages of the compiler,
- made a project with `swarm new`, and ran its test with `swarm test`.

This is a good time to write something larger. In the next chapter we make [a game](guessing-game.md). If you would rather know the
parts first, go on with [chapter 3](common.md), and come back to the game later.

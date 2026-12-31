# Hello, project!

A project is a folder with an `eciton.toml` in it. You could make one by hand, but there is a command for that:

```sh
$ eciton new hello
hello is ready:

  cd hello
  eciton test
  eciton run
```

Let us do what it says, and look into the folder:

```text
hello/
  eciton.toml               its name, and what it needs
  src/main.etn             where it starts
  src/greetings.etn        a module
  tests/greetings_test.etn its test
  Dockerfile
```

There are also a `.gitignore` and a `.dockerignore`. The interesting part is `src`, so start there.

## Two files

`src/main.etn` is the entry point of the program:

```shown src/main.etn "The program that eciton new makes"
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

The first import is new. `hello.greetings` is the file `src/greetings.etn` of the project `hello`. The others are modules of the standard library.

There are some things in `main` that we have not talked about, and that is fine. It takes the first command-line argument, or
`world` if there is none, and passes it to `greetings.hello`. Try it:

```sh
$ eciton run
Hello, world!
$ eciton run . Ada
Hello, Ada!
```

## A test from the start

The project comes with a test, because a test that has to be set up first never gets written:

```shown tests/greetings_test.etn "A test"
import assert
import hello.greetings

test "says hello" do
  assert.equal(greetings.hello("Ada"), "Hello, Ada!")
end
```

It reads like a sentence. `eciton test` runs all files in `tests/` that end in `_test.etn`:

```sh
$ eciton test
tests/greetings_test.etn
  ok      says hello
1 passed, 0 failed
```

## Type checking without running

While you write, you often only want to know whether the types still fit together. `eciton check` does the type checking and runs nothing.
If it says nothing, there are no errors. It also looks at files that [nobody imports yet](projects.md#files-that-nobody-imports).

Even better is to have it done for you. `eciton run --watch` restarts the program [whenever you save a file](tools.md#watch-mode).

## Summary

You are already off to a great start! In this chapter you

- installed Eciton,
- wrote a program in one file, and ran it with `eciton run`,
- read your first compiler errors,
- made a project with `eciton new`, and ran its test with `eciton test`.

This is a good time to write something larger. In the next chapter we build [a deploy pipeline](deploy-pipeline.md). If you would rather know the
parts first, go on with [chapter 3](common.md), and come back to the pipeline later.

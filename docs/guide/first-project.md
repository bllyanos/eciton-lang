# Hello, project!

A project is a folder with an `amerta.toml` in it. You could make one by hand, but there is a command for that:

```sh
$ amerta new hello
hello is ready:

  cd hello
  amerta test
  amerta run
```

Let us do what it says, and look into the folder:

```text
hello/
  amerta.toml               its name, and what it needs
  src/main.amt             where it starts
  src/greetings.amt        a module
  tests/greetings_test.amt its test
  Dockerfile
```

There are also a `.gitignore` and a `.dockerignore`. The interesting part is `src`, so start there.

## Two files

`src/main.amt` is the entry point of the program:

```shown src/main.amt "The program that amerta new makes"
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

The first import is new. `hello.greetings` is the file `src/greetings.amt` of the project `hello`. The others are modules of the standard library.

There are some things in `main` that we have not talked about, and that is fine. It takes the first command-line argument, or
`world` if there is none, and passes it to `greetings.hello`. Try it:

```sh
$ amerta run
Hello, world!
$ amerta run . Ada
Hello, Ada!
```

## A test from the start

The project comes with a test, because a test that has to be set up first never gets written:

```shown tests/greetings_test.amt "A test"
import assert
import hello.greetings

test "says hello" do
  assert.equal(greetings.hello("Ada"), "Hello, Ada!")
end
```

It reads like a sentence. `amerta test` runs all files in `tests/` that end in `_test.amt`:

```sh
$ amerta test
tests/greetings_test.amt
  ok      says hello
1 passed, 0 failed
```

## Type checking without running

While you write, you often only want to know whether the types still fit together. `amerta check` does the type checking and runs nothing.
If it says nothing, there are no errors.

Even better is to have it done for you. `amerta run --watch` restarts the program [whenever you save a file](tools.md#watch-mode).

## Summary

You are already off to a great start! In this chapter you

- installed Amerta,
- wrote a program in one file, and ran it with `amerta run`,
- read your first compiler errors,
- made a project with `amerta new`, and ran its test with `amerta test`.

This is a good time to write something larger. In the next chapter we build [a deploy pipeline](deploy-pipeline.md). If you would rather know the
parts first, go on with [chapter 3](common.md), and come back to the pipeline later.

# Hello, project!

A project is a folder with a `terium.toml` in it. You could make one by hand, but there is a command for that:

```sh
$ terium new hello
hello is ready:

  cd hello
  terium test
  terium run
```

Let us do what it says, and look into the folder:

```text
hello/
  terium.toml               its name, and what it needs
  src/main.terium             where it starts
  src/greetings.terium        a module
  tests/greetings_test.terium its test
  Dockerfile
```

There are also a `.gitignore` and a `.dockerignore`. The interesting part is `src`, so start there.

## Two files

`src/main.terium` is the entry point of the program:

```shown src/main.terium "The program that terium new makes"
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

The first import is new. `hello.greetings` is the file `src/greetings.terium` of the project `hello`. The others are modules of the standard library.

There are some things in `main` that we have not talked about, and that is fine. It takes the first command-line argument, or
`world` if there is none, and passes it to `greetings.hello`. Try it:

```sh
$ terium run
Hello, world!
$ terium run . Ada
Hello, Ada!
```

## A test from the start

The project comes with a test, because a test that has to be set up first never gets written:

```shown tests/greetings_test.terium "A test"
import assert
import hello.greetings

test "says hello" do
  assert.equal(greetings.hello("Ada"), "Hello, Ada!")
end
```

It reads like a sentence. `terium test` runs all files in `tests/` that end in `_test.terium`:

```sh
$ terium test
tests/greetings_test.terium
  ok      says hello
1 passed, 0 failed
```

## Type checking without running

While you write, you often only want to know whether the types still fit together. `terium check` does the type checking and runs nothing.
If it says nothing, there are no errors.

Even better is to have it done for you. `terium run --watch` restarts the program [whenever you save a file](tools.md#watch-mode).

## Summary

You are already off to a great start! In this chapter you

- installed Tetramorium,
- wrote a program in one file, and ran it with `terium run`,
- read your first compiler errors,
- made a project with `terium new`, and ran its test with `terium test`.

This is a good time to write something larger. In the next chapter we build [a deploy pipeline](deploy-pipeline.md). If you would rather know the
parts first, go on with [chapter 3](common.md), and come back to the pipeline later.

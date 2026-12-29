# Getting started

Every journey starts somewhere. In this chapter we

- install Tetramorium,
- write a program that prints `Hello, world!`,
- and let `terium new` make a project, with a test in it.

## Installation

Tetramorium is one program. The compiler, the formatter, the test runner, the standard library and this book are all inside of it, so there is
nothing else to install afterwards.

For now it is built from source. That needs [Rust](https://rustup.rs) and a few minutes. In the folder of Tetramorium:

```sh
$ cargo build --release
$ ln -s "$PWD/target/release/terium" ~/.local/bin/terium
```

The second line links it into a directory where most shells look for programs. To see whether that worked, ask for its version:

```sh
$ terium version
terium 0.5.0
```

If you see a number, everything is ready. If your shell does not know `terium`, then `~/.local/bin` is not on your `PATH`.

> In this book, lines that you type in a terminal start with a `$`. You do not type the `$` itself. Lines without one are what the
> program answers.

## Your editor

You can write Tetramorium in any text editor. It is nicer in one that knows the language, though. `terium lsp` works with every editor
that speaks the Language Server Protocol: it shows errors while you type and types on hover, completes, adds missing
imports, and renames a symbol in the whole project. `editors/README.md` says how to set up Neovim and VS Code.

## All commands

You will meet most of these on the way, one at a time:

| Command | What it does |
| --- | --- |
| `terium new hello` | makes a [small project](first-project.md) that runs. `--web` makes a web server |
| `terium run hello.terium` | runs a file, or the project in a folder. What follows are the command-line arguments of the program |
| `terium check` | type checks, and runs nothing |
| `terium repl` | evaluates [what you type](tools.md#the-repl), line by line |
| `terium test` | runs the [tests](projects.md#tests) of a project |
| `terium format` | writes files in the one style of Tetramorium |
| `terium build` | builds a [standalone executable](production.md#building-an-executable), which runs without Tetramorium |
| `terium docs --serve` | shows this book, and the pages of your project, at `http://localhost:4400` |
| `terium top` | inspects a [running program](production.md#observability) |

Now that Tetramorium is there, let us write something with it.

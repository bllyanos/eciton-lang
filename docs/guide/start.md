# Getting started

Every journey starts somewhere. In this chapter we

- install swarm,
- write a program that prints `Hello, world!`,
- and let `swarm new` make a project, with a test in it.

## Installation

swarm is one program. The compiler, the formatter, the tests, the library and this book are all inside of it, so there is nothing
else to install afterwards.

For now it is built from its sources. That needs [Rust](https://rustup.rs) and a few minutes. In the folder of swarm:

```sh
$ cargo build --release
$ ln -s "$PWD/target/release/swarm" ~/.local/bin/swarm
```

The second line puts it where your shell looks for programs. To see whether that worked, ask for its version:

```sh
$ swarm version
swarm 0.4.0
```

If you see a number, everything is ready. If your shell does not know `swarm`, then `~/.local/bin` is not on your `PATH`.

> In this book, lines that you type in a terminal start with a `$`. You do not type the `$` itself. Lines without one are what the
> program answers.

## Your editor

You can write swarm in anything that writes text. It is nicer in an editor that knows it, though. `swarm lsp` works with every editor
that speaks the Language Server Protocol: it shows mistakes while you type, types when you point at a name, completes, adds missing
imports, and gives a name another one in the whole project. `editors/README.md` says how to set up Neovim and VS Code.

## All commands

You will meet most of these on the way, one at a time:

| Command | What it does |
| --- | --- |
| `swarm new hello` | makes a [small project](first-project.md) that runs. `--web` makes a web server |
| `swarm run hello.swr` | runs a file, or the project in a folder. What follows is for the program |
| `swarm check` | only looks for mistakes |
| `swarm repl` | runs [what you type](tools.md#trying-things-out), line by line |
| `swarm test` | runs the [tests](projects.md#tests) of a project |
| `swarm format` | writes files in the one style of swarm |
| `swarm build` | makes [one file](production.md#a-program-as-one-file) of a program, which runs without swarm |
| `swarm docs --serve` | shows this book, and the pages of your project, at `http://localhost:4400` |
| `swarm top` | looks into a [program that runs](production.md#looking-into-it) |

Now that swarm is there, let us write something with it.

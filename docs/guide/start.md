# Getting started

Every journey starts somewhere. In this chapter we

- install Eciton,
- write a program that prints `Hello, world!`,
- and let `eciton new` make a project, with a test in it.

## Installation

Eciton is one program. The compiler, the formatter, the test runner, the standard library and this book are all inside of it, so there is
nothing else to install afterwards.

On Linux with x86-64, one line installs it:

```sh
$ curl -fsSL https://eciton.editiano.com/install.sh | sh
```

The [script](https://github.com/bllyanos/eciton-lang/blob/main/install.sh) downloads the newest release from GitHub, compares its checksum, and puts `eciton` into `~/.local/bin`. It
needs no root, and the same line updates it later. You can also download it yourself, from the page
[Releases](https://github.com/bllyanos/eciton-lang/releases). To see whether it worked, ask for its version:

```sh
$ eciton version
eciton 0.10.0
```

If you see a number, everything is ready. If your shell does not know `eciton`, then `~/.local/bin` is not on your `PATH`.

You can also build it from source, which needs [Rust](https://rustup.rs) and a few minutes. In a clone of the
[repository](https://github.com/bllyanos/eciton-lang), run `cargo build --release`. The program is then
`target/release/eciton`. macOS and Windows do not work yet.

> In this book, lines that you type in a terminal start with a `$`. You do not type the `$` itself. Lines without one are what the
> program answers.

## Your editor

You can write Eciton in any text editor. It is nicer in one that knows the language, though. `eciton lsp` works with every editor
that speaks the Language Server Protocol: it shows errors while you type and types on hover, completes, adds missing
imports, and renames a symbol in the whole project. `editors/README.md` says how to set up Neovim and VS Code.

## All commands

You will meet most of these on the way, one at a time:

| Command | What it does |
| --- | --- |
| `eciton new hello` | makes a [small project](first-project.md) that runs. `--web` makes a web server |
| `eciton run hello.etn` | runs a file, or the project in a folder. What follows are the command-line arguments of the program |
| `eciton check` | type checks, and runs nothing |
| `eciton repl` | evaluates [what you type](tools.md#the-repl), line by line |
| `eciton do seed` | runs a [script](tools.md#scripts) of the project, `scripts/seed.etn` |
| `eciton test` | runs the [tests](projects.md#tests) of a project. It also takes files of `tests/`, and `--only="a guest"` runs the tests with this text in their name |
| `eciton format` | writes files in the one style of Eciton |
| `eciton build` | builds a [standalone executable](production.md#building-an-executable), which runs without Eciton |
| `eciton docs --serve` | shows this book, and the pages of your project, at `http://localhost:4400` |
| `eciton top` | inspects a [running program](production.md#observability) |

Now that Eciton is there, let us write something with it.

# Development tools

Writing a program is a loop: change something, start it, look, change something. This page is about making that feedback loop short.

## A new project

```sh
eciton new hello            # a program and its test
eciton new --web shop       # an HTTP server with one route, and its tests
```

Both make a folder with an `eciton.toml`, a `Dockerfile` as in [In Docker](production.md#in-docker), and the
ignore files for Git and Docker. The folder has to be new, so nothing gets overwritten.

## Watch mode

```sh
eciton run --watch          # what follows is for the program, as always
eciton test --watch
eciton test --watch tests/seats_test.etn
```

This restarts the program when one of its files changes, and says so:

```
watch: src/users.etn has changed, so the program starts again
```

- **It watches the sources of the program**: the modules it imports, also those of
  [packages in folders](packages.md#local-packages), `eciton.toml` and `eciton.lock`, and everything in
  [`assets`](command-line.md#embedded-files). What it only reads or writes at runtime with `files` does not count. With `test`, new
  files in `tests/` count too.
- **The old one ends as with [SIGTERM](production.md#graceful-shutdown)**, so actors get `on Shutdown`. The new one
  is ready by then, and starts once the old one is gone, so its ports are free. What only was in memory
  is lost.
- **A compile error ends nothing.** The errors are shown, and the old program goes on until they are fixed.
- Several changes in quick succession cause one restart. Ctrl-C ends all of it.

## Scripts

Most projects have small jobs beside the program itself: filling a database with examples, applying migrations, cleaning up. Each of them is a
file in `scripts/`, with a `main` of its own. It is a program like any other, so it can import the modules of your project, and the
compiler checks it:

```
# Fills the database with a few books.

import io
import shop.books
import system

fn main() do
  io.print("adding", books.examples(), "with", system.args())
end
```

If that is `scripts/seed.etn`, `eciton do` runs it by its name:

```sh
$ eciton do
  migrate  Applies the migrations.
  seed     Fills the database with a few books.
$ eciton do seed --small
```

- **What follows the name is for the script.** Flags for Eciton stand before it: `eciton do --watch seed`.
- **It runs in the folder of the project**, whichever of its folders you are in.
- **The list** shows the first line of the comment on top.
- **A name** has lowercase letters, digits and `_`. Files in folders below `scripts/` are no scripts.
- **A package can have scripts too.** With the package `orm`, `eciton do orm.check` runs its `scripts/check.etn`. Nothing in a package ever
  runs unless you ask for it.
- `eciton check` looks at all scripts of the project.

On a server there is no `eciton`, but [an executable can have scripts inside](production.md#scripts-in-the-executable).

## The REPL

`eciton repl` is an interactive shell (*read-eval-print loop*). It evaluates what you type, line by line, and shows each value with its type:

```text
$ eciton repl
1> prices = [3, 5]
prices: List[Int] = [3, 5]
2> prices |> lists.map(price -> price * 2)
[6, 10] : List[Int]
3> fn total(list: List[Int]) Int do
 |   lists.sum(list)
 | end
6> total(prices)
8 : Int
7> 1 / 0
crashed: division by zero
  at repl:7
```

- **Everything can be declared**: functions, types, traits, actors and registries. The modules of the library are there
  without an import. In a project, or with `eciton repl <folder>`, `import shop.users` brings in a file of it.
- **Every line runs once.** A variable keeps its value, and a second binding with the same name shadows the
  first. Functions keep the definitions that they were compiled with: if `total` is defined again, a function
  that calls the old one has to be defined again too.
- Mutually recursive functions have to be entered together. So do the clauses of a function: they
  end with an empty line.
- **Errors and crashes only end the line.** Ctrl-C does so too, and Ctrl-D ends everything. Actors that you
  spawned go on, also while you type.
- The arrow keys go through the history and move the cursor. Ctrl-A and Ctrl-E go to the ends of the line.
- Standard input can be a file as well: `eciton repl < lines.txt`. `io.read_line()` then takes the next line.

Every value that was bound or shown stays in memory until the end, so this is no place for a service. A
file that was imported is not read again when it changes, a function of C cannot be stopped with Ctrl-C, and
values are only shown up to 2,000 characters.

## Formatting

`eciton format` formats every file of a project in the one style of Eciton. There are no settings. An editor with the language server `eciton lsp` can do it whenever you save. In CI, `eciton format --check` says which files are not formatted, and changes
nothing.

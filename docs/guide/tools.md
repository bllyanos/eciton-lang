# While you work

Writing a program is a circle: change something, start it, look, change something. This page is about making that circle short.

## A new project

```sh
swarm new hello            # a program and its test
swarm new --web shop       # an HTTP server with one route, and its tests
```

Both make a folder with a `swarm.toml`, a `Dockerfile` as in [In Docker](production.md#in-docker), and what
Git and Docker should leave out. The folder has to be new, so nothing gets written over.

## Start again by itself

```sh
swarm run --watch          # what follows is for the program, as always
swarm test --watch
```

This starts the program again when one of its files changes, and says so:

```
watch: src/users.swr has changed, so the program starts again
```

- **What counts is what the program is made of**: the modules it imports, also those of
  [packages in folders](packages.md#from-a-folder), `swarm.toml` and `swarm.lock`, and everything in
  [`assets`](command-line.md#files-inside-of-the-program). What it only reads or writes with `files` does not. With `test`, new
  files in `tests/` count too.
- **The old one ends as with [SIGTERM](production.md#when-it-has-to-end)**, so servers hear `on Shutdown`. The new one
  is ready by then, and starts once the old one is gone, so its ports are free. What only was in memory
  is lost.
- **With mistakes nothing ends.** They are shown, and the old program goes on until they are gone.
- Several changes within a moment count once. Ctrl-C ends all of it.

## Trying things out

`swarm repl` runs what you type, line by line, and shows each value with its type:

```text
$ swarm repl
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

- **Everything can be declared**: functions, types, traits, servers and registries. The modules of swarm are there
  without an import. In a project, or with `swarm repl <folder>`, `import shop.users` brings in a file of it.
- **Every line runs once.** A name keeps its value, and another line with the same name puts a new one in its
  place. Functions go on with what they were written with: if `total` is written again, a function that calls
  the old one has to be written again too.
- Functions that call each other have to come in one go. That is so for versions of a function too: they
  end with an empty line.
- **Mistakes and crashes only end the line.** Ctrl-C does so too, and Ctrl-D ends everything. Actors that you
  spawned go on, also while you type.
- The arrows bring back earlier lines and move in the line. Ctrl-A and Ctrl-E go to its ends.
- What comes from a file is read as well: `swarm repl < lines.txt`. `io.read_line()` then takes the next line.

Every value that has a name or was shown stays in the memory until the end, so this is no place for a service. A
file that was imported is not read again when it changes, a function of C cannot be stopped with Ctrl-C, and
values are only shown up to 2,000 characters.

## One style

`swarm format` writes every file of a project in the one style of swarm. There are no settings. An editor with `swarm lsp` can do it whenever you save. In a CI, `swarm format --check` says which files are not formatted, and changes
nothing.

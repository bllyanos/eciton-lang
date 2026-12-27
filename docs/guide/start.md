# Getting started

## Install it

swarm is one program. It is built from its sources with Rust, and has to be found on the `PATH`:

```sh
cargo build --release
ln -s "$PWD/target/release/swarm" ~/.local/bin/swarm
```

## A first program

Save this as `hello.swr`:

```swarm
import io

fn main() do
  name = "Ada"
  io.print("Hello, #{name}!")      # => Hello, Ada!
end
```

```sh
swarm run hello.swr
```

A program starts in `main`. `io` is a module of the library, and has to be imported like any other.
`#{name}` puts a value into a text.

## The commands

| Command | What it does |
| --- | --- |
| `swarm new hello` | makes a [small project](command-line.md#a-new-project) that runs. `--web` makes a web server |
| `swarm run hello.swr` | runs a file, or the project in a folder. What follows is for the program |
| `swarm check` | only looks for mistakes |
| `swarm repl` | runs [what you type](command-line.md#trying-things-out), line by line |
| `swarm test` | runs the tests of a project |
| `swarm format` | writes files in the one style of swarm |
| `swarm build` | makes [one file](production.md#a-program-as-one-file) of a program, which runs without swarm |
| `swarm docs --serve` | shows these pages, and those of your project, at `http://localhost:4400` |
| `swarm lsp` | answers an editor |

`swarm run --watch` starts a program again [when its files change](command-line.md#while-you-work-on-it), and
`swarm run --time hello.swr` also says how long it took, and how much memory it needed. With
`--profile` it says [which functions the time went to](production.md#where-the-time-goes).

## Your editor

`swarm lsp` works with every editor that knows the Language Server Protocol. It shows mistakes while
you type, types and comments on hover, completes names, adds missing imports, formats, finds every use
of a name, and renames it in the whole project. `editors/README.md` says how to set up Neovim and
VS Code.

## Mistakes

The compiler says what is wrong, and often what to write instead:

```swarm
fn main() do
  total = 3
  io.print(totl)      # error: `totl` is not defined
end
```

A name that is never used does not compile either. If that is meant, the line ends with a comment,
which can have a reason behind it:

```swarm
prices = [3, 4]
total = lists.sum(prices) # --ignore: shown in the next version
```

## And now?

- **You like to see things grow:** [Two people, one seat](../learn/one-seat.md) sells the same ticket twice, and then never again. It
  is the first of six chapters about one program.
- **You like to know the parts first:** go on with [Values](values.md).

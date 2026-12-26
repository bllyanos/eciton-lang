# Files and the command line

## A new project

```sh
swarm new hello            # a program and its test
swarm new --web shop       # an HTTP server with one route, and its tests
```

Both make a folder with a `swarm.toml`, a `Dockerfile` as in [In Docker](production.md#in-docker), and what
Git and Docker should leave out. The folder has to be new, so nothing gets written over.

## While you work on it

```sh
swarm run --watch          # what follows is for the program, as always
swarm test --watch
```

This starts the program again when one of its files changes, and says so:

```
watch: src/users.swr has changed, so the program starts again
```

- **What counts is what the program is made of**: the modules it imports, also those of
  [packages in folders](projects.md#from-a-folder), `swarm.toml` and `swarm.lock`, and everything in
  [`assets`](#files-inside-of-the-program). What it only reads or writes with `files` does not. With `test`, new
  files in `tests/` count too.
- **The old one ends as with [SIGTERM](production.md#when-it-has-to-end)**, so servers hear `on Shutdown`. The new one
  is ready by then, and starts once the old one is gone, so its ports are free. What only was in memory
  is lost.
- **With mistakes nothing ends.** They are shown, and the old program goes on until they are gone.
- Several changes within a moment count once. Ctrl-C ends all of it.

## Trying things out

`swarm repl` runs what you type, line by line, and shows each value with its type:

```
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

## Files

```swarm
fn main() do
  match files.lines("orders.txt") do
    Ok(lines) -> lines |> lists.for_each(io.print)
    Err(why) -> io.print(why)      # => there is no file orders.txt
  end
end
```

`files.read` gives the whole text, and `files.read_bytes` what is no text. `files.write` makes a file
or puts a new one in its place, and `files.append` adds to its end. Nothing has to be closed there.

`files.open` is for going through a file step by step, and for writing to it again and again. It gives
an actor for the file, and everything goes by messages. So many actors can use one file, and their
lines never mix:

```swarm
log = files.open("app.log", Adding)?
call WriteLine("ready") on log?
```

- `Reading` needs the file to be there. `Writing` starts with an empty one, `Adding` writes at the
  end, and `Changing` reads and writes at one position.
- What it accepts is listed at `OpenFile`. Every reply is a `Result`, and the end of the file is a
  `None` in it.
- The file is closed when the actor that opened it ends. `defer cast Close on log` closes it when a
  function ends.

## Files inside of the program

Templates, migrations and pictures belong to a program like its code. The module `assets` takes them in
when the program is compiled:

```swarm
PAGE = assets.text("templates/page.html")
LOGO = assets.bytes("public/logo.png")
MIGRATIONS = assets.folder("migrations")

fn main() do
  io.print(PAGE)                   # => <h1>Hello {name}</h1>
  io.print(bytes.length(LOGO))     # => 4
  io.print(maps.keys(MIGRATIONS))  # => ["1_users.sql", "2_notes.sql"]
end
```

- **It is the same with `swarm run` and in a file from `swarm build`**, which has them inside. Nothing is
  read from the disk while the program runs, so a change there needs a new start.
- **A path is written out**, and starts at the folder with the `swarm.toml`. A file that is not there is a
  mistake before the program runs. In a package it starts at the folder of the package.
- **Nothing outside of the project gets in**, also not over a link. Files that start with a dot stay out
  of `assets.folder`.
- `assets.folder` gives a `Map` from the paths in there to `Bytes`, in the order of their names.
- Together they can have 64 MB, in up to 10,000 files for each folder. They stay in the memory all the
  time, so large ones are better read with `files`.
- Whoever has the program can read them. Passwords and keys belong into the environment.

[`http.asset`](web.md#files-for-a-browser) sends them to a browser.

## Around a program

```swarm
#| fn add(text: String), do: io.print("added", text)
fn main() do
  match system.args() do
    ["add", text] -> add(text)
    _ -> do
      io.print("usage: swarm run notes.swr add <text>")
      system.exit(2)
    end
  end
end
```

- What stands behind the file is for the program, so `--time` stands before it:
  `swarm run --time notes.swr add milk`.
- `system.env("PORT")` is an `Option`. `io.read_line()` gives the next line somebody types, and `None`
  at the end.
- `time.now()` is a moment: milliseconds since 1970. `time.date` makes a `Date` of it, in UTC or in a
  [zone](#time-zones), and `time.moment` goes back. `time.ticks()` measures how long something takes.
- `random.int(1, 6)`, `random.pick(list)` and the others cannot be guessed, so they are good for
  tokens too.

## Time zones

A moment is the same everywhere, so programs keep and send moments. A zone is only needed to show one,
or to read what a person wrote:

```swarm
jakarta = results.unwrap(time.zone("Asia/Jakarta"))
moment = options.unwrap(time.parse_iso("2026-12-24T18:00:00Z"))
time.to_iso(moment, jakarta)          # => "2026-12-25T01:00:00.000+07:00"
time.date(moment, jakarta).day        # => 25
```

`time.local_zone()` is the one of this computer. The zones come from the system. In a small container,
install its package `tzdata`.

## Options

`args` reads the command line into a struct. The type of a field says what fits, and its comment is
the help:

```swarm
## Greets people.
struct Options do
  ## Who to greet.
  @args.Positional
  names: List[String]
  ## How often.
  @args.Short("t")
  @validations.Max(Fixed(5))
  times: Int = 1
  loud: Bool
end

fn main() do
  options: Result[Options, Stop] = args.parse(Options, ["ada", "grace", "-t", "2", "--loud"])
  io.print(options)
end
```

```output
Ok(Options { names: ["ada", "grace"], times: 2, loud: true })
```

- A program takes `args.read(Options) |> args.or_exit`, which prints the help or what is wrong and
  ends, with 0 for help and 2 for a mistake. `args.parse` reads any list of words, for tests.
- Between options there can be rules too, with an [`impl Rules`](data.md#rules-of-your-own).
- A field needs a value, unless it has a default or is an `Option`, a `List` or a `Bool`. A `Bool` is
  a switch, and `--no-loud` turns it off.

## Several commands

`clib` is for programs like `git add` and `git log`. Each command has a struct for its options:

```swarm
## Adds a note.
struct Add do
  @args.Positional
  text: String
end

fn add(options: Add) Result[Void, String], do: files.append("notes.txt", options.text + "\n")

fn list() Result[Void, String] do
  files.lines("notes.txt")? |> lists.for_each(io.print)
  Ok()
end

fn main() do
  clib.run("notes", "Keeps notes in a file.", [
    clib.command("add", Add, add),
    clib.simple("list", "Shows all notes.", list),
  ])
end
```

`notes --help` shows the commands, and `notes add --help` what one of them takes. The program ends
with 0, with 1 after an `Err`, and with 2 if the words make no sense.

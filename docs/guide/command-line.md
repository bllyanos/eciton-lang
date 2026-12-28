# Files and the command line

Some of the most useful programs have no window and no web page. They take some arguments, read some files, and print something. You will build one of these in this chapter: a small program that keeps notes.

On the way there you learn how to read and write files, how to parse command-line arguments, and how to handle time zones.

## Command-line arguments

What somebody types after the name of your program are its *command-line arguments*. `system.args()` returns them as a list of strings, and a list can be destructured with patterns:

```amerta
#| fn add(text: String), do: io.print("added", text)
fn main() do
  match system.args() do
    ["add", text] -> add(text)
    _ -> do
      io.print("usage: amerta run notes.amt add <text>")
      system.exit(2)
    end
  end
end
```

- Everything after the file goes to the program, so a flag for Amerta itself, like `--time`, stands before it:
  `amerta run --time notes.amt add milk`.
- `system.env("PORT")` reads an environment variable, as an `Option`. `io.read_line()` returns the next line
  of standard input, and `None` at the end.
- `time.now()` is a timestamp: milliseconds since 1970. `time.date` makes a `Date` of it, in UTC or in a
  [zone](#time-zones), and `time.moment` converts back. `time.ticks()` measures how long something takes.
- `random.int(1, 6)`, `random.pick(list)` and the others cannot be predicted, so they are good for
  tokens too.

That is all you need for one or two arguments. When there are flags and numbers, use a parser.

## Flags and options

`args` parses the command line into a struct. The type of a field says which values are valid, and its doc
comment is the help text:

```amerta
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

- A program uses `args.read(Options) |> args.or_exit`, which prints the help or the error and
  exits, with code 0 for help and 2 for an error. `args.parse` parses any list of strings, for tests.
- Validation rules that involve several options are possible too, with an [`impl Rules`](data.md#custom-validation-rules).
- A field is required, unless it has a default or is an `Option`, a `List` or a `Bool`. A `Bool` is
  a flag, and `--no-loud` turns it off.

## Subcommands

`clib` is for programs with subcommands, like `git add` and `git log`. Each command has a struct for its options:

```amerta notes.amt "A program that keeps notes"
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

`notes --help` shows the commands, and `notes add --help` what one of them takes. The exit code
is 0, or 1 after an `Err`, or 2 if the arguments are invalid.

This is a whole program, and it is really useful. Try to add a command `clear` that asks for confirmation first.

## Files

A file may not be there, so everything about files is a [`Result`](errors.md):

```amerta
fn main() do
  match files.lines("orders.txt") do
    Ok(lines) -> lines |> lists.for_each(io.print)
    Err(why) -> io.print(why)      # => there is no file orders.txt
  end
end
```

`files.read` returns the whole file as a string, and `files.read_bytes` is for binary data. `files.write`
creates a file or overwrites it, and `files.append` adds to its end. Nothing has to be closed there.

`files.open` is for reading a file piece by piece, and for writing to it repeatedly. It returns the address of
an actor for the file, and every operation is a message. So many actors can use one file concurrently, and
their lines never mix:

```amerta
log = files.open("app.log", Adding)?
call WriteLine("ready") on log?
```

- `Reading` needs the file to be there. `Writing` starts with an empty one, `Adding` writes at the
  end, and `Changing` reads and writes at one position.
- The messages it accepts are listed at `OpenFile`. Every reply is a `Result`, and the end of the file is a
  `None` in it.
- The file is closed when the actor that opened it ends. `defer cast Close on log` closes it when a
  function ends.

## Embedded files

Templates, migrations and images belong to a program like its code. The module `assets` embeds them at
compile time:

```amerta
PAGE = assets.text("templates/page.html")
LOGO = assets.bytes("public/logo.png")
MIGRATIONS = assets.folder("migrations")

fn main() do
  io.print(PAGE)                   # => <h1>Hello {name}</h1>
  io.print(bytes.length(LOGO))     # => 4
  io.print(maps.keys(MIGRATIONS))  # => ["1_users.sql", "2_notes.sql"]
end
```

- **It is the same with `amerta run` and in a file from `amerta build`**, which has them inside. Nothing is
  read from the disk at runtime, so a change there needs a restart.
- **A path is a literal**, relative to the folder with the `amerta.toml`. A file that does not exist is a
  compile error. In a package the path is relative to the folder of the package.
- **Nothing outside of the project gets in**, not even through a symbolic link. Hidden files, which start with
  a dot, stay out of `assets.folder`.
- `assets.folder` returns a `Map` from the paths in there to `Bytes`, sorted by name.
- Together they can have 64 MB, in up to 10,000 files for each folder. They stay in memory all the
  time, so large ones are better read with `files`.
- Everybody who has the program can read them. Passwords and keys belong in environment variables.

[`http.asset`](web.md#static-files) sends them to a browser.

## Time zones

A timestamp is the same everywhere, so programs store and send timestamps. A time zone is only needed to
format one, or to parse what a person wrote:

```amerta
jakarta = results.unwrap(time.zone("Asia/Jakarta"))
moment = options.unwrap(time.parse_iso("2026-12-24T18:00:00Z"))
time.to_iso(moment, jakarta)          # => "2026-12-25T01:00:00.000+07:00"
time.date(moment, jakarta).day        # => 25
```

`time.local_zone()` is the one of this computer. The time zone database comes from the system. In a small container,
install its package `tzdata`.

## Summary

- `system.args()` is a list, and patterns destructure it. `args` parses options into a struct, and `clib` is for subcommands.
- Everything about files is a `Result`. `files.read` and `files.write` are for whole files, and `files.open` for reading and writing piece by piece.
- `assets` embeds files in the program at compile time.
- Store timestamps, and use time zones only to format them.

The example [log_report](../examples/log_report.md) is a larger program of this kind. It reads several logs at once, each in a task of its own.

Next, we decode input from outside, like [JSON](data.md), and validate that it is what you expect.

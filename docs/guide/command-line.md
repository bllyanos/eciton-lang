# Files and the command line

Some of the most useful programs have no window and no web page. They take some arguments, read some files, and print something. You will build one of these in this chapter: a small program that keeps notes.

On the way there you learn how to read and write files, how to parse command-line arguments, and how to handle time zones.

## Command-line arguments

What somebody types after the name of your program are its *command-line arguments*. `system.args()` returns them as a list of strings, and a list can be destructured with patterns:

```eciton
#| fn add(text: String), do: io.print("added", text)
fn main() do
  match system.args() do
    ["add", text] -> add(text)
    _ -> do
      io.print("usage: eciton run notes.etn add <text>")
      system.exit(2)
    end
  end
end
```

- Everything after the file goes to the program, so a flag for Eciton itself, like `--time`, stands before it:
  `eciton run --time notes.etn add milk`.
- `system.env("PORT")` reads an environment variable, as an `Option`. `io.read_line()` returns the next line
  of standard input, and `None` at the end.
- `io.print_error(text)` writes a line to standard error. Messages about problems belong there, because standard output may go into a file or into
  the next program: `eciton run report.etn > report.txt`.
- `system.current_folder()`, `system.host_name()` and `system.cores()` describe where the program runs.
- `time.now()` is a timestamp: milliseconds since 1970. `time.date` makes a `Date` of it, in UTC or in a
  [zone](#time-zones), and `time.moment` converts back. `time.ticks()` measures how long something takes.
- `random.int(1, 6)`, `random.pick(list)` and the others cannot be predicted, so they are good for
  tokens too.

- `random.seed(42)` and the functions that begin with `next_` give the same values every time, for tests and games.

That is all you need for one or two arguments. When there are flags and numbers, use a parser.

## Flags and options

`args` parses the command line into a struct. The type of a field says which values are valid, and its doc
comment is the help text:

```eciton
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

```eciton notes.etn "A program that keeps notes"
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

```eciton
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

```eciton
log = files.open("app.log", Adding)?
call WriteLine("ready") on log?
```

- `Reading` needs the file to be there. `Writing` starts with an empty one, `Adding` writes at the
  end, and `Changing` reads and writes at one position.
- The messages it accepts are listed at `OpenFile`. Every reply is a `Result`, and the end of the file is a
  `None` in it.
- The file is closed when the actor that opened it ends. `defer cast Close on log` closes it when a
  function ends.

### Finding files

`files.glob` takes a pattern as in a shell, and `files.walk` returns everything in a folder, recursively, with size,
time and permissions:

```eciton
files.glob("docs/guide/w*.md")  # => ["docs/guide/web-apps.md", "docs/guide/web.md"]

sources = files.walk("programs")? |> lists.filter(one -> paths.extension(one.path) == "etn")
io.print(lists.sum(lists.map(sources, one -> one.size)) > 0)  # => true
```

- `*` is any part of a name, `**` any number of folders, and `{jpg,png}` one of several texts. All of it is at
  `paths.matches`, which needs no disk.
- Hidden files are only found if the pattern has the dot too.
- `files.walk(folder, enters)` only enters the folders for which the function returns `true`, for example not `.git`.

The module `paths` takes paths apart and puts them together. **A path that comes from outside belongs into
`paths.join_inside`**, so nobody gets out of a folder with `../`:

```eciton
paths.join_inside("/srv/films", "new/alien.mp4")  # => Ok("/srv/films/new/alien.mp4")
paths.join_inside("/srv/films", "../../etc/passwd") |> results.is_ok  # => false
"/srv/films/alien.mp4" |> paths.with_extension("srt")  # => "/srv/films/alien.srt"
```

### Changing files

```eciton
folder = files.temp_folder()?
files.write("#{folder}/draft.txt", "hello")?
files.copy("#{folder}/draft.txt", "#{folder}/final.txt")?
files.write_atomic("#{folder}/final.txt", "hello world")?
files.read("#{folder}/final.txt")  # => Ok("hello world")
```

- **`files.temp_folder` is deleted when its actor ends**, with everything in it, also after a crash and when the whole
  program ends. Only `kill -9` leaves it behind. `files.temp_file` does the same for one file.
- **`files.write_atomic` never leaves half a file behind.** Use it for whatever must not break when the power fails: a
  configuration, or a list that others read at the same time.
- `files.copy` and `files.rename` replace an existing file. `files.copy_all` copies a folder with everything in it.
- **`files.delete_all` deletes a folder with everything in it.** It never follows a symbolic link out of it, and
  refuses `/` and paths that end with `..`.

### Watching files

`files.watch` calls a function whenever something in a folder changes. So a program can read its configuration anew, or
build an index of notes while somebody writes them:

```eciton
watch = files.watch("notes", path -> io.print("changed:", path))?
```

It says which file, and not what happened: look at the file then, as it may be gone. It works on Linux, and
`cast Close on watch` ends it.

## Embedded files

Templates, migrations and images belong to a program like its code. The module `assets` embeds them at
compile time:

```eciton
PAGE = assets.text("templates/page.html")
LOGO = assets.bytes("public/logo.png")
MIGRATIONS = assets.folder("migrations")

fn main() do
  io.print(PAGE)                   # => <h1>Hello {name}</h1>
  io.print(bytes.length(LOGO))     # => 4
  io.print(maps.keys(MIGRATIONS))  # => ["1_users.sql", "2_notes.sql"]
end
```

- **It is the same with `eciton run` and in a file from `eciton build`**, which has them inside. Nothing is
  read from the disk at runtime, so a change there needs a restart.
- **A path is a literal**, relative to the folder with the `eciton.toml`. A file that does not exist is a
  compile error. In a package the path is relative to the folder of the package.
- **Nothing outside of the project gets in**, not even through a symbolic link. Hidden files, which start with
  a dot, stay out of `assets.folder`.
- `assets.folder` returns a `Map` from the paths in there to `Bytes`, sorted by name.
- Together they can have 64 MB, in up to 10,000 files for each folder. They stay in memory all the
  time, so large ones are better read with `files`.
- Everybody who has the program can read them. Passwords and keys belong in environment variables.

[`http.asset`](web.md#static-files) sends them to a browser.

## Zip and tar archives

`archives.pack` packs a folder, and the end of the name says into what. `archives.unpack` looks at the content:

```eciton
archives.pack("site", "site.tar.gz")?        # or .zip, .tar and .tgz
archives.unpack("upload.zip", "films")?
archives.unpack("upload.zip", "films", 50_000_000)?  # at most 50 MB
```

`archives.zip` and `archives.unzip` do the same in memory, for example for a download:

```eciton
report = archives.zip({"films.csv": b"title\nMetropolis\n", "about.txt": b"All films"})?
archives.unzip(report, 1_000)?["about.txt"]  # => b"All films"
```

**An archive from somebody else is safe to unpack.** Names like `../../.ssh/authorized_keys` and links that lead out of the
folder are an `Err`, and nothing is written through a link. There can be 100,000 files, and 1 GB if there is no other limit,
so a small file that expands to very much does no harm either.

- What was unpacked before an `Err` stays. Unpack into a `files.temp_folder` if that matters.
- Encrypted zips cannot be read.

## Running other programs

`processes.output` runs a program and returns what it wrote. If it fails, the `Err` has its error message:

```eciton
processes.output("echo", ["two words"])  # => Ok("two words")
processes.output("sh", ["-c", "echo no such branch >&2; exit 1"])  # => Err("sh ended with exit code 1: no such branch")
```

**The arguments are a list, and no shell reads them.** So `processes.output("git", ["log", branch])` is safe, whatever
stands in `branch`. Nothing expands `*` and `~` either: `files.glob` finds files.

`processes.run` returns the exit code and both outputs as `Bytes`, whatever the exit code is. Both take a `Command`
too, with everything else that a program needs:

```eciton
sort = processes.Command(
  program: "sort",
  args: ["-r"],
  folder: Some("programs"),
  variables: {"LC_ALL": "C"},
  input: b"ada\ngrace\n",
  timeout: Some(60_000),
)
done = processes.run(sort)?
io.print(done.code, done.output)  # => 0 b"grace\nada\n"
```

- **A program ends with its actor.** If the actor that waits for it crashes or its task is stopped, the program is
  killed, together with everything that it started. The same happens when the whole program ends.
- That is also why nothing stays in the background: `sh -c "server &"` ends the server as soon as the shell is done.
  What should live longer is a job for systemd or a container.
- After the timeout it is killed, and the result is an `Err`. Without one, the caller waits as long as it takes.
- Each output can have 100 MB, or `most` bytes.
- `processes.attach("vim", ["notes.txt"])` gives the terminal to another program and returns its exit code.

### Programs that run for long

`processes.start` sends the output to an actor while the program runs. This one shows how a build goes on:

```eciton
actor Shows do
  on Output(data: Bytes), do: io.write(results.unwrap_or(strings.from_bytes(data), "?"))
  on Errors(data: Bytes), do: io.write(results.unwrap_or(strings.from_bytes(data), "?"))
  on Exit(code: Int) do
    io.print("ended with", code)
    stop
  end
end

fn build() Result[Address[Process], String] do
  processes.start(processes.Command(program: "make", folder: Some("site")), _ -> spawn Shows())
end
#| fn main() do
#|   _ = build
#| end
```

- The actor implements the protocol `Receiver`. Data comes in pieces of any size, and `Exit` is the last message.
- **When the actor ends, the program is killed.** So a supervisor that restarts the actor also restarts the program,
  if the actor starts it `on Start`.
- The next piece is read when the last one has been handled, so a program cannot flood its actor.
- `cast Stop(5_000) on process` asks it to end with SIGTERM, and kills it if it still runs after 5 seconds.
- With `takes_input: true`, `call Input on process` returns the actor for its standard input. `call Write(data) on input`
  waits until the program can take it, and `cast Close on input` ends it.

## Apps in the terminal

An editor or a menu reacts to every key, and not only to whole lines. `terminal.run` gives the terminal to an actor, and
every key becomes a message:

```eciton
actor Counter(terminal: Address[Terminal]) do
  state count: Int = 0

  on Start, do: show(count)

  on Key(key: Key) do
    match key do
      ArrowUp -> do
        show(count + 1)
        next with (count: count + 1)
      end
      Char("q") or Ctrl("c") -> cast Close on terminal
      _ -> None
    end
  end

  on Pasted(_: String), do: None
  on Mouse(_: Mouse), do: None
  on Resized(_: Size), do: show(count)
end

fn show(count: Int), do: io.write("\u{1b}[2J\u{1b}[H#{count}   Up: more, q: quit")

fn main() do
  match terminal.run(terminal.Settings(full_screen: true), t -> spawn Counter(t)) do
    Ok(_) -> None
    Err(why) -> io.print(why)      # => there is no terminal here
  end
end
```

- **Ctrl-C is a key like any other**, so an app has to react to it. A signal from outside still ends the program.
- However the program ends, the terminal is as before. If the app crashes, `run` returns an `Err` with the reason.
- Everything is drawn with `io.write` and the escape sequences of terminals. [`strings.width`](../types/strings.md#unicode-and-length)
  says how many columns a text takes.
- `terminal.read_secret("Password: ")` asks for a line and does not show it. It needs no app.
- `terminal.is_terminal()` tells whether somebody sits there, or the output goes to a file.

## Dates in other formats

Files of banks and old programs write dates in their own way. `time.parse` and `time.format` take a pattern, with the
same letters as in Java and Swift:

```eciton
moment = time.parse("31/12/2026 23:15", "dd/MM/yyyy HH:mm")?
time.format(moment, "d MMM yyyy")          # => "31 Dec 2026"
time.parse("31/02/2026", "dd/MM/yyyy")     # => Err("`31/02/2026` is no date that exists")
```

Both take a time zone too, and after it the names of the months in another language:
`time.parse("17 Agustus 2026", "d MMMM yyyy", jakarta, locales.months(indonesian))`. To write a date for people, use
[`locales`](locales.md), which knows how each country does it.

## Time zones

A timestamp is the same everywhere, so programs store and send timestamps. A time zone is only needed to
format one, or to parse what a person wrote:

```eciton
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
- `files.glob` and `files.walk` find files, and `paths` works with their names.
- `archives` packs and unpacks zip and tar, with limits.
- `processes` runs other programs, without a shell, and never leaves one behind.
- `assets` embeds files in the program at compile time.
- `terminal` is for apps that react to every key.
- Store timestamps, and use time zones only to format them.

The example [log_report](../examples/log_report.md) is a larger program of this kind. It reads several logs at once, each in a task of its own.

Next, we decode input from outside, like [JSON](data.md), and validate that it is what you expect.

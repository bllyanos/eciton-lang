# Projects and tests

A program of several files is a folder with a `swarm.toml`:

```
hello/
  swarm.toml            [package], and name = "hello"
  src/main.swr          where it starts
  src/users.swr         a module
  tests/users_test.swr  its tests
```

```sh
swarm run hello       # or just swarm run, inside of it
swarm test hello
```

## Modules

Every file is a module, with the name of the file. Only what is `pub` can be used from outside:

```swarm
pub LIMIT = 3

pub struct User do
  name: String
end

pub fn is_valid(user: User) Bool, do: user.name != ""

fn secret() Int, do: 7 # --ignore
```

In another file, an import starts with the name of the project, and every use says where it comes
from: `import hello.users`, then `users.is_valid(user)`. Types and their shapes need no module in
front, as long as only one imported module has that name.

Where two of them do, `users.Row` says which one is meant, in a type, in a pattern and to make a
value. A pattern needs it only seldom, because it means the shape of the value it looks at.

Two modules cannot import each other.

## Constants

A name at the top of a file is worked out once, before `main`, and never changes. With `pub`, other
modules see it as `users.LIMIT`.

## Tests

Tests stand in `tests/`, in files that end in `_test.swr`:

```swarm
import assert
import strings

test "makes a text loud" do
  assert.equal(strings.upper("ada"), "ADA")
  assert.is_true(strings.contains("Grace", "ra"))
end
```

Each test runs in a program of its own, and fails if it crashes. Servers can be started in there like
anywhere else.

### What they miss

`swarm test --coverage` says how much of each file the tests came to, and `--coverage=src/users.swr`, or a
folder, shows what they missed:

```
src/users.swr: no test came to
  14 |     Err(why) -> log.error("cannot load", {"why": why})
     |
  21 |   if age > 17 do "adult" else "child" end
     |                                ^

what the tests came to
  src/main.swr     0 %  0 of 4 lines, 0 of 2 branches, and no test imports it
  src/users.swr   86 %  12 of 14 lines, 5 of 7 branches
  together        66 %  12 of 18 lines, 5 of 9 branches
```

- A line counts where a statement begins, and only if the tests came to everything that begins there. The marks
  show what is missing in one that they came to in part.
- A branch is one version of a function, one arm of a `match`, or one side of an `if`. An `if` without `else` has
  only one, so nothing says that its condition was always true. The sides of `and` and `or`, and what leaves
  at a `?`, do not count for themselves.
- Files in `src/` that no test imports count too. The tests themselves and packages do not.
- `--coverage=lcov.info` writes a file that editors and services read. It says whether the tests came to a line,
  and not how often.

## Packages

A package is somebody else's project, in a repository of Git:

```sh
swarm add github.com/ana/greetings          # the newest version
swarm add github.com/ana/greetings@1.4.0    # at least this one
swarm update                                # newer versions of everything, if they are compatible
swarm update greetings                      # only of this one
swarm remove greetings
```

`import greetings` then finds its `src/greetings.swr`, and `import greetings.words` its
`src/words.swr`. These belong to it:

| | | In Git |
| --- | --- | --- |
| `swarm.toml` | what your project needs, written by you or by `swarm add` | yes |
| `swarm.lock` | which versions, commits and files that is, written by swarm | yes |
| `packages/` | the files. `run`, `test`, `check` and `build` fetch what is missing | no |
| `swarm.local.toml` | folders that you use [in their place](#from-a-folder), if any | no |

```toml
[package]
name = "hello"
swarm = "0.1"

[dependencies]
greetings = { git = "github.com/ana/greetings", version = "1.4.0" }
```

- **A version is the least you want.** You get the newest that is compatible: 1.5.2 will do for 1.4.0,
  but 2.0.0 will not. Below 1.0 the second number counts, so 0.3.1 will do for 0.3.0, and 0.4.0 will
  not.
- **Nothing changes by itself.** Everybody who has your `swarm.lock` gets the same files, until
  somebody says `swarm update`. If the files of a version are others than back then, swarm refuses
  them.
- **Everybody shares one copy**, unless two packages need versions that do not fit together. Then each
  has its own.
- **An address** is one like `github.com/ana/greetings`, or with `https://`, `ssh://`, `file://` or
  `git@github.com:ana/greetings.git`. Git fetches it, so private repositories work with the keys you
  have.
- **What you change in `packages/` does not get lost**: swarm stops instead of writing over it. A
  folder that you put in there yourself is a package too, and swarm leaves it alone.
- A package is only files. Nothing of it runs before your program does.
- **A package that calls C has to be allowed to**, as [C can do anything](c.md#packages):
  `calls_c = ["zlib"]` under `[package]`.

### From a folder

While you work on a package and on what uses it, take it from its folder. Every change there counts at
once, without a version and without fetching:

```sh
swarm add --local ../greetings      # only on this computer
swarm remove --local greetings      # the one from Git again
```

This writes `swarm.local.toml`, which belongs into `.gitignore`. `swarm.toml` and `swarm.lock` stay as
they are, so nobody else notices.

If the two always belong together, like the parts of one repository, `swarm.toml` can say so for
everybody:

```toml
[dependencies]
greetings = { path = "../greetings" }
```

`swarm add ../greetings` writes that line. A path starts at the folder of the `swarm.toml` it stands in.

- **The folder goes before everything else.** If another package needs `greetings` from Git, it gets
  the folder too, whatever version it asks for.
- **`swarm.lock` has only what comes from Git**, also what the folder needs from there. What a local
  folder needs beyond that is kept in `packages/`. `swarm add`, `remove`, `update` and `fetch` write
  into `swarm.lock` what others get, as if your local folders were not there.
- **What the folder needs comes from your project** and not from its own `packages/`. Its
  `swarm.local.toml` does not count here.
- Mistakes name the file where it is, and editors go there. A name of the package can only be changed in
  the package.
- `swarm build` puts it into the program like everything else, and says so if it is a local one.

A package from Git cannot need a folder, as only its author has that. So use `--local` for what will be
published, or change the line to `git` and `version` before you make a version.

### Making one

A package is a project with a `name` whose main module is called the same, like `src/greetings.swr`. It
needs no `src/main.swr`, and `swarm check` and `swarm test` work in there. A version is a tag:

```sh
git tag v1.4.0
git push origin v1.4.0
```

Its `tests/`, `examples/` and hidden files stay out of the projects that use it.

## Versions of swarm

`swarm = "0.1"` in `swarm.toml` says which swarm a project is written for. Until 1.0, the second number
changes when something works differently. Another swarm then does not guess, but says so. If the right
one is installed in `~/.local/share/swarm/<version>/swarm`, that one takes over by itself.

`swarm version` says which one you have, and the `CHANGELOG.md` of swarm what is new.

## Documentation

A comment with `##` describes what stands below it. Editors show it, and `swarm docs` makes pages of
all that is `pub`. See [Comments and documentation](../reference/comments.md).

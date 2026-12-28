# Packages

Sooner or later you need something that somebody else has written already. In swarm there is no central place for that. A package is just a project in a repository of Git, and its address is its name.

These commands add it, bring in newer versions, and take it out again:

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

## From a folder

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

## Making one

A package is a project with a `name` whose main module is called the same, like `src/greetings.swr`. It
needs no `src/main.swr`, and `swarm check` and `swarm test` work in there. A version is a tag:

```sh
git tag v1.4.0
git push origin v1.4.0
```

Its `tests/`, `examples/` and hidden files stay out of the projects that use it.

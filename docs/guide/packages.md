# Packages

Sooner or later you need something that somebody else has written already. Eciton has no central package registry. A package is just a project in a Git repository, and its address is its name.

These commands add, update and remove a dependency:

```sh
eciton add github.com/ana/greetings          # the newest version
eciton add github.com/ana/greetings@1.4.0    # at least this one
eciton update                                # newer versions of everything, if they are compatible
eciton update greetings                      # only of this one
eciton remove greetings
```

`import greetings` then finds its `src/greetings.etn`, and `import greetings.words` its
`src/words.etn`. These belong to it:

| | | In Git |
| --- | --- | --- |
| `eciton.toml` | the dependencies of your project, written by you or by `eciton add` | yes |
| `eciton.lock` | the lock file: their exact versions, commits and files, written by Eciton | yes |
| `packages/` | the files. `run`, `test`, `check` and `build` fetch what is missing | no |
| `eciton.local.toml` | folders that you use [in their place](#local-packages), if any | no |

```toml
[package]
name = "hello"
eciton = "0.1"

[dependencies]
greetings = { git = "github.com/ana/greetings", version = "1.4.0" }
```

- **A version is a minimum.** You get the newest compatible one, as in semantic versioning: 1.5.2 will do
  for 1.4.0, but 2.0.0 will not. Below 1.0 the minor version counts, so 0.3.1 will do for 0.3.0, and 0.4.0
  will not.
- **Builds are reproducible.** Everybody who has your `eciton.lock` gets the same files, until
  somebody runs `eciton update`. If the files of a version have changed since then, Eciton refuses
  them.
- **All packages share one copy** of a dependency, unless two of them need incompatible versions. Then each
  has its own.
- **An address** is one like `github.com/ana/greetings`, or with `https://`, `ssh://`, `file://` or
  `git@github.com:ana/greetings.git`. Git fetches it, so private repositories work with the keys you
  have.
- **What you change in `packages/` does not get lost**: Eciton stops instead of overwriting it. A
  folder that you put in there yourself is a package too, and Eciton leaves it alone.
- There are no install scripts. A package is only files, and nothing of it runs before your program does. It can have
  [scripts](tools.md#scripts) that you run by name.
- **A package that calls C has to be allowed to**, as [C can do anything](c.md#packages):
  `calls_c = ["zlib"]` under `[package]`.

## Local packages

While you work on a package and on a project that uses it, use the package from its folder. Every change
there takes effect at once, without a version and without fetching:

```sh
eciton add --local ../greetings      # only on this computer
eciton remove --local greetings      # the one from Git again
```

This writes `eciton.local.toml`, which belongs in `.gitignore`. `eciton.toml` and `eciton.lock` stay as
they are, so nobody else notices.

If the two always belong together, like the parts of a monorepo, `eciton.toml` can say so for
everybody:

```toml
[dependencies]
greetings = { path = "../greetings" }
```

`eciton add ../greetings` writes that line. A path is relative to the folder of its `eciton.toml`.

- **The folder takes precedence.** If another package needs `greetings` from Git, it gets
  the folder too, whatever version it asks for.
- **`eciton.lock` has only what comes from Git**, including the dependencies of the folder. What a local
  folder needs beyond that is kept in `packages/`. `eciton add`, `remove`, `update` and `fetch` write
  into `eciton.lock` what others get, as if your local folders were not there.
- **The dependencies of the folder come from your project** and not from its own `packages/`. Its
  `eciton.local.toml` does not count here.
- Compile errors name the file where it is, and editors go there. What the package declares can only be
  renamed in the package.
- `eciton build` includes it in the program like every dependency, and says so if it is a local one.

A package from Git cannot depend on a folder, as only its author has that. So use `--local` for what will be
published, or change the line to `git` and `version` before you make a version.

## Publishing a package

A package is a project with a `name` whose main module is called the same, like `src/greetings.etn`. It
needs no `src/main.etn`, and `eciton check` and `eciton test` work in there. A version is a tag:

```sh
git tag v1.4.0
git push origin v1.4.0
```

`eciton` in its `eciton.toml` says for which version it is written. If its tests also pass with a newer one, it can name both, and nobody
has to wait for a new version of the package to move on:

```toml
[package]
name = "greetings"
version = "1.4.0"
eciton = ["0.12", "0.13"]
```

- Only write down what you have tested. An older Eciton can stand in a [folder of its own](projects.md), and
  `~/.local/share/eciton/0.12.0/eciton test` runs the tests with it.
- `eciton add` and `eciton update` take the newest version of a package that works with the Eciton that runs them.
- For a project, one version is enough.

Its `tests/`, `examples/` and hidden files are not copied into the projects that use it.

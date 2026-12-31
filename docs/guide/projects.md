# Modules and testing

The first programs of this book were one file. The shop of the last chapter had several parts already. In this chapter you learn how to split a program into modules, test it, measure the test coverage, and use what others
have written.

A program of several files is a folder with an `eciton.toml`:

```text
hello/
  eciton.toml            [package], and name = "hello"
  src/main.etn          where it starts
  src/users.etn         a module
  tests/users_test.etn  its tests
```

`eciton run hello` runs it, `eciton test hello` tests it, and inside of the folder you can leave out the name.

## Modules

Every file is a module, and has the name of its file. There is nothing to declare. But not everything in a file is meant for others, so only what is `pub` is visible from outside. That is the *public API* of the module:

```eciton src/users.etn "A module, and what it shows"
pub LIMIT = 3

pub struct User do
  name: String
end

pub fn is_valid(user: User) Bool, do: user.name != ""

fn secret() Int, do: 7 # --ignore
```

Another file uses it with an import that starts with the name of the project: `import hello.users`. From there on, every use is qualified with the module: `users.is_valid(user)`. When you read a file, you never have to
search for where a function lives.

Types, their variants and actors are used so often that they need no qualifier, as long as only one of the imported modules has that name: `User(name: "Ada")` works without `users.` in front. Where two of them have it, `users.Row` says which one is meant.

Circular imports are not allowed: two modules cannot import each other. If you feel that they have to, there is mostly a third one hiding in them, with what both need.

### Organizing modules

There is no rule for how large a file should be. A good question is: *what would change together?* The seats of a hall and the rules for holding them belong together. How a seat looks in the browser does not. In
[the deploy pipeline](deploy-pipeline.md#testing-the-pipeline), the transitions were one file, and talking was another.

## Constants

A binding at the top level of a file is a constant. It is evaluated once, before `main`, and never changes. With `pub`, other modules see it as `users.LIMIT`. Constants are written in capital letters.

## Tests

Tests are in `tests/`, in files that end in `_test.etn`. The name of a test is a sentence that says what should be true:

```eciton
import assert
import strings

test "makes a text loud" do
  assert.equal(strings.upper("ada"), "ADA")
  assert.is_true(strings.contains("Grace", "ra"))
end
```

Each test runs in a program of its own, and fails if it crashes. So tests are isolated: one can never leave state behind for the next one. Actors can be started in there like anywhere else, and they are gone when the test is over.

If a function returns a `Result` or an `Option`, a test can use [`?`](errors.md). An `Err` or a `None` fails the test, with the error and its line. The test needs no `Ok()` at its end:

```eciton
#| import assert
#| import files
#|
test "keeps a note" do
  files.write("/tmp/note.txt", "buy tea")?
  assert.equal(files.read("/tmp/note.txt")?, "buy tea")
end
```

If the assertion `assert.equal` fails, it shows both values. `assert.is_true` can only say that it was not true, so use `equal` where you can.

To run only some of the tests, name their files, or a part of their names:

```sh
eciton test tests/seats_test.etn tests/prices_test.etn
eciton test --only="a guest"          # the tests with this text in their name
```

Both work together, and with `--watch` too. `--only` can be there several times, and then runs every test that one of the texts fits. If no test has such a name, `eciton test` says so and ends with the exit code 1.

If a test runs for more than three seconds, `eciton test` prints its name to standard error while it is still running, so you know what you are waiting for.

### Files that nobody imports

`eciton check` also checks the files in `src/` that no other file imports. An error in one of them counts like any other, and without one there is a warning that nobody imports the file. `eciton run`, `build` and `test` ignore these files. There is no warning for a file with a `main` of its own, nor in a [package](packages.md), where others do the importing.

### Waiting for another actor

After a `cast`, the other actor may not have done its work yet. `assert.eventually` calls a function until it returns `true`, and fails
after five seconds, or another limit in milliseconds:

```eciton
#| import assert
#|
#| actor Counter do
#|   state count: Int = 0
#|   on Add(n: Int), do: next with (count: count + n)
#|   on Relay(n: Int, to: Address[Counter]), do: cast Add(n) on to
#|   on Total Int, do: count
#| end
#|
test "a relay passes it on" do
  first = spawn Counter()
  second = spawn Counter()
  cast Relay(3, second) on first
  assert.eventually(() -> call Total on second == 3)
end
```

To compare a value, `assert.eventually_equal(() -> call Total on second, 3)` is better: if it fails, it shows the last value and the expected one, like `assert.equal`.

A `call` from the same actor needs none of that: messages from one actor to another arrive in order, so the reply comes after
the effect of every `cast` before it.

### Testing with time

A session that expires after an hour should not need a test that takes an hour. `time.pause()` pauses the clock of a test: time stands still
while an actor runs, and as soon as all of them wait, it jumps to the next [timer](timers.md).

```eciton
#| import assert
#| import time
#|
actor Session do
  on Start, do: cast Expire on self after 3_600_000
  on Expire, do: stop
end

test "a session expires after an hour" do
  time.pause()
  session = spawn Session()
  time.sleep(3_599_999)
  assert.is_true(actors.alive(session))
  time.sleep(2)
  assert.is_true(not actors.alive(session))
end
```

This applies to `time.sleep`, `cast ... after`, timeouts, `time.now` and `time.ticks`, and to what is built on them, like `cron`, `jobs`
and values in `kv` that expire. Such a test is not only fast: a slow computer cannot make it fail either.

While something from outside can still come, there is no jump, and time passes as usual: a query or another program is still running, or a connection or a
port is open. So a `call` does not time out only because a query takes a while.

### Test coverage

`eciton test --coverage` reports how much of each file the tests executed, and `--coverage=src/users.etn`, or a
folder, shows what they missed:

```
src/users.etn: no test came to
  14 |     Err(why) -> log.error("cannot load", {"why": why})
     |
  21 |   if age > 17 do "adult" else "child" end
     |                                ^

what the tests came to
  src/main.etn     0 %  0 of 4 lines, 0 of 2 branches, and no test imports it
  src/users.etn   86 %  12 of 14 lines, 5 of 7 branches
  together        66 %  12 of 18 lines, 5 of 9 branches
```

- A line counts where a statement begins, and it is covered only if the tests executed everything that begins
  there. The marks show what is missing in a line that is partly covered.
- A branch is one clause of a function, one arm of a `match`, or one side of an `if`. An `if` without `else` has
  only one, so nothing says that its condition was always true. The operands of `and` and `or`, and the early
  return of a `?`, do not count as branches.
- Files in `src/` that no test imports count too. The tests themselves and packages do not.
- `--coverage=lcov.info` writes a report that editors and services read. It says whether a line was executed,
  and not how often.

## Pinning the Eciton version

`eciton = "0.1"` in `eciton.toml` says which version of Eciton a project is written for. Until 1.0, the minor version
changes with every breaking change. Another version of Eciton then does not guess, but says so. If the right
one is installed in `~/.local/share/eciton/<version>/eciton`, that one takes over by itself.

`eciton version` says which one you have, and the `CHANGELOG.md` of Eciton what is new.

## Documentation

A comment with `##` is a *doc comment*: it documents the declaration below it. Editors show it, and `eciton docs` generates pages for the public API. This book and the pages of [the library](../library/index.md) are made that way. If there is code in such a comment, it is run,
so examples cannot get out of date. See [Comments and documentation](../reference/comments.md).

## Summary

- A file is a module. `pub` exports something, and every use says which module it comes from.
- Split a program where things change for different reasons.
- `eciton test` runs what is in `tests/`, or the files that you name. `--only="a guest"` runs the tests with this text in their name, and `--coverage` shows what the tests did not execute.

- `eciton test` runs what is in `tests/`, and `--coverage` shows what the tests did not execute.
- `?` in a test fails it with the error. `eciton check` also finds mistakes in files that nobody imports.
- `assert.eventually` and `assert.eventually_equal` wait for the effect of another actor, and after `time.pause()` a test never waits for a timer.

The next page is about [using what others wrote](packages.md), and the one after it about [working faster](tools.md).

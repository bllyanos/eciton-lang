# Projects that grow

The first programs of this book were one file. The shop of the last chapter had several parts already. In this chapter you learn how to cut a program into modules, test it, see what the tests have missed, and use what others
have written.

A program of several files is a folder with a `swarm.toml`:

```text
hello/
  swarm.toml            [package], and name = "hello"
  src/main.swr          where it starts
  src/users.swr         a module
  tests/users_test.swr  its tests
```

`swarm run hello` runs it, `swarm test hello` tests it, and inside of the folder you can leave out the name.

## Modules

Every file is a module, and has the name of its file. There is nothing to declare. But not everything in a file is meant for others, so only what is `pub` can be used from outside:

```swarm src/users.swr "A module, and what it shows"
pub LIMIT = 3

pub struct User do
  name: String
end

pub fn is_valid(user: User) Bool, do: user.name != ""

fn secret() Int, do: 7 # --ignore
```

Another file gets at it with an import that starts with the name of the project: `import hello.users`. From there on, every use says where it comes from: `users.is_valid(user)`. When you read a file, you never have to
search for where a function lives.

Types and their shapes are used so often that they need no module in front, as long as only one of the imported modules has that name. Where two of them do, `users.Row` says which one is meant.

Two modules cannot import each other. If you feel that they have to, there is mostly a third one hiding in them, with what both need.

### How to cut

There is no rule for how large a file should be. A good question is: *what would change together?* The seats of a hall and the rules for holding them belong together. How a seat looks in the browser does not. In
[the guessing game](guessing-game.md#a-test-that-does-not-have-to-guess), the rules were one file, and talking was another.

## Constants

A name at the top of a file is worked out once, before `main`, and never changes. With `pub`, other modules see it as `users.LIMIT`. They are written in capital letters.

## Tests

Tests stand in `tests/`, in files that end in `_test.swr`. A test has a sentence that says what should be true:

```swarm
import assert
import strings

test "makes a text loud" do
  assert.equal(strings.upper("ada"), "ADA")
  assert.is_true(strings.contains("Grace", "ra"))
end
```

Each test runs in a program of its own, and fails if it crashes. So one test can never leave something behind for the next one. Servers can be started in there like anywhere else, and they are gone when the test is over.

If `assert.equal` fails, it shows both values. `assert.is_true` can only say that it was not true, so take `equal` where you can.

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

## Versions of swarm

`swarm = "0.1"` in `swarm.toml` says which swarm a project is written for. Until 1.0, the second number
changes when something works differently. Another swarm then does not guess, but says so. If the right
one is installed in `~/.local/share/swarm/<version>/swarm`, that one takes over by itself.

`swarm version` says which one you have, and the `CHANGELOG.md` of swarm what is new.

## Documentation

A comment with `##` describes what stands below it. Editors show it, and `swarm docs` makes pages of all that is `pub`. This book and the pages of [the library](../library/index.md) are made that way. If there is code in such a comment, it is run,
so examples cannot get old. See [Comments and documentation](../reference/comments.md).

## Summary

- A file is a module. `pub` shows something to others, and every use says where it comes from.
- Cut a program where things change for different reasons.
- `swarm test` runs what is in `tests/`, and `--coverage` shows what the tests did not come to.

The next page is about [using what others wrote](packages.md), and the one after it about [working faster](tools.md).

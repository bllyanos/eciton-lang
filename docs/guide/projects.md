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

## Packages

A package is a folder in `packages/`: `import greetings` finds `packages/greetings/greetings.swr`.
Fetching them from Git is not there yet.

## Documentation

A comment with `##` describes what stands below it. Editors show it, and `swarm docs` makes pages of
all that is `pub`. See [Comments and documentation](../reference/comments.md).

# Modules and annotations

## Imports

Every file is a module, with the name of the file. An import brings in the module, and each use says
where it comes from:

| Import | What it finds |
| --- | --- |
| `import io` | a module of [the library](../library/index.md) |
| `import hello.users` | `src/users.swr` of the project `hello` |
| `import hello.db.users` | `src/db/users.swr`, which is used as `users` |
| `import greetings` | the main module of a [package](../guide/projects.md#packages), `packages/greetings/src/greetings.swr` |

- Functions and constants need the module in front: `users.find(1)`. Types, their shapes and traits do
  not, as long as only one imported module has that name.
- Two modules cannot import each other.
- A module of the program cannot have the name of one of the library. A variable can, and hides it.
- A missing import is one mistake for each module, and editors can add it.
- A file without a `swarm.toml` around it runs too. Its imports start with the name of its folder.

## What others see

Everything is private unless it says `pub`: functions, types, servers, protocols, traits, annotations
and constants. Whoever sees a type sees all of its fields and shapes. A registry is there for all files of its
project, or of its package, and for nobody else.

A value can still come from a type that is not `pub`: others can hand it on, and only not name its type.

## Constants

```swarm
pub LIMIT = 3
GREETING: String = "hello, " + strings.upper("ada")

fn main(), do: io.print(LIMIT, GREETING)      # => 3 hello, ADA
```

They are worked out once, before `main`, those of imported modules first. Besides them there are only
declarations outside of functions.

## Annotations

An annotation is something noted about a type, a shape or a field:

```swarm
annotation Column(name: String, width: Int)

struct User do
  @Column("Name", 20)
  name: String
end
```

- It is checked like a call, and its values have to be written out.
- It is only data, and changes nothing by itself. `reflection` reads it back.
- Those of the library are `@json.Name`, `@yaml.Name`, `@sqlite.Name`, `@args.Short`, `@args.Positional`,
  and the rules in `validations`.

## Tests

```swarm
import assert

test "one and one" do
  assert.equal(1 + 1, 2)
end
```

- They stand in files below `tests/` that end in `_test.swr`, and nowhere else.
- Such a file is a module like any other: it imports what it tests, and sees only what is `pub`.
- `swarm test` runs each in a program of its own. One fails if it crashes.

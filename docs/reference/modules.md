# Modules and annotations

## Imports

Every file is a module, with the name of the file. An import brings the module into scope, and its declarations are
used with a qualified name:

| Import | Resolves to |
| --- | --- |
| `import io` | a module of [the library](../library/index.md) |
| `import hello.users` | `src/users.etn` of the project `hello` |
| `import hello.db.users` | `src/db/users.etn`, which is used as `users` |
| `import greetings` | the main module of a [package](../guide/packages.md), `packages/greetings/src/greetings.etn` |

- Functions and constants are qualified with the module: `users.find(1)`. Types, their variants, actors and
  traits need no qualifier, as long as only one imported module has that name. If several do, the compiler asks for it.
- Circular imports are not allowed.
- A module of the program cannot have the name of a library module. A variable can, and shadows it.
- A missing import is reported once for each module, and editors can add it.
- A file without an `eciton.toml` around it runs too. Its imports start with the name of its folder.

## Visibility

Declarations are private to their module unless they are `pub`: functions, types, actors, protocols, traits,
annotations and constants. The fields and variants of a visible type are all visible. A registry is visible in all
files of its project, or of its package, and nowhere else.

A public function can still return a value of a private type: other modules can pass it on, but cannot name its type.

## Constants

```eciton
pub LIMIT = 3
GREETING: String = "hello, " + strings.upper("ada")

fn main(), do: io.print(LIMIT, GREETING)      # => 3 hello, ADA
```

They are evaluated once, before `main`, those of imported modules first. Apart from constants, the top level of a
file only contains declarations.

## Annotations

An annotation is metadata for a type, a variant or a field:

```eciton
annotation Column(name: String, width: Int)

struct User do
  @Column("Name", 20)
  name: String
end
```

- It is type-checked like a call, and its arguments must be literals.
- It has no effect by itself. `reflection` reads it at runtime.
- Those of the library are `@json.Name`, `@yaml.Name`, `@csv.Name`, `@sqlite.Name`, `@args.Short`, `@args.Positional`,
  and the validation rules in `validations`.

## Tests

```eciton
import assert

test "one and one" do
  assert.equal(1 + 1, 2)
end
```

- Tests are only allowed in files below `tests/` that end in `_test.etn`.
- Such a file is a module like any other: it imports what it tests, and only sees the public API.
- `eciton test` runs each test in isolation, as a program of its own. A test fails if it crashes. `eciton test tests/users_test.etn` only runs the tests in this file, and `--only="text"` only those whose name contains the text.
- `?` works in a test: an `Err` or a `None` fails it, with the error and the line.

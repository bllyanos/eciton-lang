# For coding agents

This project is written in Eciton 0.0. You may not know the language, so do not guess:

- `eciton help language` prints the whole language on one page. Read it before you write code.
- `eciton help lists` shows a module of the library, `eciton help lists.map` one function, and `eciton help "random number"` searches. It knows the packages in `eciton.toml` too.

After every change:

```sh
eciton check      # mistakes, with what to write instead
eciton test       # the tests in tests/, or only some with --only="a name"
eciton format
```

- Variables do not change. A loop cannot collect something: use `lists.map`, `lists.reduce`, or a function that calls itself.
- State that changes is in an actor. What can fail returns a `Result`, and `?` passes the error on.
- `src/main.etn` is where the program begins. Everything else is in modules beside it, which tests can import.
- Do not edit `packages/` and `eciton.lock`: `eciton add`, `eciton update` and `eciton remove` do that.

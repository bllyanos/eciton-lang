# With an AI agent

No model has learned Eciton yet, and a coding agent can still write it well: the compiler says what is wrong and what to write instead, and the docs fit
into its context. Tell it where they are.

## The prompt

Copy this, and put your own idea in the last line:

```text
Use the programming language Eciton. You do not know it yet, so learn it first:
1. If `eciton version` does not work, install it: curl -fsSL https://eciton.editiano.com/install.sh | sh
2. Run `eciton help language`. It prints the whole language on one page. Read all of it.
3. Look up every function of the library before you use it: `eciton help lists`, `eciton help lists.map`, `eciton help "random number"`. Do not guess.
4. Create a project with `eciton new <name>`, or `eciton new --web <name>` for a web server.
5. After every change, run `eciton check`, then `eciton test`. Write tests for what matters.
6. More pages, for example about actors and databases: https://eciton.editiano.com/llms.txt

Build this: ...
```

`eciton new` also writes an `AGENTS.md` with the rules for working in the project, which most agents read on their own. Change it as you like, or delete it.

## Why it works

- **The compiler teaches.** It knows the habits of other languages, and its messages name the way in Eciton: [Coming from another language](coming-from.md) has the list.
- **Lookup needs no network**, and is always about the installed version. In a project, it knows the packages too.
- **What compiles mostly works.** Every case of a `match` is there, no `Result` is forgotten, and no two actors share memory.
- **Results as JSON.** `eciton check --json` and `eciton test --json` print one object:

```json
{"ok":false,"problems":[{"file":"src/main.etn","line":4,"column":3,"severity":"error","message":"`nam` is not defined. Did you mean `name`?"}]}
```

A `file` is relative to the folder of the project. `eciton test --json` has `passed`, `failed` and a list `tests`, each with its `file`, `name`, `ok`, `message` and `milliseconds`. What the tests print
themselves goes to standard error then. If the code does not compile, it has `problems` as above. Both end with an exit code other than 0 if something is wrong.

## What helps

- Ask for tests first. An agent that can check itself needs you less.
- Ask for the types and the messages of the actors before the code. They are short, and mistakes in a design are cheap to see there.
- If a message of the compiler sent the agent the wrong way, [tell us](https://github.com/bllyanos/eciton-lang/issues). It is a bug.

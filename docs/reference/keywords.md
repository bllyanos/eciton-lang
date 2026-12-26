# Keywords

These words cannot be names:

| Word | What it is for |
| --- | --- |
| `None` | an `Option` [without a value](types.md#option-and-result) |
| `and` | both are true. `&&` means the same |
| `as` | names a [whole pattern](patterns.md#a-name-for-the-whole), or the [place in a registry](actors.md#registries) |
| `break` | leaves a [loop](control-flow.md#loops) |
| `continue` | goes on with the next turn of a loop |
| `defer` | puts something off [until the function ends](control-flow.md#defer) |
| `delegate` | lets a process of its own [work out a reply](actors.md#how-a-handler-ends) |
| `do` | begins a block |
| `else` | what happens [otherwise](control-flow.md#if) |
| `elsif` | another condition |
| `end` | ends a block |
| `extern` | names a library of C, and [what is used of it](c.md) |
| `false` | a `Bool` |
| `fn` | a [function](functions.md), or its type |
| `for` | goes through [a list, a map or a range](control-flow.md#loops), and stands in an `impl` |
| `if` | a [condition](control-flow.md#if) |
| `impl` | the functions of a [trait](functions.md#traits) for one type |
| `import` | makes [another module](modules.md#imports) known |
| `in` | what a loop goes through |
| `loop` | repeats until something leaves it |
| `match` | picks what fits [a pattern](control-flow.md#match) |
| `next` | how a [state changes](actors.md#how-a-handler-ends) without a reply |
| `not` | the opposite of a Bool. `!` means the same |
| `or` | at least one is true. `\|\|` means the same |
| `protocol` | names [messages](actors.md#protocols) that several servers accept |
| `pub` | lets [other modules](modules.md#what-others-see) see something |
| `receive` | waits for [news about other actors](actors.md#monitors-and-links) |
| `registry` | gives actors [names](actors.md#registries) |
| `reply` | answers a message and [changes the state](actors.md#how-a-handler-ends) |
| `return` | leaves a function |
| `self` | the address of [this actor](actors.md#addresses) |
| `server` | an actor [with a state](actors.md#servers) |
| `spawn` | [starts](actors.md#starting-and-stopping) an actor |
| `state` | what a server keeps |
| `stop` | ends this actor |
| `struct` | a type [with fields](types.md#struct) |
| `supervisor` | starts other actors, and [starts them again](actors.md#supervisors) |
| `test` | a [test](modules.md#tests) |
| `trait` | functions that types [have in common](functions.md#traits) |
| `true` | a `Bool` |
| `type` | a type [with several shapes](types.md#type) |
| `under` | which supervisor a new actor belongs to |
| `while` | repeats as long as something is true |
| `with` | [changes some fields](expressions.md#with), or some of a state |

These mean something only at their place, and can be names anywhere else:

| Word | What it is for |
| --- | --- |
| `alias` | [another name](types.md#alias) for a type |
| `newtype` | a [type of its own](types.md#newtype) around another one |
| `annotation` | [notes](modules.md#annotations) about types and fields |
| `on` | which [message](actors.md#servers) a server handles, and where one goes |
| `from` | names whoever waits, for a [later reply](actors.md#replying-later) |
| `call` | sends a message and [waits](actors.md#sending) |
| `cast` | sends a message and goes on |
| `within` | how long a `call` waits |
| `after` | how long a `cast` waits before it goes off, and how long a `receive` waits |
| `child` | whom a [supervisor](actors.md#supervisors) starts |
| `restart` | whom a supervisor starts again |
| `across` | with `nodes`: a registry that is the same [on all nodes](actors.md#registries) |
| `unless` | with `taken`: starts an actor [if its name is free](actors.md#registries) |

Words of other languages that people try, like `let` or `class`, get a mistake that says what swarm
has instead.

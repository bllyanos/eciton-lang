# Keywords

These words are reserved, and cannot be identifiers:

| Keyword | Meaning |
| --- | --- |
| `None` | an `Option` [without a value](types.md#option-and-result) |
| `actor` | declares an [actor](actors.md#declaring-an-actor): its state and message handlers |
| `and` | logical and. `&&` means the same |
| `as` | binds a [whole pattern](patterns.md#as-patterns), or [registers](actors.md#registries) an actor |
| `break` | leaves a [loop](control-flow.md#loops) |
| `continue` | skips to the next iteration of a loop |
| `defer` | postpones an expression [until the function exits](control-flow.md#defer) |
| `delegate` | lets another actor [compute the reply](actors.md#handler-results) |
| `do` | begins a block |
| `else` | the branch for a [false condition](control-flow.md#if) |
| `elsif` | another condition |
| `end` | ends a block |
| `extern` | declares [foreign functions](c.md) of a C library |
| `false` | a `Bool` |
| `fn` | a [function](functions.md), or its type |
| `for` | iterates over [a list, a map or a range](control-flow.md#loops), and names the type of an `impl` |
| `if` | a [conditional](control-flow.md#if) |
| `impl` | implements a [trait](functions.md#traits) for one type |
| `import` | imports [another module](modules.md#imports) |
| `in` | the collection that a `for` iterates over |
| `loop` | repeats until something leaves it |
| `match` | [pattern matching](control-flow.md#match) |
| `next` | [updates the state](actors.md#handler-results) without a reply |
| `not` | logical negation. `!` means the same |
| `or` | logical or. `\|\|` means the same |
| `protocol` | a set of [messages](actors.md#protocols) that several actors accept |
| `pub` | makes a declaration [visible to other modules](modules.md#visibility) |
| `receive` | waits for [the end of monitored actors](actors.md#monitors-and-links) |
| `registry` | maps [names to actors](actors.md#registries) |
| `reply` | replies to a message and [updates the state](actors.md#handler-results) |
| `return` | returns from a function |
| `self` | the address of [this actor](actors.md#addresses) |
| `spawn` | [starts](actors.md#lifecycle) an actor |
| `state` | a state variable of an actor |
| `stop` | ends this actor |
| `struct` | a type [with fields](types.md#struct) |
| `supervisor` | starts other actors, and [restarts them](actors.md#supervisors) |
| `test` | a [test](modules.md#tests) |
| `trait` | an interface that types [implement](functions.md#traits) |
| `true` | a `Bool` |
| `type` | a [sum type](types.md#type-sum-types) |
| `under` | the supervisor of a new actor |
| `while` | repeats as long as a condition is true |
| `with` | [updates some fields](expressions.md#with), or some state variables |

These are contextual keywords, and can be identifiers anywhere else:

| Keyword | Meaning |
| --- | --- |
| `alias` | [another name](types.md#alias) for a type |
| `newtype` | a [distinct type](types.md#newtype) that wraps another one |
| `annotation` | [metadata](modules.md#annotations) for types and fields |
| `on` | declares a [message handler](actors.md#declaring-an-actor), and names the receiver of a message |
| `from` | binds the caller, for a [deferred reply](actors.md#deferred-replies) |
| `call` | sends a message and [waits](actors.md#sending-messages) |
| `cast` | sends a message without waiting |
| `within` | the timeout of a `call` |
| `after` | the delay of a `cast`, and the timeout of a `receive` |
| `child` | a child of a [supervisor](actors.md#supervisors) |
| `restart` | the restart strategy of a supervisor |
| `across` | with `nodes`: a [distributed registry](actors.md#registries) |
| `unless` | with `taken`: starts an actor [only if its name is free](actors.md#registries) |

Keywords of other languages, like `let` or `class`, give a compile error that names the equivalent in Tetramorium.

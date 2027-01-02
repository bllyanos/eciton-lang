# Coming from another language

What is written differently in Eciton, side by side. The compiler knows most of these habits, and its message says what to write instead.

## From any of them

| You may write | In Eciton |
| --- | --- |
| `let x = 1`, `var x = 1`, `x := 1` | `x = 1` |
| `x += 1`, `x++` | `x = x + 1`, which makes a new variable. In an actor: `next with (x: x + 1)` |
| `{ ... }` or an indented block | `do ... end` |
| `else if`, `elif` | `elsif` |
| `a ? b : c` | `if a do b else c end` |
| `null`, `nil`, `undefined` | `None`, in an `Option` |
| `list.map(f)`, `text.length` | `lists.map(list, f)`, `strings.length(text)` |
| `'text'` | `"text"` |
| `x => x + 1`, `lambda x: x + 1`, `\|x\| x + 1` | `x -> x + 1` |
| `List<Int>`, `Int[]` | `List[Int]` |
| `switch`, `case` | `match value do pattern -> result end` |
| `// comment` | `# comment` |
| `const LIMIT = 3` | `LIMIT = 3`, outside of functions |
| `class` with fields that change | a `struct` for data, an [`actor`](actors.md) for state that changes |

## A loop that collects

This is the habit that takes longest to lose. A variable from outside of a loop cannot change inside of it:

```eciton
prices = [3, 4, 5]
total = lists.sum(prices)
cheap = lists.filter(prices, p -> p < 5)
doubled = lists.map(prices, p -> p * 2)
longest = lists.reduce(["a", "abc", "ab"], "", (best, word) -> if strings.length(word) > strings.length(best) do word else best end)
io.print(total, cheap, doubled, longest)      # => 12 [3, 4] [6, 8, 10] abc
```

If it is more complicated, write a function that calls itself and takes what has been collected as a parameter. It needs no stack, however long it runs.

## Python

| Python | Eciton |
| --- | --- |
| `f"Hi {name}"` | `"Hi #{name}"` |
| `[x * 2 for x in xs if x > 1]` | `xs \|> lists.filter(x -> x > 1) \|> lists.map(x -> x * 2)` |
| `d.get("a", 0)` | `maps.get(d, "a") \|> options.unwrap_or(0)` |
| `xs[1:3]`, `xs[-1]` | `lists.slice(xs, 1, 3)`, `lists.last(xs)` |
| `try: ... except E as e:` | `match ... do Ok(x) -> ... Err(why) -> ... end` |
| `range(3)` | `0..2`, where the last number is included |
| `x in xs` | `lists.contains(xs, x)` |
| `3 / 2 == 1.5` | `3 / 2` is `1`. Write `3.0 / 2` |
| `def f(a, b=1)` | no defaults for parameters: a second `fn f(a)` that calls `f(a, 1)`, or a struct with defaults |
| `async def`, `await` | nothing: every call waits, and only its own actor. `tasks.map` runs many at once |

## TypeScript

| TypeScript | Eciton |
| --- | --- |
| `` `Hi ${name}` `` | `"Hi #{name}"` |
| `a ?? b` | `options.unwrap_or(a, b)` |
| `user?.email` | `options.map(user, u -> u.email)` |
| `{ ...user, age: 3 }` | `user with (age: 3)` |
| `type A = { kind: "x", n: number } \| ...` | `type A = X(n: Int) \| ...` |
| `await Promise.all(urls.map(get))` | `tasks.map(urls, get)` |
| `throw new Error("no")` | `return Err("no")` |
| `JSON.parse(text) as User` | `user: User = json.read(text)?`, which checks it |
| `===` | `==`, which compares content |

## Go

| Go | Eciton |
| --- | --- |
| `if err != nil { return err }` | `?` behind the call |
| `go work()` | `spawn work()` |
| a channel | the mailbox of an [actor](actors.md): `cast Add(1) on counter` |
| `sync.Mutex` around a map | an actor that has the map in its state |
| `select` with a timeout | `call Total on counter within 500` |
| `defer f.Close()` | `defer` is there too. `files.read` needs none |
| `func (u User) Name()` | `fn name(user: User) String` |

## Rust

| Rust | Eciton |
| --- | --- |
| `fn f(n: i32) -> i32` | `fn f(n: Int) Int` |
| `enum Shape { Circle(f64) }` | `type Shape = Circle(radius: Float)`, with names for the fields |
| `match x { 1 => a, _ => b }` | `match x do 1 -> a; _ -> b end`, or a line for each |
| `if let Some(x) = y` | `match y do Some(x) -> ...; None -> ... end` |
| `&`, `mut`, lifetimes | nothing: values do not change, and each actor frees its own memory |
| `impl Trait for Type` | the same, with `do ... end` |
| `Vec<T>`, `HashMap<K, V>` | `List[T]`, `Map[K, V]` |

## Elixir

| Elixir | Eciton |
| --- | --- |
| `%{"a" => 1}` | `{"a": 1}` |
| `{:ok, x}`, `{:error, why}` | `Ok(x)`, `Err(why)` |
| `:atom` | a variant of a `type` |
| `"a" <> b`, `a ++ b` | `"a" + b`, `a + b` |
| `fn x -> x + 1 end` | `x -> x + 1` |
| `case x do` | `match x do` |
| `GenServer.call(pid, {:add, 1})` | `call Add(1) on counter`, which the compiler checks |
| `{:reply, n, state}` | `reply n with (count: n)` |
| `Supervisor` with a list of children | `supervisor App do child Counter(0) end` |

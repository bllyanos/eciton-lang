# The whole language on one page

Eciton is a compiled, statically typed language with actors. Values never change, there is no `null` and there are no exceptions. This page is
enough to write a program. `eciton help language` prints it, and the other pages of the reference have every detail.

## A file

```eciton src/main.etn
# A comment. `##` in front of a declaration is its documentation.
import io
import lists

LIMIT = 3                                   # a constant, with a name in capital letters

## Greets somebody.
pub fn greet(name: String) String do        # `pub` is for other files
  "Hello, #{name}!"                         # the last value is the result
end

fn double(n: Int) Int, do: n * 2            # a body of one expression

fn main() do
  io.print(greet("Ada"), double(LIMIT))     # => Hello, Ada! 6
end
```

- Every module has to be imported, also those of the library: `import io`. `src/db/users.etn` of the project `shop` is `import shop.db.users`, and
  then `users.find(1)`. Types and actors need no module in front.
- A block is `do ... end`. There are no braces and no semicolons.
- Call with parentheses, and by position. Only structs, variants and texts take names.
- Parameters have types, and the result type stands right behind them, without an arrow. Without one, a function returns nothing.

## Values

```eciton
count = 3                                   # Int. There is no `let`
price = 2.50                                # Float, 64 bits
cost = Decimal("19.99")                     # exact, for money
name = "Ada"                                # String, only with double quotes
pair = ("ada", 36)
ages = {"ada": 36, "bob": 41}
list = [1, 2, 3]
label = """
  two lines
  of text
  """

io.print(count / 2, count % 2, list[0], ages["ada"], pair[0])           # => 1 1 1 36 ada
io.print(list + [4], [0 | list], "a" + "b")                             # => [1, 2, 3, 4] [0, 1, 2, 3] ab
io.print(maps.get(ages, "eve"), lists.length(list), math.to_float(3))   # => None 3 3.0
io.print(price * 2, cost, strings.length(name), strings.trim(label) != "")   # => 5.0 19.99 3 true
```

- **Nothing changes a value.** `lists.append(list, 4)` and `maps.put(ages, "eve", 9)` return a new one. Writing `count = count + 1` makes a new variable
  with the same name.
- Functions stand in modules and take the value first: `lists.map(list, f)`, not `list.map(f)`. `|>` passes a value on: `list |> lists.map(f)`.
- `+` does not turn a number into text: write `"#{count}"`.
- An unused variable is an error. Call it `_` if it has to be there.

## Types

```eciton
struct User do
  name: String
  age: Int = 0                              # a default
  email: Option[String] = None
end

type Shape =                                # a sum type: one of its variants
  | Circle(radius: Float)
  | Rect(width: Float, height: Float)
  | Empty

newtype UserId = Int                        # not the same as an Int

fn area(shape: Shape) Float do
  match shape do
    Circle(radius) -> math.PI * radius * radius
    Rect(width:, height:) -> width * height
    Empty -> 0.0
  end
end

fn main() do
  ada = User(name: "Ada", age: 36)
  older = ada with (age: ada.age + 1)       # a copy with another field
  io.print(older.age, area(Rect(width: 2.0, height: 3.0)), UserId(7))    # => 37 6.0 UserId(7)
end
```

The types are `Int`, `Float`, `Decimal`, `Bool`, `String`, `Bytes`, `List[A]`, `Map[K, V]`, `Set[A]`, `Option[A]`, `Result[A, E]`, tuples like `(Int, String)`, functions
like `fn(Int) String`, and `Address[Actor]`. Generic functions are `fn first[A](list: List[A]) Option[A]`.

## Decisions and loops

```eciton
n = 7
size = if n > 9 do "large" elsif n > 3 do "medium" else "small" end
io.print(size)                              # => medium

word = match n do
  0 -> "none"
  1 or 2 -> "few"
  n when n > 100 -> "very many"
  _ -> do
    half = n / 2
    "about twice #{half}"
  end
end
io.print(word)                              # => about twice 3

for i in 1..3 do                            # 1, 2 and 3
  io.print(i)
end
for i, name in ["ada", "bob"] do io.print(i, name) end
for (name, age) in [("ada", 36)] do io.print(name, age) end
for key, value in {"a": 1} do io.print(key, value) end
```

```output
medium
about twice 3
1
2
3
0 ada
1 bob
ada 36
a 1
```

- `if` and `match` are expressions. Conditions are a `Bool`, with `and`, `or` and `not`.
- A `match` has to cover every case, and the compiler says which one is missing.
- **A loop only does something, and returns nothing.** It cannot count in a variable from outside, as variables do not change. To compute something, use `lists.map`,
  `lists.filter`, `lists.reduce`, or a function that calls itself:

```eciton
fn sum(list: List[Int], so_far: Int) Int
fn sum([], so_far), do: so_far
fn sum([first | rest], so_far), do: sum(rest, so_far + first)

fn main() do
  io.print(sum([1, 2, 3], 0))                                              # => 6
  io.print([1, 2, 3] |> lists.reduce(0, (sum, n) -> sum + n))              # => 6
  io.print([3, 1, 2] |> lists.filter(n -> n > 1) |> lists.sort)            # => [2, 3]
end
```

`fn sum(...) Int` without a body declares the types, and the clauses below it have patterns. A lambda is `n -> n * 2`, `(a, b) -> a + b`, or `n -> do ... end`.

## Errors

What can fail returns a `Result`, and what can be missing an `Option`:

```eciton
fn age_of(text: String) Result[Int, String] do
  age = strings.parse_int(text) |> options.ok_or("#{text} is no number")?  # `?` returns the error
  if age < 0 do
    return Err("nobody is #{age} years old")
  end
  Ok(age)
end

fn main() do
  for text in ["36", "x", "-1"] do
    match age_of(text) do
      Ok(age) -> io.print("age", age)
      Err(why) -> io.print("error:", why)
    end
  end
  io.print(age_of("x") |> results.unwrap_or(0))
end
```

```output
age 36
error: x is no number
error: nobody is -1 years old
0
```

- There is no `try`, `catch` or `throw`. `?` only works in a function that returns a `Result` with the same error type, or an `Option`.
- A `Result` that nobody looks at does not compile. `_ = files.delete(path)` ignores it on purpose.
- `panic("...")`, an index that is not there, or `results.unwrap` of an `Err` is a *crash*. It ends the actor, and nobody can catch it. Use it for bugs only.

## Actors

State that changes is in an actor. It handles one message after the other, and shares no memory:

```eciton
actor Counter(first: Int) do
  state count: Int = first

  on Add(n: Int), do: next with (count: count + n)     # no reply
  on Total Int, do: count                              # replies with an Int
  on Take(n: Int) Result[Int, String] do
    if n > count do
      return Err("only #{count} left")
    end
    reply Ok(count - n) with (count: count - n)        # a reply and new state
  end
end

registry counters: Counter                             # names for actors

supervisor App do                                      # restarts what crashes
  restart one
  child Counter(10) as counters("main")
end

fn main() do
  app = spawn App()
  link app                                             # without App, there is no program
  counter = counters("main")
  cast Add(5) on counter                               # goes on at once
  io.print(call Total on counter)                      # => 15
  io.print(call Take(99) on counter)                   # => Err("only 15 left")
end
```

- `call` waits for the reply, at most 5 seconds: `call Total on counter within 500`. Then the caller crashes.
- `on Start` runs first, also after a restart. `cast Tick on self after 1_000` is a timer. `stop` ends the actor.
- The program ends with `main`. A server keeps it with `time.sleep(time.infinity)`.
- `tasks.map(urls, http.get)` runs a function for many values at once. You need no actor for that.

## A web server and a database

```eciton
struct Note do
  id: Int
  text: String
end

struct NewNote do
  text: String
end

fn route(request: Request, db: Address[Database]) Result[Response, String]
fn route(Request(method: "GET", path: ["notes"], ..), db) do
  notes: List[Note] = call Query("select id, text from notes order by id") on db?
  Ok(http.json(notes))
end
fn route(Request(method: "POST", path: ["notes"], ..) as request, db) do
  new: NewNote = json.read(http.body_text(request)?)?
  call Run("insert into notes (text) values (:text)", new) on db?
  Ok(http.status(201))
end
fn route(Request(method: "GET", path: [], ..), _), do: Ok(http.html(html"<h1>Notes</h1>"))
fn route(_, _), do: Ok(http.status(404))

fn answer(request: Request, db: Address[Database]) Response do
  match route(request, db) do
    Ok(response) -> response
    Err(why) -> http.text(why) with (status: 400)
  end
end
#| fn main() do
#|   db = sqlite.open(":memory:") |> results.unwrap
#|   call Run("create table notes (id integer primary key, text text not null)") on db |> results.unwrap
#|   _ = answer(http.Request(method: "POST", path: ["notes"], query: {}, headers: {}, peer: "", body: http.Here(b"{\"text\":\"tea\"}")), db)
#|   io.print(strings.from_bytes(answer(http.Request(method: "GET", path: ["notes"], query: {}, headers: {}, peer: ""), db).body))      # => Ok("[{\"id\":1,\"text\":\"tea\"}]")
#| end
```

`http.serve(8080, request -> answer(request, db))` starts it. The type on the left decides what `json.read`, `csv.read` or `Query` decode into.

## Tests

```eciton tests/users_test.etn
import assert
import strings

test "trims a name" do
  assert.equal(strings.trim(" ada "), "ada")
end
```

They are in `tests/`, in files that end with `_test.etn`. Each test runs alone. `?` in a test fails it with the error.

## Commands

| | |
| --- | --- |
| `eciton new shop`, `eciton new --web shop` | create a project |
| `eciton check` | find mistakes, without running anything |
| `eciton run`, `eciton run file.etn` | run it |
| `eciton test`, `eciton test --only="a name"` | run tests |
| `eciton format` | format the code |
| `eciton build` | make an executable |
| `eciton help lists`, `eciton help lists.map`, `eciton help "random number"` | look something up, also in packages |
| `eciton add github.com/bllyanos/eciton-pg` | add a package |

`eciton check --json` and `eciton test --json` print what they find for other programs.

## The library

| For | Modules |
| --- | --- |
| data | `lists`, `maps`, `sets`, `strings`, `options`, `results`, `math`, `bytes`, `regex`, `random` |
| formats | `json`, `yaml`, `toml`, `csv`, `xml`, `base64` in `bytes`, `html` |
| the system | `io`, `files`, `paths`, `system`, `args`, `clib`, `time`, `log` |
| the network | `http`, `urls`, `tcp`, `mail` |
| storage | `sqlite`, `kv`, `jobs` |
| actors | `actors`, `tasks`, `tables`, `topics`, `cluster` |
| other | `assert`, `crypto`, `validations`, `reflection`, `terminal`, `locales` |

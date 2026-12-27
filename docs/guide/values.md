# Values

## Names

A name gets its value with `=`, and keeps it. A name can be used again for another value: the old
value does not change, and is only out of reach.

```swarm
price = 4
price = price * 2
io.print(price)      # => 8
```

The type is found out. It can be written too, where that helps: `price: Int = 4`.

## Numbers

```swarm
7 / 2                              # => 3
7 % 2                              # => 1
7.0 / 2                            # => 3.5
1_000_000                          # => 1000000
Decimal("0.1") + Decimal("0.2")    # => 0.3
```

- An `Int` has 64 bits. What does not fit is a crash, and never a wrong number.
- Two whole numbers divide into a whole number. An `Int` next to a `Float` becomes one.
- `Decimal` is exact, for money. `Float` is not.
- `U8`, `I32` and the others have a fixed size, for files and networks.

## Texts

```swarm
name = "Zoë"
"Hello, #{name}"                   # => "Hello, Zoë"
strings.length(name)               # => 3
strings.upper(name) + "!"          # => "ZOË!"
strings.split("a,b,c", ",")        # => ["a", "b", "c"]
strings.split_once("a=b=c", "=")   # => Some(("a", "b=c"))
strings.slice("teapot", 0, 3)      # => "tea"
strings.find("teapot", "pot")      # => Some(3)
strings.pad_start("7", 3, "0")     # => "007"
strings.parse_float("2.5")         # => Some(2.5)
strings.parse_decimal("0.10")      # => Some(0.10)
```

Positions count characters from 0, and a character is a code point of Unicode. What people see as one can
be several of them: 👍🏽 is a thumb and a color.

A text over several lines stands between `"""`, and loses its indentation. In `'single quotes'`,
`#{` means nothing.

### Patterns

The module `regex` looks for patterns, also known as regular expressions. They stand in `r"..."`, where
a backslash is only a backslash:

```swarm
regex.matches("2026-12-24", r"\d+-\d+-\d+")                      # => true
regex.find_all("tea 3, jam 12", r"\d+") |> lists.map(m -> m.text)  # => ["3", "12"]
regex.replace("2026-12-24", r"(\d+)-(\d+)-(\d+)", "$3.$2.$1")    # => "24.12.2026"
```

`matches` wants all of the text, and `contains` any part of it. A pattern with a mistake does not
compile. Any pattern takes time in proportion to the text, so it is safe on what strangers send.

## Lists

```swarm
numbers = [3, 1, 2]
lists.sort(numbers)                # => [1, 2, 3]
numbers + [4]                      # => [3, 1, 2, 4]
[0 | numbers]                      # => [0, 3, 1, 2]
numbers[0]                         # => 3
lists.get(numbers, 9)              # => None
```

`numbers[9]` would be a crash, and `lists.get` asks first. Nothing changes a list: `lists.sort` gives
a new one.

What most programs do with lists is there already:

```swarm
words = ["tea", "jam", "milk", "tea"]
lists.count(words, w -> w == "tea")          # => 2
lists.unique(words)                          # => ["tea", "jam", "milk"]
lists.max_by(words, strings.length)          # => Some("milk")
lists.group_by(words, strings.length)        # => {3: ["tea", "jam", "tea"], 4: ["milk"]}
lists.partition(words, w -> w == "tea")      # => (["tea", "tea"], ["jam", "milk"])
lists.slice(words, 1, 3)                     # => ["jam", "milk"]
lists.chunk(words, 3)                        # => [["tea", "jam", "milk"], ["tea"]]
lists.zip(words, [1, 2])                     # => [("tea", 1), ("jam", 2)]
```

## Maps

```swarm
stock = {"tea": 3, "jam": 0}
stock["tea"]                       # => 3
maps.get(stock, "milk")            # => None
maps.put(stock, "milk", 1)         # => {"tea": 3, "jam": 0, "milk": 1}
```

Any value can be a key. A map keeps the order in which its keys were added.

`maps.update` works out one entry from what it was, or puts a first value there. So this counts:

```swarm
words = ["tea", "jam", "tea"]
words |> lists.reduce({}, (counts, word) -> maps.update(counts, word, 1, n -> n + 1))   # => {"tea": 2, "jam": 1}
```

`maps.entries` gives a list of pairs, for all that lists can do, and `maps.from` makes a map of one:

```swarm
#| stock = {"tea": 3, "jam": 0}
maps.filter(stock, (_, count) -> count > 0)                      # => {"tea": 3}
maps.map_values(stock, count -> count * 2)                       # => {"tea": 6, "jam": 0}
maps.entries(stock) |> lists.sort_by((name, _) -> name)          # => [("jam", 0), ("tea", 3)]
```

## Tuples

Some values that belong together, without a name for them:

```swarm
links = [("home", "/"), ("news", "/news")]
for (title, url) in links do
  io.print(title, "is at", url)
end
```

```output
home is at /
news is at /news
```

Tuples have an order: the first parts that differ decide. So a list can be sorted by several things at
once, here the most visits first, and by name where they are equal:

```swarm
#| struct Page do
#|   name: String
#|   count: Int
#| end
pages = [Page(name: "/shop", count: 3), Page(name: "/cart", count: 5), Page(name: "/login", count: 3)]
sorted = pages |> lists.sort_by(page -> (-page.count, page.name))
io.print(sorted |> lists.map(page -> page.name))      # => ["/cart", "/login", "/shop"]
```

## One step after the other

A value has no methods. `|>` hands it to the next function, as its first argument:

```swarm
["b", "a"]
  |> lists.sort
  |> lists.map(strings.upper)
  |> lists.join("-")               # => "A-B"
```

`x |> f(y)` is `f(x, y)`. A dot only stands before a field, or after a module.

## Looking at values

`io.print` is for people who use the program: it writes text without quotes. `io.inspect` writes a
value as it is made in a program, and gives it back. So it can stand in the middle of a chain, and be
taken out again without changing anything:

```swarm
sorted = [3, 1, 2]
  |> io.inspect("before")
  |> lists.sort
io.print("sorted:", sorted)
```

```output
before: [3, 1, 2]
sorted: [1, 2, 3]
```

## An example: who drinks the most coffee?

Somebody has kept a list in the kitchen. Each line is a name and a number of cups, and not everybody wrote neatly:

```swarm
LIST = "ada 3\nbob 1\n\neve two\nada 2\nbob 1"

fn cups(line: String) Option[(String, Int)] do
  match strings.split_once(line, " ")? do
    (name, count) -> Some((name, strings.parse_int(count)?))
  end
end

fn main() do
  LIST
    |> strings.split("\n")
    |> lists.filter_map(cups)                       # leaves out what cannot be read
    |> lists.group_by((name, _) -> name)
    |> maps.map_values(all -> lists.sum(lists.map(all, (_, n) -> n)))
    |> io.print                                    # => {"ada": 5, "bob": 2}
end
```

Read it from top to bottom, and each step is one sentence: cut it into lines, read each, put those of one name together, and add
them up. To see what is on the way, put a `|> io.inspect` between two steps.

The empty line and the "two" of Eve are silently left out. Whether that is right is a question for the kitchen. [Errors](errors.md)
shows how to say what was wrong instead.

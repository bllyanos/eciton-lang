# Collections

A collection is a value that holds other values. A *list* has any number of elements of one type, in an order. A *map* finds a value by its
key. A *tuple* groups a fixed number of values that may have different types.

## Lists

```terium
numbers = [3, 1, 2]
lists.sort(numbers)                # => [1, 2, 3]
numbers + [4]                      # => [3, 1, 2, 4]
[0 | numbers]                      # => [0, 3, 1, 2]
numbers                            # => [3, 1, 2]
```

Look at the last line. After sorting and appending, `numbers` is still what it was. Collections are immutable, so every function returns a *new* list. Other code that
holds the old one does not notice a thing.

> Is that not slow? A [list in Tetramorium](../types/lists.md) is no linked list, but a *slice*: a view of an array in contiguous memory. The array only has to be copied if something else
> still references the old list. If it is uniquely referenced, Tetramorium mutates it in place, and you cannot tell the difference.

There are two ways to access an element:

```terium
numbers = [3, 1, 2]
numbers[0]                         # => 3
lists.get(numbers, 9)              # => None
```

And what is `numbers[9]`? The index is out of range, so the program crashes:

```sh
$ terium run numbers.terium
main crashed: index 9 is out of range (length 3)
  at numbers.terium:5
```

So take `numbers[0]` when you *know* that it is there, and `lists.get` when you do not. The second returns an `Option`, and you decide what
happens if there is no such element.

### The lists module

Before you write a loop, look into [`lists`](../library/lists.md). What you need is probably in there:

```terium
words = ["tea", "jam", "milk", "tea"]
lists.count(words, w -> w == "tea")          # => 2
lists.unique(words)                          # => ["tea", "jam", "milk"]
lists.max_by(words, strings.length)          # => Some("milk")
lists.group_by(words, strings.length)        # => {3: ["tea", "jam", "tea"], 4: ["milk"]}
lists.partition(words, w -> w == "tea")      # => (["tea", "tea"], ["jam", "milk"])
lists.chunk(words, 3)                        # => [["tea", "jam", "milk"], ["tea"]]
lists.zip(words, [1, 2])                     # => [("tea", 1), ("jam", 2)]
lists.window([3, 5, 4], 2)                   # => [[3, 5], [5, 4]]
```

`w -> w == "tea"` is an *anonymous function*, also called a lambda: a function without a name. It takes a `w`, and returns whether that is tea. We come to
these in the [next part](functions.md#higher-order-functions).

## Maps

A map holds key-value pairs, like a dictionary in Python. Any value can be a key:

```terium
stock = {"tea": 3, "jam": 0}
stock["tea"]                       # => 3
maps.get(stock, "milk")            # => None
maps.put(stock, "milk", 1)         # => {"tea": 3, "jam": 0, "milk": 1}
```

It is the same as with lists: `stock["milk"]` would crash, `maps.get` returns an `Option`, and `maps.put` returns a new map. A map also keeps its keys in
insertion order.

A common task is to count things. For that you want to say: *if the word is new, start with 1, or else add 1 to what is there.* That is
`maps.update`:

```terium
words = ["tea", "jam", "tea"]
words |> lists.reduce({}, (counts, word) -> maps.update(counts, word, 1, n -> n + 1))   # => {"tea": 2, "jam": 1}
```

`lists.reduce` iterates over the list with an *accumulator*, a value that each step passes on to the next: here a map that starts empty. (To
count is so common that `lists.frequencies` does just this.)

`maps.entries` converts a map to a list of pairs, so that you can use the functions for lists, and `maps.from` converts such a list to a map:

```terium
stock = {"tea": 3, "jam": 0}
maps.filter(stock, (_, count) -> count > 0)                      # => {"tea": 3}
maps.map_values(stock, count -> count * 2)                       # => {"tea": 6, "jam": 0}
maps.entries(stock) |> lists.sort_by((name, _) -> name)          # => [("jam", 0), ("tea", 3)]
```

If you only want to know *whether* something is there, take a [set](../types/maps.md#sets), a collection that holds each item once.

## Tuples

Those pairs are tuples: a few values that belong together, identified by their position and not by a name.

```terium
links = [("home", "/"), ("news", "/news")]
for (title, url) in links do
  io.print(title, "is at", url)
end
```

```output
home is at /
news is at /news
```

Tuples can be compared, too. Their order is *lexicographic*: the first element that differs decides. That gives you a neat way to sort by several
keys at once. Here the pages with the most visits come first, and those with the same number are sorted by name:

```terium
#| struct Page do
#|   name: String
#|   count: Int
#| end
pages = [Page(name: "/shop", count: 3), Page(name: "/cart", count: 5), Page(name: "/login", count: 3)]
sorted = pages |> lists.sort_by(page -> (-page.count, page.name))
io.print(sorted |> lists.map(page -> page.name))      # => ["/cart", "/login", "/shop"]
```

If a tuple gets more than two or three elements, or you have to think about which one was which, give them names. That is a
[struct](data-types.md).

## Who drinks the most coffee?

Let us put it together. Somebody has kept a list in the kitchen. Each line is a name and a number of cups, and not everybody wrote neatly:

```terium coffee.terium "Adds up the cups of everybody"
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

Read `main` from top to bottom, and each step is one sentence: split it into lines, parse each, group them by name, and add them up. If
one of them surprises you, put a `|> io.inspect` behind it.

The `?` in `cups` says: *if this is `None`, return early with `None`.* [Chapter 5](errors.md) has the details.

There is something to think about, too. The empty line and the "two" of Eve are silently skipped. Is that right? For a kitchen list, maybe. For
invoices, certainly not. We will come back to it.

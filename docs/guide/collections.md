# Lists, maps and tuples

Three types hold several values. A *list* has any number of one kind, in an order. A *map* finds a value by its key. A *tuple* ties a few
values together that may be of different kinds.

## Lists

```swarm
numbers = [3, 1, 2]
lists.sort(numbers)                # => [1, 2, 3]
numbers + [4]                      # => [3, 1, 2, 4]
[0 | numbers]                      # => [0, 3, 1, 2]
numbers                            # => [3, 1, 2]
```

Look at the last line. After sorting and adding, `numbers` is still what it was. Every function gives a *new* list. Whoever else has the old
one does not notice a thing.

> Is that not slow? A [list in swarm](../types/lists.md) is no linked list, but a window to a row of items. Only if somebody still has the old list, something has to be copied. If nobody does, swarm changes it in place, and you cannot tell the
> difference.

To get at one item, there are two ways:

```swarm
numbers = [3, 1, 2]
numbers[0]                         # => 3
lists.get(numbers, 9)              # => None
```

And what is `numbers[9]`? There is no such item, so the program crashes:

```sh
$ swarm run numbers.swr
main crashed: index 9 is out of range (length 3)
  at numbers.swr:5
```

So take `numbers[0]` when you *know* that it is there, and `lists.get` when you do not. The second gives an `Option`, and you decide what
happens if there is nothing.

### What is there already

Before you write a loop, look into [`lists`](../library/lists.md). What you need is probably in there:

```swarm
words = ["tea", "jam", "milk", "tea"]
lists.count(words, w -> w == "tea")          # => 2
lists.unique(words)                          # => ["tea", "jam", "milk"]
lists.max_by(words, strings.length)          # => Some("milk")
lists.group_by(words, strings.length)        # => {3: ["tea", "jam", "tea"], 4: ["milk"]}
lists.partition(words, w -> w == "tea")      # => (["tea", "tea"], ["jam", "milk"])
lists.chunk(words, 3)                        # => [["tea", "jam", "milk"], ["tea"]]
lists.zip(words, [1, 2])                     # => [("tea", 1), ("jam", 2)]
```

`w -> w == "tea"` is a small function without a name: it takes a `w`, and says whether that is tea. We come to these in the
[next part](functions.md#functions-as-values).

## Maps

A map has a value for each key, like a dictionary. Any value can be a key:

```swarm
stock = {"tea": 3, "jam": 0}
stock["tea"]                       # => 3
maps.get(stock, "milk")            # => None
maps.put(stock, "milk", 1)         # => {"tea": 3, "jam": 0, "milk": 1}
```

It is the same as with lists: `stock["milk"]` would crash, `maps.get` asks first, and `maps.put` gives a new map. A map also keeps the order in
which its keys were added.

A common task is to count things. For that you want to say: *if the word is new, start with 1, or else add 1 to what is there.* That is
`maps.update`:

```swarm
words = ["tea", "jam", "tea"]
words |> lists.reduce({}, (counts, word) -> maps.update(counts, word, 1, n -> n + 1))   # => {"tea": 2, "jam": 1}
```

`lists.reduce` goes through the list, and carries something along: here a map that starts empty.

`maps.entries` makes a list of pairs, for all that lists can do, and `maps.from` makes a map of one:

```swarm
stock = {"tea": 3, "jam": 0}
maps.filter(stock, (_, count) -> count > 0)                      # => {"tea": 3}
maps.map_values(stock, count -> count * 2)                       # => {"tea": 6, "jam": 0}
maps.entries(stock) |> lists.sort_by((name, _) -> name)          # => [("jam", 0), ("tea", 3)]
```

## Tuples

Those pairs are tuples: some values that belong together, without a name for them.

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

Tuples have an order, too: the first part that differs decides. That gives you a neat way to sort by several things at once. Here the pages
with the most visits come first, and those with the same number go by name:

```swarm
#| struct Page do
#|   name: String
#|   count: Int
#| end
pages = [Page(name: "/shop", count: 3), Page(name: "/cart", count: 5), Page(name: "/login", count: 3)]
sorted = pages |> lists.sort_by(page -> (-page.count, page.name))
io.print(sorted |> lists.map(page -> page.name))      # => ["/cart", "/login", "/shop"]
```

If a tuple gets more than two or three parts, or you have to think about which one was which, give it names. That is a
[struct](data-types.md).

## Who drinks the most coffee?

Let us put it together. Somebody has kept a list in the kitchen. Each line is a name and a number of cups, and not everybody wrote neatly:

```swarm coffee.swr "Adds up the cups of everybody"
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

Read `main` from top to bottom, and each step is one sentence: cut it into lines, read each, put those of one name together, and add them up. If
one of them surprises you, put a `|> io.inspect` behind it.

The `?` in `cups` says: *if this is `None`, stop here, and give `None`.* [Chapter 5](errors.md) has the details.

There is something to think about, too. The empty line and the "two" of Eve are silently left out. Is that right? For a kitchen list, maybe. For
invoices, certainly not. We will come back to it.

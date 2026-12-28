# Map

**What it is:** a hash table. It finds a value by its key at once, however many there are. And unlike most hash tables, it remembers in which order the keys were added.

In memory there are two parts. One has the entries, one after the other as they came. The other says for each key where in there it is.

## Writing it

```swarm
{"tea": 3, "jam": 0}                           # => {"tea": 3, "jam": 0}
points = {(0, 1): "north", (1, 0): "east"}
points[(1, 0)]                                 # => "east"
seen: Map[String, Int] = {}
maps.length(seen)                              # => 0
```

All keys have one type, and all values too. **Any value can be a key**: a number, a tuple, a struct, a list, and even the address of an actor. Two keys are the same if they are equal.

If your keys are always the same few words, like `name` and `age`, you do not want a map but a [struct](../guide/data-types.md). In JavaScript or Elixir one often takes a map for both.

## Getting at a value

```swarm
stock = {"tea": 3, "jam": 0}
stock["tea"]                                          # => 3
maps.get(stock, "milk")                               # => None
maps.get(stock, "milk") |> options.unwrap_or(0)       # => 0
maps.has_key(stock, "jam")                            # => true
```

`stock["milk"]` is a crash: *there is no "milk" in this map*. Take it if a missing key is a mistake in the program, and `maps.get` for all the rest.

There is no pattern for a map. Match on what `maps.get` gives, or on two of them at once:

```swarm
stock = {"tea": 3, "jam": 0}
match (maps.get(stock, "tea"), maps.get(stock, "jam")) do
  (Some(tea), Some(jam)) -> io.print(tea + jam)      # => 3
  _ -> io.print("one of them is not in the list")
end
```

## Changing it

As always, you get a new one:

```swarm
stock = {"tea": 3, "jam": 0}
maps.put(stock, "milk", 1)                 # => {"tea": 3, "jam": 0, "milk": 1}
maps.put(stock, "tea", 9)                  # => {"tea": 9, "jam": 0}
maps.remove(stock, "tea")                  # => {"jam": 0}
maps.update(stock, "tea", 1, n -> n + 1)   # => {"tea": 4, "jam": 0}
maps.merge(stock, {"jam": 5})              # => {"tea": 3, "jam": 5}
```

A key that gets another value keeps its place. One that is taken out and comes back stands at the end. Two maps are equal if they have the same entries, in whatever order.

## Going through it

```swarm
stock = {"tea": 3, "jam": 0}
for item, count in stock do
  io.print(item, count)
end
maps.filter(stock, (_, count) -> count > 0)                      # => {"tea": 3}
maps.entries(stock) |> lists.sort_by((name, _) -> name)          # => [("jam", 0), ("tea", 3)]
```

```output
tea 3
jam 0
{"tea": 3}
[("jam", 0), ("tea", 3)]
```

`maps.entries` gives a list of pairs, and `maps.from` makes a map of one. So everything that lists can do, maps can do too.

## What it costs

| | | A million times |
| --- | --- | --- |
| `map[key]`, `maps.get`, `maps.has_key` | one step, however large it is | 62 ms |
| `maps.put`, `maps.remove` | the same, if nobody else holds the map | 99 ms |
| `maps.put`, when somebody still has the old one | copies all of it | |
| finding a key by its *value* | looks at every entry | |
| sending it to another actor | copies every entry | |

The second line is the usual case in a server: `next with (stock: maps.put(stock, item, n))` holds the only one, and so nothing is copied.

## Good habits

- **Let the key be what you search by.** A list of users in which you search by id wants to be a `Map[UserId, User]`.
- **For counting and grouping**, there are `maps.update` and `lists.group_by`.
- **A state that only grows is a leak.** If keys come from outside, decide when they go again.
- **Do not rely on others for the order.** You can rely on it in swarm, but JSON objects or a database need not keep it.

All functions are in [`maps`](../library/maps.md).

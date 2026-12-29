# Map

**Representation:** an insertion-ordered hash table, with O(1) lookup. It has two parts: a dense array of entries in insertion order, and a hash index that points into it. The `dict` of Python has the same layout.

## Literals

```terium
{"tea": 3, "jam": 0}                           # => {"tea": 3, "jam": 0}
points = {(0, 1): "north", (1, 0): "east"}
points[(1, 0)]                                 # => "east"
seen: Map[String, Int] = {}
maps.length(seen)                              # => 0
```

All keys have the same type, and so do all values. **Keys can be of nearly any type**: numbers, tuples, structs, lists, and even addresses of actors. Keys are compared by structural equality.

If the keys are known at compile time, like `name` and `age`, use a [struct](../guide/data-types.md) instead. JavaScript objects and Elixir maps are used for both, Tetramorium maps are only dictionaries.

## Lookup

```terium
stock = {"tea": 3, "jam": 0}
stock["tea"]                                          # => 3
maps.get(stock, "milk")                               # => None
maps.get(stock, "milk") |> options.unwrap_or(0)       # => 0
maps.has_key(stock, "jam")                            # => true
```

`stock["milk"]` crashes: *there is no "milk" in this map*. Use it if a missing key is a bug, and `maps.get`, which returns an `Option`, otherwise.

Unlike Elixir, Tetramorium has no map patterns. Match on the result of `maps.get`, or on a tuple of several:

```terium
stock = {"tea": 3, "jam": 0}
match (maps.get(stock, "tea"), maps.get(stock, "jam")) do
  (Some(tea), Some(jam)) -> io.print(tea + jam)      # => 3
  _ -> io.print("one of them is not in the list")
end
```

## Updating

Maps are immutable, so every function returns a new one:

```terium
stock = {"tea": 3, "jam": 0}
maps.put(stock, "milk", 1)                 # => {"tea": 3, "jam": 0, "milk": 1}
maps.put(stock, "tea", 9)                  # => {"tea": 9, "jam": 0}
maps.remove(stock, "tea")                  # => {"jam": 0}
maps.update(stock, "tea", 1, n -> n + 1)   # => {"tea": 4, "jam": 0}
maps.merge(stock, {"jam": 5})              # => {"tea": 3, "jam": 5}
maps.merge(stock, {"jam": 5, "tea": 1}, (a, b) -> a + b)   # => {"tea": 4, "jam": 5}
```

Overwriting a key keeps its position. A key that is removed and inserted again goes to the end. Equality ignores the order: two maps are equal if they have the same entries.

## Iteration

```terium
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

`maps.entries` returns a list of key-value tuples, and `maps.from` builds a map from one. So every function of `lists` can be used on maps as well.

## Sets

A set holds each item once. The type `Set[A]` of the module [`sets`](../library/sets.md) is a map without values, so it has the same speed, and keeps the insertion order as well:

```terium
import sets
admins = sets.from(["ada", "bob"])
online = sets.from(["bob", "eve", "bob"])
sets.contains(admins, "ada")                              # => true
sets.intersection(admins, online) |> sets.to_list         # => ["bob"]
sets.difference(online, admins) |> sets.to_list           # => ["eve"]
```

To count items instead, take `lists.frequencies`.

## Performance

| Operation | Complexity | A million times |
| --- | --- | --- |
| `map[key]`, `maps.get`, `maps.has_key` | O(1) on average | 62 ms |
| `maps.put`, `maps.remove` | amortized O(1) if the map is uniquely referenced, as it is mutated in place | 99 ms |
| `maps.put`, while the old map is still referenced | O(n), a copy | |
| searching by *value* | O(n) | |
| sending it to another actor | O(n), a deep copy | |

Unlike the maps of Elixir or Clojure, this is not a persistent data structure with structural sharing: an update is either in place, or a full copy. The state of an actor is the first case: in `next with (stock: maps.put(stock, item, n))`, the map is uniquely referenced, and nothing is copied.

## Best practices

- **Use it as an index.** A list of users that is searched by id should be a `Map[UserId, User]`.
- **For counting and grouping**, use `maps.update` and `lists.group_by`.
- **An unbounded map in the state of an actor is a memory leak.** If keys come from user input, define when they expire.
- **The order is guaranteed only within Tetramorium.** Other JSON parsers and databases need not preserve it.

All functions are in [`maps`](../library/maps.md) and [`sets`](../library/sets.md).

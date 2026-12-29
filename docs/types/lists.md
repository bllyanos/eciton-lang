# List

**Representation:** an ordered, homogeneous collection. Its elements are stored contiguously in a dynamic array, and a list is a *slice* of that array: a reference to it, an offset and a length. Several lists can share one array.

```text
numbers = [3, 1, 2, 5]          array: 3   1   2   5
[_, _ | rest] = numbers                └── numbers ──┘
                                               └ rest┘
```

It is **not a linked list**. If you come from Elixir, Erlang or Haskell, this is the important difference: access by index, the length and the last element are all O(1). If you come from Go, think of a slice, and in Java or
Python of an `ArrayList` or a `list`, but immutable.

## Literals

```terium
[3, 1, 2]
[0 | [1, 2]]             # => [0, 1, 2]
[1, 2] + [3]             # => [1, 2, 3]
1..5                     # => [1, 2, 3, 4, 5]
```

All elements have the same type, so `[1, "a"]` does not compile. For a heterogeneous list, define a [sum type](../guide/variants.md). `[x | list]` prepends (*cons*). A range is a list too, and is inclusive.

## Destructuring

A pattern matches a list of an exact length, or *at least* that many elements and the rest (head and tail):

```terium
fn describe(list: List[Int]) String
fn describe([]), do: "nothing"
fn describe([one]), do: "only #{one}"
fn describe([first, second | _]), do: "#{first}, then #{second}, and maybe more"

fn main() do
  io.print(describe([]))               # => nothing
  io.print(describe([7]))              # => only 7
  io.print(describe([7, 8, 9]))        # => 7, then 8, and maybe more
end
```

`[first | rest]` works as in Elixir, and is just as cheap: `rest` is another slice of the same array, so it is O(1). A recursive function over a list copies nothing:

```terium
fn largest_step(list: List[Int], found: Int) Int
fn largest_step([a, b | rest], found), do: largest_step([b | rest], math.max(found, math.abs(b - a)))
fn largest_step(_, found), do: found

fn main(), do: io.print(largest_step([3, 4, 9, 7], 0))      # => 5
```

List patterns are refutable, as a list can have any length. So a destructuring assignment like `[a, b] = list` does not compile. Use `match`, or a function with multiple clauses.

## Accessing elements

```terium
list = ["a", "b", "c"]
list[1]                       # => "b"
lists.get(list, 9)            # => None
lists.first(list)             # => Some("a")
lists.last(list)              # => Some("c")
lists.slice(list, 1, 3)       # => ["b", "c"]
lists.put(list, 1, "z")       # => ["a", "z", "c"]
```

Indices are zero-based, and negative indices are not supported. `list[9]` crashes if it is out of bounds, and `lists.get` returns an `Option`.

## Performance

| Operation | Complexity | A million times |
| --- | --- | --- |
| `list[i]`, `lists.length`, `lists.last` | O(1) | 4 ms |
| `[first \| rest]` in a pattern, `lists.slice` | O(1), a new slice | 15 ms |
| `[item \| list]`, prepend | amortized O(1), as there is spare capacity in front | 8 ms |
| `list + [item]`, append | amortized O(1) if `list` is uniquely referenced, as it is mutated in place | 51 ms |
| `list + [item]`, while the old list is still referenced | O(n), a copy. Only the first append may use the spare capacity | |
| `lists.put(list, i, item)`, replace | O(1) if `list` is uniquely referenced, and else a copy | 13 ms |
| `lists.insert`, `lists.remove` | O(n), a copy | |
| `lists.binary_search` in a sorted list | O(log n) | |
| `lists.contains`, `find`, `count` | O(n) | |
| sending it to another actor | O(n), a deep copy | |

The idiom of Elixir, *prepend, and reverse at the end*, is not needed here. Append where you want to append.

## Best practices

- **Prefer the higher-order functions of [`lists`](../library/lists.md)** to manual recursion. `map`, `filter`, `group_by`, `max_by` and `chunk` state the intent.
- **Avoid repeated linear search.** `lists.contains` in a loop over another list is O(n·m). Build a [set](maps.md#sets) or a [map](maps.md) once, and look up in that.
- **Use `lists.get` and `lists.first` if an element may be missing**, and `list[0]` only if you know that the list is not empty.
- **It works well as a FIFO queue.** Enqueue with `list + [item]`, and dequeue with `[first | rest]`, both in O(1). The memory of dequeued elements is reclaimed.
- **For what is due next, or the best of many**, there are priority queues in [`queues`](../library/queues.md). Sorting a list again after each change is O(n log n), and those take O(log n).
- **Avoid sending very long lists in messages**, as they are copied. If several actors read the same large data, use a [table](../guide/tasks.md#tables).

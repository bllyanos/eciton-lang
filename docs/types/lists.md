# List

**What it is:** any number of values of *one* type, in an order. In memory, the items stand side by side in one row, and a list is a *window* to such a row: where it begins, and how long it is.

```text
numbers = [3, 1, 2, 5]          row:   3   1   2   5
[_, _ | rest] = numbers                └── numbers ──┘
                                               └ rest┘
```

It is **no linked list**. If you come from Elixir, Erlang or Haskell, this is the important difference: the last item is as near as the first, and `list[1000]` is one step and not a thousand. If you come from Java, Go or
Python: it is like an array that grows, only that nobody can change it under your hands.

## Writing it

```swarm
[3, 1, 2]
[0 | [1, 2]]             # => [0, 1, 2]
[1, 2] + [3]             # => [1, 2, 3]
1..5                     # => [1, 2, 3, 4, 5]
```

All items have the same type. `[1, "a"]` does not compile. If you need both, make a [`type`](../guide/variants.md) with two shapes. A range is a list as well, and both ends are in it.

## Taking it apart

In a pattern, a list has so many items, or *at least* so many and a rest:

```swarm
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

`[first | rest]` is what you know from Elixir, and it is just as good here: `rest` is only another window to the same row. So a function that takes a list apart step by step copies nothing:

```swarm
fn largest_step(list: List[Int], found: Int) Int
fn largest_step([a, b | rest], found), do: largest_step([b | rest], math.max(found, math.abs(b - a)))
fn largest_step(_, found), do: found

fn main(), do: io.print(largest_step([3, 4, 9, 7], 0))      # => 5
```

A list can always have another length. So `[a, b] = list` alone does not compile, because nobody could say what happens if there are three. Use `match`, or versions of a function.

## Getting at one item

```swarm
list = ["a", "b", "c"]
list[1]                       # => "b"
lists.get(list, 9)            # => None
lists.first(list)             # => Some("a")
lists.last(list)              # => Some("c")
lists.slice(list, 1, 3)       # => ["b", "c"]
```

Positions begin at 0, and there are no negative ones. `list[9]` is a crash, and `lists.get` an `Option`.

## What it costs

| | | A million times |
| --- | --- | --- |
| `list[i]`, `lists.length`, `lists.last` | one step | 4 ms |
| `[first \| rest]` in a pattern, `lists.slice` | a new window | 15 ms |
| `[item \| list]`, at the front | cheap, there is room in front | 8 ms |
| `list + [item]`, at the end | cheap, if nobody else holds the list: then it grows in place | 51 ms |
| `list + [item]`, when somebody still has the old one | the first may use the free room behind it. The others copy all of it | |
| `lists.contains`, `find`, `count` | look at every item | |
| sending it to another actor | copies every item | |

Compare that with the rule of Elixir, *never add at the end, turn it around when you are done*. Here you do not have to. Add where you want it.

## Good habits

- **First look into [`lists`](../library/lists.md).** `map`, `filter`, `group_by`, `max_by` or `chunk` say what you mean. With a function that calls itself, whoever reads it has to find out.
- **Do not search in it all the time.** `lists.contains` in a loop over another list looks at everything again and again. Make a [map](maps.md) of it once.
- **Ask for what may not be there.** `list[0]` is right if you have just checked it. `lists.first` is right everywhere else.
- **As a queue it is fine.** Add with `list + [item]`, take with `[first | rest]`. What was taken is given back.
- **For very long ones in a message**, think of the copy. Several actors that read the same large list want a [table](../guide/tasks.md#tables).

# Control flow

## If

```eciton
n = 5
size = if n > 9 do "large" elsif n > 3 do "medium" else "small" end
io.print(size)      # => medium
```

- A condition must be a `Bool`. There are no truthy or falsy values.
- `if` is an expression, and evaluates to the branch that was taken. Without an `else` it has no value.

## Match

```eciton
fn describe(list: List[Int]) String do
  match list do
    [] -> "nothing"
    [n] when n < 0 -> "one below zero"
    [_] -> "one"
    [first | rest] -> "#{first} and #{lists.length(rest)} more"
  end
end

fn main() do
  io.print(describe([]), "/", describe([-1]), "/", describe([1, 2, 3]))      # => nothing / one below zero / 1 and 2 more
end
```

- The branches are tried from top to bottom, and the first one that matches is taken. See
  [Patterns](patterns.md).
- A `match` must be exhaustive, and an unreachable branch does not compile. A branch with a guard does not count
  towards exhaustiveness, as the guard may be false.
- The body after the arrow is one expression, or a block between `do` and `end`.

## Loops

```eciton
for i in 1..3 do io.write("#{i} ") end
for name in ["ada", "bob"] do io.write("#{name} ") end
for i, name in ["ada", "bob"] do io.write("#{i}#{name} ") end
for (name, age) in [("ada", 36)] do io.write("#{name}#{age} ") end
for key, value in {"a": 1} do io.write("#{key}#{value}") end
```

```output
1 2 3 ada bob 0ada 1bob ada36 a1
```

- `for` iterates over a list, a range, or a map, with a variable for the key and one for the value. With two variables
  over a list, the first is the index.
- The last variable can be a tuple pattern, nested as deep as needed: `for i, (name, (x, y)) in ...`.
- `while condition do` repeats as long as the condition is true, and `loop do` repeats until it is left.
- `break` leaves the innermost loop, and `continue` skips to its next iteration. `return` returns from the function,
  and so leaves all loops.
- A loop whose body always ends in its first round does not compile, as with a `next` in every branch of it. `next` ends the
  handler, and not only the round.
- A loop is a statement, not an expression. `lists.map`, `lists.filter` and `lists.reduce` compute one from a list.

A binding inside of a loop body goes out of scope after each iteration, so a loop cannot accumulate a value.

## Return

`return value` returns from a function, and `return` alone from one that returns `Void`. The last expression of a
function is its return value, so `return` is only needed to return early.

## Defer

`defer` postpones an expression until the function exits: at its end, with `return`, with `?`, and after a
crash too. Deferred expressions run in reverse order (last in, first out):

```eciton
fn work() do
  defer io.print("first in, last out")
  defer io.print("last in, first out")
  io.print("working")
end

fn main(), do: work()
```

```output
working
last in, first out
first in, last out
```

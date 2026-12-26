# Control flow

## If

```swarm
n = 5
size = if n > 9 do "large" elsif n > 3 do "medium" else "small" end
io.print(size)      # => medium
```

- A condition has to be a `Bool`. Nothing else counts as true or false.
- `if` has the value of the branch that was taken. Without an `else` it has none.

## Match

```swarm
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

- The branches are tried from top to bottom, and the first that fits is taken. What can stand there is
  in [Patterns](patterns.md).
- Everything that can come has to be covered, and a branch that can never be taken does not compile. A
  branch with `when` covers nothing, as its condition may be false.
- After the arrow stands one expression, or a block between `do` and `end`.

## Loops

```swarm
for i in 1..3 do io.write("#{i} ") end
for name in ["ada", "bob"] do io.write("#{name} ") end
for i, name in ["ada", "bob"] do io.write("#{i}#{name} ") end
for (name, age) in [("ada", 36)] do io.write("#{name}#{age} ") end
for key, value in {"a": 1} do io.write("#{key}#{value}") end
```

```output
1 2 3 ada bob 0ada 1bob ada36 a1
```

- `for` goes through a list, a range, or a map, with a name for the key and one for the value.
- The last name can be a tuple that is taken apart, as deep as wanted: `for i, (name, (x, y)) in ...`.
- `while condition do` repeats as long as it is true, and `loop do` until something leaves it.
- `break` leaves the inner loop, and `continue` goes on with its next turn. `return` leaves the function,
  and so all loops.
- A loop has no value. `lists.map`, `lists.filter` and `lists.reduce` make one out of a list.

A name that gets a value inside of a loop is gone after that turn, so a loop cannot count something up.

## Return

`return value` leaves a function, and `return` alone one that gives nothing. The last expression of a
function is what it gives, so `return` is only needed to leave earlier.

## Defer

`defer` puts an expression off until the function ends: at its end, with `return`, with `?`, and after a
crash too. What was put off last runs first:

```swarm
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

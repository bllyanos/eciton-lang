# Control flow

A program has to choose, and it has to repeat things. The first works as you would expect. The second needs a little getting used to.

## If

```swarm
score = 80
if score >= 75 do
  io.print("passed")      # => passed
end
```

The condition has to be a `Bool`. An empty list, a zero or an empty text are not *kind of false*. If you want to know whether a list is empty,
ask for that: `lists.is_empty(list)`.

`if` has a value, so it can stand wherever one is needed:

```swarm
score = 80
grade = if score >= 90 do "A" elsif score >= 75 do "B" else "C" end
io.print(grade)      # => B
```

That is why there is no `score >= 75 ? "B" : "C"`. It would be the same thing twice.

## Match

When there are more than two ways, `match` is easier to read. It takes a value, and goes down the list until something fits:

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
  io.print(describe([]))              # => nothing
  io.print(describe([-1]))            # => one below zero
  io.print(describe([1, 2, 3]))       # => 1 and 2 more
end
```

A pattern does two things at the same time. It *asks* whether the value looks like this, and it *names* the parts of it. `[first | rest]` fits any
list with at least one item, and then you have the first one and the others.

Everything that can come has to be covered. You have seen what the compiler says otherwise.

`match` and [versions of a function](functions.md#a-version-for-each-case) can do the same. Take versions if the whole function is about the
choice, and `match` if it is one step among others.

## Repeating something

`for` goes through a list, a range, or a map:

```swarm
for i in 1..3 do
  io.print(i)
end

for i, name in ["Ada", "Linus"] do
  io.print(i, name)
end
```

```output
1
2
3
0 Ada
1 Linus
```

With two names, the first one is the position. That is all there is to `for`: it *does* something for each item, and it has no value.

## Counting without counting up

Now you may want to add up some prices, and write this:

```swarm
prices = [4, 7, 5]
sum = 0
for price in prices do
  sum = sum + price # --ignore
end
io.print(sum)      # => 0
```

Zero! Remember that [names do not change](values.md#names-do-not-change). In each turn, `sum = sum + price` makes a *new* name inside of the loop, and
it is gone when the turn is over. Without the `# --ignore` the compiler would even have said that nobody uses it. The `sum` outside is
still the 0 that it always was.

So how is it done? Mostly, somebody has done it for you:

```swarm
prices = [4, 7, 5]
lists.sum(prices)                                          # => 16
prices |> lists.map(price -> price * 2)                    # => [8, 14, 10]
prices |> lists.reduce(100, (left, price) -> left - price) # => 84
```

`lists.reduce` is the one behind all others. It starts with a value, here 100, and gives each item together with what came out so far to a
function. If nothing else fits, this does.

## A function that calls itself

Not everything is about a list. How often can you double 3 until it is more than 100? Nobody knows beforehand how many steps that takes. Here a
function calls itself:

```swarm
fn doublings(size: Int, times: Int) Int do
  if size > 100 do times else doublings(size * 2, times + 1) end
end

fn main() do
  io.print(doublings(3, 0))      # => 6
end
```

Every call has its own `size` and its own `times`. Instead of changing two variables, we call the function with two new values. You did the same in
the guessing game, with `turn`.

If you have been burnt by this in other languages: a call at the very end of a function takes no room on the stack here. It can go on for a
million turns, or for ever.

There are also `while` and `loop`, with `break` and `continue`. As nothing changes, they are only good for work that asks the outside world again
and again, and you will see them seldom. The [reference](../reference/control-flow.md) has them.

## Summary

This chapter was long, so here it is in short:

- A name stands for one value, for good. What looks like a change is a new name.
- Types are found out inside of a function, and written down at its edge. They never turn into each other by themselves.
- Lists, maps and texts are never changed. Functions of the library give new ones, and `|>` strings them together.
- What may not be there is an `Option`, and you have to look at it.
- `if` and `match` have a value, and a `match` forgets nothing.
- For repeating, there are `lists.map` and its friends first, `for` if something should just be done, and a function that calls itself for the rest.

To practice, try one of these:

- Say what is wrong with a list of cups of coffee, and in which line, instead of leaving lines out.
- Write a function that gives the *n*th number of Fibonacci. Then ask it for the 90th.
- Print the song *Ten green bottles*, with the right words for one and for no bottle.

So far our values were numbers, texts, and lists of them. The next chapter is about [values that you design yourself](data-types.md).

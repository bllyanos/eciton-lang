# Control flow

Control flow is about branching and repetition. The first works as you would expect. The second needs a little getting used to, because variables are
immutable.

## If

```eciton
score = 80
if score >= 75 do
  io.print("passed")      # => passed
end
```

The condition has to be a `Bool`. There are no *truthy* and *falsy* values, such as an empty list, a zero or an empty string. If you want to know whether a list is empty,
ask for that: `lists.is_empty(list)`.

`if` is an expression: it has a value, so it can stand wherever one is needed:

```eciton
score = 80
grade = if score >= 90 do "A" elsif score >= 75 do "B" else "C" end
io.print(grade)      # => B
```

That is why there is no ternary operator, as in `score >= 75 ? "B" : "C"`. It would be the same thing twice.

## Match

When there are more than two branches, `match` is easier to read. It does *pattern matching*: it compares a value with one pattern after the other, and
takes the first branch that matches:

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
  io.print(describe([]))              # => nothing
  io.print(describe([-1]))            # => one below zero
  io.print(describe([1, 2, 3]))       # => 1 and 2 more
end
```

A pattern does two things at the same time. It *tests* whether the value has this structure, and it *destructures* it, which means that it binds its parts
to variables. `[first | rest]` matches any list with at least one element, and then you have the first one and the rest. The `when` behind a pattern is a
*guard*, one more condition for the branch.

A `match` has to be exhaustive: every possible value has to be covered. You have seen what the compiler says otherwise.

`match` and [multi-clause functions](functions.md#multiple-clauses) can do the same. Use clauses if the whole function is about the
choice, and `match` if it is one step among others.

## Loops

`for` iterates over a list, a range, or a map:

```eciton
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

With two variables, the first one is the index. That is all there is to `for`: it is there for its side effects, and it has no value.

## Iterating without a counter

Now you may want to add up some prices, and write this:

```eciton
prices = [4, 7, 5]
sum = 0
for price in prices do
  sum = sum + price # --ignore
end
io.print(sum)      # => 0
```

Zero! Remember that [variables are immutable](values.md#immutability-and-shadowing). In each iteration, `sum = sum + price` makes a *new* variable in the scope of the
loop body. It shadows the outer one, and is gone when the iteration is over. Without the `# --ignore` the compiler would even have reported it as unused. The
`sum` outside is still the 0 that it always was.

So how is it done? Mostly with a higher-order function of the library:

```eciton
prices = [4, 7, 5]
lists.sum(prices)                                          # => 16
prices |> lists.map(price -> price * 2)                    # => [8, 14, 10]
prices |> lists.reduce(100, (left, price) -> left - price) # => 84
```

`lists.reduce` is the most general one, also known as a *fold*. It starts with an initial value, here 100, and calls a function with the accumulator, which
is the result so far, and each element. If nothing else fits, this does.

## Recursion

Not everything is about a list. How often can you double 3 until it is more than 100? The number of steps is not known beforehand. This is a case for *recursion*, a
function that calls itself:

```eciton
fn doublings(size: Int, times: Int) Int do
  if size > 100 do times else doublings(size * 2, times + 1) end
end

fn main() do
  io.print(doublings(3, 0))      # => 6
end
```

Every call has its own `size` and its own `times`. Instead of mutating two variables, we call the function with two new arguments. You did the same in
the [deploy pipeline](deploy-pipeline.md#making-it-run), with its state.

If you have been burnt by a stack overflow in other languages: a *tail call*, a call that is the very last thing in a function, takes no room on the stack
here. It can go on for a million iterations, or for ever.

There are also `while` and `loop`, with `break` and `continue`. As variables are immutable, they are only good for work that polls the outside world again
and again, and you will see them seldom. The [reference](../reference/control-flow.md) has them.

## Summary

This chapter was long, so here it is in short:

- Variables are immutable. What looks like an assignment is a new variable that shadows the old one.
- Types are inferred inside of a function, and written down in its signature. Conversions are explicit.
- Lists, maps and strings are immutable. Functions of the library return new ones, and `|>` connects them to a pipeline.
- A value that may be absent is an `Option`, and you have to handle both cases.
- `if` and `match` are expressions, and a `match` is exhaustive.
- To iterate, use `lists.map` and its friends first, `for` for side effects, and recursion for the rest.

To practice, try one of these:

- Say what is wrong with a list of cups of coffee, and in which line, instead of leaving lines out.
- Write a function that returns the *n*th Fibonacci number. Then ask it for the 90th.
- Print the song *Ten green bottles*, with the right words for one and for no bottle.

So far our values were numbers, strings, and collections of them. The next chapter is about [types that you define yourself](data-types.md).

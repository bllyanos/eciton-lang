# Common programming concepts

This chapter is about things that nearly every language has: variables, types, functions and control flow. None of it is special to Tetramorium,
but some of it works differently from what you may be used to, and those are the places where we stop longer.

- [Variables and values](values.md): numbers and strings, and why values are immutable.
- [The type system](types.md): what types are for, and what is special about them in Tetramorium.
- [Collections](collections.md): lists, maps and tuples.
- [Functions](functions.md): also with several clauses, and as values.
- [Control flow](control-flow.md): conditions, pattern matching, loops and recursion.

You do not need a project for any of this. `terium repl` evaluates what you type, and shows the result. It is the best companion for this
chapter:

```text
$ terium repl
1> prices = [3, 5]
prices: List[Int] = [3, 5]
2> prices |> lists.map(price -> price * 2)
[6, 10] : List[Int]
```

> In the short listings of this chapter there is no `main`. Put them into one, or type them into the repl. What stands behind `# =>` is
> the value of that line.

# Common ideas

This chapter is about things that nearly every language has: values, functions, choosing and repeating. None of it is special to swarm,
but some of it works differently from what you may be used to, and those are the places where we stop longer.

- [Names and values](values.md): numbers and texts, and why a name does not change.
- [What types are](types.md): what they are for, and what is special about them in swarm.
- [Lists, maps and tuples](collections.md): many values at once.
- [Functions](functions.md): also with a version for each case.
- [Control flow](control-flow.md): choosing, and repeating without changing anything.

You do not need a project for any of this. `swarm repl` runs what you type, and shows what comes out. It is the best companion for this
chapter:

```text
$ swarm repl
1> prices = [3, 5]
prices: List[Int] = [3, 5]
2> prices |> lists.map(price -> price * 2)
[6, 10] : List[Int]
```

> In the short listings of this chapter there is no `main`. Put them into one, or type them into the repl. What stands behind `# =>` is
> the value of that line.

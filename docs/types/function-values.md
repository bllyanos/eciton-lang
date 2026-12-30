# Functions and closures

**Representation:** functions are first-class values: they can be bound to a variable, stored in a collection, passed as an argument and returned. `fn(Int, String) Bool` is the type of a function that takes an `Int` and a `String`, and returns a `Bool`.

## Anonymous functions

```eciton
double: fn(Int) Int = n -> n * 2
double(4)                                          # => 8
[1, 2, 3] |> lists.map(n -> n * 2)                 # => [2, 4, 6]
["a", "b"] |> lists.map(strings.upper)             # => ["A", "B"]
```

The parameters of an anonymous function (a *lambda*) have no type annotations. Their types are inferred from the context, or from the annotation of the variable, as for `double`. A named function is passed by its name, without parentheses.

For more than one expression, use a block:

```eciton
is_even: fn(Int) Bool = n -> do
  half = n / 2
  half * 2 == n
end
is_even(8)                                         # => true
```

## Closures

An anonymous function can use the variables of the enclosing scope, and captures them *by value*:

```eciton
fn adder(n: Int) fn(Int) Int, do: x -> x + n

fn main() do
  add_ten = adder(10)
  io.print(add_ten(5))      # => 15
end
```

As values are immutable, the classic pitfall of closures in a loop, where all of them see the *last* value of the loop variable, cannot occur.

## Limitations

- **Functions cannot be compared.** `f == g` does not compile, as the equality of functions is undecidable in general.
- **An anonymous function has only one clause.** For several cases, use `match` in its body, or a named function.
- **They can be sent to an actor on the same node**, together with a copy of their captures. They are not serializable, so they cannot be sent to another node or written to a file.

## Best practices

- **Use lambdas for one-liners, and named functions for the rest.**
- **Take a callback as the last parameter**, as the library does.
- **If a callback only selects one of a few behaviors, use a [sum type](../guide/variants.md).** Unlike a function, it can be inspected, compared and serialized.

[Higher-order functions](../guide/functions.md#higher-order-functions) in the book has more examples.

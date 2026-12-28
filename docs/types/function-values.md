# Functions

**What it is:** code that you can give a name, keep in a list, and hand to others. `fn(Int, String) Bool` is the type of a function that takes an `Int` and a `String`, and gives a `Bool`.

## Writing it

```swarm
double: fn(Int) Int = n -> n * 2
double(4)                                          # => 8
[1, 2, 3] |> lists.map(n -> n * 2)                 # => [2, 4, 6]
["a", "b"] |> lists.map(strings.upper)             # => ["A", "B"]
```

A function without a name says no types. The compiler sees what will arrive, or you write it at the name, as for `double`. A function that has a name already is just handed over, without parentheses.

If it needs more than one line, there is a block:

```swarm
is_even: fn(Int) Bool = n -> do
  half = n / 2
  half * 2 == n
end
is_even(8)                                         # => true
```

## What it takes along

A function without a name can use the names around it. It takes their *values* along, and as those never change, there are no surprises:

```swarm
fn adder(n: Int) fn(Int) Int, do: x -> x + n

fn main() do
  add_ten = adder(10)
  io.print(add_ten(5))      # => 15
end
```

In JavaScript or Python, a function made in a loop can see the *last* value of the counter instead of its own. That cannot happen here.

## What is special

- **Two functions cannot be compared.** `f == g` does not compile, as nobody can say in general whether two functions do the same.
- **They have no versions.** For several cases use `match` inside, or a function with a name.
- **They can be sent to an actor of the same program**, and what they took along is copied with them. They cannot go to another machine, and cannot be written to a file.

## Good habits

- **Short ones without a name, long ones with.** If it does not fit on a line, its name is worth more than the space it saves.
- **Take a function as the last parameter**, as the library does, so that it reads well at the end of a line.
- **If a function is used only to choose between a few cases, use a [`type`](../guide/variants.md).** A type can be looked at, stored, and sent anywhere.

[Functions as values](../guide/functions.md#functions-as-values) in the book has more examples.

# Bool

**Representation:** `true` or `false`, stored in the variable itself, without an allocation.

**Operators:**

```amerta
age = 20
is_open = true
age >= 18 and is_open           # => true
age < 18 or not is_open         # => false
```

The logical operators are the keywords `and`, `or` and `not`. `and` and `or` use short-circuit evaluation: in `a and b`, `b` is not evaluated if `a` is false. So this is safe with an empty list:

```amerta
list: List[Int] = []
not lists.is_empty(list) and list[0] > 3      # => false
```

**No truthiness:** a condition has to be a `Bool`. Zero, an empty string and an empty list are neither truthy nor falsy, and using them as a condition is a type error. Write the comparison, as in `count > 0`:

```amerta
count = 3
if count do      # error: a condition must be Bool, got Int
  io.print("some")
end
```

**Pattern matching:** `if` is enough most of the time. For a combination of two booleans, a `match` on a tuple is clearer:

```amerta
fn price(is_member: Bool, is_child: Bool) Int do
  match (is_member, is_child) do
    (_, true) -> 0
    (true, false) -> 5
    (false, false) -> 8
  end
end

fn main(), do: io.print(price(true, false))      # => 5
```

The `match` is exhaustive, and the compiler checks that.

## Best practices

- **Name it like a predicate**: `is_open`, `has_paid`, `can_edit`.
- **Replace related flags with a sum type.** `is_paid` and `is_sent` allow an order that is sent and not paid. [Making illegal states unrepresentable](../guide/variants.md#making-illegal-states-unrepresentable) shows how.
- **Avoid boolean parameters.** What does `open("a.txt", true)` do? `files.open("a.txt", Adding)` is self-explanatory, and the variant needs just one more line.

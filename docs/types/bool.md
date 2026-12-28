# Bool

**What it is:** `true` or `false`. It is one word, and needs no memory of its own.

**How to use it:**

```swarm
age = 20
is_open = true
age >= 18 and is_open           # => true
age < 18 or not is_open         # => false
```

`and`, `or` and `not` are words here. The right side is only looked at if it still matters: in `a and b`, `b` is not worked out when `a` is false. So this is safe with an empty list:

```swarm
list: List[Int] = []
not lists.is_empty(list) and list[0] > 3      # => false
```

**What is special:** nothing else counts as true or false. A zero, an empty text and an empty list are none. You write what you mean, as in `count > 0`, and the compiler says so if you forget:

```swarm
count = 3
if count do      # error: a condition must be Bool, got Int
  io.print("some")
end
```

**Taking it apart:** `if` is enough most of the time. Two of them at once are nicer in a `match`:

```swarm
fn price(is_member: Bool, is_child: Bool) Int do
  match (is_member, is_child) do
    (_, true) -> 0
    (true, false) -> 5
    (false, false) -> 8
  end
end

fn main(), do: io.print(price(true, false))      # => 5
```

The compiler knows that these are all the cases there are.

## Good habits

- **Give it a name that is a question**: `is_open`, `has_paid`, `can_edit`.
- **Two of them that belong together are often a type.** `is_paid` and `is_sent` allow an order that is sent and not paid. [One of several shapes](../guide/variants.md#an-order-that-cannot-be-wrong) shows the way out.
- **As a parameter, it says nothing to whoever reads the call.** What does `open("a.txt", true)` do? `files.open("a.txt", Adding)` is clear, and the shape needs just one more line.

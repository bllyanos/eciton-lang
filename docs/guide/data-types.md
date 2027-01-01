# Structs and custom types

Numbers and strings will take you far, but your program is not about strings. It is about users, orders, tickets. In this chapter you define types for
these things.

There are two ways to do that, and good programs use both. A *struct* is for what belongs **together**: a user has a name *and* an age. A
*sum type* is for what is **one of several** variants: a payment is cash *or* a card. We start with the first.

## Structs

```eciton
struct User do
  name: String
  age: Int
  role: String = "member"
end

fn main() do
  ada = User(name: "Ada", age: 36)
  io.print(ada.name, ada.role)      # => Ada member
end
```

A struct has a name and fields, and every field has a type. A field can have a default value, as `role` does, and can be left out then. The default can also be a constant or a call, which runs for every value that needs it.

When you construct one, you write the names of the fields. That is more to type than `User("Ada", 36)`. But think of a function that wants a
`from` and a `to`, both strings. If somebody mixes them up, no compiler in the world can tell. With names, everybody can see it.

If you already have a variable with the name of the field, `User(name:, age: 36)` is short for `User(name: name, age: 36)`.

## Updating an immutable struct

Ada has a birthday. Structs are immutable like all values, so we make a new Ada:

```eciton
#| struct User do
#|   name: String
#|   age: Int
#| end
#| fn main() do
#|   ada = User(name: "Ada", age: 36)
older = ada with (age: 37)
io.print(older)            # => User { name: "Ada", age: 37 }
io.print(ada.age)          # => 36
#| end
```

`with` copies all fields from the old one, except for those that you name. You can compare structs as well. This is *structural equality*: two values are
equal if all of their fields are.

## Associated functions

A struct has only data. If you come from a language with classes, you may ask where the methods go. They are plain functions that take the
struct as their first parameter, and so they work with `|>`:

```eciton rectangles.etn "A struct, and functions for it"
struct Rectangle do
  width: Int
  height: Int
end

fn area(r: Rectangle) Int, do: r.width * r.height

fn turn(r: Rectangle) Rectangle, do: Rectangle(width: r.height, height: r.width)

fn fits_into(small: Rectangle, large: Rectangle) Bool do
  small.width <= large.width and small.height <= large.height
end

fn main() do
  poster = Rectangle(width: 50, height: 70)
  frame = Rectangle(width: 80, height: 60)
  io.print(area(poster))                          # => 3500
  io.print(poster |> fits_into(frame))            # => false
  io.print(poster |> turn |> fits_into(frame))    # => true
end
```

In a real program a struct and its functions often have a module of their own, and then a call reads like `rectangles.area(poster)`.

Structs are for things that always have the same fields. But is an order that has been sent the same as one that nobody has paid yet? For those there
are [sum types](variants.md).

# Data of your own

Numbers and texts will take you far, but your program is not about texts. It is about users, orders, tickets. In this chapter you give these
things a type.

There are two ways to do that, and good programs use both. A *struct* is for what belongs **together**: a user has a name *and* an age. A
*type with shapes* is for what is **one of several**: a payment is cash *or* a card. We start with the first.

## Structs

```swarm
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

A struct has a name and fields, and every field has a type. A field can have a value to start with, as `role` does, and can be left out then.

When you make one, you write the names of the fields. That is more to type than `User("Ada", 36)`. But think of a function that wants a
`from` and a `to`, both texts. If somebody mixes them up, no compiler in the world can tell. With names, everybody can see it.

If you already have a name that is called like the field, `User(name:, age: 36)` is short for `User(name: name, age: 36)`.

## Changing one, which you cannot

Ada has a birthday. As always, nothing changes, so we make a new Ada:

```swarm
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

`with` takes everything from the old one, but for what you name. You can compare them as well: two values are equal if all of their fields are.

## Functions that belong to it

A struct has only data. If you come from a language with classes, you may ask where the methods go. They are plain functions that take the
struct first, and so they work with `|>`:

```swarm rectangles.swr "A struct, and functions for it"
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

In a real program a struct and its functions often have a file together, and then they read like `rectangles.area(poster)`.

Structs are for things that always have the same parts. But is an order that has been sent the same as one that nobody has paid yet? For those there
is [the other kind of type](variants.md).

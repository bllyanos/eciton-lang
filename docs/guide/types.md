# The type system

The word *type* has come up on every page so far. It is worth stopping for a moment to say what one is, because the type system of Tetramorium has a
character of its own, and most compiler errors are about types.

## What a type is

A type is a set of values, together with the operations on them. It answers two questions: *what can it be?* And *what can I do with it?*

A `Bool` can be `true` or `false`, and it can be the condition of an `if`. A `U8` can be one of 256 integers, and you can do arithmetic with it. A
`String` can be any text at all, and you can slice it, but not divide it by two.

So when a function says that it takes a `U8`, it says two things. To the caller: *only pass me one of these.* And to its author: *you can
rely on that.* Neither has to check at runtime.

The best types say as much as possible. Think of the state of a traffic light. As a `String`, it can be `"red"`, but also `"rde"` or a novel. With `type Light = Red
| Yellow | Green` there are three values, and an invalid one cannot be written down.

## Static typing

Tetramorium is **statically** typed: every type is known and checked at compile time. A type error is a message on your screen, and not a crash next week. Python,
JavaScript and Elixir are dynamically typed: they mostly find out at runtime.

That includes code that your tests never reach, and [the messages between actors](actors.md#typed-messages).

## Strong typing

It is also **strongly** typed: a value of one type is never silently treated as another. A string does not become a number, a number is not *truthy*, and there is no
`null` that belongs to every type:

```terium
count = 3
if count do      # error: a condition must be Bool, got Int
  io.print("some")
end
```

You have to write `count > 0`. There is no dynamic type either, one that turns the type checker off, as `any` does in TypeScript.

[Type conversions](values.md#type-conversion) are explicit function calls, so you can see them in the code. There is one exception, `1 + 0.5`.

## Type inference

If everything has a type, why do we write so few? Because the compiler *infers* them. `price = 4` can only be an `Int`, and `lists.map(prices, p -> p * 2)` returns a list
of the return type of the function. There is no guessing in it. If a type is ambiguous, or does not match, you get an error:

```terium
fn pick(is_new: Bool) Int do
  price = if is_new do 4 else "free" end      # error: this value is Int or String
  price
end
```

You do annotate types in signatures and definitions: for parameters, return types, fields and messages. Those are the interfaces that other code relies on.

## Nominal typing

Here are two structs with the same fields:

```terium
struct Meter do
  value: Float
end

struct Mile do
  value: Float
end

fn walk(far: Meter) String, do: "walked #{far.value} m"

fn main() do
  io.print(walk(Mile(value: 1.0)))      # error: `far` in `walk` expects Meter, got Mile
end
```

They have the same structure, but they are two types, because they have two names. This is called *nominal typing*, and it is on purpose. A meter is not a mile, even if both
are a number. TypeScript has *structural typing* instead: there, types with the same fields are compatible.

The exception is a [protocol](protocols-and-traits.md#protocols). Protocols are structural: they ask only which messages an actor accepts, and not what it is called.

## Kinds of types

These are the kinds of types in Tetramorium, and each has its place in this book:

| Kind | It is for | Example |
| --- | --- | --- |
| Primitive types | numbers, strings, booleans | `Int`, `String`, `Bool` |
| Generic types | collections and optional values | `List[Int]`, `Map[String, Int]`, `Option[Int]` |
| [struct](data-types.md), a product type | fields that belong together | a user has a name *and* an age |
| [type](variants.md), a sum type | one of several variants | a payment is cash *or* a card |
| [newtype](generics.md#alias-or-newtype) | a distinct type with the same representation | `TicketId` and `Level` are both an `Int` |
| [alias](generics.md#alias-or-newtype) | another name for the same type | `alias Stock = Map[String, Int]` |
| [Function types](functions.md#higher-order-functions) | functions as values | `fn(Int) Int` |
| [Address](actors.md) | a typed reference to an actor | `Address[Counter]` |

Each built-in type has [a page of its own](../types/index.md): its memory layout, destructuring, performance and best practices.

## Runtime cost

There is none. Type checking is done at compile time, and a `newtype` around a number *is* just that number at runtime.

What types cost is a little time while you write. You have to decide what something is before you use it. The more a program grows, and the more people work on it, the
more of that time comes back. When you change a type, the compiler shows you every place that has to change with it.

Now you know what types are for. Next are the [collections](collections.md), which hold many values.

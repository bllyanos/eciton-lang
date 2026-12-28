# What types are

The word *type* has come up on every page so far. It is worth stopping for a moment to say what one is, because types in swarm have a
character of their own, and most of the messages of the compiler are about them.

## A set of values, and what can be done with them

A type answers two questions about a value: *what can it be?* And *what can I do with it?*

A `Bool` can be `true` or `false`, and it can stand in an `if`. A `U8` can be one of 256 numbers, and you can calculate with it. A `String` can be
any text at all, and you can cut it, but not divide it by two.

So when a function says that it takes a `U8`, it says two things. To whoever calls it: *only bring me one of these.* And to whoever writes it: *you can
rely on that.* Neither has to check.

The best types say as much as possible. Think of the state of a traffic light. As a `String`, it can be `"red"`, but also `"rde"` or a novel. With `type Light = Red
| Yellow | Green` there are three, and nothing else can be written down.

## Known before it runs

swarm is **statically** typed: every type is known before the program runs. A mistake is a message on your screen, and not a crash next week. Python,
JavaScript and Elixir mostly find out while the program runs.

That includes the lines that are never reached in your tests, and [the messages between servers](servers.md#only-messages-that-it-knows).

## Never something else by itself

It is also **strongly** typed: a value of one type never silently passes for another. A text does not become a number, a number is not *true*, and there is no `null`
that fits everywhere:

```swarm
count = 3
if count do      # error: a condition must be Bool, got Int
  io.print("some")
end
```

You have to write `count > 0`. There is no type for *anything* either, one that turns the checks off, as `any` does in TypeScript.

Whenever a value has to change its type, [a function does it](values.md#from-one-type-to-another), and you can see it in the code. There is one exception, `1 + 0.5`.

## Found out, but not guessed

If everything has a type, why do we write so few? Because the compiler works them out. `price = 4` can only be an `Int`, and `lists.map(prices, p -> p * 2)` gives a list
of whatever comes out of the function. It is called *inference*, and there is no guessing in it. If something is not clear, or does not fit, you are told:

```swarm
fn pick(is_new: Bool) Int do
  price = if is_new do 4 else "free" end      # error: this value is Int or String
  price
end
```

You do write types at the edges: for parameters, for what a function gives back, for fields and for messages. Those are the places that others see.

## The name counts

Here are two structs with the same thing in them:

```swarm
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

They look alike, but they are two types, because you gave them two names. That is on purpose. A meter is not a mile, even if both are a number. If you know
TypeScript, that is different there: things with the same fields fit.

The exception is a [protocol](protocols-and-traits.md#protocols). It asks only which messages a server accepts, and not what it is called.

## Which kinds there are

All types are made in one of these ways, and each has its place in this book:

| Kind | It is for | Example |
| --- | --- | --- |
| Those of the language | numbers, texts, yes and no | `Int`, `String`, `Bool` |
| Those that hold others | many values, or maybe none | `List[Int]`, `Map[String, Int]`, `Option[Int]` |
| [struct](data-types.md) | what belongs together | a user has a name *and* an age |
| [type](variants.md) | one of several shapes | a payment is cash *or* a card |
| [newtype](generics.md#another-name-or-a-type-of-its-own) | the same inside, but not to be mixed up | `TicketId` and `Level` are both an `Int` |
| [alias](generics.md#another-name-or-a-type-of-its-own) | a shorter word for the same type | `alias Stock = Map[String, Int]` |
| functions | something that can be called | `fn(Int) Int` |
| [Address](servers.md) | the way to a server | `Address[Counter]` |

Each of those that come with the language has [a page of its own](../types/index.md): what it looks like in memory, how to take it apart, what is cheap and what is not, and what are good habits.

## What it costs

Nothing, while the program runs. The checks are done by then, and a `newtype` around a number *is* just that number.

What it costs is a little time while you write. You have to decide what something is before you use it. The more a program grows, and the more people work on it, the
more of that time comes back. When you change a type, the compiler shows you every place that has to change with it.

Now you know what types are for. Next are those that [hold many values](collections.md).

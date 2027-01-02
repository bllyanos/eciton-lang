# Designing a chat

This page has little code. It is about what comes before: how to get from a few sentences to a handful of actors. The
result is a program that you can [read as a whole](../examples/chat.md).

## What it should do

> People go into a room, and see what the others write there, at once. Who comes in later sees what was said last. It has to
> survive a restart. There will be many rooms, and most of them are quiet.

## Finding the nouns, and then doubting them

A usual way is to underline the nouns: *people*, *rooms*, *messages*. Three classes, in many languages. Here the question is
another one:

| Noun | Does it change? | Does something happen while others wait? | So it is |
| --- | --- | --- | --- |
| A message | no. What is said is said | no | a struct |
| A room | yes, people come and go | yes, somebody writes while others read | an actor |
| A person | hardly | their connection does | see below |

A message is an immutable value, and that settles it. A *room* has state that changes while others use it, the clear case for an
actor. The person is the interesting one.

## One actor for all rooms?

The first sketch often looks like this: a `Chat` that has a map of all rooms.

```eciton
actor Chat do
  state rooms: Map[String, List[String]] = {}

  on Say(room: String, text: String) do
    next with (rooms: maps.update(rooms, room, [text], said -> said + [text]))
  end

  on Said(room: String) List[String] do
    options.unwrap_or(maps.get(rooms, room), [])
  end
end

fn main() do
  chat = spawn Chat()
  cast Say("cats", "meow") on chat
  cast Say("dogs", "woof") on chat
  io.print(call Said("cats") on chat)      # => ["meow"]
end
```

It works. Now try two questions from [the list](from-idea-to-design.md#on-one-page):

- *While it is busy, who has to wait?* Everybody. A big quarrel among the dogs holds up the cats.
- *If it crashes, who loses something?* Everybody again.

The cats and the dogs have nothing to do with each other. **Independent state should not share an actor**, or it shares the
queue and the crashes too.

## One actor for each room

Then the map with the rooms goes away, and it does not go into another actor. It is what a `registry` is:

```eciton
registry rooms: Room

actor Room(name: String) do
  state said: List[String] = []

  on Say(text: String), do: next with (said: said + [text])
  on Said List[String], do: said
  on Name String, do: name
end

fn room(name: String) Address[Room] do
  spawn Room(name) as rooms(name) unless taken
end

fn main() do
  cast Say("meow") on room("cats")
  cast Say("woof") on room("dogs")
  io.print(call Said on room("cats"))      # => ["meow"]
end
```

`unless taken` solves a small race condition on the way. Checking the name and registering it is one atomic step. If two people
open the same room in the same moment, one `spawn` creates it, and both get the same address.

The code got shorter, by the way. A `Room` does not have to say *which* room it means all the time. That is mostly a good sign.

## And a person?

Is there an actor `Person`? Let us ask what it would look after. The name? That does not change. The connection? That
exists already: every WebSocket has an actor of its own, because somebody has to hear what comes in.

So it is not the *person* who is an actor but the *visit*. Somebody with two open tabs is there twice, and if one tab
closes, exactly one visit ends. A `Person` would have to count tabs, and one day it would count wrong.

> Look for what has a beginning and an end of its own. That makes a better actor than what has a name.

## Who tells whom?

A visitor writes "hello". The visit sends it to the room, and then there are two ways:

1. **The room knows all visits**, and sends it to each one.
2. **The room publishes to a topic**, and each visit subscribes.

For [the ticket shop](watching.md) we took the second one, publish/subscribe, as the hall should not care who listens. Here it
is less clear, as the room *does* care: people want to see who is there.

So the room keeps a list of its visits, and monitors each of them. When a tab is closed, the room gets a `Down`, and the others
read that Ada has left. This costs a few lines, and it buys an answer to "who is here?" that is always right. The example does
it this way.

Neither is wrong. What matters is to notice that there was a choice, and what decided it.

## What survives a restart?

As in [the night it crashed](the-crash.md): go through the state, and ask what you would miss.

- *What was said*: yes. It goes into SQLite.
- *Who is here*: no! After a restart nobody is here, all connections are gone. A saved list would be full of ghosts.

That second one is easily overlooked. Some state is *transient*: it is only true as long as the program runs, and persisting it
makes it wrong.

## Quiet rooms

"There will be many rooms, and most of them are quiet." An idle actor needs a few kilobytes, so ten thousand quiet rooms take
as much memory as a photo. For most programs the work ends here.

If it does not for yours, a room can end when its last visitor leaves. All that is worth keeping is in the database, and `unless
taken` starts a new one for the next visitor.

There is one catch. Somebody can come in at the very moment when the room ends, and their `call` fails. So whoever enters has to
[try again](../guide/registries.md#actors-that-stop-by-themselves). It happens rarely, which makes it worse: no test finds it, and a busy evening does.

## The picture

```text
Browser ── WebSocket ── visit ──┐
Browser ── WebSocket ── visit ──┼── Room "cats" ──┐
                                │                 ├── SQLite
Browser ── WebSocket ── visit ──┴── Room "dogs" ──┘
```

And the check: *if this part gets slow, or crashes, who notices?*

| Part | Who notices |
| --- | --- |
| A visit | one tab |
| A room | the people in there, for a moment |
| The database | everybody who writes. It is the one thing that all share |

The last line shows where to look first if it ever gets slow. It is good to know that before.

## What to take along

- **Independent state should not share an actor.** The cats do not wait for the dogs.
- **Look for what has a beginning and an end of its own**, like a visit, and not for what has a name.
- **Some state is only true while the program runs.** Do not save it.

Next is a program where the first of these leads to the opposite: everything depends on everything. [Designing a game](designing-a-game.md)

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
| A room | yes, people come and go | yes, somebody writes while others read | a server |
| A person | hardly | their connection does | see below |

A message is an immutable value, and that settles it. A *room* has state that changes while others use it, the clear case for a
server. The person is the interesting one.

## One server for all rooms?

The first sketch often looks like this: a `Chat` that has a map of all rooms.

```swarm
server Chat do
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

It works. Now try the two questions of [the last page](need-a-server.md#a-short-test):

- *While it is busy, who has to wait?* Everybody. A big quarrel among the dogs holds up the cats.
- *If it crashes, who loses something?* Everybody again.

The cats and the dogs have nothing to do with each other. **Independent state should not share a server**, or it shares the
queue and the crashes too.

## One server for each room

Then the map with the rooms goes away, and it does not go into another server. It is what a `registry` is:

```swarm
registry rooms: Room

server Room(name: String) do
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

Is there a server `Person`? Let us ask what it would look after. The name? That does not change. The connection? That
exists already: every WebSocket has a server of its own, because somebody has to hear what comes in.

So it is not the *person* who is a server but the *visit*. Somebody with two open tabs is there twice, and if one tab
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

"There will be many rooms, and most of them are quiet." An idle server needs a few kilobytes, so ten thousand quiet rooms take
as much memory as a photo. For most programs the work ends here.

If it does not for yours, a room can end when its last visitor leaves. All that is worth keeping is in the database, and `unless
taken` starts a new one for the next visitor. Nobody outside notices, as they only ever knew the name.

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

## The steps, for your own program

1. Write down what it should do, in sentences and not in classes.
2. For each noun: does it change? If not, it is a struct.
3. For what changes: who should not have to wait for whom? There you cut.
4. For each server: what would you miss after a crash? Only that is persisted.
5. Draw the arrows. Those of `call` must not make a cycle, or there can be a deadlock.
6. For each part: who notices if it is slow?

Next is a program where these steps were taken, and where some things still went wrong. [A dashboard that never
waits](dashboard.md)

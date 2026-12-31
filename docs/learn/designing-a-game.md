# Designing a game

In [the chat](designing-a-chat.md), one actor for all was the mistake. Here it is the answer. This page is about how one finds
out which of the two it is.

## What it should do

> Everybody is an ant in one forest. Ants walk around, carry leaves home, and bite beetles. Everybody sees everybody else move. The
> beetles move by themselves. Who comes back later still has their level.

And what the sentences leave out: a few dozen players, in browsers. It is fine if somebody sees a step a tenth of a second late. It is
not fine if two ants carry away the same leaf, or stand on the same place.

## One actor for each ant?

Everything here moves by itself, at the same time as the others. If there is any program that is made for actors, it is this one. So
the first sketch has an actor for each ant, and before it moves, it asks whether the place is free:

```eciton
actor Ant(start: Int) do
  state at: Int = start

  on Where Int, do: at

  on Step(others: List[Address[Ant]]) do
    if not lists.any(others, other -> call Where on other == at + 1) do
      next with (at: at + 1)
    end
  end
end
#| fn main() do
#|   ant = spawn Ant(1)
#|   cast Step([spawn Ant(2)]) on ant
#|   io.print(call Where on ant)
#| end
```

There are three problems with it:

- **The answer is old.** When it arrives, the other ant may have moved. Both can step onto the same place.
- **They ask each other.** Two ants that do this in the same moment wait for each other, and that is a
  [deadlock](need-an-actor.md#two-actors-that-ask-each-other).
- **Nobody knows what the forest looks like.** To draw it, somebody has to ask everybody, and by the last answer the first one is
  out of date. The picture shows a moment that never was.

One can repair each of them. There could be an actor for each place, which knows who stands there. Then an ant leaves one place and
enters the next, and between those two messages it is nowhere, or in both.

## What has to be true together?

This is where the third question of [the list](from-idea-to-design.md#3-what-has-to-be-true-together) helps. Draw the circles:

- an ant and the place where it stands,
- a leaf and the ant that takes it,
- a beetle, its health, and all the ants that bite it.

An ant is in all three, and the next ant too. The circles overlap until there is only one left, around the whole forest.

In the chat, the cats and the dogs had nothing to do with each other. Here everything has to do with everything near it, and that is
what makes it a game.

> What moves by itself in the story does not need to run by itself in the program.

## The forest as a value

So the forest is one value, and a step is a function: from the forest as it is to the forest a moment later. It needs no actor at
all.

```eciton
struct Ant do
  name: String
  at: Int
  # Where the player wants to go.
  push: Int = 0
  load: Int = 0
end

struct Forest do
  ants: List[Ant]
  leaves: List[Int]
end

fn step(forest: Forest) Forest, do: lists.reduce(forest.ants, forest with (ants: []), move)

fn move(forest: Forest, ant: Ant) Forest do
  ant = ant with (at: ant.at + ant.push, push: 0)
  if lists.contains(forest.leaves, ant.at) do
    leaves = lists.filter(forest.leaves, leaf -> leaf != ant.at)
    forest with (ants: lists.append(forest.ants, ant with (load: ant.load + 1)), leaves:)
  else
    forest with (ants: lists.append(forest.ants, ant))
  end
end

fn main() do
  # Both want the leaf in the middle.
  forest = Forest(ants: [Ant(name: "ana", at: 1, push: 1), Ant(name: "bob", at: 3, push: -1)], leaves: [2])
  new = step(forest)
  io.print(lists.map(new.ants, ant -> ant.load), new.leaves)      # => [1, 0] []
end
```

The race condition is gone, and nobody had to solve it: Ana is first, and then the leaf is not there any more. It is not fair to Bob, but
it is always *right*.

This has a second advantage, and in daily work it is the bigger one. The rules of the game are plain functions. A test builds a forest,
makes a hundred steps, and looks at the result. It needs no players, and no time passes.

## One actor, and a clock

Somebody has to keep the forest, take what the players want, and make a step again and again. *That* is an actor, and it is small, as
it knows no rules:

```eciton
#| struct World do
#|   steps: Int = 0
#|   pushes: Map[String, Int] = {}
#| end
#| fn step(world: World) World, do: World(steps: world.steps + 1)
#| fn push(world: World, name: String, by: Int) World, do: world with (pushes: maps.put(world.pushes, name, by))
FOREST: Topic[World] = topics.topic("forest")

actor Forest do
  state world: World = World()

  on Start, do: cast Step on self

  on Push(name: String, by: Int), do: next with (world: push(world, name, by))

  on Step do
    cast Step on self after 130
    new = step(world)
    topics.publish(FOREST, new)
    next with (world: new)
  end
end
#| fn main() do
#|   forest = spawn Forest()
#|   cast Push("ana", 1) on forest
#| end
```

- **A key does not move an ant.** `Push` only notes what the player wants, and the next step does it. So nobody gets faster by pressing
  faster, or with a program that sends a thousand keys a second.
- **The next `Step` is ordered by the last one.** If a step takes too long, the game gets slower, but steps never pile up in the
  mailbox.
- **When nobody plays, it can stop.** The first player who comes in sends a `Step` again. An empty forest then costs nothing.

## While it is busy, everybody has to wait

That is the sentence that was a warning in the chat. Here it is true, and it is what we want: nobody may move while a step is
computed. But it has a price: **there are 130 ms for everything that this actor does.** So the question changes. It is no longer
*how do I cut it*, but *what can I keep away from it?*

- **Finding a way.** Somebody clicks on a far place, and the way there leads around the water. That is a search through half the
  map. The actor of the *player* does it, with the forest that it saw last, and sends the finished way. If something stands there by
  then, the ant stops. Nothing breaks.
- **Drawing.** The forest publishes one value to a [topic](../guide/tasks.md#topics), and does not know who looks. Each player has an
  actor of its own that turns it into a page.
- **Slow connections.** They only hold up the actor of that one player. It keeps the newest forest and forgets the others, as nobody
  wants to see where the ants were three seconds ago.

So there are many actors after all. They were cut at another place than in the first sketch: not between the ants, but between
the forest and those who look at it.

## What survives a restart?

- *Level and points of an ant, and the leaves in the nest*: yes, players would miss them.
- *Where everybody stands, and the beetles*: no. After a restart there is a new forest, and nobody minds.

The first version saves every half minute, and when somebody leaves. So a crash can cost half a minute of points. In a shop that
would be a scandal, and in a game with ants it is fine. This is a decision, so write it down.

It is also the weak place of this design. The forest waits for the database itself, and if the disk is slow, all ants stand still. For
a few rows in SQLite nobody notices. If somebody ever does, an actor between the two takes the rows and writes them, and the
forest goes on.

## A bug that was found later

The game has a line with news: "Ana came out of the nest." When a few people came at once, everybody read that several times.

The news were a part of the forest. A step began with an empty list, so each of them was published once. But the forest was also
published when somebody came in or left, in between, and then the news of the last step went out again.

It was not a typing mistake, but two different things in one value:

- **State** is what is true now: *Ana stands here.* It can be sent twice, or a copy can be left out, and nothing is wrong.
- **An event** is what happened: *Ana came in.* If it is sent twice, it happened twice.

Whoever keeps only the newest forest gets the state right, and still can miss an event. So ask for every message: *what if it comes twice,
and what if it does not come?* If the two are in one value, as they are here, whoever publishes has to take the old events out first.

## The picture

```text
Browser ── player ── Push, Walk ──┐
Browser ── player ── Push, Walk ──┼── Forest ── SQLite
Browser ── player ── Push, Walk ──┘     │
              ▲                         │
              └──── topic "forest" ─────┘   every 130 ms
```

| Part | Who notices if it is slow or crashes |
| --- | --- |
| A player | one browser |
| The forest | everybody |
| The database | everybody, twice a minute |

## When it gets too big

With thousands of ants, a step does not fit into 130 ms any more. Then look at the circles again. An ant in the north has nothing
to do with one in the south, so the *map* can be cut: one actor for each region, and a rule for what happens at the border.

That border is hard. An ant that crosses it leaves one actor and enters another, and all the problems of the first sketch are back,
though only there. So do not begin with it. The rules are functions from one value to the next, and they do not care whether that
value is the whole forest or a quarter of it.

## What to take along

- **Look at what has to be true together**, and not at what moves. That decides how many actors there are.
- **One actor for all can be right.** Then keep everything away from it that somebody else can do.
- **Put the rules into plain functions**, and let the actor only keep the state and the time.
- **State can be sent twice, and events cannot.**

Next is a program where a good plan met the real world. [A dashboard that never waits](dashboard.md)

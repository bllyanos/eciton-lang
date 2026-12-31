# From an idea to a design

You have a few sentences that say what a program should do, and an empty file. This page is about the way between the two. It is
the same way for every program, and the case studies after it go it step by step.

The order matters. **Actors come late**, only at the fourth question. Who begins with them has decided already, before
knowing what about.

## 1. What should it do?

Write it down in sentences, as you would tell a friend. No classes, no tables, no names of modules.

> People book a table in a restaurant. Nobody gets a table that somebody else has. Who books gets an email.

Then add what the sentences leave out: how many, how often, and what may never happen. *One restaurant or a thousand? Is it bad
if the email comes a minute late? Is it bad if two people get the same table?* The answers differ a lot in what they cost, and most
of a design follows from the last kind.

## 2. What changes?

Go through the nouns. What never changes is a value, so it is a struct, and many can read it at the same time. A booking that was
made is a value. Which tables are free is not.

What is left is mostly short. It is the *state* of the program, and the rest of the design is about it.

## 3. What has to be true together?

*This table is free* and *now it is mine* belong together: if anything can happen in between, two people get the table. Look for all
such pairs, and draw a circle around each one. **A circle must not be cut**, so everything in it goes to one place: one
actor, or one transaction of the database.

This question goes before the next one, as a program that is fast and wrong helps nobody.

## 4. Who should not wait for whom?

Now cut, as often as you like, but only between the circles. Two evenings have nothing to do with each other, so they can be
two actors. The email can take ten seconds, and nobody should wait for that, so it gets one of its own.

For every actor, finish the sentence of [the last page](need-an-actor.md#a-short-test):

> *This one looks after* ____ *, and while it is busy,* ____ *has to wait.*

If the second gap says "everybody", that is a reason to look again. It is not always a mistake, as
[the game](designing-a-game.md) shows.

## 5. What would you miss after a crash?

Go through the state once more. For each part, there are three answers:

- **I would miss it**, like the bookings. It goes into a database, *before* you tell anybody that it is done.
- **It can be found out again**, like how many tables are free. Compute it at the start.
- **It would be wrong**, like who is looking at the page right now. Let it go.

And for what is done outside of the program, like an email: *is it worse if it happens twice, or not at all?* Both can happen, and
you have to choose.

## 6. What if it is slow?

Draw the parts and the arrows between them. Those of a `call` must not make a circle, or there can be a
[deadlock](need-an-actor.md#two-actors-that-ask-each-other). Then point at each part: *it takes a minute now, or it is gone. Who
notices?* Where everybody does, you have found what to look at first when there is trouble.

## On one page

| Question | What you get |
| --- | --- |
| What should it do, how much of it, and what may never happen? | a few sentences |
| What changes? | the state, and the structs |
| What has to be true together? | what must stay in one place |
| Who should not wait for whom? | the actors |
| What would you miss after a crash? | what is persisted |
| What if it is slow? | a picture, and its weak place |

Expect to go back. In every case study here, a later question has thrown out an earlier answer. That is not a detour. It is much
cheaper on paper.

Here is the first one. [Designing a chat](designing-a-chat.md)

# Learn by building

The [guide](../guide/index.md) explains one thing after the other. These pages do it the other way round: they
begin with a problem, get it wrong first, and look at what happens. What the language has for it comes when it is needed.

## The ticket shop

On Friday at ten, the Blue Room sells tickets for a concert. It is a small hall, and a well-known band. At one second past
ten there will be more people than seats, all of them clicking on the same ones.

Over six chapters we write the shop for that. At the end it does this:

```sh
$ curl -X POST localhost:8080/seats/A1/hold -d ada
{"seat":"A1","number":1}
$ curl -X POST localhost:8080/seats/A1/hold -d bob
A1 is taken
```

| Chapter | What goes wrong first | What helps |
| --- | --- | --- |
| [Two people, one seat](one-seat.md) | a seat is sold twice | a server, and one message instead of two |
| [Ten minutes to pay](ten-minutes.md) | an old timer takes the seat from somebody else | variants, timers, numbers |
| [The bank is slow](slow-bank.md) | one buyer holds up the whole hall | where work belongs, `monitor` |
| [The night it crashed](the-crash.md) | sold seats are free again | a supervisor, and SQLite |
| [Opening the doors](opening.md) | nobody can reach it | routes as patterns, tests without a network |
| [Everybody watches](watching.md) | people click on seats that are long gone | topics and WebSockets |

It helps to know [values](../guide/values.md) and [functions](../guide/functions.md) a little. No chapter needs more than
that, and each one is a program that runs, so you can save it and break it yourself.

## Thinking in actors

Then there are pages about the question that comes after the syntax: which actors should there be at all?

- [Do you need a server?](need-a-server.md) Five programs that work, and still are a bad idea.
- [Designing a chat](designing-a-chat.md) From a few sentences on paper to actors, step by step, with the ways not taken.
- [A dashboard that never waits](dashboard.md) How a real program was built, and the mistakes that were found in it.

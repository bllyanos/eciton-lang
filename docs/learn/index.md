# Project: a ticket shop

You know enough now to build something real. This chapter is one long project, like the deploy pipeline, only that this time there are people, money, and a bank that does not answer.

On Friday at ten, the Blue Room sells tickets for a concert. It is a small hall, and a well-known band. At one second past ten there will be more people than seats, all of them clicking on the
same ones.

We write the shop for that. At the end it does this:

```sh
$ curl -X POST localhost:8080/seats/A1/hold -d ada
{"seat":"A1","number":1}
$ curl -X POST localhost:8080/seats/A1/hold -d bob
A1 is taken
```

## How we go about it

We do not start with the right solution. Each part begins with one that looks fine, and then we watch it go wrong. That is on purpose: you understand a lock on a door much better after somebody has walked in.

| Part | What goes wrong first | What helps |
| --- | --- | --- |
| [Two people, one seat](one-seat.md) | a race condition: a seat is sold twice | an actor, and one atomic message instead of two |
| [Ten minutes to pay](ten-minutes.md) | a stale timer takes the seat from somebody else | variants, timers, unique numbers |
| [The bank is slow](slow-bank.md) | one buyer blocks the whole hall | moving blocking work out of the actor, `monitor` |
| [The night it crashed](the-crash.md) | a restart loses the state, and sold seats are free again | a supervisor, and persistence in SQLite |
| [Opening the doors](opening.md) | nobody can reach it | routing with pattern matching, tests without a network |
| [Everybody watches](watching.md) | people see stale data, and click on seats that are long gone | publish/subscribe with topics, and WebSockets |

The last three use things that have their own chapters only later: [databases](../guide/storage.md) and [the web](../guide/web.md). You will learn just as much of them here as the shop needs.

Every part is a program that runs. Save it as a file, start it, and then break it yourself.

It is Friday, one minute to ten. [Let them in](one-seat.md).

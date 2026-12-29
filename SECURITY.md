# Security

Tetramorium is an experiment, and nobody has audited it. Think twice before you put something important on the open internet with it,
and read [Exposing it to the internet](docs/guide/production.md#exposing-it-to-the-internet) first.

## Reporting a vulnerability

Please do not open a public issue. Use **Report a vulnerability** on the *Security* tab of this repository on GitHub: only the
maintainer sees that. Say what an attacker can do, and how to reproduce it. It is one person in their spare
time, so an answer can take some days.

## What counts

- Memory that is read or written where it should not be, by any program without `extern` functions of C.
- Input over the network that crashes, blocks or exhausts a server of the library beyond the
  [documented limits](docs/reference/runtime.md#limits): HTTP, WebSockets, TLS, TCP, cluster.
- Errors in `crypto`, `sessions`, or the certificate checks of the client.
- A package that can do something when it is only added or fetched, without being run.

These do not count: a program can do everything that its user can, as there is no sandbox. And whoever has the secret of a cluster
can send any message to any actor in it.

## Versions

Only the newest version gets fixes.

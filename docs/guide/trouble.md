# When something goes wrong

Three things are worth having before the first user comes: a copy of the data that was tried, a way back to the
version before, and somebody who calls when the numbers look bad.

## A copy of the data

### SQLite

`vacuum into` writes the whole database into a new file while the program goes on:

```swarm
fn backup(db: Address[Database], file: String) Result[Int, String] do
  call Run("vacuum into ?", file) on db within 600_000
end
```

- **Do not copy `shop.db` with `cp`** while the program runs. The newest data is in `shop.db-wal` beside it, and the
  copy may be of two moments at once.
- The new file must not be there yet, so put the time into its name. It is only whole once `backup` gave an `Ok`.
- A [job](storage.md) every night can do that, and `http.send` or a tool like `restic` brings the file to another
  machine. On the same disk it only helps against mistakes of your own.

To bring it back, with the program stopped:

```sh
rm -f shop.db-wal shop.db-shm
cp shop-2026-12-27.db shop.db
```

**The first line matters.** After a crash or `kill -9` these two files are still there. SQLite would put what is in
them over the old copy, and the result is a mix of both, without any error.

### PostgreSQL

```sh
pg_dump -Fc shop > shop.dump
createdb shop_again && pg_restore --exit-on-error -d shop_again shop.dump
```

It writes one moment, while everybody goes on. For less than a day of lost data there is archiving of the WAL,
which those who host PostgreSQL mostly do already.

### Try it

A copy that nobody ever brought back is a hope. Once a month, on another machine: bring the newest one back, start
the program with it, and look whether yesterday's data is there. `pragma integrity_check` says `ok` for a file that
is whole, and says nothing about whether it is the right one.

## Back to the version before

Keep the programs and not only the newest one. With Docker, each version has a tag of its own:

```sh
docker build -t shop:42 .
docker stop shop && docker rename shop shop-41
docker run -d --init --name shop -p 8080:8080 -v shop:/data shop:42
```

and back, in seconds:

```sh
docker rm -f shop && docker rename shop-41 shop && docker start shop
```

Without Docker, keep `shop-41` and `shop-42` side by side, and let a link say which one systemd starts.

**The old version has to understand the new data**, or there is no way back:

- Add tables and columns first, with a default or as an `Option`, and let the program use them.
- Take the old ones away one version later, once nobody would go back that far.
- The same goes for messages between the nodes of a [cluster](cluster.md), and for the fields of JSON that others
  read.
- Make a copy of the data right before a version that changes tables.

## Who calls when it looks bad

[The numbers](production.md#numbers) are there already. These are rules for Prometheus, with a program that is
called `shop`:

```yaml
groups:
  - name: shop
    rules:
      - alert: Gone
        expr: up{job="shop"} == 0
        for: 1m
      # More than 1 of 100 answers is an error of the server.
      - alert: Errors
        expr: |
          sum(rate(http_server_request_duration_seconds_count{job="shop", http_response_status_code=~"5.."}[5m]))
            > 0.01 * sum(rate(http_server_request_duration_seconds_count{job="shop"}[5m]))
        for: 5m
      # A supervisor starts them again, but somebody should know why.
      - alert: Crashes
        expr: sum by (actor) (increase(swarm_actor_crashes_total{job="shop", actor!="HttpRequest"}[10m])) > 5
      # About 80 of 100 of what the container has.
      - alert: Memory
        expr: process_memory_usage_bytes{job="shop"} > 800e6
        for: 10m
      # The least of today is a third more than that of yesterday.
      - alert: MemoryGrows
        expr: |
          min_over_time(process_memory_usage_bytes{job="shop"}[6h])
            > 1.3 * min_over_time(process_memory_usage_bytes{job="shop"}[6h] offset 1d)
        for: 1h
      # An actor gets more than it can do.
      - alert: TooSlow
        expr: max by (actor) (swarm_mailbox_longest{job="shop"}) > 1000
        for: 2m
      - alert: Refused
        expr: increase(swarm_connections_refused_total{job="shop"}[5m]) > 0
```

Without Prometheus, something from outside that asks for a page every minute is the least. It should be a page
that needs the database:

```swarm
#| registry databases: Database
fn route(request: Request) Response
fn route(Request(path: ["health"], ..)) do
  found: Result[Option[Int], String] = call First("select 1") on databases("shop")
  if results.is_ok(found) do http.text("ok") else http.status(503) end
end
fn route(_), do: http.status(404)
```

## Where to look

| What you see | Where to look first |
| --- | --- |
| Everything is slow | `swarm top`: a `LONGEST` that grows is the actor that all others wait for |
| One core is busy, the others are not | the same one. [Split it](servers.md), or let others read from a `Table` |
| Answers with 500 | the log. Each crash has the reason and the line of the program, and the trace the way there |
| Memory grows | `swarm top`: `ALIVE` that grows is actors that nobody ends, `LARGEST` one that keeps too much |
| Connections are refused | `ss -tn state established` says from where. Then the [limits](production.md#connections) |
| It ends with code 137 | the system took it, mostly for its memory. `dmesg` or `docker inspect` says so |

`docker kill --signal=TERM` lets it [finish](production.md#when-it-has-to-end). `kill -9` loses what is only in
memory, but no data of a database that was written.

## Before it is open to everybody

- **Only the web server has a port to the outside.** The port of a cluster, `/metrics` and the database belong into a
  private network. Whoever finds the secret of a cluster can do what the program can.
- **Secrets come from the environment** or from files that only the program can read, and `UMask=0077` in systemd
  keeps what it writes away from others. The secret of a cluster is a random one: `openssl rand -base64 32`.
- **A log-in needs a limit** for each name and each visitor. A hash takes a core for some 50 ms by design. swarm only
  makes as many at the same time as there are cores, so others still get their answers, but the log-ins wait.
- **Hash the password also if nobody has that name.** Otherwise the time says who has an account.
- **If a proxy stands before it**, `http.behind_proxy` believes its `x-forwarded-for`. So nobody may reach the
  program without it.

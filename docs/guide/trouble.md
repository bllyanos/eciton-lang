# Backups and troubleshooting

Three things are worth having before the first user comes: a backup that was tested, a way to roll back to the
previous version, and alerts when the metrics look bad.

## Backups

### SQLite

`vacuum into` writes a consistent snapshot of the database into a new file while the program goes on:

```eciton
fn backup(db: Address[Database], file: String) Result[Int, String] do
  call Run("vacuum into ?", file) on db within 600_000
end
```

- **Do not copy `shop.db` with `cp`** while the program runs. The newest data is in the write-ahead log `shop.db-wal`
  beside it, and the copy may be inconsistent.
- The new file must not exist yet, so put the time into its name. It is only complete once `backup` returned an `Ok`.
- A [job](storage.md) every night can do that, and `http.send` or a tool like `restic` copies the file to another
  machine. On the same disk it only helps against mistakes of your own.

To restore it, with the program stopped:

```sh
rm -f shop.db-wal shop.db-shm
cp shop-2026-12-27.db shop.db
```

**The first line matters.** After a crash or `kill -9` these two files are still there. SQLite would replay
them over the backup, and the result is a corrupt mix of both, without any error.

### PostgreSQL

```sh
pg_dump -Fc shop > shop.dump
createdb shop_again && pg_restore --exit-on-error -d shop_again shop.dump
```

It writes a consistent snapshot, while the database stays in use. To lose less than a day of data there is archiving
of the write-ahead log (WAL), which hosting providers for PostgreSQL mostly do already.

### Test the restore

A backup that nobody ever restored is a hope. Once a month, on another machine: restore the newest one, start
the program with it, and check that yesterday's data is there. `pragma integrity_check` says `ok` for a file that
is not corrupt, and says nothing about whether it is the right one.

## Rolling back

Keep the previous versions of the program, and not only the newest one. With Docker, each version has a tag of its own:

```sh
docker build -t shop:42 .
docker stop shop && docker rename shop shop-41
docker run -d --init --name shop -p 8080:8080 -v shop:/data shop:42
```

and back, in seconds:

```sh
docker rm -f shop && docker rename shop-41 shop && docker start shop
```

Without Docker, keep `shop-41` and `shop-42` side by side, and let a symbolic link say which one systemd starts.

**The old version has to be able to read the new data**, or there is no way back:

- Add tables and columns first, with a default or as an `Option`, and let the program use them.
- Remove the old ones one version later, once nobody would roll back that far.
- The same goes for messages between the nodes of a [cluster](cluster.md), and for the fields of JSON that others
  read.
- Make a backup right before a version with a schema migration.

## Alerting

[The metrics](production.md#metrics) are there already. These are alerting rules for Prometheus, with a program that is
called `shop`:

```yaml
groups:
  - name: shop
    rules:
      - alert: Gone
        expr: up{job="shop"} == 0
        for: 1m
      # More than 1 of 100 responses is a server error.
      - alert: Errors
        expr: |
          sum(rate(http_server_request_duration_seconds_count{job="shop", http_response_status_code=~"5.."}[5m]))
            > 0.01 * sum(rate(http_server_request_duration_seconds_count{job="shop"}[5m]))
        for: 5m
      # A supervisor starts them again, but somebody should know why.
      - alert: Crashes
        expr: sum by (actor) (increase(eciton_actor_crashes_total{job="shop", actor!="HttpRequest"}[10m])) > 5
      # About 80 of 100 of what the container has.
      - alert: Memory
        expr: process_memory_usage_bytes{job="shop"} > 800e6
        for: 10m
      # The minimum of today is a third more than that of yesterday.
      - alert: MemoryGrows
        expr: |
          min_over_time(process_memory_usage_bytes{job="shop"}[6h])
            > 1.3 * min_over_time(process_memory_usage_bytes{job="shop"}[6h] offset 1d)
        for: 1h
      # An actor gets more messages than it can process.
      - alert: TooSlow
        expr: max by (actor) (eciton_mailbox_longest{job="shop"}) > 1000
        for: 2m
      - alert: Refused
        expr: increase(eciton_connections_refused_total{job="shop"}[5m]) > 0
```

Without Prometheus, an external service that requests a *health check* every minute is the minimum. It should be a
route that needs the database:

```eciton
#| registry databases: Database
fn route(request: Request) Response
fn route(Request(path: ["health"], ..)) do
  found: Result[Option[Int], String] = call First("select 1") on databases("shop")
  if results.is_ok(found) do http.text("ok") else http.status(503) end
end
fn route(_), do: http.status(404)
```

## Diagnosing problems

| Symptom | Where to look first |
| --- | --- |
| Everything is slow | `eciton top`: a `LONGEST` that grows is an actor that all others wait for, and its name stands below the table |
| One core is busy, the others are not | the same one. [Split it](actors.md), or let others read from a `Table` |
| Responses with 500 | the log. Each crash has the reason, the actor, and [the functions that led there](supervision.md#reading-a-crash). A trace shows what came before |
| Memory grows | `eciton top`: `ALIVE` that grows is actors that nobody ends, `LARGEST` one that keeps too much |
| Connections are refused | `ss -tn state established` says from where. Then the [limits](production.md#connections) |
| It ends with code 137 | the system killed it, mostly because it was out of memory. `dmesg` or `docker inspect` says so |

`docker kill --signal=TERM` causes a [graceful shutdown](production.md#graceful-shutdown). `kill -9` loses what is only
in memory, but no data that was written to a database.

## Launch checklist

- **Only the web server has a public port.** The port of a cluster, `/metrics` and the database belong in a
  private network. An attacker with the secret of a cluster can do what the program can.
- **Secrets come from environment variables** or from files that only the program can read, and `UMask=0077` in systemd
  makes the files that it writes private. The secret of a cluster is a random one: `openssl rand -base64 32`.
- **A log-in needs a [rate limit](web-apps.md#rate-limiting)** for each name and each visitor. A password hash takes a
  core for some 20 ms by design. Eciton only computes as many at the same time as there are cores, so other requests
  still get their responses, but the log-ins wait.
- **Hash the password also if nobody has that name.** Otherwise the response time reveals who has an account (a
  *timing attack*).
- **Behind a reverse proxy**, `http.behind_proxy` trusts its `x-forwarded-for`. So nobody may reach the
  program without the proxy.

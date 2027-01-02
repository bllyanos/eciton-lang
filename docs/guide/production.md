# Running in production

On your own computer, everything works. This chapter is about the other place: a machine that you do not sit at, with people who use it at three in the morning.

You learn how to build a program as a single executable or a Docker image, how it shuts down gracefully, what to log, and how to observe it while it runs. Then come [several machines](cluster.md), and [what to do when it goes
wrong](trouble.md).

## Building an executable

`eciton build examples/users_api` writes `users_api`, a standalone executable of about 7 MB that needs neither Eciton nor
the sources. `eciton build <program> <file>` gives it another name.

- It has the machine code of the program and a small runtime, and starts within a few milliseconds. A program that uses neither
  SQLite nor the network nor `log` gets a smaller runtime, and is about 3.5 MB. Its
  [metrics](#metrics) can only go to a collector with `http://`, as TLS is not in there.
- The sources are not in it. Names of functions, files and types are, so crashes say where they happened. Text in
  the code is readable too, so a secret does not belong there.
- It runs on every processor of its CPU architecture, also on old ones and in virtual machines.
- It runs on the same operating system and CPU architecture as the Eciton that built it, or on [another
  one](#cross-compiling) if you say so.
- All arguments are for the program. `ECITON_THREADS=2` limits its threads.
- Templates, migrations and other files that the program embeds with [`assets`](command-line.md#embedded-files)
  are in it too. What it reads with `files`, like settings, is not.
- If you distribute it, add `THIRD-PARTY-LICENSES.txt` from the repository of Eciton. The runtime in it contains other open source libraries,
  whose licenses ask for that.

### Scripts in the executable

What `eciton do` runs on your computer, like a migration, often has to run on the server too. `eciton build` puts the
[scripts](tools.md#scripts) into the executable that `eciton.toml` lists:

```toml
[build]
scripts = ["migrate"]
```

```sh
eciton build . server
./server do migrate     # runs scripts/migrate.etn
./server do             # says which scripts it has
./server                # starts the program, as always
```

- **Only what is listed is inside.** So nobody can run `seed` on the database of your customers by mistake.
- **A name that is not there is an error**, and the program does not start instead.
- **The word `do` is reserved only if there are scripts.** Otherwise your program gets it like every other argument.
- Files that a script embeds with `assets` are in the executable too. A script of a package is listed as `"orm.check"`.

Eciton 0.6 and older ignore `[build]`, so write at least `eciton = "0.13"` under `[package]`.

### Cross-compiling

```sh
eciton build --for aarch64-linux examples/users_api     # an ARM server, a Raspberry Pi with 64 bits
eciton build --for x86_64-linux examples/users_api      # Intel and AMD
```

This needs Eciton for the target platform, in the same version, as `~/.local/share/eciton/<version>/eciton-aarch64-linux`.
With the sources of Eciton and Docker, you can build it with `ci/dist.py --install aarch64-linux`. Your
program is compiled here, and the runtime comes from that file.

**An older Linux** may refuse a program, and say that a version of `GLIBC` is not found. A program needs a
glibc that is not older than the one its Eciton was made with. What `ci/dist.py` makes needs only
2.27 of 2018, which every Debian since 10 and Ubuntu since 18.04 has. With one for your own system in the same
place, `--for` takes that one too. Alpine has no glibc, so programs do not run there.

There is no Eciton for macOS and Windows yet.

## In Docker

With a *multi-stage build*, one image has Eciton and builds the program, and another one only has the program:

```dockerfile
FROM eciton:0.13 AS build
COPY . .
RUN eciton build . /server

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /server /usr/local/bin/server
USER 1000
ENTRYPOINT ["server"]
```

```sh
docker build -t shop . && docker run --init -p 8080:8080 -v shop:/data shop
```

- `ci/image.py --install` in the sources of Eciton makes the image `eciton:0.13`. It is on no server yet, so it
  has to be on the computer that builds. `docker save shop | ssh server docker load` copies the finished one
  to a server, without an image registry in between.
- **Packages** are copied if they were fetched already, so `eciton fetch` before `docker build` is enough, and no
  key for private ones gets into the image.
- `ca-certificates` is for requests to others over HTTPS, and `tzdata` for time zones. If you need neither,
  leave that line out. Alpine has no glibc, so it does not work there.
- Eciton respects the resource limits of the container: `--memory` sets how much an actor may have, and `--cpus` how many
  threads there are.
- `docker stop` causes a [graceful shutdown](#graceful-shutdown).

## Graceful shutdown

`docker stop`, systemd and Kubernetes ask a program to end with the signal SIGTERM, and Ctrl-C asks with SIGINT.
Eciton then lets it finish its open work:

1. An `HttpServer` accepts no more connections, finishes open requests, and closes WebSockets with 1001.
2. A `jobs.Worker` begins no more jobs, and finishes those it has.
3. Every actor of yours that has `on Shutdown` gets that message, and can persist what it only has in memory:

```eciton
actor Clicks(file: String) do
  state waiting: Map[String, Int] = {}

  on Clicked(code: String), do: next with (waiting: maps.update(waiting, code, 1, n -> n + 1))
  on Shutdown() do
    match files.write(file, json.write(waiting)) do
      Ok() -> next with (waiting: {})
      Err(why) -> log.error("clicks are lost", {"reason": why})
    end
  end
end
```

- **Actors shut down in reverse order of their start**, so start dependencies first, as in a
  supervisor: first the store, then the web server. Actors of the same kind get it together.
- **The timeout for all of them together is 9 seconds**, as Docker waits for 10. `ECITON_SHUTDOWN_TIMEOUT` sets
  another one in milliseconds. If that is not enough, the log says who was not done, and the exit code is 1
  instead of 0.
- **A second signal ends the program at once.** So does the first, if nobody has `on Shutdown`.

## Resource limits

One faulty actor should not affect the others, so there are limits to the resources it can use:

| | Default | To change it, in the actor itself |
| --- | --- | --- |
| Memory of an actor | a quarter of what the program may have, and at least 32 MB | `actors.limit_memory(500_000_000)` |
| Time of a request to an `HttpServer` | 60 seconds | `actors.limit_time(300_000)` |
| Time of any other actor | no limit | `actors.limit_time(5_000)` |

An actor that exceeds a limit crashes: a request gets a 500, a supervisor restarts an actor, and
`tasks.await` returns an `Err`. A route is run by the actor of its request, so it can set its own:

```eciton
fn route(request: Request) Response
fn route(Request(path: ["report"], ..)) do
  actors.limit_time(300_000)
  http.text(long_report())
end
fn route(_), do: http.status(404)
#| fn long_report() String, do: ""
```

- What the program may have is the limit of its container, or else the memory of the machine. `ECITON_MEMORY` sets
  another number, in bytes.
- `main` has no limit, so a program that works on a lot of data can do that there.
- A single function of the library is not interrupted, so it can exceed the limit for a moment.
- Messages in the mailbox and the contents of a `Table` do not count.

### Connections

Incoming connections have two limits: how many there are in total, and how many from one IP address.

```eciton
#| fn main() do
http.limit_connections(10_000, 200)
#| end
```

- **A connection above the limit** gets a 503, or is closed at once over TLS and at a `Listener`. Existing
  connections notice nothing, and the log says once a minute that connections are refused.
- **By default** there can be as many as the system allows for open files and memory, up to about 130,000 for each
  GB. One address gets a quarter of them. Addresses in private networks have no limit of their own then, as a proxy
  often has one of these.
- **Behind a proxy** all connections come from its address, so set both numbers to the same, and let the proxy count.
- An IPv6 address counts by its first half (the /64 prefix), as one network has all of the second.
- systemd allows 524,288 open files, and Docker mostly more. `LimitNOFILE=` and `--ulimit nofile=` change that.
- The limit is for all ports of the program together. `tcp.limit_connections` sets the same one.
- **All connections together may buffer a quarter of the memory**: requests and WebSocket messages that did not arrive
  completely yet, and with HTTP/2 also responses that the client did not read yet. Above it, each connection that has
  more than an equal share is closed, a request with a 503 and a WebSocket with the code 1013.
- `eciton.connections.refused` counts them.

## Logs

Log messages go to standard error, with the time and the module:

```eciton
struct SlowAnswer do
  url: String
  took: Int
end

fn main() do
  log.info("link added", {"code": "abc"})
  log.warn("slow answer", SlowAnswer(url: "https://example.com", took: 1_200))
end
```

```
2026-12-25T09:30:00.000Z info  link added code=abc [links_http]
2026-12-25T09:30:01.200Z warn  slow answer url=https://example.com took=1200 [watcher]
```

- **Logs are structured.** The message is always the same string, and what differs goes into the attributes: a map,
  or a struct where they have different types. So they can be counted and searched later.
- **There are four log levels**: `log.debug`, `log.info`, `log.warn` and `log.error`.
- **A crash is logged as well**, as an error. With `LOG_FORMAT=json` and in a collector it has attributes: `actor`, `name` (the key in a registry), `handler`,
  `place`, and `chain`, the [functions that called each other](supervision.md#reading-a-crash).
- **They follow OpenTelemetry**, and go to a collector if there is one. The program goes on if it is
  slow or gone, and a warning says how many were lost.

| Variable | What it does |
| --- | --- |
| `LOG_LEVEL` | the lowest level that is logged. The default is `info` |
| `LOG_FORMAT=json` | writes one line of JSON for each, crashes of actors included |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | where the collector is, like `http://localhost:4318` |
| `OTEL_SERVICE_NAME` | the name of the program there |
| `OTEL_TRACES_SAMPLER=parentbased_traceidratio` | traces only a sample of the requests: `OTEL_TRACES_SAMPLER_ARG=0.01` is one of a hundred |
| `OTEL_METRIC_EXPORT_INTERVAL` | how often metrics are exported, in milliseconds. The default is `60000` |
| `OTEL_LOGS_EXPORTER=none` | does not export the logs. The same goes for `METRICS` and `TRACES` |
| `SSL_CERT_FILE` | the certificates that requests to other servers trust |
| `ECITON_SHUTDOWN_TIMEOUT` | the timeout of a graceful shutdown, in milliseconds |
| `ECITON_THREADS` | how many threads a built program has |
| `MALLOC_ARENA_MAX` | into how many parts the free memory is divided, by default one per thread and one more. Fewer need less memory, and more can be a little faster |
| `ECITON_MEMORY` | how much memory the program may have, in bytes, where the [limits](#resource-limits) depend on it |

## Observability

`eciton top` shows what a program on the same computer is doing, updated every second:

```
$ eciton top
shop  4711  up 3 h 12 min  cpu 34%  memory 91 MB  threads 4  connections 212
requests 1840/s  half under 5 ms  99 of 100 under 25 ms  with 5xx -

ACTOR                           ALIVE  STARTS/S    MSGS/S   CPU%  WAITING  LONGEST   MEMORY  LARGEST  CRASHES
HttpRequest                         3      1840      1840   21.0        -        -    12 KB     4 KB        2
Stock                               1         -      1840    4.1        7        7    88 KB    88 KB        -

LONGEST MAILBOXES                                             WAITING
Stock stocks("tea")                                                 7
```

- **`LONGEST` is the one to watch.** It is the length of the longest mailbox among these actors. If it grows,
  that actor is too slow for the messages it gets. Below the table are the five actors with the most messages, by their name.
- `eciton top 4711` picks one of several programs, `--once` prints a single time, and `--json` is for
  scripts.
- In a [cluster](cluster.md#monitoring) it shows the other nodes too.
- It opens no port. It sends the signal SIGUSR1, and the program writes one file that only its own user
  can read. So it works for the same user on the same machine, and in the same container.

### Profiling

`eciton run --profile` is a sampling CPU profiler. It shows at the end which functions used the time, also after Ctrl-C:

```
$ eciton run --profile
profile: 2674 ms of work, looked at 2670 times
                own    with what it calls
    1712 ms  64.0 %      1712 ms  64.0 %  (sort)
     521 ms  19.5 %       521 ms  19.5 %  price_of  src/orders.etn:31
     204 ms   7.6 %      2437 ms  91.1 %  report  src/orders.etn:12
```

- The first time is that of the function itself, and the second includes everything that it calls. What stands in
  parentheses is Eciton itself. An anonymous function is named after the one around it, as in `report ->`.
- `profile.folded` has all call stacks, by kinds of actors, for a flame graph. Open it at <https://speedscope.app>, which
  keeps it in the browser, or give it to `flamegraph.pl`. `--profile=other.folded` names another file.
- **It measures CPU time and not waiting.** An actor that waits for a database, a file or another actor uses none
  then. `eciton top` shows how full mailboxes are.
- A function that ends with a tail call is not on the stack any more, so it does not appear as the caller. Of a
  deep recursion only the innermost 250 calls are kept.
- Files, requests to other servers, and C libraries `on one thread` have threads of their own, which
  it does not see.
- Each thread takes a sample after every millisecond of work, or after 4 on some systems. So the profile is
  about the total time, and says nothing about a single call. Without the option there is no overhead.
- A program from `eciton build` does not have it.

### Metrics

The same numbers, and custom metrics of the program, go to an OpenTelemetry collector or to Prometheus:

```eciton
#| fn charge(id: String) Int, do: strings.length(id)
fn route(request: Request) Response
fn route(Request(path: ["orders", id], ..)) do
  metrics.count("orders", 1, {"kind": "new"})
  receipt = metrics.time("charge.seconds", () -> charge(id))
  http.text("paid #{receipt}")
end
fn route(Request(path: ["metrics"], ..)), do: http.text(metrics.text())
fn route(_), do: http.status(404)
```

- `metrics.count` is a counter, which only goes up, `metrics.gauge` is for what goes up and down, and
  `metrics.record` is for a distribution, like sizes or durations.
- **For Prometheus**, a route returns `metrics.text()`. Everybody who can open it sees all metrics, so do not
  expose it to the internet.
- **For a collector**, `OTEL_EXPORTER_OTLP_ENDPOINT` is enough.
- `eciton.topics.lost` goes up when a subscriber of a [topic](tasks.md#topics) is too slow.
- `http.server.request.duration` ends when the response is sent. For `http.stream` and `http.events` that
  is when it begins.

### Traces

A trace shows one request with everything that followed from it, and how long each step took. A step is called a
*span*. Tracing needs a collector, and nothing in the program: requests, calls to other servers, messages between
actors and tasks are spans by themselves, and the header `traceparent` connects them with other programs
(*distributed tracing*). You can add more where it helps:

```eciton
#| fn charge(id: String) Int, do: strings.length(id)
#| fn work(id: String) Int do
traces.rename("POST /orders/:id")
traces.note({"order": id})
traces.span("charge card", () -> charge(id))
#| end
```

- **A crash is a span that failed**, with its reason, and log messages belong to the span in which they were written.
- The values of messages and the query string of a URL are not in there, as they can be
  secrets. What you put into `traces.note` is.
- To try it: `docker run -p 16686:16686 -p 4318:4318 jaegertracing/jaeger`, and
  `OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318` for the program.

Metrics are always collected, which makes a small web server about 5% slower. Tracing every request
makes it 25% slower, and one of a hundred 10%.

## Exposing it to the internet

- An `HttpsServer` can be exposed directly [with a certificate](web.md#https).
- Put everything under a [supervisor](supervision.md), so a crash is only a line in the log.
- Keep what must not get lost in a [database](storage.md). Everything in the state of an actor or in a
  table is gone after a restart.
- Pass passwords and keys in environment variables, and read them with `system.env`.

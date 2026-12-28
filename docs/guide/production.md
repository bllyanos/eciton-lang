# Running it for real

On your own computer, everything works. This chapter is about the other place: a machine that you do not sit at, with people who use it at three in the morning.

You learn how to make one file or an image of a program, how it ends without dropping anybody, what to write into a log, and how to look into it while it runs. Then come [several machines](cluster.md), and [what to do when it goes
wrong](trouble.md).

## A program as one file

`swarm build examples/users_api` writes `users_api`, a file of about 12 MB that needs neither swarm nor
the sources. `swarm build <program> <file>` gives it another name.

- It is swarm itself with the sources behind it, and compiles them when it starts, which takes about
  0.1 s. So anybody who has the file can also read the sources.
- It runs on the same system and processor as the swarm that built it, or on [another one](#for-another-computer)
  if you say so.
- All arguments are for the program. `SWARM_THREADS=2` limits its threads.
- Pages, migrations and other files that the program takes with [`assets`](command-line.md#files-inside-of-the-program)
  are in it too. What it reads with `files`, like settings, is not.

### For another computer

```sh
swarm build --for aarch64-linux examples/users_api     # an ARM server, a Raspberry Pi with 64 bits
swarm build --for x86_64-linux examples/users_api      # Intel and AMD
```

This needs swarm for that system, in the same version, as `~/.local/share/swarm/<version>/swarm-aarch64-linux`.
Whoever has the sources of swarm and Docker makes it with `ci/dist.py --install aarch64-linux`. Nothing
else changes: the program is compiled on the other computer when it starts, and not here.

**An older Linux** may refuse a program, and say that a version of `GLIBC` is not found. A program needs a
glibc that is not older than the one its swarm was made with. What `ci/dist.py` makes is content with
2.27 of 2018, which every Debian since 10 and Ubuntu since 18.04 has. With one for your own system in the same
place, `--for` takes that one too. Alpine has no glibc, so programs do not run there.

There is no swarm for macOS and Windows yet.

## In Docker

One image has swarm and builds the program, and another one only has the program:

```dockerfile
FROM swarm:0.4 AS build
COPY . .
RUN swarm build . /server

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=build /server /usr/local/bin/server
USER 1000
ENTRYPOINT ["server"]
```

```sh
docker build -t shop . && docker run --init -p 8080:8080 -v shop:/data shop
```

- `ci/image.py --install` in the sources of swarm makes the image `swarm:0.4`. It is on no server yet, so it
  has to be on the computer that builds. `docker save shop | ssh server docker load` takes the finished one
  elsewhere, without a registry in between.
- **Packages** come along if they are there already, so `swarm fetch` before `docker build` is enough, and no
  key for private ones gets into the image.
- `ca-certificates` is for requests to others over HTTPS, and `tzdata` for time zones. Whoever needs neither can
  leave that line out. Alpine has no glibc, so it does not work there.
- swarm sees the limits of the container: `--memory` sets how much an actor may have, and `--cpus` how many
  threads there are.
- `docker stop` lets it [finish what it is at](#when-it-has-to-end).

## When it has to end

`docker stop`, systemd and Kubernetes ask a program to end with SIGTERM, and Ctrl-C asks with SIGINT.
swarm then lets it finish what it is at:

1. An `HttpServer` takes no more connections, answers what it has begun, and closes WebSockets with 1001.
2. A `jobs.Worker` begins no more jobs, and finishes those it has.
3. Every server of yours that has `on Shutdown` hears it, and can write down what it only has in memory:

```swarm
server Clicks(file: String) do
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

- **The last that started is the first to hear it**, so start what others need before them, as in a
  supervisor: first the store, then the web server. Servers of the same kind hear it together.
- **Everybody together has 9 seconds**, as Docker waits for 10. `SWARM_SHUTDOWN_TIMEOUT` sets another
  time in milliseconds. If that is not enough, the log says who was not done, and the exit code is 1
  instead of 0.
- **A second signal ends the program at once.** So does the first, if nobody has `on Shutdown`.

## Limits

One actor that goes wrong should not take the others along, so there is a limit to what it can take:

| | Without a word | To change it, in the actor itself |
| --- | --- | --- |
| Memory of an actor | a quarter of what the program may have, and at least 32 MB | `actors.limit_memory(500_000_000)` |
| Time of a request to an `HttpServer` | 60 seconds | `actors.limit_time(300_000)` |
| Time of any other actor | no limit | `actors.limit_time(5_000)` |

Whoever goes beyond crashes: a request gets a 500, a supervisor starts a server again, and
`tasks.await` gives an `Err`. A route is run by the actor of its request, so it can set its own:

```swarm
fn route(request: Request) Response
fn route(Request(path: ["report"], ..)) do
  actors.limit_time(300_000)
  http.text(long_report())
end
fn route(_), do: http.status(404)
#| fn long_report() String, do: ""
```

- What the program may have is the limit of its container, or else the memory of the machine.
- `main` has no limit, so a program that works on a lot of data can do that there.
- A single function of the library is not stopped halfway, so it can go beyond for a moment.
- Messages that wait and what a `Table` holds do not count.

### Connections

Connections that come in have two limits: how many there are at all, and how many from one address.

```swarm
#| fn main() do
http.limit_connections(10_000, 200)
#| end
```

- **Whoever comes when it is full** hears 503, or is closed at once over TLS and at a `Listener`. Those who are
  there already notice nothing, and the log says once a minute that connections are refused.
- **Without a word** there can be as many as the system allows for files and memory, up to about 130,000 for each
  GB. One address gets a quarter of them. Addresses in private networks have no limit of their own then, as a proxy
  often has one of these.
- **Behind a proxy** all connections come from its address, so set both numbers to the same, and let the proxy count.
- An IPv6 address counts by its first half, as one place has all of the second.
- systemd allows 524,288 files, and Docker mostly more. `LimitNOFILE=` and `--ulimit nofile=` change that.
- It counts for all ports of the program together. `tcp.limit_connections` is the same one.
- `swarm.connections.refused` counts them.

## Logs

What a program says about its work goes to the error output, with the time and the module:

```swarm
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

- **The message is always the same text**, and what differs goes into the values: a map, or a struct
  where they have different types. So they can be counted and searched later.
- **There are four levels**: `log.debug`, `log.info`, `log.warn` and `log.error`.
- **They follow OpenTelemetry**, and go to a collector if there is one. The program goes on if it is
  slow or gone, and a warning says how many were lost.

| Variable | What it does |
| --- | --- |
| `LOG_LEVEL` | from which level on logs count. `info` if nobody says so |
| `LOG_FORMAT=json` | writes one line of JSON for each, crashes of actors included |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | where the collector is, like `http://localhost:4318` |
| `OTEL_SERVICE_NAME` | what the program is called there |
| `OTEL_TRACES_SAMPLER=parentbased_traceidratio` | follows only a part of the requests: `OTEL_TRACES_SAMPLER_ARG=0.01` is one of a hundred |
| `OTEL_METRIC_EXPORT_INTERVAL` | how often numbers go out, in milliseconds. `60000` if nobody says so |
| `OTEL_LOGS_EXPORTER=none` | leaves the logs out. The same goes for `METRICS` and `TRACES` |
| `SSL_CERT_FILE` | the certificates that requests to other servers trust |
| `SWARM_SHUTDOWN_TIMEOUT` | how long the end may take, in milliseconds |
| `SWARM_THREADS` | how many threads a built program has |

## Looking into it

`swarm top` shows what a program on the same computer is at, second by second:

```
$ swarm top
shop  4711  up 3 h 12 min  cpu 34%  memory 91 MB  threads 4  connections 212
requests 1840/s  half under 5 ms  99 of 100 under 25 ms  with 5xx -

ACTOR                           ALIVE  STARTS/S    MSGS/S   CPU%  WAITING  LONGEST   MEMORY  LARGEST  CRASHES
HttpRequest                         3      1840      1840   21.0        -        -    12 KB     4 KB        2
Stock                               1         -      1840    4.1        7        7    88 KB    88 KB        -
```

- **`LONGEST` is the one to watch.** It is how many messages wait for the actor that has the most of
  them. If it grows, that actor is too slow for what it gets.
- `swarm top 4711` picks one of several programs, `--once` prints a single time, and `--json` is for
  scripts.
- In a [cluster](cluster.md#watching-it) it shows the other nodes too.
- It opens no port. It sends the signal SIGUSR1, and the program writes one file that only its own user
  can read. So it works for the same user on the same machine, and in the same container.

### Where the time goes

`swarm run --profile` says at the end which functions the program was busy with, also after Ctrl-C:

```
$ swarm run --profile
profile: 2674 ms of work, looked at 2670 times
                own    with what it calls
    1712 ms  64.0 %      1712 ms  64.0 %  (sort)
     521 ms  19.5 %       521 ms  19.5 %  price_of  src/orders.swr:31
     204 ms   7.6 %      2437 ms  91.1 %  report  src/orders.swr:12
```

- The first time is what a function did itself, and the second has everything that it calls. What stands in
  parentheses is swarm itself. A function without a name is called like the one around it, as in `report ->`.
- `profile.folded` has every way that led there, by kinds of actors. Open it at <https://speedscope.app>, which
  keeps it in the browser, or give it to `flamegraph.pl`. `--profile=other.folded` names another file.
- **It counts work and not waiting.** An actor that waits for a database, a file or another actor does nothing
  then. `swarm top` shows how full mailboxes are.
- A function whose last step is to call another one is gone by then, so it does not stand around that. Of a
  deep recursion only the innermost 250 calls are kept.
- Files, requests to other servers, and C libraries `on one thread` have threads of their own, which
  it does not see.
- Each thread looks at itself after every millisecond of work, or after 4 on some systems. So it is
  about what takes long together, and says nothing about a single call. Without the option there is no cost.
- A program from `swarm build` does not have it.

### Numbers

The same numbers, and those of the program itself, go to a collector of OpenTelemetry or to Prometheus:

```swarm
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

- `metrics.count` is for what only goes up, `metrics.gauge` for what goes up and down, and
  `metrics.record` for how large or slow something was.
- **For Prometheus**, a route gives `metrics.text()`. Whoever can open it sees all numbers, so keep it
  away from the outside.
- **For a collector**, `OTEL_EXPORTER_OTLP_ENDPOINT` is enough.
- `swarm.topics.lost` goes up when a listener of a [topic](tasks.md#topics) is too slow.
- `http.server.request.duration` ends when the answer is sent. For `http.stream` and `http.events` that
  is when it begins.

### Traces

A trace shows one request with everything that followed from it, and how long each step took. It needs a
collector, and nothing in the program: requests, calls to other servers, messages between actors and
tasks are steps by themselves, and `traceparent` connects them with other programs. More can be said
where it helps:

```swarm
#| fn charge(id: String) Int, do: strings.length(id)
#| fn work(id: String) Int do
traces.rename("POST /orders/:id")
traces.note({"order": id})
traces.span("charge card", () -> charge(id))
#| end
```

- **A crash is a step that failed**, with its reason, and what is logged on the way belongs to its step.
- The values of messages and what stands behind the `?` of an address are not in there, as they can be
  secrets. What you put into `traces.note` is.
- To try it: `docker run -p 16686:16686 -p 4318:4318 jaegertracing/jaeger`, and
  `OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318` for the program.

Numbers are always counted, which makes a small web server about 5% slower. Following every request
makes it 25% slower, and one of a hundred 10%.

## A web server for others

- An `HttpsServer` can stand in the open [with a certificate](web.md#https).
- Put everything under a [supervisor](supervision.md), so a crash is only a line in the log.
- Keep what must not get lost in a [database](storage.md). Whatever is in the state of a server or in a
  table is gone after a restart.
- Hand passwords and keys over with the environment, and read them with `system.env`.

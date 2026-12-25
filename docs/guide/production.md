# Running it for real

## A program as one file

`swarm build examples/users_api` writes `users_api`, a file of about 12 MB that needs neither swarm nor
the sources. `swarm build <program> <file>` gives it another name.

- It is swarm itself with the sources behind it, and compiles them when it starts, which takes about
  0.1 s. So anybody who has the file can also read the sources.
- It runs on the same system and processor as the swarm that built it.
- All arguments are for the program. `SWARM_THREADS=2` limits its threads.
- Other files of a project, like settings, are not in it.

## When it has to end

`docker stop`, systemd and Kubernetes ask a program to end with SIGTERM, and Ctrl-C asks with SIGINT.
swarm then lets it finish what it is at:

1. An `HttpServer` takes no more connections, answers what it has begun, and closes WebSockets with 1001.
2. A `jobs.Worker` begins no more jobs, and finishes those it has.
3. Every server of yours that has `on Shutdown` hears it, and can write down what it only has in memory:

```swarm
server Clicks(file: String) do
  state waiting: Map[String, Int] = {}

  on Clicked(code: String), do: next with (waiting: maps.put(waiting, code, options.unwrap_or(maps.get(waiting, code), 0) + 1))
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
| `SSL_CERT_FILE` | the certificates that requests to other servers trust |
| `SWARM_SHUTDOWN_TIMEOUT` | how long the end may take, in milliseconds |
| `SWARM_THREADS` | how many threads a built program has |

## A web server for others

- Put a proxy like Caddy or nginx in front, for TLS, compression and HTTP/2.
- Put everything under a [supervisor](supervision.md), so a crash is only a line in the log.
- Keep what must not get lost in a [database](storage.md). Whatever is in the state of a server or in a
  table is gone after a restart.
- Hand passwords and keys over with the environment, and read them with `system.env`.

## What is missing

swarm is young. Not there yet:

- TLS for its own servers, and bodies of HTTP that come in pieces.
- Packages that are fetched from Git.
- Calling functions of C.
- Time zones other than UTC.

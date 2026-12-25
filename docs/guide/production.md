# Running it for real

## A program as one file

`swarm build examples/users_api` writes `users_api`, a file of about 12 MB that needs neither swarm nor
the sources. `swarm build <program> <file>` gives it another name.

- It is swarm itself with the sources behind it, and compiles them when it starts, which takes about
  0.1 s. So anybody who has the file can also read the sources.
- It runs on the same system and processor as the swarm that built it.
- All arguments are for the program. `SWARM_THREADS=2` limits its threads.
- Other files of a project, like settings, are not in it.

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

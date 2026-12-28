# Other servers and TCP

So far, others asked us. Now we ask them: another service over HTTP, or whatever speaks a protocol of its own.

## Asking other servers

```swarm
#| struct User do
#|   name: String
#|   age: Int
#| end
#| token = "secret"
page = http.get("https://example.com/")?
io.print(page.status, strings.from_bytes(page.body)?)

http.post_json("https://example.com/users", User(name: "Ada", age: 36))?

http.send(http.Outgoing(
  method: "DELETE",
  url: "https://example.com/users/7",
  headers: [("authorization", "Bearer #{token}")],
  timeout: 5_000,
))?
```

- **An `Err` means there was no answer**, and says why. A status like 404 is an answer.
- **`timeout` is for all of it together**, looking up the name too, and is 30 seconds if nothing else is
  said. If a host has several addresses and one does not answer, the next one is tried 0.25 seconds later.
- **Where an answer leads, the request follows**, up to 10 times, and not with `follow: false`. On the
  way to another server it leaves `authorization` and `cookie` behind.
- **`https` only trusts the certificates of the system**, or those in the file `SSL_CERT_FILE`.
- Only the actor that asked waits. A connection is used again if the next request to the same server comes
  within 30 seconds.
- Servers may pack their answers with gzip, and they come out unpacked. If the request has a header
  `accept-encoding` of its own, or `range`, the answer stays as the server sent it, and
  `bytes.gunzip` can help.
- An answer can have 100 MB, unpacked. `http.download(url, path)` writes one of any size to a file, and
  `http.fold_answer` goes through it piece by piece, as it comes.

`urls |> tasks.map(http.get)` asks many at once.

### Sending large bodies

`http.upload` sends a file of any size, and `http.with_pieces` a body that is made meanwhile, like
`http.stream` [on the other side](web.md#large-bodies):

```swarm
#| url = "https://example.com/films/7"
http.Outgoing(method: "PUT", url:) |> http.upload("film.mp4")?

http.Outgoing(method: "POST", url:)
  |> http.with_pieces(out -> do
    for n in 1..1_000_000 do
      cast Send(strings.bytes("#{n}\n")) on out
    end
    Ok()
  end)
  |> http.send()?
```

- **The function runs in an actor of its own**, and waits whenever the server does not read as fast. If it
  gives an `Err` or crashes, the request breaks off with an `Err`, so nobody takes half of a body for all of
  it.
- **`http.with_pieces(size, make)`** says how many bytes there will be. Some servers ask for that. A file
  always does.
- **A server that answers early** with a status from 300 on, like 413, ends the body. The function is
  stopped, its `defer` still runs, and the answer is what `http.send` gives.
- **The function can run twice**: if the server sends the request on with a 307 or 308, the new address needs
  the body too. With 1 MB or more, or without a size, swarm first asks whether the server wants the body
  (`expect: 100-continue`), and waits a second at most. So mostly it only runs for the right one.
- **`timeout` counts for each piece**, and then once more for the answer. How long the function takes to make
  a piece does not count.
- `http.fold_answer` takes such a request too, and inside of the function, `http.fold_body` or
  `http.fold_answer` can hand on what comes from somewhere else.
- A file of 1 GB went out with 20 MB of memory.

## TCP

A connection is a server like any other: a `Listener` takes connections, and each gets a `Socket` and
a server of the program.

```swarm
registry listeners: Listener

server Echo(socket: Address[Socket]) do
  on Received(data: Bytes), do: cast Send(data) on socket
end

supervisor App do
  restart one
  child Listener(8080, socket -> spawn Echo(socket)) as listeners("echo")
end

fn main() do
  spawn App()
  time.sleep(time.infinity)
end
```

- The server of the program has to keep the protocol `Connection`: `on Received(data: Bytes)`.
- Port 0 is any free one, and `call Port on listener` says which.
- If one of the two ends, so does the other. With an `on Down(who, reason)` the server hears that its
  connection is over, and calls `stop` by itself.
- The next piece is read when `Received` is done, so nobody drowns in data.
- Data comes in pieces of any size: a line can come in two of them, or two lines in one.
  [Bytes in parts](../reference/packed.md) shows how to take them apart.
- `tcp.connect(host, port, socket -> spawn Client(socket))` goes the other way. After 10 seconds without a
  connection it is an `Err`.
- `TlsListener(8443, start, tcp.Certificate(chain: "chain.pem", key: "key.pem"))` does the same with TLS, and
  `start` is asked once a connection is secure. The files can change [as for a web
  server](web.md#https).
- Both listen at all addresses of the machine.
- `tcp.limit_connections(all, from_one)` says [how many there can be](production.md#connections).

A longer example is in `programs/tcp.swr`.

### Asking and waiting for the answer

Many protocols go in turns: one side asks, the other answers. For those, `tcp.open` gives a connection
that is read like a file, when somebody asks for the next piece:

```swarm
#| host = "example.com"
connection = tcp.open(host, 7)?
call Write(b"hello") on connection?
answer = call Read(2_000) on connection?      # None is the end
io.print(answer)
```

- `call Read(2_000)` gives an `Err` if nothing comes for so many milliseconds. `call Read` waits as long
  as it takes, so it needs a `within`.
- `call Secure(host) on connection` goes on with TLS, for protocols that start without. The other side
  has to prove with a certificate that it is `host`.
- `call IsQuiet on connection` says whether it can be used again after a while.
- It closes along with the actor that opened it.

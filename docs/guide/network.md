# Other servers and TCP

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
- An answer can have 100 MB. `http.download(url, path)` writes one of any size to a file, and
  `http.fold_answer` goes through it piece by piece, as it comes. What is sent has to be in the memory.

`urls |> tasks.map(http.get)` asks many at once.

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
- A `Listener` has no TLS yet, and listens at all addresses of the machine.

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

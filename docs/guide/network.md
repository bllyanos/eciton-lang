# HTTP clients and TCP

So far, our program was the server. Now it is the client: of another service over HTTP, or of anything that speaks its own protocol over TCP.

## HTTP requests

```eciton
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

- **An `Err` means there was no response**, and says why. A status like 404 is a response.
- **`http.header(page, "etag")`** returns one header of a response.
- **`timeout` is for the whole request**, including the DNS lookup, and is 30 seconds by
  default. If a host has several addresses and one does not answer, the next one is tried 0.25 seconds later.
- **Redirects are followed**, up to 10 times, and not with `follow: false`. Another server only gets
  the headers that describe the request, like `accept` and `content-type`, and none that could be a secret, like
  `authorization`, `cookie` or `x-api-key`.
- **`https` only trusts the certificates of the system**, or those in the file `SSL_CERT_FILE`.
- Only the calling actor waits. A connection is reused if the next request to the same server comes
  within 30 seconds.
- Servers may compress their responses with gzip, and they are decompressed for you. If the request has its own
  header `accept-encoding`, or `range`, the response stays as the server sent it, and
  `bytes.gunzip` can help.
- A response can have 100 MB, decompressed. `http.download(url, path)` writes one of any size to a file, and
  `http.fold_answer` processes it chunk by chunk, as it arrives.

`urls |> tasks.map(http.get)` sends many requests concurrently.

### URLs

Do not put a URL together from strings that somebody else wrote. The module [`urls`](../library/urls.md) encodes each part, and takes a URL
apart again:

```eciton
search = urls.Url(host: "shop.example", path: "/search", query: [("q", "tea & jam")])
urls.write(search)                                                  # => "https://shop.example/search?q=tea%20%26%20jam"
"/users/" + urls.encode("a/b")                                      # => "/users/a%2Fb"
urls.join("https://shop.example/tea/", "../cups")                   # => Ok("https://shop.example/cups")
```

If a stranger tells your program where to connect to, like for a webhook, check `url.host` first. The HTTP client reads URLs with the same
code, so it goes to the host that you have seen. A name can still lead into your own network, so for such a program let a firewall decide.

### Sending large bodies

`http.upload` streams a file of any size, and `http.with_pieces` a body that is generated on the fly, like
`http.stream` [in a server](web.md#large-bodies):

```eciton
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

- **The function runs in an actor of its own**, with backpressure: it waits whenever the server does not read as
  fast. If it returns an `Err` or crashes, the request is aborted with an `Err`, so nobody mistakes a partial body
  for a complete one.
- **`http.with_pieces(size, make)`** announces the size in bytes. Some servers require that. A file
  always does it.
- **A server that responds early** with a status from 300 on, like 413, ends the body. The function is
  stopped, its `defer` still runs, and `http.send` returns the response.
- **The function can run twice**: if the server redirects the request with a 307 or 308, the new URL needs
  the body too. With 1 MB or more, or without a size, Eciton first asks whether the server wants the body
  (`expect: 100-continue`), and waits a second at most. So mostly it only runs for the right one.
- **`timeout` applies to each chunk**, and then once more to the response. How long the function takes to generate
  a chunk does not count.
- `http.fold_answer` takes such a request too, and inside of the function, `http.fold_body` or
  `http.fold_answer` can forward what comes from somewhere else.
- A file of 1 GB went out with 20 MB of memory.

## TCP

A connection is an actor like any other: a `Listener` accepts connections, and each gets a `Socket` and
an actor of the program.

```eciton
registry listeners: Listener

actor Echo(socket: Address[Socket]) do
  on Received(data: Bytes), do: cast Send(data) on socket
end

supervisor App do
  restart one
  child Listener(8080, socket -> spawn Echo(socket)) as listeners("echo")
end

fn main() do
  app = spawn App()
  link app
  time.sleep(time.infinity)
end
```

- The actor of the program has to implement the protocol `Connection`: `on Received(data: Bytes)`.
- Port 0 is any free one, and `call Port on listener` says which.
- If one of the two ends, so does the other. With an `on Down(who, reason)` the actor is notified that its
  connection is closed, and calls `stop` by itself.
- The next chunk is read when `Received` is done. That is backpressure, so data cannot pile up.
- TCP is a stream of bytes, so data comes in chunks of any size: a line can come in two of them, or two lines in one.
  [Binary patterns](../reference/packed.md) destructure them.
- `tcp.connect(host, port, socket -> spawn Client(socket))` is the client side. It has a timeout of 10 seconds, and
  then returns an `Err`.
- `TlsListener(8443, start, tcp.Certificate(chain: "chain.pem", key: "key.pem"))` does the same with TLS, and
  `start` is called after the TLS handshake. The files can change [as for a web
  server](web.md#https).
- Both listen on all network interfaces of the machine. `ListenerAt("127.0.0.1", 8080, start)` listens at one address
  only, so other machines cannot connect.
- `tcp.limit_connections(all, from_one)` says [how many there can be](production.md#connections).

A longer example is in `programs/tcp.etn`.

### Lines

Many protocols send lines. A `LineSocket` between the socket and the actor of the program puts them together:

```eciton
actor Greets(lines: Address[LineSocket]) do
  on Line(text: String), do: cast Send("hello #{text}") on lines
end

fn main() do
  listener = spawn Listener(7000, socket -> spawn LineSocket(socket, lines -> spawn Greets(lines)))
  link listener
  time.sleep(time.infinity)
end
```

- The actor implements the protocol `LineReceiver`. A line arrives without its line break, `\n` or `\r\n`.
- A line can have 64 KB, so nobody can fill the memory with one that never ends. A longer one closes the connection, and
  so does one that is not valid UTF-8.

### Unix sockets

A Unix socket is a path in the file system instead of a port. Only programs on the same machine can connect, and only
those that may write to the file:

```eciton
#| actor Echo(socket: Address[Socket]) do
#|   on Received(data: Bytes), do: cast Send(data) on socket
#| end
fn main() do
  listener = spawn UnixListener("/run/shop/admin.sock", socket -> spawn Echo(socket))
  _ = call Path on listener      # from here on, others can connect
  time.sleep(time.infinity)
end
```

`tcp.connect_unix(path, start)` and `tcp.open_unix(path)` connect to one. The file is deleted when the listener ends.

### Request and response over TCP

In many protocols, one side sends a request and the other a response. For those, `tcp.open` returns a connection
that is read like a file, one chunk at a time on request:

```eciton
#| host = "example.com"
connection = tcp.open(host, 7)?
call Write(b"hello") on connection?
answer = call Read(2_000) on connection?      # None is the end
io.print(answer)
```

- `call Read(2_000)` has a timeout in milliseconds, and returns an `Err` after that. `call Read` waits as long
  as it takes, so it needs a `within`.
- `call ReadLine(2_000)` reads one line, with the same limits as a `LineSocket`.
- `call Secure(host) on connection` switches to TLS, for protocols that start without (as with STARTTLS). The server
  has to prove with a certificate that it is `host`.
- `call IsQuiet on connection` says whether an idle connection can be reused.
- It closes along with the actor that opened it.

## UDP

UDP sends single packets, without a connection. A packet arrives whole or not at all, and nobody is notified when one
is lost. `udp.ask` sends one and waits for the response, and a `UdpSocket` receives them:

```eciton
actor Echo(socket: Address[UdpSocket]) do
  on Received(data: Bytes, from: Peer), do: cast Send(data, from) on socket
end

fn main() do
  echo = spawn UdpSocket("127.0.0.1", 0, socket -> spawn Echo(socket))
  io.print(udp.ask("localhost", call Port on echo, b"hello", 5_000))  # => Ok(b"hello")
end
```

- The first argument is the address to listen at, and `"::"` is all of them.
- The next packet is read when `Received` is done. If they come faster, the operating system drops some.
- **The sender of a packet can be forged.** So never send much more back than what came, or others use the program to
  flood somebody else.

## Looking up names

`http` and `tcp` look up hosts by themselves. `dns` is for programs that want to know more:

```eciton
addresses = dns.addresses("localhost")?        # the IP addresses of a host
servers = dns.mail_servers("example.com")?     # MX records, the preferred server first
texts = dns.texts("example.com")?              # TXT records, for example to check who owns a domain
```

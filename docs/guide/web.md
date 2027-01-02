# Web servers

Most programs talk to people through a browser. In this chapter you write web servers: pages, an API, cookies and sessions, and connections that stay open. The [ticket shop](../learn/opening.md) had a small one already. Here is all that you can
do.

A web server is one function from a `Request` to a `Response`. That is really all. There is no router to learn: every route is a clause of that function, and its pattern destructures the request.

```eciton
struct User do
  name: String
end

fn route(request: Request) Response
fn route(Request(method: "GET", path: [], ..)), do: http.html(html"<h1>Hello</h1>")
fn route(Request(method: "GET", path: ["users", name], ..)), do: http.json(User(name:))
fn route(Request(method: "POST", path: ["users"], ..) as request), do: sign_up(request)
fn route(_), do: http.status(404)

fn sign_up(request: Request) Response do
  user: Result[User, String] = http.body_text(request) |> results.unwrap_or("") |> json.read
  match user do
    Ok(user) -> http.json(user) with (status: 201)
    Err(why) -> http.text(why) with (status: 422)
  end
end

fn main(), do: http.serve(8080, route)
```

- `GET` also handles `HEAD` requests: they get the same headers, without the body.
- What many routes have in common, like logging or authentication, is for [middleware](web-apps.md#middleware).
- `http.text`, `http.html`, `http.json`, `http.status` and `http.redirect` create a response, and `with`
  updates it.
- Every request runs in an actor of its own. If it crashes, the response is a 500, and the others do not
  notice. The same goes for one that takes longer than 60 seconds, or [too much
  memory](production.md#resource-limits).
- When the program shuts down, it [finishes open requests](production.md#graceful-shutdown) first.
- `http.body_text(request)` returns the body as a string, and `http.body(request)` as `Bytes`, with up to 10 MB
  by default. Larger ones are for [`http.save_body`](#large-bodies).
  `http.bytes(picture, "image/png")` responds with binary data.
- Headers can have 64 KB. A client that is silent for a minute is disconnected.
- It speaks HTTP/1.1 and [HTTP/2](#http-2), also [over TLS](#https), and [compresses](#compression)
  responses.

`child HttpServer(8080, route)` puts it under a [supervisor](supervision.md):

```eciton
#| fn route(_: Request) Response, do: http.status(404)
supervisor App do
  restart one
  child HttpServer(8080, route)
end

fn main() do
  app = spawn App()
  link app
  time.sleep(time.infinity)
end
```

`link` matters when the supervisor gives up, for example because the port is taken. Then the program ends with exit code 1, and
systemd or Docker notices. Without it, `main` would sleep on in a program that serves nobody.

`HttpServerAt("127.0.0.1", 8080, route)` only listens at one address. Behind a proxy on the same machine, nobody can go
around the proxy then.

As a route is a function, a test can call it without a server:
`route(http.Request(method: "POST", path: ["users"], query: {}, headers: {}, body: http.Here(b"..."), peer: ""))`.

## HTTPS

With a TLS certificate, the same routes are served over `https://` and `wss://`:

```eciton
#| fn route(_: Request) Response, do: http.status(404)
#| fn main() do
folder = "/etc/letsencrypt/live/example.com"
http.serve(443, route, http.Certificate(chain: folder + "/fullchain.pem", key: folder + "/privkey.pem"))
#| end
```

Under a supervisor it is an `HttpsServer`, and an `HttpServer` beside it redirects every client that comes
without TLS:

```eciton
#| fn route(_: Request) Response, do: http.status(404)
supervisor App(certificate: Certificate) do
  restart one
  child HttpsServer(443, route, certificate)
  child HttpServer(80, to_https)
end

fn to_https(request: Request) Response do
  match maps.get(request.headers, "host") do
    Some(host) -> http.redirect("https://#{host}#{request.target}") with (status: 308)
    None -> http.status(400)
  end
end
```

- **New certificates need no restart.** When the files change, as with Let's Encrypt every 60 days, new
  connections get the new ones, at most a second later. If they are invalid, the old one stays, and the log
  says why.
- At the start, a missing or invalid file is a crash with the reason: `cannot use the key in key.pem: it
  belongs to another certificate than the one in chain.pem`.
- It speaks TLS 1.2 and 1.3, and has secure defaults, so there is nothing to configure.
- The TLS handshake has a timeout of 10 seconds. An idle connection takes about 12 KB, and 4 KB
  without TLS.
- Ports below 1024 are privileged on Linux: `AmbientCapabilities=CAP_NET_BIND_SERVICE` in systemd, and in
  a container they are mostly free.

## HTTP/2

There is nothing to switch on: browsers negotiate HTTP/2 by themselves over TLS, and the route is
the same. Without TLS it is for clients that know in advance that the server supports it, like a proxy, or
`curl --http2-prior-knowledge`.

- Many requests are multiplexed over one connection, up to 100 at once, and each still runs in an actor of its
  own. A slow one does not block the others.
- Every stream has its own flow control: `http.stream` and `http.events` only produce as much as the client
  reads. Streamed bodies work too. A WebSocket needs HTTP/1.1, and browsers know that.
- When the program shuts down, the client is told to send new requests elsewhere, and open requests are
  finished.
- **A connection counts once**, however many requests it has. [Limits](production.md#connections) are about connections.
- **Abusive clients are disconnected**, which protects against denial of service: those that begin requests only
  to cancel them, send frames without content, or headers that never end. A response that nobody reads for a
  minute is dropped, and while 16 MB of responses are buffered, no other request of that connection begins.

## Compression

Text, JSON, CSS, scripts and the like are compressed with gzip, from 1 KB on, for every client that sends
`accept-encoding: gzip`. Browsers do, and there is nothing to switch on.

- **Streamed responses** are compressed too, those of `http.stream` and `http.events`. Nothing is held back:
  every chunk can be read as soon as it is there. Up to 8 KB of the previous data are kept for each of them.
- Files and strings that are part of the program are compressed once, and not for every request.
- Images, videos and other formats stay as they are, and so does a response that has a `content-encoding`
  already. `vary: accept-encoding` tells caches that there are two versions.
- 10 KB of JSON become 1.4 KB and take about 0.1 ms. More than 1 MB is compressed in another thread, so it
  blocks nobody else.

> **Do not mix a secret with input of others.** Encryption hides the content of a response, but not its length.
> If an attacker can have a string of theirs repeated in it, the compressed response gets shorter whenever that
> string also occurs somewhere else in there. An attacker who sees the size and can try often finds out a secret
> that way, letter by letter (the attack is called BREACH). So do not put both in one response, or send that one
> uncompressed:

```eciton
#| fn found(_: String) List[String], do: []
#| struct Found do
#|   words: String
#|   token: String
#|   pages: List[String]
#| end
fn search(words: String, token: String) Response do
  http.json(Found(words:, token:, pages: found(words))) |> http.uncompressed()
end
```

Cookies are not affected, because headers are not compressed together with the body.

## Static files

`http.asset` responds with a file from a folder that is [embedded in the
program](command-line.md#embedded-files):

```eciton
PUBLIC = assets.folder("public")

fn route(request: Request) Response
fn route(Request(method: "GET", path: ["api" | rest], ..)), do: http.json(rest)
fn route(Request(method: "GET", path:, ..) as request), do: http.asset(request, PUBLIC, path)
fn route(_), do: http.status(404)
#| fn status(path: List[String]) Int do
#|   route(http.Request(method: "GET", path:, query: {}, headers: {}, peer: "")).status
#| end
#| fn main(), do: io.print(status([]), status(["docs"]), status(["no"]))
```

```output
200 200 404
```

- The file extension determines the content type: `text/css` for `app.css`. A folder stands for the
  `index.html` in it.
- Only what is in `PUBLIC` can be served, whatever path a client asks for.
- Browsers revalidate their cache every time, and if they have the newest version already, they only get a 304,
  which is a few bytes. The header `cache-control` says how long they need not ask.

## Serving files from disk

`http.file` responds with a file of any size, or with a 404:

```eciton
fn route(request: Request) Response
fn route(Request(method: "GET", path: ["films", name], ..) as request), do: http.file(request, "films/#{name}")
fn route(Request(method: "GET", path: ["users"], ..) as request), do: http.json(all_users()) |> http.with_etag(request)
fn route(_), do: http.status(404)
#| fn all_users() List[String], do: []
```

- **It is streamed**, so a film does not have to fit into memory, and the size is known at the
  start.
- **Range requests work**, with the header `range`: players jump to any position, and a download resumes
  where it broke off. `http.asset` can do that too.
- **A client with a current copy gets a 304.** The `ETag` is computed from the size and the modification time. If
  the file changes during the transfer, the connection breaks, so nobody gets half of the old one and half of the new.
- **`http.with_etag(request)`** does the same for any response, with an `ETag` computed from its body. The body is
  still created each time, but it is not sent again.
- The path is used as it is. An element of `request.path` never leads out of a folder (*path traversal*), and
  neither does it name a file elsewhere if a folder stands in front of it. All other input from outside has to be
  validated.

## Large bodies

A body with more than 1 MB is streamed: it is still on its way when the route begins, so the route decides what
happens to it, and nothing has to fit into memory:

```eciton
fn route(request: Request) Response
fn route(Request(method: "PUT", path: ["videos", id], ..) as request) do
  match http.save_body(request, "videos/#{urls.encode(id)}", 5_000_000_000) do
    Ok(size) -> http.text("#{size} bytes")
    Err(why) -> http.text(why) with (status: 422)
  end
end

fn route(Request(method: "GET", path: ["numbers"], ..)), do: http.stream("text/plain", out -> count(out, 1))
fn route(_), do: http.status(404)

fn count(out: Address[Stream], n: Int) Void do
  if n <= 1_000_000 do
    cast Send(strings.bytes("#{n}\n")) on out
    count(out, n + 1)
  end
end
```

- **`http.save_body`** writes it to a file, and deletes that if there is an error or it is too large.
- **`http.fold_body(request, first, f)`** processes it in any other way, chunk by chunk.
- **`http.stream(kind, make)`** responds with a body that is generated on the fly. `make` runs in an actor of its
  own, with backpressure: it waits whenever the client does not read as fast. Files that it opens are closed at its end.
- **`http.stream(kind, size, make)`** also announces the size of the body, so a browser can show the
  progress. If `make` sends more or less than that, the connection breaks.
- **A client that disconnects stops it**, and its `defer` still runs. If `make` crashes, the connection breaks, so
  nobody mistakes a partial body for a complete one.
- Waiting for a body does not count for the timeout of 60 seconds, and a stream has none.
- 500 MB went each way with 18 MB of memory.

## Server-sent events

`http.events` keeps a response open and sends events, which a page receives with `new EventSource("/news")`.
It is simpler than a WebSocket if only the server has something to say:

```eciton
actor News do
  state readers: List[Address[Stream]] = []

  on Subscribe(reader: Address[Stream]) do
    monitor reader
    next with (readers: [reader] + readers)
  end

  on Publish(text: String) do
    for reader in readers do
      cast Send(http.event(text)) on reader
    end
  end

  on Down(who, _) do
    next with (readers: lists.filter(readers, r -> r != who))
  end
end

fn route(request: Request, news: Address[News]) Response do
  match request.path do
    ["news"] -> http.events(out -> do
      cast Subscribe(out) on news
      time.sleep(time.infinity)
    end)
    _ -> http.status(404)
  end
end
```

- With a [topic](tasks.md#topics) nobody has to keep a list: `topics.watch(NEWS, text -> out |> cast Send(http.event(text)))`
  replaces `Subscribe`, and the subscription ends when the reader leaves.
- The response stays open as long as the function runs. `cast Close on out` ends it from anywhere.
- `http.event(text, name)` is for `addEventListener(name, ...)`, and `http.event(text, name, id)` lets a
  browser say in the header `last-event-id` how far it got.
- Every 30 seconds a keep-alive goes out that browsers ignore, so proxies do not close the connection.
- When the program ends, so do these responses, and browsers reconnect by themselves.

## Forms and cookies

```eciton
@validations.Email
newtype Email = String

struct SignUp do
  @validations.Min(Fixed(3))
  name: String
  email: Email
  news: Bool
end

fn sign_up(request: Request) Response do
  form: Result[SignUp, List[Problem]] = http.body_text(request) |> results.unwrap_or("") |> validations.form
  match form do
    Ok(_) -> http.redirect("/") |> http.with_cookie(http.Cookie(name: "color", value: "green", lifetime: Some(86_400_000)))
    Err(problems) -> http.json(problems) with (status: 422)
  end
end

fn color_of(request: Request) Option[String], do: http.cookies(request) |> maps.get("color")
```

- Validation rules that involve several fields, like a password that is typed twice, are an
  [`impl Rules`](data.md#custom-validation-rules).
- An empty field is `None` in an `Option`, a checkbox is a `Bool`, and a `List` has all fields with its name.
- Authentication is for the [module `sessions`](web-apps.md#sessions-and-authentication).
- A cookie is `Secure`, `HttpOnly` and `SameSite=Lax` by default, so other sites cannot
  submit forms in the name of a user. Browsers also accept it from `http://localhost`.
- `urls.encode` encodes a string for a URL.

## HTML templates

A template is written as `html"..."`, or `html"""..."""` over several lines. Interpolated values are escaped, so
they are only text there. Fragments of a page have the type `Html`, and are inserted as they are, alone or as a list:

```eciton
#| import http
#| import html
struct Guest do
  name: String
  site: Option[String] = None
  is_here: Bool = false
end

fn row(guest: Guest) Html do
  html"""
  <li><label><input type="checkbox" name="#{guest.name}" checked="#{guest.is_here}"> #{guest.name}</label>
    <a href="#{guest.site}">site</a></li>
  """
end

fn page(guests: List[Guest]) Response do
  http.html(html"""
    <!doctype html>
    <title>#{lists.length(guests)} guests</title>
    <ul>#{lists.map(guests, row)}</ul>
    """)
end
#| fn main(), do: io.print(page([Guest(name: "<Ada>")]).status)
```

- **Functions are the templates.** What several pages share is a function that takes an `Html`.
- **A fragment can be optional.** An `Option[Html]` leaves nothing there for `None`: `#{options.map(problem, text -> html"<p>#{text}</p>")}`.
- **Attributes can be optional.** If a Bool is the whole value, it is a boolean attribute, which is there or not,
  and with `None` it is left out as well. In `aria-...`, `data-...` and those where `false` is a valid value, a
  Bool is written out.
- **URLs** in `href`, `src` and the like cannot run code. If a value results in one like `javascript:...`, the
  page has `about:invalid#` there. The schemes `http`, `https`, `mailto`, `tel` and `sms` are allowed, and so are
  URLs without a scheme. Another one works if it is a literal part of the template: `href="myapp:#{id}"`.
- **Values in some places do not compile**, because there escaping is not enough against cross-site scripting
  (XSS): in a `<script>`, a `<style>` or an `onclick`, without quotes, as the name of a tag, and in the `src` of a
  `<script>`. The message says what to do instead.
- **Values for a script** go through `html.data("cart", cart)`. The script reads them with
  `JSON.parse(document.getElementById("cart").textContent)`.
- **`html.Html(text)`** takes a string as raw HTML, like a file of the program: `html.Html(assets.text("about.html"))`.
  It is not escaped, so only use it for content that you trust. `page.value` is the HTML of a page as a string.
- Each fragment has to end outside of a tag, but not every element has to be closed in it.

## WebSockets

A WebSocket is another response to a request, at the same port. Every connection gets an actor of the
program, which receives `Received` and sends with `Send`:

```eciton
actor Guest(socket: Address[WebSocket]) do
  on Received(text: String), do: cast Send("You said #{text}") on socket
end

fn route(request: Request) Response
fn route(Request(path: ["chat"], ..)), do: http.websocket(socket -> spawn Guest(socket))
fn route(_), do: http.status(404)
```

- `cast SendBytes(data) on socket` sends a binary message, like an image. Received messages are always text.
- `cast Close on socket` ends it, and so does the end of `Guest`. If the client disconnects, `Guest` ends
  too, unless it has `on Down(who, reason)`.
- `Received` always has a complete text message, of up to 10 MB. Binary messages are refused.
- A connection takes about 9 KB, half of it in Linux. One core and 1 GB held 110,000 of them.
- A `ping` every 30 seconds keeps proxies from closing it.
- Pages of any origin may connect. If cookies matter,
  [`http.same_origin`](web-apps.md#csrf-protection) around the route refuses the others.

### WebSocket clients

`http.connect` opens a WebSocket to another server, with the same kind of actor to receive the messages:

```eciton
actor Listener(socket: Address[WebSocket]) do
  on Received(text: String), do: io.print(text)
end

fn main() do
  match http.connect("ws://localhost:1/chat", socket -> spawn Listener(socket)) do
    Ok(socket) -> cast Send("hello") on socket
    Err(why) -> io.print(why)  # => cannot connect to ws://localhost:1/chat: connection refused
  end
end
```

`wss://` is with TLS, and `http.connect_with` takes headers too, such as `authorization`. There is no
automatic reconnect: an actor with `on Down` is notified of the end, and can do that.

The examples *chat*, *links*, *reminders* and *users_api* are whole programs with a web server.

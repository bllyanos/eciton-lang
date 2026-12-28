# Web servers

Most programs talk to people through a browser. In this chapter you write web servers: pages, an API, cookies and sessions, and connections that stay open. The [ticket shop](../learn/opening.md) had a small one already. Here is all that you can
do.

A web server is one function from a `Request` to a `Response`. That is really all. There is no router to learn: every address is a version of that function, and the pattern takes it apart.

```swarm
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

- `GET` is also for those who ask with `HEAD`: they get the same headers, and the body stays here.
- `http.text`, `http.html`, `http.json`, `http.status` and `http.redirect` make a response, and `with`
  changes it.
- Every request runs in an actor of its own. If it crashes, the answer is a 500, and the others do not
  notice. The same goes for one that takes longer than 60 seconds, or [too much
  memory](production.md#limits).
- When the program has to end, it [answers what it has begun](production.md#when-it-has-to-end) first.
- `http.body_text(request)` gives the body as a text, and `http.body(request)` as `Bytes`, with up to 10 MB
  if nothing else is said. What is larger is for [`http.save_body`](#large-bodies).
  `http.bytes(picture, "image/png")` answers with any.
- Headers can have 64 KB. Whoever is silent for a minute is cut off.
- It speaks HTTP/1.1 and [HTTP/2](#http-2), also [over TLS](#https), and [packs](#compression) what gets
  smaller by that.

`child HttpServer(8080, route)` puts it under a [supervisor](supervision.md):

```swarm
#| fn route(_: Request) Response, do: http.status(404)
supervisor App do
  restart one
  child HttpServer(8080, route)
end

fn main() do
  spawn App()
  time.sleep(time.infinity)
end
```

As a route is a function, a test can ask it without a server:
`route(http.Request(method: "POST", path: ["users"], query: {}, headers: {}, body: http.Here(b"..."), peer: ""))`.

## HTTPS

With a certificate, the same routes are there for `https://` and `wss://`:

```swarm
#| fn route(_: Request) Response, do: http.status(404)
#| fn main() do
folder = "/etc/letsencrypt/live/example.com"
http.serve(443, route, http.Certificate(chain: folder + "/fullchain.pem", key: folder + "/privkey.pem"))
#| end
```

Under a supervisor it is an `HttpsServer`, and an `HttpServer` beside it sends everybody there who comes
without TLS:

```swarm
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
  connections get the new ones, at most a second later. If they are wrong, the old one stays, and the log
  says why.
- At the start, a missing or wrong file is a crash with the reason: `cannot use the key in key.pem: it
  belongs to another certificate than the one in chain.pem`.
- It speaks TLS 1.2 and 1.3, and picks what is safe by itself, so there is nothing to set.
- A connection has to be secure within 10 seconds. One that is silent takes about 12 KB, and 4 KB
  without TLS.
- Ports below 1024 need a permission on Linux: `AmbientCapabilities=CAP_NET_BIND_SERVICE` in systemd, and in
  a container they are mostly free.

## HTTP/2

There is nothing to switch on: browsers pick HTTP/2 by themselves when they come over TLS, and the route is
the same. Without TLS it is for whoever knows that it is there, like a proxy, or
`curl --http2-prior-knowledge`.

- Many requests share a connection, up to 100 at once, and each still runs in an actor of its own. A slow one
  does not hold up the others.
- `http.stream` and `http.events` only make as much as the other side takes, each by itself, and bodies in
  pieces work too. A WebSocket needs HTTP/1.1, and browsers know that.
- When the program has to end, the other side is told to ask somebody else, and what it has begun is
  answered.
- **A connection counts once**, however many requests it has. [Limits](production.md#connections) are about those.
- **Nobody can wear it down for free.** Whoever begins requests only to give them up, sends frames that bring
  nothing, or headers that never end, is cut off. An answer that nobody takes for a minute is given up, and
  while 16 MB of answers wait, no other request of that connection begins.

## Compression

Texts, JSON, styles, scripts and the like go out packed with gzip, from 1 KB on, to everybody who says
`accept-encoding: gzip`. Browsers do, and there is nothing to switch on.

- **What is made in pieces** is packed too, `http.stream` and `http.events`. Nothing waits for more: every
  piece can be read as soon as it is there. Up to 8 KB of what came before are kept for each of them.
- Files and texts that are part of the program are packed once, and not for every request.
- Pictures, films and other kinds stay as they are, and so does an answer that has a `content-encoding`
  already. `vary: accept-encoding` tells caches that there are two versions.
- 10 KB of JSON become 1.4 KB and take about 0.1 ms. More than 1 MB is packed in another thread, so nobody
  else waits for it.

> **A secret beside what others choose.** Encryption hides what an answer says, but not how long it is. If
> somebody can have a text of theirs repeated in it, it gets shorter whenever that text is also somewhere
> else in there. Whoever sees the size and can try often finds out a secret that way, letter by letter (the
> attack is called BREACH). So do not put both in one answer, or send that one as it is:

```swarm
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

Cookies are no such secret, because headers are not packed together with the body.

## Files for a browser

`http.asset` answers with a file from a folder that is [part of the
program](command-line.md#files-inside-of-the-program):

```swarm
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

- The ending of the name says what the browser is told: `text/css` for `app.css`. A folder stands for the
  `index.html` in it.
- Only what is in `PUBLIC` can come out, whatever somebody asks for.
- Browsers ask for them every time, and whoever has the newest one already only gets a 304, which is a few
  bytes. The header `cache-control` says how long they need not ask.

## Files from the disk

`http.file` answers with a file of any size, or with a 404:

```swarm
fn route(request: Request) Response
fn route(Request(method: "GET", path: ["films", name], ..) as request), do: http.file(request, "films/#{name}")
fn route(Request(method: "GET", path: ["users"], ..) as request), do: http.json(all_users()) |> http.with_etag(request)
fn route(_), do: http.status(404)
#| fn all_users() List[String], do: []
```

- **It goes out in pieces**, so a film does not have to fit into the memory, and the size is known at the
  start.
- **Others can ask for a part of it**, with the header `range`: players jump to any place, and a download goes
  on where it broke off. `http.asset` can do that too.
- **Whoever has it already gets a 304.** The `ETag` is made of the size and the time of the last change. If
  the file changes on its way, the connection breaks, so nobody gets half of the old one and half of the new.
- **`http.with_etag(request)`** does the same for any answer, with an `ETag` made of its body. It is still
  made each time, but it does not go over the line again.
- The path is used as it is. A part of `request.path` never leads out of a folder, and neither does it name a
  file elsewhere if a folder stands in front of it. Everything else that comes from outside has to be checked.

## Large bodies

A body with more than 1 MB is still on its way when the route begins, so the route decides what happens
to it, and nothing has to fit into the memory:

```swarm
fn route(request: Request) Response
fn route(Request(method: "PUT", path: ["videos", id], ..) as request) do
  match http.save_body(request, "videos/#{http.encode(id)}", 5_000_000_000) do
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

- **`http.save_body`** writes it to a file, and deletes that if something goes wrong or it is too large.
- **`http.fold_body(request, first, f)`** does anything else with it, piece by piece.
- **`http.stream(kind, make)`** answers with a body that is made meanwhile. `make` runs in an actor of its
  own, and waits whenever the other side does not read as fast. Files that it opens are closed at its end.
- **`http.stream(kind, size, make)`** also says how large the body will be, so a browser shows how much is
  still to come. If `make` sends more or less than that, the connection breaks.
- **Whoever goes away stops it**, and its `defer` still runs. If `make` crashes, the connection breaks, so
  nobody takes half of a body for all of it.
- Waiting for a body does not count for the limit of 60 seconds, and a stream has none.
- 500 MB went each way with 18 MB of memory.

## Events for a browser

`http.events` keeps a response open and sends events, which a page gets from `new EventSource("/news")`.
It is simpler than a WebSocket if only the server has something to say:

```swarm
server News do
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
  in place of `Subscribe` is all, and it is over when the reader leaves.
- The response stays open as long as the function runs. `cast Close on out` ends it from anywhere.
- `http.event(text, name)` is for `addEventListener(name, ...)`, and `http.event(text, name, id)` lets a
  browser say in the header `last-event-id` how far it got.
- Every 30 seconds something goes out that browsers skip, so proxies do not close it.
- When the program ends, so do these responses, and browsers connect again by themselves.

## Forms and cookies

```swarm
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

- Rules between fields, like a password that is typed twice, are an
  [`impl Rules`](data.md#rules-of-your-own).
- An empty field is `None` in an `Option`, a box is a `Bool`, and a `List` has all fields with its name.
- Who is logged in is for the [module `sessions`](web-apps.md#who-is-logged-in).
- A cookie is `Secure`, `HttpOnly` and `SameSite=Lax` unless it says otherwise, so other sites cannot
  send forms in the name of a user. Browsers also take it from `http://localhost`.
- `http.encode` makes a text fit for an address.

## Pages

A page is written as `html"..."`, or `html"""..."""` over several lines. Whatever a value brings along, it is
only text there. Pieces of a page are of the type `Html`, and go into others as they are, alone or as a list:

```swarm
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
- **An attribute can be missing.** If a Bool is all of its value, there is the attribute or there is none,
  and with `None` there is none as well. In `aria-...`, `data-...` and those where `false` is a word, a Bool is
  written out.
- **Addresses** in `href`, `src` and the like only go somewhere. If a value makes one like `javascript:...`, the
  page has `about:invalid#` there. `http`, `https`, `mailto`, `tel`, `sms` and those without any of it are fine.
  Another one works if it is written out: `href="myapp:#{id}"`.
- **Some places do not compile**, because there a text could become something else: in a `<script>`, a
  `<style>` or an `onclick`, without quotes, as the name of a tag, and where a `<script>` comes from. The
  message says what to do instead.
- **Values for a script** go through `html.data("cart", cart)`. The script reads them with
  `JSON.parse(document.getElementById("cart").textContent)`.
- **`html.Html(text)`** takes a text as it is, like a file of the program: `html.Html(assets.text("about.html"))`.
  Whoever writes that says that it is safe. `page.value` is the text of a page.
- Each piece has to end outside of a tag, but not every element has to end in it.

## WebSockets

A WebSocket is another answer to a request, at the same port. Every connection gets a server of the
program, which hears `Received` and sends with `Send`:

```swarm
server Guest(socket: Address[WebSocket]) do
  on Received(text: String), do: cast Send("You said #{text}") on socket
end

fn route(request: Request) Response
fn route(Request(path: ["chat"], ..)), do: http.websocket(socket -> spawn Guest(socket))
fn route(_), do: http.status(404)
```

- `cast Close on socket` ends it, and so does the end of `Guest`. If the other side goes, `Guest` ends
  too, unless it has `on Down(who, reason)`.
- `Received` always has a whole text, of up to 10 MB. Binary messages are refused.
- A connection takes about 9 KB, half of it in Linux. One core and 1 GB held 110,000 of them.
- A `ping` every 30 seconds keeps proxies from closing it.
- Every page in the world may connect. If cookies matter,
  [`http.same_origin`](web-apps.md#only-our-own-pages) around the route refuses the others.

### The other side

`http.connect` goes to a WebSocket of another server, with the same kind of server to hear what comes:

```swarm
server Listener(socket: Address[WebSocket]) do
  on Received(text: String), do: io.print(text)
end

fn main() do
  match http.connect("ws://localhost:1/chat", socket -> spawn Listener(socket)) do
    Ok(socket) -> cast Send("hello") on socket
    Err(why) -> io.print(why)  # => cannot connect to ws://localhost:1/chat: connection refused
  end
end
```

`wss://` is with TLS, and `http.connect_with` takes headers too, such as `authorization`. Nobody
connects again by itself: a server with `on Down` hears about the end, and can do that.

The examples *chat*, *links*, *reminders* and *users_api* are whole programs with a web server.

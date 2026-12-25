# Web servers

A web server is one function from a `Request` to a `Response`. There is no router: every address is a
version of that function, and the pattern takes it apart.

```swarm
struct User do
  name: String
end

fn route(request: Request) Response
fn route(Request(method: "GET", path: [], ..)), do: http.html("<h1>Hello</h1>")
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

- `http.text`, `http.html`, `http.json`, `http.status` and `http.redirect` make a response, and `with`
  changes it.
- Every request runs in an actor of its own. If it crashes, the answer is a 500, and the others do not
  notice. The same goes for one that takes longer than 60 seconds, or [too much
  memory](production.md#limits).
- When the program has to end, it [answers what it has begun](production.md#when-it-has-to-end) first.
- Bodies are `Bytes`. `http.body_text(request)` makes a text of one, and `http.bytes(picture, "image/png")`
  answers with any.
- Headers can have 64 KB and a body 10 MB. Whoever is silent for a minute is cut off.
- It speaks HTTP/1.1. TLS, compression and HTTP/2 are for a proxy in front, like Caddy or nginx.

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

As a route is a function, a test can ask it without a server: `route(Request(method: "GET", path: []))`.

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
    Ok(_) -> http.redirect("/") |> http.with_cookie(http.Cookie(name: "session", value: crypto.token(), lifetime: Some(86_400_000)))
    Err(problems) -> http.json(problems) with (status: 422)
  end
end

fn session_of(request: Request) Option[String], do: http.cookies(request) |> maps.get("session")
```

- An empty field is `None` in an `Option`, a box is a `Bool`, and a `List` has all fields with its name.
- A cookie is `Secure`, `HttpOnly` and `SameSite=Lax` unless it says otherwise, so other sites cannot
  send forms in the name of a user. Browsers also take it from `http://localhost`.
- `http.encode` makes a text fit for an address, and `http.escape` for a page. Whatever people write
  has to go through it before it stands in HTML.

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
- Every page in the world may connect. If cookies matter, compare `origin` in the headers before the
  answer.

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

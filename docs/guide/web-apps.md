# Web applications

Most web applications need the same things around their [routes](web.md): authentication, rate limiting, and
protection against requests from other sites. This chapter begins with middleware, which is how all of them are added, and
then goes through them one by one.

## Middleware

*Middleware* is code that runs before and after a route, for many routes at once. There is no framework for it, and nothing to
register. A route is a function from a `Request` to a `Response`, and middleware is a function that takes a route and
returns another:

```eciton
#| fn route(_: Request) Response, do: http.status(404)
fn with_time(route: fn(Request) Response) fn(Request) Response do
  request -> do
    start = time.ticks()
    response = route(request)
    log.info("answered", {"path": request.target, "ms": "#{time.ticks() - start}"})
    response
  end
end

fn main(), do: http.serve(8080, route |> with_time())
```

What stands before `route(request)` sees the request first, and what stands after it has the response, which it can also change:
`response with (status: 201)`.

### Refusing a request

Middleware that does not call the route answers by itself, and the route never runs:

```eciton
#| OPEN = false
fn when_open(route: fn(Request) Response) fn(Request) Response do
  request -> match request.path do
    ["shop" | _] when not OPEN -> http.text("We are closed") with (status: 503)
    _ -> route(request)
  end
end
```

The pattern `["shop" | _]` limits this to `/shop` and everything below it.

### Order

Middleware is applied with the pipe operator. **The last one in the pipeline is the outermost, so it sees a request first**:

```eciton
#| struct Site do
#|   sessions: Sessions[Int]
#| end
#| fn route(_: Request, _: Site) Response, do: http.status(404)
registry limiters: Limiter

fn routes(site: Site) fn(Request) Response do
  (request -> route(request, site))
    |> http.same_origin()
    |> http.limit(limiters("all"), http.visitor)
end

supervisor App(site: Site) do
  restart one
  child Limiter(300, 60_000) as limiters("all")
  child HttpServer(8080, routes(site))
end
```

Here a client over its limit is refused before anything else happens. The first line is a closure, which gives the route what it needs besides the request.
If only some paths need middleware, the route applies it for those: `http.limit(api, limiter, http.visitor)(request)`.

### Passing data to a route

In some frameworks, middleware attaches the current user to the request, and the route hopes that it is there. A `Request` has no
place for that. Instead, the route takes the user as an argument, and middleware turns it into an ordinary route:

```eciton
#| fn account(_: Request, id: Int) Response, do: http.text("Hello #{id}")
#| fn home() Response, do: http.text("Hello")
fn logged_in(page: fn(Request, Int) Response, all: Sessions[Int]) fn(Request) Response do
  request -> match sessions.find(all, request) do
    Ok(Some(id)) -> page(request, id)
    Ok(None) -> http.redirect("/login")
    Err(why) -> do
      log.error("cannot read the session", {"reason": why})
      http.status(500)
    end
  end
end

fn route(request: Request, all: Sessions[Int]) Response
fn route(Request(path: ["account"], ..) as request, all), do: logged_in(account, all)(request)
fn route(Request(path: [], ..), _), do: home()
fn route(_, _), do: http.status(404)
```

`account` cannot be called without a user, and the compiler checks that.

### Middleware in the standard library

| Function | What it does |
|---|---|
| `http.same_origin` | refuses requests that other sites cause: [CSRF protection](#csrf-protection) |
| `http.cors` | lets pages of other origins read responses: [CORS](#cors) |
| `http.limit` | refuses clients that send too many requests: [rate limiting](#rate-limiting) |
| `http.behind_proxy` | takes the address of the client from the [proxy](#rate-limiting) |

## Sessions and authentication

The browser keeps a session token in a cookie, and a [database](storage.md) has the data of the session: here the ID
of the user, but any type will do.

```eciton
#| struct User do
#|   id: Int
#| end
#| fn find_user(_: Request) Result[Option[User], String], do: Ok(None)
#| fn home(id: Int) Response, do: http.text("Hello #{id}")
fn open(db: Address[Database]) Result[Sessions[Int], String], do: sessions.open(db, "sessions")

fn answer(request: Request, all: Sessions[Int]) Result[Response, String]
fn answer(Request(method: "POST", path: ["login"], ..) as request, all) do
  match find_user(request)? do
    Some(user) -> Ok(http.redirect("/") |> http.with_cookie(sessions.start(all, request, user.id)?))
    None -> Ok(http.text("wrong email or password") with (status: 401))
  end
end

fn answer(Request(method: "POST", path: ["logout"], ..) as request, all) do
  Ok(http.redirect("/login") |> http.with_cookie(sessions.finish(all, request)?))
end

fn answer(request, all) do
  match sessions.find(all, request)? do
    Some(id) -> Ok(home(id))
    None -> Ok(http.redirect("/login"))
  end
end
```

- **Every log-in starts a new session**, and the one before is over. This prevents *session fixation*, where an
  attacker gives somebody a session that the attacker knows already.
- **The database only has a hash of the token.** Somebody who reads the database cannot log in with that.
- **The cookie** is only sent over TLS or to the same computer, no script can read it, and other sites cannot submit
  forms with it.
- A session expires 30 days after the log-in: `sessions.open(db, "sessions")? with (lifetime: 3_600_000)` sets an
  hour. An expired one is invalid, also if the browser kept the cookie.
- `sessions.update(all, request, change)` changes the data of a session, like a cart, and
  `sessions.finish_all(all, id -> id == 7)` ends all sessions of a user, for example after a new password.
- Hashing the passwords is for [`crypto.hash_password`](storage.md#passwords-and-secrets).

## CSRF protection

A browser sends the cookies of a user along, whatever page caused the request. So another site could make it submit
a form to ours, and that would act in the name of the user. This attack is called *cross-site request forgery*
(CSRF). `http.same_origin(route)` responds to such a request with a 403:

- `GET` is always allowed, because a link from another site has to work. **So a `GET` must not have side
  effects.** A WebSocket is not allowed.
- Browsers say themselves where a request comes from, in the headers `sec-fetch-site` and `origin`. So there
  is no CSRF token in every form, and nothing to forget. Clients that are no browsers have no cookies of
  somebody else, and are allowed.
- `http.same_origin(route, ["https://admin.example.com"])` allows that origin as well.

## CORS

A browser does not let a page read responses of another origin, unless that one allows it (*cross-origin resource
sharing*). `http.cors` does, for the origins that you list:

```eciton
#| fn route(_: Request) Response, do: http.status(404)
RULES = http.Cors(origins: ["https://app.example.com"], headers: ["authorization"], with_cookies: true)

fn main(), do: http.serve(8080, route |> http.cors(RULES))
```

- The *preflight request* that a browser sends before, with `OPTIONS`, never reaches the route.
- `*` allows every origin, and does not work together with cookies.
- Cookies of `sessions` are not sent from another site, only from one of the same domain, like
  `app.example.com` and `api.example.com`. Then `http.same_origin` needs the origin too.

## Rate limiting

A `Limiter` counts requests per key. `Limiter(10, 60_000)` allows a burst of ten, and after that one every six
seconds, so there is no fixed window after which all of them start over:

```eciton
registry limiters: Limiter

fn log_in(request: Request, email: String) Response do
  match call Take("#{http.visitor(request)} #{email}") on limiters("log in") do
    Ok(_) -> http.text("welcome")
    Err(wait) -> http.too_many(wait)
  end
end
```

- **A log-in needs a second limit**, by the visitor alone: `call Take(http.visitor(request)) on limiters("visitors")`, with
  `Limiter(50, 3_600_000)` for example. With the one above alone, somebody could try one password for each of a thousand emails.
- **`http.limit(route, limiter, key)`** does that for a whole route. The response is a 429 with `retry-after`.
- **The key is up to you**: `http.visitor` is the IP address of the client, without the port. With IPv6 it is
  the first half (the /64 prefix), as every home has all addresses behind it. A user or an API key works as well.
- **Behind a proxy**, every client has the address of the proxy. `http.behind_proxy(route)` takes the one that the
  proxy writes into `x-forwarded-for`, and has to stand around the limit, so after it in the pipeline. Leave it out
  if others can reach the program without the proxy, because they can write anything there.
- It remembers 100,000 keys, in 20 MB, and drops those that were not used for a while. One limiter counts for one
  program: two machines allow twice as much. After a restart it starts anew.

The example *reminders* has all of this.

## OpenAPI

The module `openapi` describes the HTTP API of a program in a format that many tools support: they show it as
documentation, or generate a client in another language. Each operation is a value with examples, and the schema is
derived from their types: the fields, the [validation rules](data.md), the names of `@json.Name`, and the doc
comments above them.

```eciton
#| import openapi
struct NewUser do
  ## What others call them.
  @validations.Max(Fixed(50))
  name: String
end

struct User do
  id: Int
  name: String
end

API = openapi.Api(name: "Users", version: "1", operations: [
  openapi.Operation(
    method: "POST",
    path: "/users",
    does: "Adds a user",
    takes: openapi.takes_json(NewUser(name: "Ada")),
    answers: [openapi.gives_json(201, "the new user", User(id: 1, name: "Ada")), openapi.gives_text(422, "what is wrong")],
  ),
  openapi.Operation(
    method: "GET",
    path: "/users/{id}",
    does: "One user",
    parameters: [openapi.in_path("id", 1, "the number of the user")],
    answers: [openapi.gives_json(200, "the user", User(id: 1, name: "Ada")), openapi.gives_nothing(404, "there is none")],
  ),
])

fn route(request: Request) Response
fn route(Request(method: "GET", path: ["openapi.json"], ..)), do: http.json(openapi.document(API))
fn route(Request(method: "POST", path: ["users"], ..)), do: http.json(User(id: 1, name: "Ada")) with (status: 201)
fn route(Request(method: "GET", path: ["users", _], ..)), do: http.json(User(id: 1, name: "Ada"))
fn route(_), do: http.status(404)

test "the description is true" do
  assert.equal(openapi.check(API, route), [])
end
#| fn main(), do: io.print(openapi.check(API, route))
```

- **`openapi.check`** calls the route for each operation with its examples, one after the other. The response has to
  match the first of the `answers`: its status, its content type, and in JSON exactly the fields of the type. Each
  difference is returned as a string.
- It cannot find responses that the route gives and nobody described, and it does not test the other `answers`.
- **`login: Some(openapi.Bearer)`** is the authentication scheme, and `is_open: true` marks operations that need none. In
  the test, a function around the route adds the credentials.
- **To look at it**, give the URL to any OpenAPI viewer. This shows the one of a program that runs here:

```sh
docker run --rm --network host -e PORT=8081 -e SWAGGER_JSON_URL=http://localhost:8080/openapi.json swaggerapi/swagger-ui
```

The browser loads it from another origin, as the port differs, so that route needs
[`http.cors`](#cors) with the origin `http://localhost:8081`.

The example *users_api* has one.

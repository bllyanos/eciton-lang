# Web applications

What most web applications need around their [routes](web.md): who is logged in, how often somebody may ask,
and which pages may do it. A route is a function from a `Request` to a `Response`, and what goes around it is
a function that takes one and gives another:

```swarm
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

The last one in the chain is asked first. There is nothing else to it, so your own ones look the same:

```swarm
fn with_time(route: fn(Request) Response) fn(Request) Response do
  request -> do
    start = time.ticks()
    response = route(request)
    log.info("answered", {"path": request.target, "ms": "#{time.ticks() - start}"})
    response
  end
end
```

And if only some addresses need it, the route calls it for those: `http.limit(api, limiter, http.visitor)(request)`.

## Who is logged in

The browser keeps a token in a cookie, and a [database](storage.md) what belongs to it: here the number of the
user, but any type will do.

```swarm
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

- **Every log in is a new session**, and the one before is over. So nobody can hand somebody a session that
  they know already.
- **The database only has a hash of the token.** Whoever reads it cannot log in with that.
- **The cookie** only goes over TLS or to the same computer, no script can read it, and other sites cannot send
  forms with it.
- It lasts 30 days from the log in: `sessions.open(db, "sessions")? with (lifetime: 3_600_000)` is an hour. What
  is over counts no more, also if the browser kept the cookie.
- `sessions.update(all, request, change)` changes what belongs to a session, like a cart, and
  `sessions.finish_all(all, id -> id == 7)` ends all of a user, for example after a new password.
- The passwords themselves are for [`crypto.hash_password`](storage.md#passwords-and-secrets).

## Only our own pages

A browser sends the cookies of a user along, whatever page made it ask. So another site could have it send a
form to ours, and that would act in the name of the user (this is called CSRF). `http.same_origin(route)`
answers such a request with a 403:

- `GET` always goes through, because a link from another site has to work. **So a `GET` must not change
  anything.** A WebSocket does not go through.
- Browsers say themselves where a request comes from, in the headers `sec-fetch-site` and `origin`. So there
  is no secret token in every form, and nothing to forget. Programs that are no browsers have no cookies of
  somebody else, and go through.
- `http.same_origin(route, ["https://admin.example.com"])` lets that one in as well.

## Pages of other sites

A browser does not let a page read answers of another site, unless that says so. `http.cors` does, for the
origins that you name:

```swarm
#| fn route(_: Request) Response, do: http.status(404)
RULES = http.Cors(origins: ["https://app.example.com"], headers: ["authorization"], with_cookies: true)

fn main(), do: http.serve(8080, route |> http.cors(RULES))
```

- What a browser asks before, with `OPTIONS`, never reaches the route.
- `*` is for every page there is, and not together with cookies.
- Cookies of `sessions` do not come along from another site, only from one of the same domain, like
  `app.example.com` and `api.example.com`. Then `http.same_origin` needs the origin too.

## Not too often

A `Limiter` counts for each key. `Limiter(10, 60_000)` lets ten through at once, and after that one every six
seconds, so there is no moment when all of them start over:

```swarm
registry limiters: Limiter

fn log_in(request: Request, email: String) Response do
  match call Take("#{http.visitor(request)} #{email}") on limiters("log in") do
    Ok(_) -> http.text("welcome")
    Err(wait) -> http.too_many(wait)
  end
end
```

- **`http.limit(route, limiter, key)`** does that for a whole route. The answer is a 429 with `retry-after`.
- **The key is up to you**: `http.visitor` is the address of whoever asks, without the port. With IPv6 it is
  the first half, as every home has all addresses behind it. A user or an API key works as well.
- **Behind a proxy**, everybody has the address of the proxy. `http.behind_proxy(route)` takes the one that the
  proxy writes into `x-forwarded-for`, and has to stand around the limit, so after it in the chain. Leave it out
  if others can reach the program without the proxy, because they can write anything there.
- It remembers 100,000 keys, in 20 MB, and forgets who was not there for a while. One limiter counts for one
  program: two machines let through twice as much. After a restart it starts anew.

The example *reminders* has all of this.

## A description for others

The module `openapi` describes what a program answers in a format that many tools know: they show it to people, or
make a client in another language out of it. Each operation is a value with examples, and the types of these say the
rest: the fields, the [rules](data.md) of `validations`, the names of `@json.Name`, and the `##` texts above
them.

```swarm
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

- **`openapi.check`** asks the route for each operation with its examples, one after the other. The first of the
  answers has to come: its status, its kind, and in JSON exactly the fields of the type. What is different comes
  as a text.
- It cannot find what the route answers and nobody described, and it does not try the other answers.
- **`login: Some(openapi.Bearer)`** says how others log in, and `is_open: true` which operations need none of it. In the
  test, a function around the route adds what a log in would.
- **To look at it**, give the address to any program for OpenAPI. This shows the one of a program that runs here:

```sh
docker run --rm --network host -e PORT=8081 -e SWAGGER_JSON_URL=http://localhost:8080/openapi.json swaggerapi/swagger-ui
```

The browser gets it from another port, so that route needs
[`http.cors`](#pages-of-other-sites) with the origin `http://localhost:8081`.

The example *users_api* has one.

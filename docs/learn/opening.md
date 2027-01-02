# Opening the doors

There is a hall that never sells a seat twice, forgets nothing important, and stands up again when it falls. Only one thing is
missing: people live in browsers, and there is nobody to talk to them.

## What people can ask for

Before any code, on paper. Three things are enough:

| Request | What it means | What can come back |
| --- | --- | --- |
| `GET /seats` | How does the hall look? | the map |
| `POST /seats/A1/hold` | I want this one | a number, or: it is taken |
| `POST /seats/A1/pay` | Here is my money, and the number | a ticket, or: too late |

Every line will be one line of code. In Eciton the router is a function from a request to a response, and each route is a clause
of it, with a [pattern](../guide/web.md) for the method and the path:

```eciton "Three routes, as on paper"
#| fn main(), do: io.print(route(http.Request(method: "GET", path: ["seats"], query: {}, headers: {}, peer: "")).status)
fn route(request: Request) Response
fn route(Request(method: "GET", path: ["seats"], ..)), do: http.text("the map")
fn route(Request(method: "POST", path: ["seats", seat, "hold"], ..)) do
  http.text("you want #{seat}")
end
fn route(Request(method: "POST", path: ["seats", seat, "pay"], ..)) do
  http.text("you pay for #{seat}")
end
fn route(_), do: http.status(404)
```

The first clause that matches is taken. `seat` is a variable in the pattern, so it is bound to that segment of the path.

## The whole shop

Here is all of it, with the hall of the last parts. It is the longest piece of code in these pages, and there is nothing in
it that you have not seen:

```eciton "The whole shop"
registry halls: Hall

HOLD = 600_000

type Seat =
  | Free
  | Held(by: String, number: Int)
  | Sold(to: String)

struct Receipt do
  seat: String
  number: Int
end

actor Hall(names: List[String]) do
  state seats: Map[String, Seat] = maps.from(lists.map(names, name -> (name, Free)))
  state count: Int = 0

  on Hold(seat: String, who: String) Result[Receipt, String] do
    match maps.get(seats, seat) do
      Some(Free) -> do
        number = count + 1
        cast Release(seat, number) on self after HOLD
        held = maps.put(seats, seat, Held(who, number))
        reply Ok(Receipt(seat:, number:)) with (seats: held, count: number)
      end
      Some(_) -> Err("#{seat} is taken")
      None -> Err("there is no #{seat}")
    end
  end

  on Pay(receipt: Receipt) Result[String, String] do
    match maps.get(seats, receipt.seat) do
      Some(Held(who, now)) when now == receipt.number -> do
        reply Ok(who) with (seats: maps.put(seats, receipt.seat, Sold(who)))
      end
      _ -> Err("your time for #{receipt.seat} is over")
    end
  end

  on Release(seat: String, number: Int) do
    match maps.get(seats, seat) do
      Some(Held(_, now)) when now == number -> do
        next with (seats: maps.put(seats, seat, Free))
      end
      _ -> None
    end
  end

  # Who sits where is nobody's business.
  on Look Map[String, String], do: maps.map_values(seats, describe)
end

fn describe(seat: Seat) String
fn describe(Free), do: "free"
fn describe(Held(_, _)), do: "held"
fn describe(Sold(_)), do: "sold"

fn route(request: Request) Response
fn route(Request(method: "GET", path: ["seats"], ..)) do
  http.json(call Look on halls("blue room"))
end

fn route(Request(method: "POST", path: ["seats", seat, "hold"], ..) as request) do
  match http.body_text(request) do
    Ok(who) when who != "" -> answer(call Hold(seat, who) on halls("blue room"))
    _ -> http.text("who are you?") with (status: 422)
  end
end

fn route(Request(method: "POST", path: ["seats", _, "pay"], ..) as request) do
  receipt: Result[Receipt, String] = http.body_text(request) |> results.then(json.read)
  match receipt do
    Ok(receipt) -> answer(call Pay(receipt) on halls("blue room"))
    Err(_) -> http.text("that is no receipt") with (status: 422)
  end
end

fn route(_), do: http.status(404)

# 409 means: nothing is wrong with your request, but somebody else was there first.
fn answer[A](result: Result[A, String]) Response
fn answer(Ok(value)), do: http.json(value)
fn answer(Err(reason)), do: http.text(reason) with (status: 409)

supervisor Shop do
  restart one
  child Hall(["A1", "A2", "B1", "B2"]) as halls("blue room")
  child HttpServer(8080, route)
end
#| 
#| fn ask(method: String, path: List[String], body: String) (Int, String) do
#|   response = route(http.Request(method:, path:, query: {}, headers: {}, body: http.Here(strings.bytes(body)), peer: ""))
#|   (response.status, results.unwrap(strings.from_bytes(response.body)))
#| end
#| 
#| fn main() do
#|   spawn Hall(["A1"]) as halls("blue room")
#|   io.print(ask("POST", ["seats", "A1", "hold"], "ada"))     # => (200, "{\"seat\":\"A1\",\"number\":1}")
#|   io.print(ask("POST", ["seats", "A1", "hold"], "bob"))     # => (409, "A1 is taken")
#|   io.print(ask("GET", ["seats"], ""))                       # => (200, "{\"A1\":\"held\"}")
#|   io.print(ask("POST", ["seats", "A1", "pay"], "{\"seat\":\"A1\",\"number\":1}"))     # => (200, "\"ada\"")
#|   io.print(ask("POST", ["seats", "A1", "pay"], "no"))       # => (422, "that is no receipt")
#| end
```

With `fn main() do shop = spawn Shop(); link shop; time.sleep(time.infinity) end` in front it runs, and two terminals can fight over a seat:

```sh
$ curl -X POST localhost:8080/seats/A1/hold -d ada
{"seat":"A1","number":1}
$ curl -X POST localhost:8080/seats/A1/hold -d bob
A1 is taken
$ curl localhost:8080/seats
{"A1":"held","A2":"free","B1":"free","B2":"free"}
```

> The database of the last part is left out here, to keep it on one page: the `insert` goes into `Pay`, right before its
> `reply`.

## Who does what

Nobody wrote anything about threads, and still 500 people can be served concurrently. The `HttpServer` gives every request an
actor of its own. Those 500 run in parallel on all cores, and are only serialized in the mailbox of the hall, for the few
microseconds that a lookup in a map takes.

This is why the call to the [slow bank](slow-bank.md) must not be in the hall, and why it is no problem at all in `route`: that
runs in the actor of the request, and blocks nobody but Ada.

And if a request crashes, it is a 500 for one person. The hall does not even notice.

## Testing without a network

`route` is a plain function from a request to a response. So a unit test needs no port and no browser. It calls the function
with a request, and checks the response:

```eciton
#| fn route(request: Request) Response
#| fn route(Request(method: "GET", path: ["seats"], ..)), do: http.json({"A1": "free"})
#| fn route(_), do: http.status(404)
#| 
fn ask(method: String, path: List[String]) Response do
  route(http.Request(method:, path:, query: {}, headers: {}, peer: ""))
end

test "the map is for everybody, and other pages are not there" do
  assert.equal(strings.from_bytes(ask("GET", ["seats"]).body), Ok("{\"A1\":\"free\"}"))
  assert.equal(ask("GET", ["admin"]).status, 404)
end
```

And the most important test of this shop is the race condition of the first part, once more. Fifty people, one seat:

```eciton
#| actor Hall do
#|   state taken: Bool = false
#|   on Hold(who: String) Result[String, String] do
#|     if taken do return Err("taken") end
#|     reply Ok(who) with (taken: true)
#|   end
#| end
#| 
test "a seat is sold once, however many want it" do
  hall = spawn Hall()
  answers = tasks.map(1..50, n -> call Hold("guest #{n}") on hall) |> results.unwrap
  assert.equal(lists.length(lists.filter(answers, results.is_ok)), 1)
end
```

One rule of the hall is still not tested: who does not pay within ten minutes loses the seat. Nobody wants to wait ten minutes for a test.
`time.pause()` pauses the clock of a test, and it jumps to the next timer whenever all actors wait:

```eciton
#| HOLD = 600_000
#| actor Hall do
#|   state by: Option[String] = None
#|   on Hold(who: String) Result[String, String] do
#|     if by != None do return Err("taken") end
#|     cast Release on self after HOLD
#|     reply Ok(who) with (by: Some(who))
#|   end
#|   on Release, do: next with (by: None)
#| end
#| 
test "a seat is free again after ten minutes" do
  time.pause()
  hall = spawn Hall()
  assert.equal(call Hold("ada") on hall, Ok("ada"))
  time.sleep(HOLD - 1)
  assert.equal(call Hold("bob") on hall, Err("taken"))
  time.sleep(2)
  assert.equal(call Hold("bob") on hall, Ok("bob"))
end
```

## What to take along

- **Write down the requests first.** The routes are that table, once more.
- **The web is only the door.** `route` translates HTTP into messages, and the hall has the logic. So the hall can be tested without HTTP, and HTTP
  without a hall.
- **Use the right status code for a no**: 404 for "there is no such thing", 409 for "somebody was faster", 422 for "I do not understand".

## Try it yourself

To keep the code short, the receipts here still have the numbers 1, 2 and 3. [The last part](the-crash.md#the-numbers-of-the-holds)
said why that is a hole. Put `crypto.token()` in their place. What else gets simpler, now that nobody has to count?

On Friday at ten it works. At one minute past ten the first angry mail arrives. [Everybody watches](watching.md)

# Everybody watches

> *"I clicked on eleven seats. All eleven were taken. Your map is a lie."*

The map is not a lie, it is only stale. It was right when Kim opened the page, and in the first minute of the sale that is a
long time ago. It is the lesson of the [first part](one-seat.md) again: an answer is about the moment when it was given.

There it was enough to refuse her. Here we can do better, and tell her before she clicks.

## Asking again and again

The page could simply ask for the map every second, which is called *polling*. Let us count. 500 people watch, so that is 500
requests in a second, and nearly all of them hear that nothing has changed. Somebody who is unlucky still looks at a stale map
for a whole second.

It is not even a bad solution: for a page that changes once in a while, it is the best one. But here it has to be the other way
round, *push* instead of pull: the one that *knows* about a change sends it.

## The hall should not know them

The hall knows. So it could keep a list of all browsers, and send each change to all of them:

- It has to add everybody who comes, and take out everybody who goes.
- With each new kind of listener, a big screen in the foyer or a counter for the band, the hall changes.
- And selling seats, which must never go wrong, now stands right next to all of that.

A [topic](../guide/tasks.md#topics) sits in between, and decouples the two. This is *publish/subscribe*: the hall publishes to
the topic, and does not know if anybody listens. A subscriber gets the changes, and does not know who published it:

```eciton "The hall tells a topic"
struct Change do
  seat: String
  now: String
end

CHANGES: Topic[Change] = topics.topic("seats")

actor Hall do
  state sold: Map[String, String] = {}

  on Sell(seat: String, who: String) Result[Void, String] do
    if maps.has_key(sold, seat) do
      return Err("#{seat} is taken")
    end
    topics.publish(CHANGES, Change(seat:, now: "sold"))
    reply Ok() with (sold: maps.put(sold, seat, who))
  end
end

actor Screen do
  state lines: List[String] = []

  on Start do
    me = self
    topics.watch(CHANGES, change -> me |> cast Show(change))
  end

  on Show(change: Change) do
    next with (lines: lines + ["#{change.seat}: #{change.now}"])
  end

  on Lines List[String], do: lines
end

fn main() do
  hall = spawn Hall()
  foyer = spawn Screen()
  time.sleep(20)
  _ = call Sell("A1", "ada") on hall
  _ = call Sell("A1", "bob") on hall
  _ = call Sell("B2", "eve") on hall
  time.sleep(20)
  io.print(call Lines on foyer)      # => ["A1: sold", "B2: sold"]
end
```

`CHANGES` is typed, so nobody can publish anything but a `Change`. If the screen in the foyer crashes, the topic removes its
subscription. The hall never knew that there was one.

## From the hall to the browser

A browser can keep a connection open on which both sides can send at any time, a WebSocket. In Eciton each of them has an actor
of its own, and we have just written it: it is the `Screen`, only that it sends its lines out.

```eciton "An actor for each browser"
#| struct Change do
#|   seat: String
#|   now: String
#| end
#| 
#| CHANGES: Topic[Change] = topics.topic("seats")
#| registry halls: Hall
#| actor Hall do
#|   on Look Map[String, String], do: {"A1": "free"}
#| end
#| 
#| fn main(), do: io.print(route(http.Request(method: "GET", path: [], query: {}, headers: {}, peer: "")).status)
#| 
actor Watcher(socket: Address[WebSocket]) do
  on Start do
    me = self
    topics.watch(CHANGES, change -> me |> cast Show(change))
    cast Send(json.write(call Look on halls("blue room"))) on socket
  end

  on Show(change: Change), do: cast Send(json.write(change)) on socket

  on Received(_: String), do: None      # the page only listens
end

fn route(request: Request) Response
fn route(Request(method: "GET", path: ["live"], ..)) do
  http.websocket(socket -> spawn Watcher(socket))
end
fn route(_), do: http.status(404)
```

And in the page:

```js
const socket = new WebSocket(`ws://${location.host}/live`);
socket.onmessage = ({ data }) => paint(JSON.parse(data));
```

The two lines of `on Start` are in an order that matters. What if they were the other way round?

1. Kim gets the map. A1 is free.
2. A1 is sold. Nobody tells Kim, as she does not listen yet.
3. Kim listens.

She would look at a free A1 until she goes home. **Subscribe first, and get the snapshot after that.** Then it can happen that
she gets a change twice, and that does no harm, because the update is *idempotent*: applying it twice has the same result as
once. A seat that is sold twice over is sold.

There is a second trap. The function that `topics.watch` gets runs in an actor of its own. If it sent to the socket directly, a
change could arrive there *before* the snapshot, which is older and would paint over it. So it sends to the `Watcher`, and **only the
`Watcher` sends to the socket**. It handles one message after the other, and `Show` has to wait until `Start` is done: the snapshot is
always first.

## The one with the bad connection

One guest sits in a train, and the train is in a tunnel. What is sent to that phone piles up. Who is blocked by it?

- Not the hall. It only published to the topic.
- Not the others. Each has their own `Watcher`, with its own mailbox.
- Messages are only buffered for the one in the tunnel, and the buffer is bounded: a topic keeps up to 1,000 of them for
  a slow subscriber, and then drops the oldest.

Nobody had to plan for the tunnel. It follows from who has which actor. Ask of any design: *if this part gets slow, who
notices?* If the answer is "only that part", it is a good one.

## The sale is over

At the beginning of this chapter there was one map in one actor. Let us walk once more through what became of it:

```text
Browser ── a request ──┐
Browser ── a request ──┼── Hall ──┬── SQLite
   (asks the bank) ────┘          └── topic "seats" ──┬── Watcher ── Browser
                                                      ├── Watcher ── Browser
                                                      └── Screen in the foyer
```

- `Hall` decides, and never blocks.
- Blocking work runs in actors that have to wait anyway.
- What must not be lost is persisted before anybody hears "yes".
- What everybody wants to know is published to a topic.

None of that is about tickets. A booking of rooms, an auction or a game has the same picture.

## Summary

You built a program that sells every seat once, waits for a slow bank without making others wait, forgets nothing when it crashes, and shows everybody what
happens at the moment when it happens. Nearly everything in it is an idea of the chapters before: actors, messages, `Result`, supervisors and topics.

If you want to go on with it:

- **More than one computer.** With `registry halls: Hall across nodes` there is one hall for several machines, and topics can
  reach all of them: [Clustering](../guide/cluster.md).
- **A real program to read.** [chat](../examples/chat.md) has rooms, a database and a page, with tests.
- **Your own idea.** Before you begin: [Do you need an actor?](need-an-actor.md)

The shop is one long file so far. The next chapter splits a program into files: [Modules and testing](../guide/projects.md).

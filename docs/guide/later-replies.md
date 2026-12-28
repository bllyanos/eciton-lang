# Replies that come later

A server answers one message after the other. That is its strength, and it has a price: while it works on one, everybody else waits.

Imagine a doctor's office with one person at the desk. *"Please send me the report of last year."* If that person now goes to the cellar for half an hour, the phone rings and rings. There are two
ways out, and they are for two different cases.

## Somebody else does the work

The first is to send somebody else to the cellar. That is `delegate`:

```swarm reports.swr "A report that takes long"
fn build_report(id: Int) String do
  time.sleep(20)
  "report #{id}"
end

server Reports do
  state started: Int = 0

  on Report(id: Int) String, do: delegate build_report(id) with (started: started + 1)
  on Started Int, do: started
end

fn main() do
  reports = spawn Reports()
  io.print(call Report(7) on reports, call Started on reports)      # => report 7 1
end
```

An actor of its own works out the reply, and gives it to whoever waits. The server takes the next message at once. Whoever called notices nothing of it. For them it is a plain `call`.

If that actor crashes, whoever waits hears it, and the server goes on.

What is worked out over there gets a *copy* of what it needs, and cannot change the state. So `delegate` is right for work that only reads. If the result has to go into the state, the other actor sends a
message when it is done. [The bank is slow](../learn/slow-bank.md) shows that way, step by step.

## The answer is not there yet

The second case is another one: there is nothing to work out. The server just *cannot* answer yet, because something else has to happen first.

A hotel has three rooms. Five guests come. The first three get a key, and the other two sit down in the lobby. When somebody gives a key back, the first in the lobby gets it.

`from caller` gives a name to whoever waits for the reply. The server puts that into its state, as one would write a name on a list, and replies when it can, with `actors.reply`:

```swarm hotel.swr "Guests who wait in the lobby"
server Hotel(rooms: List[Int]) do
  state free: List[Int] = rooms
  state waiting: List[Caller[Int]] = []

  on Take Int from caller do
    match free do
      [room | rest] -> reply room with (free: rest)
      [] -> next with (waiting: waiting + [caller])      # no reply yet
    end
  end

  on Give(room: Int) do
    match hand_over(room, waiting) do
      Some(rest) -> next with (waiting: rest)
      None -> next with (waiting: [], free: free + [room])
    end
  end
end

# To the first who still waits. Somebody whose time was over gets nothing, so the next one does.
fn hand_over(room: Int, waiting: List[Caller[Int]]) Option[List[Caller[Int]]]
fn hand_over(_, []), do: None
fn hand_over(room, [first | rest]), do: if actors.reply(first, room) do Some(rest) else hand_over(room, rest) end

fn stay(hotel: Address[Hotel], guest: String) String do
  room = call Take on hotel
  time.sleep(5)
  cast Give(room) on hotel
  "#{guest} slept"
end

fn main() do
  hotel = spawn Hotel([101, 102, 103])
  guests = ["ada", "bob", "eve", "joe", "kim"]
  io.print(tasks.map(guests, g -> stay(hotel, g)))
  # => Ok(["ada slept", "bob slept", "eve slept", "joe slept", "kim slept"])
end
```

Look at `stay`, which is what a guest does. It is a plain `call Take on hotel`. There is no *if there is no room, try again in a second*. The guest asks, and has a room when the
answer comes, however long that takes.

Some things are worth a second look:

- `next with (waiting: waiting + [caller])` ends the handler *without* a reply. That is only possible because the handler has kept the caller for later.
- `actors.reply` says whether anybody was still waiting. A guest whose five seconds were over has left, and the room goes to the next one. Without that, it would be lost.
- If the hotel crashes, everybody in the lobby hears it at once, and nobody waits for nothing.

## Which one do I need?

Ask what the reply depends on:

- On **work** that takes long: `delegate`.
- On **somebody else** who has to do something first: `from`.

The [reference](../reference/actors.md#replying-later) has all the rules for both.

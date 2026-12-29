# Deferred replies

An actor processes one message after the other. That is its strength, and it has a price: while it works on one, all other callers wait.

Imagine a doctor's office with one person at the desk. *"Please send me the report of last year."* If that person now goes to the cellar for half an hour, the phone rings and rings. There are two
ways to defer a reply, which means to send it after the handler has ended, and they are for two different cases.

## Delegating a call

The first is to send somebody else to the cellar. That is `delegate`:

```terium reports.terium "A report that takes long"
fn build_report(id: Int) String do
  time.sleep(20)
  "report #{id}"
end

actor Reports do
  state started: Int = 0

  on Report(id: Int) String, do: delegate build_report(id) with (started: started + 1)
  on Started Int, do: started
end

fn main() do
  reports = spawn Reports()
  io.print(call Report(7) on reports, call Started on reports)      # => report 7 1
end
```

A new actor computes the reply, and sends it to the caller. The first one processes the next message at once. The caller notices nothing of it. For them it is a plain `call`.

If the new actor crashes, the caller is told, and the first one goes on.

The delegated function gets a *copy* of its arguments, and cannot update the state. So `delegate` is right for work that only reads. If the result has to go into the state, the other actor sends a
message when it is done. [The bank is slow](../learn/slow-bank.md) shows that way, step by step.

## Replying later

In the second case there is nothing to compute. The actor just *cannot* reply yet, because something else has to happen first.

A hotel has three rooms. Five guests come. The first three get a key, and the other two sit down in the lobby. When somebody gives a key back, the first in the lobby gets it.

`from caller` binds the caller, who waits for the reply, to a variable of the type `Caller`. The actor puts it into its state, as one would write a name on a waiting list, and replies when it can, with `actors.reply`:

```terium hotel.terium "Guests who wait in the lobby"
actor Hotel(rooms: List[Int]) do
  state free: List[Int] = rooms
  state waiting: List[Caller[Int]] = []

  on Take Int from caller do
    match free do
      [room | rest] -> if actors.reply(caller, room) do next with (free: rest) else next end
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

# Replies to the first caller who still waits. If a call has timed out, the next one gets the room.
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

Look at `stay`, which is what a guest does. It is a plain `call Take on hotel`. There is no polling, no *if there is no room, try again in a second*. The guest asks, and has a room when the
answer comes, however long that takes.

Some things are worth a second look:

- `next with (waiting: waiting + [caller])` ends the handler *without* a reply. That is only possible because the handler has bound the caller with `from`.
- `actors.reply` returns whether the caller was still waiting. A guest whose call has timed out, after five seconds, has left, and the room goes to the next one. Without that check, it would be lost. `Take` checks it too, as a guest can give up while the message is still in the mailbox. `reply room` would not say so.
- If the hotel crashes, all waiting callers are told at once, and nobody waits for nothing.

## Which one do I need?

Ask what the reply depends on:

- On **long-running work**: `delegate`.
- On **another event** that has to happen first: `from`.

The [reference](../reference/actors.md#deferred-replies) has all the rules for both.

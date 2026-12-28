# Address

**What it is:** the way to an actor. An `Address[Room]` leads to a server called `Room`, and the compiler knows from it which messages can be sent there. It has nothing of the server in it: no state, and no way to get at it.

If you come from Erlang or Elixir, it is a *pid* that knows whom it leads to.

## Getting one, and using it

```swarm
server Room do
  state guests: Int = 0

  on Enter, do: next with (guests: guests + 1)
  on Guests Int, do: guests
end

fn main() do
  room = spawn Room()
  cast Enter on room
  io.print(call Guests on room)      # => 1
end
```

There are four ways to get one: `spawn` gives it, `self` is your own, a [registry](../guide/registries.md) finds it by name, and somebody can send it to you.

## The kinds

| | |
| --- | --- |
| `Address[Room]` | a server called `Room` |
| `Address[Receiver]` | any server that keeps the [protocol](../guide/protocols-and-traits.md#protocols) `Receiver` |
| `Address` | some actor, and nobody knows which. `Down` has one like that. `actors.as(address, Room)` finds out |
| `Caller[Int]` | somebody who [waits for a reply](../guide/later-replies.md#the-answer-is-not-there-yet), and wants an `Int` |

## What is special

- **It is small, and can go everywhere**: into messages, into a state, into a map as a key. Two of them are equal if they lead to the same actor.
- **It can lead to nobody.** The actor may have ended since you got it. A `cast` then goes nowhere, and says nothing. A `call` crashes whoever asks, and says that nobody is there.
- **It is not a name.** When a supervisor starts a server again, that is another actor with another address. What should outlive a crash belongs into a registry.
- **It does not keep the actor alive.** An actor ends when it stops or crashes, and not when nobody has its address any more.

## Good habits

- **Keep names, and not addresses, for what lives long.** `rooms("lobby")` is right after a crash too.
- **If you keep addresses, `monitor` them**, and take them out on `Down`. [When something crashes](../guide/supervision.md#hearing-that-somebody-is-gone) shows how.
- **Give out the smallest one.** Who only has to tell something gets an `Address[Receiver]`, and can do nothing else with it.

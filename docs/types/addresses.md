# Address

**Representation:** an opaque reference to an actor, like a *pid* in Erlang and Elixir, but statically typed: an `Address[Room]` refers to a `Room` server, and the compiler checks which messages can be sent to it. It gives no access to the state of the server.

## Sending messages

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

There are four ways to obtain one: `spawn` returns it, `self` is that of the current actor, a [registry](../guide/registries.md) looks it up by key, and it can be received in a message.

## Kinds of addresses

| | |
| --- | --- |
| `Address[Room]` | a server called `Room` |
| `Address[Receiver]` | any server that implements the [protocol](../guide/protocols-and-traits.md#protocols) `Receiver` |
| `Address` | an actor of unknown type, as in `Down`. `actors.as(address, Room)` is a checked downcast |
| `Caller[Int]` | the caller of a pending `call`, to whom you can send a [deferred reply](../guide/later-replies.md#replying-later) of type `Int` |

## Semantics

- **It is a small value**, which can be sent in messages, stored in state, and used as a key of a map. Two addresses are equal if they refer to the same actor.
- **It can be stale.** The actor may have terminated in the meantime. A `cast` to it is silently dropped, and a `call` crashes the caller.
- **It does not survive a restart.** When a supervisor restarts a server, the new actor has a new address. For a stable identity, use a registry.
- **It does not keep the actor alive.** Actors are not garbage collected: an actor terminates when it stops or crashes, and not when its last address is gone.

## Best practices

- **For long-lived references, store the registry key and not the address.** `rooms("lobby")` still resolves after a restart.
- **If you store addresses, `monitor` them**, and remove them on `Down`. See [monitors](../guide/supervision.md#monitors).
- **Depend on protocols.** A server that only sends notifications should take an `Address[Receiver]`, and not the concrete server type (interface segregation).

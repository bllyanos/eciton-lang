# Several machines

Programs on several machines can work as one, like in Erlang. An actor sends messages to another wherever
that one runs, with the same `cast` and `call`, and names are the same on all of them.

**Most programs do not need this.** Several copies behind a proxy that share a Postgres are simpler, and
[`jobs`](storage.md#jobs) shares work among them. A cluster is for what lives in actors and has to be there
once: a chat room with guests on all machines, a game, a document that several people edit.

## Joining

```swarm
registry rooms: Room across nodes

server Room(name: String) do
  state said: List[String] = []
  on Say(text: String), do: next with (said: said + [text])
  on Said List[String], do: said
end

fn main() do
  cluster.join(cluster.Settings(
    find: cluster.dns("chat:7000"),
    secret: options.unwrap(system.env("CLUSTER_SECRET")),
  ))
  spawn Room("lobby") as rooms("lobby") unless taken
  cast Say("hello") on rooms("lobby")
  time.sleep(time.infinity)
end
```

- **`find` says where other nodes are**, and is asked again every 5 seconds. So a node that starts is found, and
  one that is gone is forgotten.
  - `cluster.dns("chat:7000")` takes all addresses of a name. In Docker Compose the name of a service leads to
    all its containers, and in Kubernetes that of a headless service to all its pods.
  - `cluster.fixed(["10.0.0.1:7000", "10.0.0.2:7000"])` is for machines that stay.
  - `pg.nodes(db)` of [swarm-pg](https://github.com/bllyanos/swarm-pg) is for programs that share a Postgres anyway: they
    find each other in a table.
  - Anything else is a function of yours that gives a `List[String]`.
- **All nodes have the same `secret`**, and nobody gets in without it. `openssl rand -hex 32` makes one. What goes
  between nodes is always encrypted, and there are no certificates to look after.
- **`port`** is where a node waits for others, 7000 if nothing is said. It only has to be open among the nodes.
- **`name`** is for people who read logs, and is the name of the machine if nothing is said.
- **`join` does not wait.** A node that is alone works, and goes on looking. For a program that should not begin
  alone there is `cluster.wait_for(2, 30_000)`, which gives an `Err` after 30 seconds.

## Names for all nodes

A registry `across nodes` is the same on every node: `rooms("lobby")` leads to one actor, wherever that is.

- An actor runs on the node that started it, and stays there. The others know its name a moment later, usually within
  a millisecond.
- `spawn Room(name) as rooms(name) unless taken` starts a room, unless some node has it already, and gives the
  address either way. If two nodes try at the same moment, one of them gets the name. Without `unless taken` the other
  one crashes, as always when a name is in use.
- A registry without `across nodes` belongs to its node. Its actors can still get messages from others that have
  their address.

What goes to another node has to mean something there. So functions, callers, tables and what C handed out cannot be
in a message of a server that is `across nodes`, and the compiler says so. Addresses can.

## When a node is gone

A node that ends says so, and one that is silent for 15 seconds counts as gone as well. Then on all others:

- whoever monitors an actor there gets `Down`, and a `call` that waits fails,
- its names are free again.

**Nothing moves on its own.** What was only in the memory of an actor is lost with its node, so keep in a database
what has to stay. Whoever needs the actor starts it again:

```swarm
#| registry rooms: Room across nodes
#| protocol Member do
#|   on Hear(text: String)
#| end
#| server Room(name: String) do
#|   on Join(who: Address[Member]), do: cast Hear("welcome") on who
#| end
server Guest(name: String) do
  on Start, do: cast Enter on self

  on Enter do
    room = spawn Room(name) as rooms(name) unless taken
    monitor room
    cast Join(self) on room
  end

  on Hear(text: String), do: io.print(text)

  # All guests of the room try, and one of them opens it.
  on Down(_, _), do: cast Enter on self after 200
end
```

- **Messages arrive once or not at all**, and in order between two actors. One that was on its way when a node went
  away is lost. Whoever has to know uses `call`.
- **When the net is torn apart, both sides go on**, so for a while a name can lead to two actors. When the nodes see
  each other again, the actor that has the name for longer keeps it. The other one stops, and whoever monitors it
  gets `Down` with the reason `another node has its name for longer`.
- A node that starts again is another one, so an old address never leads to a wrong actor.
- An actor that gets more messages than it can handle holds back whoever sends them, also from other nodes. So a slow
  node does not fill the memory of the others.

`examples/chat_cluster` is a whole program for this, with Docker Compose.

## Who is there

```swarm
server Watcher do
  on Start, do: cluster.watch(self)
  on NodeUp(node: cluster.Node), do: log.info("node joined", {"node": node.name})
  on NodeDown(node: cluster.Node), do: log.warn("node left", {"node": node.name})
end

fn where_is(address: Address) String do
  match cluster.node_of(address) do
    Some(node) -> node.name
    None -> "nowhere"
  end
end
```

- `cluster.nodes()` lists all nodes, this one first, and `cluster.node()` is this one.
- To run something on a certain node, start a server on each, `spawn Worker() as workers(cluster.node().name)`, and send
  it a message.

## Watching it

`swarm top` on any of the machines shows its node, and how it goes between that and the others:

```
NODE  (this is web-1)         LATENCY      SENT/S  RECEIVED/S   UNSENT
web-2                          0.4 ms      182 KB       96 KB        -
web-3                         38.0 ms       12 KB      9120 B     2 MB
```

The same is in the [metrics](production.md#numbers), with the other node as `node`:

| | |
| --- | --- |
| `swarm.cluster.nodes` | how many nodes this one sees, with itself |
| `swarm.cluster.latency` | seconds to a node and back, looked at every 5 seconds. It counts what waits in front as well |
| `swarm.cluster.sent`, `swarm.cluster.received` | bytes, before they are encrypted |
| `swarm.cluster.unsent` | bytes that wait to go there |

A program can also look at the whole cluster at once. An `observer` joins like any node, but may be another program than
the others, which do not count it: it is not in `cluster.nodes()`, nobody hears `NodeUp`, and it decides about no name.
`cluster.watch_reports` gives it what `swarm top` shows, for each node once a second:

```swarm
fn main() do
  cluster.join(cluster.Settings(
    find: cluster.dns("chat:7000"),
    secret: options.unwrap(system.env("CLUSTER_SECRET")),
    observer: true,
  ))
  cluster.watch_reports(report -> io.print("#{report.node.name} has #{report.memory / 1_000_000} MB"))
  time.sleep(time.infinity)
end
```

- The programs that it looks at need nothing for that, and do nothing for it while nobody watches.
- What counts in a report goes on from the start of the program. The difference between two is what happened in between, also
  if one got lost.
- `report.crashes` says why actors crashed: the place in the source, what the last one said, and how often. A reason can hold
  what somebody sent, like in the log.
- **It has the secret, so it is as trusted as any node.** Whoever gets into a dashboard on the internet is next to
  the cluster.

Two alarms are worth having: `nodes` is lower than it should be for a minute, and `unsent` grows. Ask every node: if one
sees three and another one two, the net between them is broken, and no node is gone.

A [trace](production.md#traces) goes on in the other node, so a slow request shows on which one it waited. Every line of
the log says which node wrote it, as in `[main@web-1]`.

## When something is wrong

| What happens | Where to look |
| --- | --- |
| A node does not join | The log says `cannot reach a node` with the reason, which is an address or a firewall, or `a node has another secret` |
| A message does not arrive | `a message differs between nodes`: they run [different versions](#new-versions). `a message cannot go to another node` says why |
| A call takes 5 seconds and fails | Its node may be silent, which counts as gone after 15 seconds. `swarm top` there shows whether the actor has too much to do |
| An actor ends by itself | `two nodes had the same name`: the net was torn apart, and the older one stayed |
| Where is this actor? | `io.inspect(address)` shows `Room#12@web-3`, and `cluster.node_of(address)` gives the node |

## New versions

Nodes can run different versions of a program for a while, so they can be replaced one after the other. When two
meet, they compare their messages: names, parameters, replies, and the types inside of them. What a handler does and
what a server keeps does not count.

- A message that is not the same on both cannot go there. The log says so at once, for the registries `across nodes`:
  `a message differs between nodes message=Room.Say node=web-2 here=Say(String) there=Say(String, Int)`.
- A `call` with such a message fails at once and says why. A `cast` is dropped, and the log says that.
- So a new message gets a new name, and the old one stays until all nodes know the new one.
- `strict: true` in the settings turns away a node with other messages.

Registries and servers are known by their module and name, so both programs need the same modules for what they share.

## Topics on all nodes

What an actor tells whoever wants to hear it is a [topic](tasks.md#topics), and one of `topics.across_nodes` reaches
the listeners of all nodes:

```swarm
struct Price do
  item: Int
  price: Decimal
end

PRICES: Topic[Price] = topics.across_nodes("prices")

fn forget_old_prices(cache: Table[Int, Decimal]) do
  topics.watch(PRICES, new -> tables.remove(cache, new.item))
end

fn change(item: Int, price: Decimal) do
  topics.publish(PRICES, Price(item:, price:))
end
```

- A value goes to each node once, and only to nodes where somebody listens.
- What one actor publishes comes in that order everywhere.
- A value can get lost: with the connection to a node, or if more than 16 MB wait for one. A node that joins hears
  what comes from then on. Whoever cannot live with that looks at the database when `NodeUp` comes, or now and then.
- If two versions of the program have different types for a topic, neither gets values of the other, and the log
  says so once.

## Limits

- Every node is connected with every other one. That is right for dozens in one data center, and not for hundreds or
  across continents.
- `link` and `under` are only for actors of the same node. Use `monitor` for others.
- A supervisor that is the same on all nodes cannot start a child with a name `across nodes`, as only the first
  node gets the name.
- A [trace](production.md) does not go on in those who listen to a topic.
- In a test there is no cluster, and a registry `across nodes` or a topic of `topics.across_nodes` works as any other.

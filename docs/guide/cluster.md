# Clustering

Programs on several machines can form a *cluster*, like in Erlang. Each running program is a *node*. An actor sends
messages to another on any node, with the same `cast` and `call`, and names in a registry can be the same on all of
them.

**Most programs do not need this.** Several instances behind a load balancer that share a Postgres are simpler, and
[`jobs`](storage.md#jobs) distributes work among them. A cluster is for what lives in actors and has to be there
once: a chat room with guests on all machines, a game, a document that several people edit.

## Node discovery

```eciton
registry rooms: Room across nodes

actor Room(name: String) do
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

- **`find` discovers the other nodes**, and is called again every 5 seconds. So a node that starts is found, and
  one that is gone is forgotten.
  - `cluster.dns("chat:7000")` takes all addresses of a DNS name. In Docker Compose the name of a service resolves to
    all its containers, and in Kubernetes that of a headless service to all its pods.
  - `cluster.fixed(["10.0.0.1:7000", "10.0.0.2:7000"])` is a static list.
  - `pg.nodes(db)` of [eciton-pg](https://github.com/bllyanos/eciton-pg) is for programs that share a Postgres anyway: they
    find each other in a table.
    - Anything else is a function of yours that returns a `List[String]`.
- **All nodes share the same `secret`**, which authenticates them. `openssl rand -hex 32` generates one. Do not
  think one up: whoever reaches the port can try guesses at home, as fast as their computers allow. The traffic
  between nodes is always encrypted, and there are no certificates to manage.
- **`port`** is where a node listens for others, by default 7000. It only has to be open among the nodes.
- **`name`** is for people who read logs, and is by default the host name of the machine.
- **`join` does not block.** A node that is alone works, and goes on looking. For a program that should not begin
  alone there is `cluster.wait_for(2, 30_000)`, which returns an `Err` after 30 seconds.

## Distributed registries

A registry `across nodes` is the same on every node: `rooms("lobby")` refers to one actor, whatever node it runs on.

- An actor runs on the node that started it, and stays there. The others know its name a moment later, usually within
  a millisecond.
- `spawn Room(name) as rooms(name) unless taken` starts a room, unless some node has it already, and returns the
  address either way. If two nodes try at the same moment, one of them gets the name. Without `unless taken` the other
  one crashes, as always when a name is in use.
- A registry without `across nodes` belongs to its node. Its actors can still get messages from others that have
  their address.

A message to another node is serialized, so it has to mean something there. Functions, callers, tables and pointers
from C cannot be in a message of an actor that is `across nodes`, and the compiler says so. Addresses can.

## Node failure

A node that ends says so, and one that is silent for 15 seconds counts as failed as well. Then on all others:

- actors that monitor an actor there get `Down`, and a `call` that waits fails,
- its names are free again.

**There is no automatic failover.** What was only in the memory of an actor is lost with its node, so keep persistent
data in a database. The actors that need the lost one start it again:

```eciton
#| registry rooms: Room across nodes
#| protocol Member do
#|   on Hear(text: String)
#| end
#| actor Room(name: String) do
#|   on Join(who: Address[Member]), do: cast Hear("welcome") on who
#| end
actor Guest(name: String) do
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

- **Messages arrive once or not at all** (*at-most-once delivery*), and in order between two actors. One that was on
  its way when a node failed is lost. If you have to know, use `call`.
- **In a network partition, both sides go on** (*split brain*), so for a while a name can refer to two actors. When the
  nodes see each other again, the actor that has the name for longer keeps it. The other one stops, and its monitors
  get `Down` with the reason `another node has its name for longer`.
- A node that restarts is a new one, so an old address never refers to a wrong actor.
- Backpressure works across nodes: an actor that gets more messages than it can handle slows down its senders, also
  those on other nodes. So a slow node does not fill the memory of the others.

`examples/chat_cluster` is a whole program for this, with Docker Compose.

## Listing nodes

```eciton
actor Watcher do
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
- To run something on a certain node, start an actor on each, `spawn Worker() as workers(cluster.node().name)`, and send
  it a message.

## Monitoring

`eciton top` on any of the machines shows its node, and the connections between that and the others:

```
NODE  (this is web-1)         LATENCY      SENT/S  RECEIVED/S   UNSENT
web-2                          0.4 ms      182 KB       96 KB        -
web-3                         38.0 ms       12 KB      9120 B     2 MB
```

The same is in the [metrics](production.md#metrics), with the other node as the attribute `node`:

| | |
| --- | --- |
| `eciton.cluster.nodes` | how many nodes this one sees, including itself |
| `eciton.cluster.latency` | round-trip time to a node in seconds, measured every 5 seconds. It includes the time in the send queue |
| `eciton.cluster.sent`, `eciton.cluster.received` | bytes, before they are encrypted |
| `eciton.cluster.unsent` | bytes in the send queue to that node |

A program can also look at the whole cluster at once. An `observer` joins like any node, but may be another program than
the others, which do not count it: it is not in `cluster.nodes()`, nobody gets `NodeUp`, and it has no vote about names.
`cluster.watch_reports` gives it what `eciton top` shows, for each node once a second:

```eciton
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

- The observed programs need no code for that, and have no overhead while nobody watches.
- The counters in a report are cumulative, from the start of the program. The difference between two reports is what
  happened in between, also if one got lost.
- `report.crashes` says why actors crashed: the place in the source, the last error message, and how often. A reason can
  contain user input, like in the log.
- **It has the secret, so it is as trusted as any node.** An attacker who gets into a dashboard on the internet is next to
  the cluster.

Two alerts are worth having: `nodes` is lower than it should be for a minute, and `unsent` grows. Check every node: if one
sees three and another one two, it is a network partition, and no node has failed.

A [trace](production.md#traces) continues on the other node, so a slow request shows on which one it waited. Every line of
the log says which node wrote it, as in `[main@web-1]`.

## Troubleshooting

| What happens | Where to look |
| --- | --- |
| A node does not join | The log says `cannot reach a node` with the reason, which is an address or a firewall, or `a node has another secret` |
| A message does not arrive | `a message differs between nodes`: they run [different versions](#rolling-upgrades). `a message cannot go to another node` says why |
| A call takes 5 seconds and fails | Its node may be silent, which counts as gone after 15 seconds. `eciton top` there shows whether the actor has too much to do |
| An actor ends by itself | `two nodes had the same name`: there was a network partition, and the older one stayed |
| Where is this actor? | `io.inspect(address)` shows `Room#12@web-3`, and `cluster.node_of(address)` gives the node |

## Rolling upgrades

Nodes can run different versions of a program for a while, so they can be replaced one after the other. When two
connect, they compare the signatures of their messages: names, parameters, replies, and the types inside of them. The
code of a handler and the state of an actor do not matter.

- A message that is not the same on both cannot go there. The log says so at once, for the registries `across nodes`:
  `a message differs between nodes message=Room.Say node=web-2 here=Say(String) there=Say(String, Int)`.
- A `call` with such a message fails at once and says why. A `cast` is dropped, and the log says that.
- So to stay backward compatible, give a changed message a new name, and keep the old one until all nodes know the new one.
- `strict: true` in the settings rejects a node with other messages.

Registries and actors are identified by their module and name, so both programs need the same modules for what they share.

## Distributed topics

A [topic](tasks.md#topics) is for publish/subscribe, and one of `topics.across_nodes` reaches
the subscribers on all nodes:

```eciton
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

- A value is sent to each node once, and only to nodes with subscribers.
- What one actor publishes arrives in that order everywhere.
- A value can get lost: with the connection to a node, or if more than 16 MB are queued for one. A node that joins gets
  what is published from then on. If that is not enough, read the database when `NodeUp` comes, or periodically.
- If two versions of the program have different types for a topic, neither gets values of the other, and the log
  says so once.

## Limits

- Every node is connected with every other one (a *full mesh*). That is right for dozens in one data center, and not for
  hundreds or across continents.
- `link` and `under` are only for actors of the same node. Use `monitor` for others.
- A supervisor that is the same on all nodes cannot start a child with a name `across nodes`, as only the first
  node gets the name.
- A [trace](production.md) does not continue in the subscribers of a topic.
- In a test there is no cluster, and a registry `across nodes` or a topic of `topics.across_nodes` works as any other.

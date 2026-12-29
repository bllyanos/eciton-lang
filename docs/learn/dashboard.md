# A dashboard that never waits

This is about a real program, written in Tetramorium. It shows the metrics of every machine in a cluster: CPU, memory, requests,
crashes, second by second in the browser. It is about what was planned, and about the bugs that only turned up in operation.

## The problem

Once a second, each machine reports. Out of that come charts, a list of events, and alerts on a phone if something is wrong. On
the way there are four that can be slow:

- the network to the machines,
- the disk where the history is stored,
- a browser on a bad connection,
- the service that sends messages to phones.

A dashboard is looked at when things go *wrong*. So the worst that could happen is that it blocks just then, because one of
these four is a part of what is going wrong.

## One for each that can be slow

```text
machines ── Scout ── Board ──── topic "news" ──┬── Viewer ── Browser
                       │                       ├── Viewer ── Browser
                       │                       └── Alarm ── Bell ── phone
                       └── Archive ── SQLite
```

| Actor | Looks after | If it gets slow |
| --- | --- | --- |
| `Scout` | the connection to the machines | reports come late |
| `Board` | the current state of everything | everybody notices. So it never blocks |
| `Archive` | storing the history | the history has a gap, and the live view goes on |
| `Viewer` | one browser | one browser |
| `Alarm` | is this worth waking somebody? | alerts come late |
| `Bell` | sending it, with retries | alerts come late |

`Board` is the heart, and it only sends asynchronously, with `cast` and `publish`. If the disk is full, `Archive` logs an error
and buffers the last points for later, while the charts in the browser go on moving.

That `Alarm` and `Bell` are two has the same reason. Sending can take ten seconds, and is retried for minutes. The actor that
decides what is worth an alert must not be blocked by that.

## Sums instead of steps

What should a machine report: "ten requests since the last time", or "5,310 requests since I started"?

The first one, a *delta*, looks handier, as it is what the chart needs. But if one report gets lost on the way, ten requests are
lost for ever. With the second one, a cumulative *counter*, it does not matter. The next report has all of it, and the chart
takes the difference:

```terium
struct Report do
  at: Int
  requests: Int
end

fn per_second(before: Report, now: Report) Float do
  (now.requests - before.requests) / (now.at - before.at)
end

fn main() do
  first = Report(at: 10, requests: 5_000)
  # The one at 11 got lost on the way.
  third = Report(at: 12, requests: 5_020)
  io.print(per_second(first, third))      # => 10.0
end
```

**Send the state, and not the change**, if a message may get lost. Electricity meters have worked like that for a hundred years.

## Four mistakes

It was tested, it ran, and it looked good. These were found only later, and some of them are old friends by now.

### The machine that was gone and there

If the connection to a machine was lost for a moment and came back, the dashboard went on saying *gone*.

Coming and going are two messages. The handler of `NodeDown` marked the machine as gone. The one of `NodeUp` checked if the
machine was known already, and if so, did nothing: it is there, after all. Nobody had thought of the state known *and* gone.

There is a trap right next to it. A machine that is gone disappears from the page after ten minutes, and that is a timer. If its
message only said "forget this machine", it would remove one that has long been back. That is [Ada's
alarm](ten-minutes.md#the-wrong-alarm), to the letter, and has the same answer: the timer says *which* absence it is about.

### The secret in the log

Alerts for phones go to a URL with a token in it, which is as good as a password. Nobody wrote it to the log. But when the
service could not be reached, the *error message* went there, and it quoted the whole URL.

Now the log only names the destination. And there is a test that tries a URL where nobody answers, and looks for the secret in the
error. Such a test is worth writing for every secret that you have.

### Nobody can log in

All tests passed. Then a real browser opened the page over plain HTTP, and the right password got a 403. Every time.

The pages had a header that asks browsers not to reveal which page a request comes from, for privacy (a referrer policy). The
server refused a form if it did not come from its own pages, for security. That protects against *CSRF*, forged requests from
other sites. Each one is best practice. Together they locked the door: the browser hid the origin, as it was told, and the
server saw a form from nowhere.

The tests never saw it, as they do not run in a browser.

### The line with teeth

The chart for all machines together looked like a saw. Each one has a data point every five seconds, but not at the same moment.
So now and then an interval had two points of a machine, and the next one had none.

It summed up the points that had *arrived* in the interval. What it needed was the *latest* point of each machine at that time:

```terium
fn together(said: List[List[(Int, Int)]], now: Int) Int do
  lists.map(said, points -> lists.filter(points, (at, _) -> at <= now))
    |> lists.filter_map(lists.last)
    |> lists.map((_, value) -> value)
    |> lists.sum
end

fn main() do
  a = [(1, 50), (6, 50), (11, 50)]
  b = [(4, 50), (10, 50), (14, 50)]      # the same, a little later
  io.print(lists.map([5, 10, 15], now -> together([a, b], now)))
  # => [100, 100, 100]
end
```

**When several clocks are involved, do not sum up what arrived. Ask what was true at that time.**

## What held

It is only fair to say what did not go wrong. The dashboard can be restarted, and the charts go on where they were. A phone
service that only answered with errors blocked nobody. And a machine that was there all the time does not "join" when only the
dashboard is new: it persists the list of machines, and after a start it waits for half a minute before it reports that one has
left.

That last one is worth a sentence of its own. **A program that starts knows nothing, and "I do not know" is not "it was not so".**

## What to take along

- **List what can be slow, and isolate each in its own actor.** The one in the middle never blocks.
- **Send counters, not deltas**, where messages can get lost.
- **After a start, find out before you report.**
- **Look for your secrets in all output**, above all in error messages.
- **Test the real thing in the real environment**, end to end. Two good rules can be a bad one together.

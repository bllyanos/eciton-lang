# Project: a deploy pipeline

Let us jump right in, and write a real program together! You will meet types with variants, functions with several clauses, `match`, modules
and tests. Here you only use them. The chapters after this one explain them properly.

We build the heart of a deploy pipeline. Somebody pushes a new version, it is built, it is tested, and if all of that passes, it
goes live. If anything fails, the old version stays where it is. You control it from the terminal:

```text
$ terium run
Commands: push <version>, pass, fail
v1 is live
> push v2
building v2, v1 is live
> pass
testing v2, v1 is live
> pass
v2 is live
```

A program like this is a *state machine*: it is always in exactly one state, and events move it to the next one. Once you look for them, you
find them everywhere: in orders, logins, connections, games and traffic lights.

| It is | Event | Then it is |
|---|---|---|
| Idle | push | Building |
| Building | pass | Testing |
| Testing | pass | Idle, and the new version is live |
| Building | fail | Idle, and the old version is live |
| Testing | fail | Idle, and the old version is live |

## A new project

You know how that goes:

```sh
$ terium new deploy
$ cd deploy
```

We do not need the greetings, so delete `src/greetings.terium` and `tests/greetings_test.terium`. What is in `src/main.terium` we write anew.

## The states

We begin with a type that says what the pipeline can be doing, and with another one for what can happen to it. Both go into a new file,
`src/pipeline.terium`:

```terium src/pipeline.terium "States and events"
## What the pipeline is doing. `live` is the version that users see.
pub type State =
  | Idle(live: String)
  | Building(version: String, live: String)
  | Testing(version: String, live: String)

## What can happen to it.
pub type Event =
  | Push(version: String)
  | Pass
  | Fail
```

Each of these types has a few *variants*. A `State` is `Idle`, `Building` or `Testing`, and nothing else, and every variant has its own fields. While
nothing runs, there is no `version` in the works, so `Idle` does not have that field. But all three have `live`, because something is live at any time.

`pub` makes a type public, so that other modules can use it. Without it, a definition is private to its file.

Many languages would use one object with an `is_building`, an `is_testing` and a `version` that is sometimes `null`. Then someday, both flags are
`true`. With variants there is no value for that, so it cannot happen.

## The transitions

Now the table from above. Each row becomes a line of code, a *clause* of the function `step`:

```terium src/pipeline.terium "The first try"
#| ## What the pipeline is doing. `live` is the version that users see, in every state.
#| type State =
#|   | Idle(live: String)
#|   | Building(version: String, live: String)
#|   | Testing(version: String, live: String)
#| 
#| ## What can happen to it.
#| type Event =
#|   | Push(version: String)
#|   | Pass
#|   | Fail
#| 
fn step(current: State, event: Event) Result[State, String]      # error: `step(Building(..), Push(..))`, `step(Testing(..), Push(..))` not covered
fn step(Idle(live), Push(version)), do: Ok(Building(version:, live:))
fn step(Building(version, live), Pass), do: Ok(Testing(version:, live:))
fn step(Testing(version, _), Pass), do: Ok(Idle(live: version))
fn step(Building(_, live), Fail), do: Ok(Idle(live:))
fn step(Testing(_, live), Fail), do: Ok(Idle(live:))
fn step(Idle(_), _), do: Err("nothing is running")
```

Read the second line like this: *when the pipeline is idle and somebody pushes a version, it starts to build that version, and what was live stays live.* The names
inside of the parentheses are *patterns*. They take a value apart, and bind its fields to variables. `_` is the *wildcard*: something is there, but we do not need
it. And `version:` is short for `version: version`.

A step can be refused, as there is nothing to pass while nothing runs. So `step` returns a `Result`: either `Ok` with the new state, or `Err` with a
reason.

But this does not compile! We have forgotten something, and the compiler tells us what:

```text
`step` is not exhaustive: `step(Building(..), Push(..))`,
`step(Testing(..), Push(..))` not covered
```

Somebody pushes a version while another one is still being
built or tested. That was no typing mistake. It is a question about the pipeline that nobody had asked yet, and we have to decide it. We say that there is one version at
a time:

```terium src/pipeline.terium "All transitions"
#| ## What the pipeline is doing. `live` is the version that users see, in every state.
#| pub type State =
#|   | Idle(live: String)
#|   | Building(version: String, live: String)
#|   | Testing(version: String, live: String)
#| 
#| ## What can happen to it.
#| pub type Event =
#|   | Push(version: String)
#|   | Pass
#|   | Fail
#| 
pub fn step(current: State, event: Event) Result[State, String]
pub fn step(Idle(live), Push(version)), do: Ok(Building(version:, live:))
pub fn step(Building(version, live), Pass), do: Ok(Testing(version:, live:))
pub fn step(Testing(version, _), Pass), do: Ok(Idle(live: version))
pub fn step(Building(_, live), Fail), do: Ok(Idle(live:))
pub fn step(Testing(_, live), Fail), do: Ok(Idle(live:))
pub fn step(Idle(_), _), do: Err("nothing is running")
pub fn step(Building(version, _), Push(_)), do: Err("still building #{version}")
pub fn step(Testing(version, _), Push(_)), do: Err("still testing #{version}")
```

Now every state has an answer to every event, and the compiler has checked it. Look at `live` as well: only one line changes it, the one
where the tests have passed. A version that fails can never go live.

## From text to events

The terminal gives us text, and `step` wants an `Event`. Two more functions for `src/pipeline.terium` translate between them:

```terium src/pipeline.terium "Text in, text out"
#| import strings
#| 
#| ## What the pipeline is doing. `live` is the version that users see, in every state.
#| pub type State =
#|   | Idle(live: String)
#|   | Building(version: String, live: String)
#|   | Testing(version: String, live: String)
#| 
#| ## What can happen to it.
#| pub type Event =
#|   | Push(version: String)
#|   | Pass
#|   | Fail
#| 
pub fn describe(current: State) String
pub fn describe(Idle(live)), do: "#{live} is live"
pub fn describe(Building(version, live)), do: "building #{version}, #{live} is live"
pub fn describe(Testing(version, live)), do: "testing #{version}, #{live} is live"

pub fn parse(line: String) Option[Event] do
  match line |> strings.trim |> strings.split(" ") do
    ["push", version] -> Some(Push(version))
    ["pass"] -> Some(Pass)
    ["fail"] -> Some(Fail)
    _ -> None
  end
end
```

- `|>` is the *pipe operator*. It passes a value on to the next function. `line |> strings.trim |> strings.split(" ")` reads as *take the
  line, trim the whitespace at its ends, and split it at the spaces*.
- `match` compares a value with patterns, and takes the first branch that matches. `["push", version]` matches a list of exactly two strings, of
  which the first is `"push"`.
- `parse` returns an `Option`. That is `Some(event)`, or `None` if the line is no command. There is no `null` in Tetramorium, so whoever calls `parse` has to handle
  both.

At the top of the file, `import strings` is needed too.

## Making it run

What is left is `src/main.terium`. It reads a line, makes a step, shows the new state, and starts over:

```shown src/main.terium "The program"
import deploy.pipeline
import io

fn main() do
  io.print("Commands: push <version>, pass, fail")
  run(pipeline.Idle(live: "v1"))
end

fn run(current: State) do
  io.print(pipeline.describe(current))
  io.write("> ")
  match io.read_line() do
    Some(line) -> run(handle(current, line))
    None -> io.print("Bye!")
  end
end

fn handle(current: State, line: String) State do
  match pipeline.parse(line) do
    Some(event) -> do
      match pipeline.step(current, event) do
        Ok(changed) -> changed
        Err(reason) -> do
          io.print("Not now: #{reason}.")
          current
        end
      end
    end
    None -> do
      io.print("I do not know that command.")
      current
    end
  end
end
```

There is no loop, and no variable that changes. `run` calls itself with the new state, which is called *recursion*. If the step was refused, or the line was no
command, that is simply the old one. When the input ends, because somebody pressed Ctrl-D, `run` calls nothing, and the program is over.

> Does that not overflow the stack? No. A call that is the very last thing in a function is a *tail call*, and it reuses the stack frame of
> its caller. It can go on for as long as you like. [Control flow](control-flow.md#recursion) has more on that.

Let us break something on purpose:

```sh
$ terium run
Commands: push <version>, pass, fail
v1 is live
> push v2
building v2, v1 is live
> pass
testing v2, v1 is live
> push v3
Not now: still testing v2.
testing v2, v1 is live
> fail
v1 is live
```

Version 2 failed its tests, and `v1` has been live the whole time.

## Testing the pipeline

`step` reads nothing and prints nothing, and its result depends only on its arguments. That is a *pure function*, and nothing is easier to test:

```shown tests/pipeline_test.terium "The transitions, tested"
import assert
import deploy.pipeline

test "a version that passes everything goes live" do
  building = pipeline.Building(version: "v2", live: "v1")
  testing = pipeline.Testing(version: "v2", live: "v1")
  assert.equal(pipeline.step(pipeline.Idle(live: "v1"), pipeline.Push("v2")), Ok(building))
  assert.equal(pipeline.step(building, pipeline.Pass), Ok(testing))
  assert.equal(pipeline.step(testing, pipeline.Pass), Ok(pipeline.Idle(live: "v2")))
end

test "a version that fails its tests never goes live" do
  testing = pipeline.Testing(version: "v2", live: "v1")
  assert.equal(pipeline.step(testing, pipeline.Fail), Ok(pipeline.Idle(live: "v1")))
end

test "only one version at a time" do
  building = pipeline.Building(version: "v2", live: "v1")
  assert.equal(pipeline.step(building, pipeline.Push("v3")), Err("still building v2"))
end
```

```sh
$ terium test
tests/pipeline_test.terium
  ok      a version that passes everything goes live
  ok      a version that fails its tests never goes live
  ok      only one version at a time
3 passed, 0 failed
```

This is a habit worth having: **pure functions decide, and side effects stay at the boundary of the program.** `pipeline.terium` decides, and `main.terium` talks to
the world.

The whole program is one of [the examples](../examples/deploy.md).

## Where this is going

In a real company, the events do not come from one terminal. A Git server pushes, a build machine reports, and ten people look at a web page, all at once.
Then the state needs one owner. In Tetramorium that is an *actor*, and here is a glimpse of it:

```terium "The same machine, as an actor"
#| ## What the pipeline is doing. `live` is the version that users see, in every state.
#| pub type State =
#|   | Idle(live: String)
#|   | Building(version: String, live: String)
#|   | Testing(version: String, live: String)
#| 
#| ## What can happen to it.
#| pub type Event =
#|   | Push(version: String)
#|   | Pass
#|   | Fail
#| 
#| pub fn step(current: State, event: Event) Result[State, String]
#| pub fn step(Idle(live), Push(version)), do: Ok(Building(version:, live:))
#| pub fn step(Building(version, live), Pass), do: Ok(Testing(version:, live:))
#| pub fn step(Testing(version, _), Pass), do: Ok(Idle(live: version))
#| pub fn step(Building(_, live), Fail), do: Ok(Idle(live:))
#| pub fn step(Testing(_, live), Fail), do: Ok(Idle(live:))
#| pub fn step(Idle(_), _), do: Err("nothing is running")
#| pub fn step(Building(version, _), Push(_)), do: Err("still building #{version}")
#| pub fn step(Testing(version, _), Push(_)), do: Err("still testing #{version}")
#| 
actor Pipeline do
  state now: State = Idle(live: "v1")

  on Tell(event: Event) Result[State, String] do
    match step(now, event) do
      Ok(changed) -> do
        reply Ok(changed) with (now: changed)
      end
      Err(reason) -> Err(reason)
    end
  end
end
#| 
#| fn main() do
#|   pipeline = spawn Pipeline()
#|   io.print(call Tell(Push("v2")) on pipeline)
#| end
```

It has a state, it receives an event, and it calls `step`, which has not changed at all. [Chapter 6](actors.md) is about this.

## Try it yourself

- Add a state `Canary` between `Testing` and going live, in which a few users see the new version already. Begin with the type, and let the compiler lead you to
  every place that has to know about it.
- Add an event `Rollback` that brings the previous version back. Which state has to remember it?

## Summary

Look at what you have used already: types with variants, functions with several clauses, `match`, `Option` and `Result`, modules, recursion,
and tests. You did not have to understand everything. The next chapters take one of these at a time, and begin with
[what most languages have in common](common.md).

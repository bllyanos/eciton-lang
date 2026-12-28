# A guessing game

Let us jump right in, and write a real program together! You will meet `match`, functions with several clauses, modules and tests.
Here you only use them. The chapters after this one explain them properly.

It is a classic for beginners. The program thinks of a number between 1 and 100. You guess. It says whether your guess was too small or too
big, and when you have it, how long it took you.

## A new project

You know how that goes:

```sh
$ amerta new guessing
$ cd guessing
```

We do not need the greetings, so delete `src/greetings.amt` and `tests/greetings_test.amt`. What is in `src/main.amt` we write anew.

## Reading a guess

The first part asks for a guess, and shows it again, to see that it arrived:

```amerta src/main.amt "Asks for a guess, and prints it"
import io

fn main() do
  io.print("Guess the number!")
  guess = io.read_line()
  io.print("You guessed: #{guess}")
end
```

`io.read_line()` waits for a line that somebody types. Run it, and type a number:

```sh
$ amerta run
Guess the number!
50
You guessed: Some("50")
```

It works, nearly. But what is that `Some` doing there?

There may be no next line. Somebody can press Ctrl-D, or the input is a file that has ended. Other languages give you an empty string
then, or `null`, and hope that you think of it. In Amerta it is a part of the type. `io.read_line` returns an `Option[String]`, and that is either
`Some("50")`, a string that is there, or `None`. Before we can use the string, we have to handle both cases:

```amerta src/main.amt "Both cases: a line, or none"
import io

fn main() do
  io.print("Guess the number!")
  match io.read_line() do
    Some(line) -> io.print("You guessed: #{line}")
    None -> io.print("Bye!")
  end
end
```

`match` compares a value with *patterns*, and takes the first branch that matches. `Some(line)` matches if there is a string, and binds it to
the variable `line`. What if we had forgotten the other case? Let us take it out:

```sh
$ amerta check
src/main.amt:8:3: match is not exhaustive: `None` not covered
 8 |   match io.read_line() do
   |   ^
```

This is a message you will come to like. A `match` has to be *exhaustive*, which means that it covers every case. A program that forgets one does not compile.

## A secret number

Now the program needs something to guess. The module `random` has a function that picks an integer from a range, and both ends are
included:

```amerta
secret = random.int(1, 100)
```

And now we compare them. This is what one would write first:

```amerta src/main.amt "This does not compile"
import io
import random

fn main() do
  secret = random.int(1, 100)
  io.print("Guess the number!")
  match io.read_line() do
    Some(line) -> if line == secret do io.print("You win!") end      # error: String and Int are never equal
    None -> io.print("Bye!")
  end
end
```

The compiler is right. What somebody types is a `String`, and the secret is an `Int`, and `"50"` is not `50`. In some languages this
compares them anyway, and is always false. Then you search for an hour.

So we have to parse the string into an integer. That can fail as well, as somebody may type `fifty`. And so `strings.parse_int` returns an
`Option` too:

```amerta
strings.parse_int("50")        # => Some(50)
strings.parse_int("fifty")     # => None
```

## Too small, too big

Every guess has one of four outcomes. It is too small, too big, right, or no number at all. In Amerta we can write
down exactly that, as a type with four *variants*:

```amerta
type Answer =
  | TooSmall
  | TooBig
  | Right
  | NoNumber
```

A value of the type `Answer` is one of these four variants, and nothing else. Now we need a function that takes a line and the secret, and
returns the right one. We put it into a module of its own, `src/game.amt`:

```amerta src/game.amt "The rules of the game"
import strings

pub type Answer =
  | TooSmall
  | TooBig
  | Right
  | NoNumber

pub fn judge(line: String, secret: Int) Answer do
  match line |> strings.trim |> strings.parse_int do
    None -> NoNumber
    Some(guess) when guess < secret -> TooSmall
    Some(guess) when guess > secret -> TooBig
    Some(_) -> Right
  end
end

pub fn say(answer: Answer) String
pub fn say(TooSmall), do: "Too small!"
pub fn say(TooBig), do: "Too big!"
pub fn say(Right), do: "You win!"
pub fn say(NoNumber), do: "That is no number."
```

There is a lot in these lines. One after the other:

- `pub` makes something public, so that other modules can use it. Without it, a definition is private to its file.
- `|>` is the *pipe operator*. It passes a value on to the next function. `line |> strings.trim |> strings.parse_int` reads as *take the
  line, trim the whitespace at its ends, and parse it as an integer*.
- `when` adds a *guard* to a branch of a `match`: a condition that has to be true as well.
- `_` is the *wildcard*. It matches anything. If the guess is neither smaller nor larger, it has to be right.
- `say` has four *clauses*, one for each variant. The signature stands once, above them. If there were a fifth variant, this would not
  compile until it has a clause too.

Why did we not write the sentences right into `judge`? Because now `judge` only decides and `say` only talks. We will be glad about that in a
moment.

## Once more, please

One guess is a short game. The program should ask again until the number is found. In other languages you would now write a loop,
with a variable that counts the guesses. In Amerta variables are immutable, so there is nothing to count up. Instead we use *recursion*: a function calls
itself with other arguments:

```shown src/main.amt "The whole game"
import guessing.game
import io
import random

fn main() do
  io.print("Guess the number! It is between 1 and 100.")
  play(random.int(1, 100), 1)
end

fn play(secret: Int, turn: Int) do
  io.write("> ")
  match io.read_line() do
    Some(line) -> do
      answer = game.judge(line, secret)
      io.print(game.say(answer))
      match answer do
        game.Right -> io.print("It took you #{turn} guesses.")
        game.NoNumber -> play(secret, turn)
        _ -> play(secret, turn + 1)
      end
    end
    None -> io.print("Bye!")
  end
end
```

`play` is one turn. After a wrong guess it calls itself with `turn + 1`, so the next turn has a number that is one higher. When the input was no
number, it goes on with the same `turn`: a typing mistake should not count. And after the right guess it calls nothing, so the game is
over.

> Does that not overflow the stack? No. A call that is the very last thing in a function is a *tail call*, and it reuses the stack frame of
> its caller. It can go on for as long as you like. [Control flow](control-flow.md#recursion) has more on that.

Let us play:

```sh
$ amerta run
Guess the number! It is between 1 and 100.
> 50
Too small!
> abc
That is no number.
> 75
Too big!
> 62
You win!
It took you 3 guesses.
```

## A test that does not have to guess

How do you test a program that thinks of another number every time? You do not. You test the part that decides, and that part takes the
secret as a parameter:

```shown tests/game_test.amt "The rules, tested"
import assert
import guessing.game

test "says how a guess compares" do
  assert.equal(game.judge("10", 50), game.TooSmall)
  assert.equal(game.judge("90", 50), game.TooBig)
  assert.equal(game.judge("50", 50), game.Right)
end

test "takes spaces, but no words" do
  assert.equal(game.judge(" 50 ", 50), game.Right)
  assert.equal(game.judge("fifty", 50), game.NoNumber)
end
```

```sh
$ amerta test
tests/game_test.amt
  ok      says how a guess compares
  ok      takes spaces, but no words
2 passed, 0 failed
```

That is why it was good to keep `judge` separate. It is a *pure function*: it reads no line and prints none, and its result depends only on
its arguments. So a test only has to call it. This is a habit worth having: **pure functions decide, and side effects stay at the boundary
of the program.** You will meet it again with actors.

The whole game is one of [the examples](../examples/guessing.md).

## Try it yourself

- The program could say `Hot!` when a guess is off by three or less. What has to change in `Answer`, and what does the compiler say
  until everything knows about it?
- Let somebody give up by typing `quit`. Should `judge` know about that?

## Summary

Look at what you have used already: `match` and `Option`, a type of your own, functions with several clauses, modules, recursion,
and tests. You did not have to understand everything. The next chapters take one of these at a time, and begin with
[what most languages have in common](common.md).

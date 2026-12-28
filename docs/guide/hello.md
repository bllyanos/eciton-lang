# Hello, world!

It is a tradition to say hello to the world in every new language. We will not break it.

Make a file called `hello.swr`. All files of swarm end in `.swr`:

```swarm hello.swr "A program that prints a greeting"
import io

fn main() do
  io.print("Hello, world!")      # => Hello, world!
end
```

Save it, and run it:

```sh
$ swarm run hello.swr
Hello, world!
```

Congratulations, you have written a swarm program!

## What is in there

Let us look at the pieces. The most important one is this:

```swarm
fn main() do

end
```

`fn` makes a function. The one called `main` is special: a program starts there, and ends when it is over. What a function does
stands between `do` and `end`. Between the parentheses would be what it takes, but `main` takes nothing.

Inside of it there is one line that does all the work: `io.print("Hello, world!")`. `io` is a *module*, and `print` one of its
functions. A module of the library has to be imported before it is used, and that is what `import io` at the top is for.

There are no semicolons. A line ends where it ends. What is inside of a block is moved in by two spaces, and if you do not feel like
counting, `swarm format hello.swr` does it for you. There is one style, and nothing to set up, so nobody has to argue about it.

## Giving something a name

A program that always says the same gets boring. So let us greet somebody:

```swarm hello.swr "A greeting for somebody"
import io

fn main() do
  name = "Ada"
  io.print("Hello, #{name}!")      # => Hello, Ada!
end
```

`name = "Ada"` gives the text a name, and `#{name}` puts it into another text. We did not say that `name` is a text. The compiler finds
that out by itself.

## A first mistake

What happens if we get it wrong? Let us write `totl` where we mean `total`:

```swarm hello.swr "A name that is not there"
fn main() do
  total = 3
  io.print(totl)      # error: `totl` is not defined
end
```

Nothing runs. swarm looks at the whole program first, and only starts it if everything fits. You will see many of these messages. They
name the file, the line and the column, show the place, and often say what to write instead. For example, here is what it says
about a name that nobody uses:

```sh
$ swarm run hello.swr
hello.swr:2:3: `total` is never used. Take it out, write `_` for it, or end the line with `# --ignore`
 2 |   total = 3
   |   ^
```

That is a mistake here and no warning, because it often is one: you meant to use it. If you did not, the message says how to tell the
compiler.

## Compiling and running

You may have wondered where the program went that was compiled. There is none. `swarm run` compiles everything in memory, which takes a
few milliseconds, and runs it at once. The result is machine code, as in Rust or Go, but there is no second step to think about.

If you want a file to give to somebody else, `swarm build` makes [one](production.md#a-program-as-one-file).

One file is enough for a small program. Real ones have more, and tests. That is what a [project](first-project.md) is for.

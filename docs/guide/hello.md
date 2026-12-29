# Hello, world!

It is a tradition to say hello to the world in every new language. We will not break it.

Make a file called `hello.terium`. All files of Tetramorium end in `.terium`:

```terium hello.terium "A program that prints a greeting"
import io

fn main() do
  io.print("Hello, world!")      # => Hello, world!
end
```

Save it, and run it:

```sh
$ terium run hello.terium
Hello, world!
```

Congratulations, you have written a Tetramorium program!

## Anatomy of a program

Let us look at the pieces. The most important one is this:

```terium
fn main() do

end
```

`fn` defines a function. The one called `main` is special: it is the entry point of a program, and the program ends when `main`
returns. The body of a function stands between `do` and `end`. Its parameters go between the parentheses, but `main` has none.

Inside of it there is one line that does all the work: `io.print("Hello, world!")`. `io` is a *module*, and `print` one of its
functions. A module of the library has to be imported before it is used, and that is what `import io` at the top is for.

There are no semicolons. A line ends where it ends. The body of a block is indented by two spaces, and if you do not feel like
counting, `terium format hello.terium` does it for you. There is one style, and nothing to configure, so nobody has to argue about it.

## Variables

A program that always says the same gets boring. So let us greet somebody:

```terium hello.terium "A greeting for somebody"
import io

fn main() do
  name = "Ada"
  io.print("Hello, #{name}!")      # => Hello, Ada!
end
```

`name = "Ada"` binds the string to a variable, and `#{name}` inserts it into another string. That is called *string interpolation*. We did
not say that `name` is a `String`. The compiler infers it.

## A first compiler error

What happens if we get it wrong? Let us write `totl` where we mean `total`:

```terium hello.terium "A name that is not there"
fn main() do
  total = 3
  io.print(totl)      # error: `totl` is not defined
end
```

Nothing runs. Tetramorium checks the whole program at compile time, and only starts it if there are no errors. You will see many of these messages. They
name the file, the line and the column, show the place, and often say what to write instead. For example, here is what it says
about an unused variable:

```sh
$ terium run hello.terium
hello.terium:2:3: `total` is never used. Take it out, write `_` for it, or end the line with `# --ignore`
 2 |   total = 3
   |   ^
```

That is an error here and not a warning, because it often is a real mistake: you meant to use it. If you did not, the message says how to tell the
compiler.

## Compiling and running

You may have wondered where the compiled executable went. There is none. `terium run` compiles everything in memory, which takes a
few milliseconds, and runs it at once. The result is machine code, as in Rust or Go, but there is no separate build step to think about.

If you want an executable to give to somebody else, `terium build` makes [one](production.md#building-an-executable).

One file is enough for a small program. Real ones have more, and tests. That is what a [project](first-project.md) is for.

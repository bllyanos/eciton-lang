# Files and names

A program is text in UTF-8, in files that end in `.swr`. Every file is a [module](modules.md).

## Lines

A new line ends a statement, except

- inside of `( )` and `[ ]`,
- after an operator or a comma,
- before a line that starts with `|>` or `.`.

`;` can stand between two statements on one line. Indentation means nothing to the compiler, and
`swarm format` takes care of it.

A block is what stands between `do` and `end`. A function on one line has `, do:` and one statement
instead.

## Names

| What | How it is written |
| --- | --- |
| variables, functions, fields, modules | a small letter or `_` first, like `find_user` |
| types, shapes, servers, messages, traits | a capital letter first, like `FindUser` |
| constants of a file | like either of the others, usually all in capitals: `LIMIT` |

Letters can be of any language. `_` alone is a place for a value nobody needs. The words that cannot be
names are in [Keywords](keywords.md).

A name counts until the end of its block, and from the line that gives it a value. Functions and types
can be used before the line that declares them. A name can get another value, also in an inner block,
where it means that until the block ends:

```swarm
n = 1
if n == 1 do
  n = 2
  io.print(n)      # => 2
end
io.print(n)        # => 1
```

A name nobody uses does not compile, unless its line ends with `# --ignore`. A reason can follow.
Parameters may stay unused.

## Values that are written out

```swarm
42                      # => 42
1_000_000               # => 1000000
0xff                    # => 255
0b1010                  # => 10
2.5e3                   # => 2500.0
true                    # => true
"a \"text\" of #{40 + 2}"      # => "a \"text\" of 42"
'no #{value} in here'   # => "no #{value} in here"
b"\x89PNG"              # => b"\x89PNG"
[1, 2]                  # => [1, 2]
{"a": 1}                # => {"a": 1}
(1, "a")                # => (1, "a")
```

In a text, `\n`, `\t`, `\r`, `\0`, `\"`, `\\` and `\u{1f44b}` stand for what cannot be written as it is,
and `\#{` is ordinary text. In `b"..."`, `\xff` is any byte. A backslash before any other letter or digit
is a mistake, so that none gets lost.

In `r"..."` everything stands for itself, also a backslash and `#{`. That suits patterns and the paths
of Windows. If there are quotes in it, it stands between `r"""` and `"""`:

```swarm
r"\d+ #{x}"             # => "\\d+ #{x}"
r"""say "hi"\n"""       # => "say \"hi\"\\n"
```

`html"..."` and `html"""..."""` are a piece of a [page](../guide/web.md#pages), of the type `Html` in the module
`html`. Everything that `#{...}` puts in there is text and never a tag, unless it is an `Html` itself:

```swarm
html"<b>#{"1 < 2"}</b>"  # => Html("<b>1 &lt; 2</b>")
```

A text over several lines stands between `"""`. It loses the indentation that all of its lines have:

```swarm
text = """
  Dear Ada,
    welcome
  """
io.print(text)
```

```output
Dear Ada,
  welcome
```

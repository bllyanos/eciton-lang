# Files and identifiers

Source files are UTF-8, with the extension `.terium`. Every file is a [module](modules.md).

## Lines

A newline ends a statement, except

- inside of `( )` and `[ ]`,
- after an operator or a comma,
- before a line that starts with `|>` or `.`.

`;` separates two statements on one line. Indentation is not significant, and `terium format` takes care of it.

A block is delimited by `do` and `end`. A function on one line has `, do:` and one statement instead.

## Identifiers

| Kind | Spelling |
| --- | --- |
| variables, functions, fields, modules | start with a lowercase letter or `_`, like `find_user` |
| types, variants, actors, messages, traits | start with an uppercase letter, like `FindUser` |
| constants | either of the two, by convention all uppercase: `LIMIT` |

Letters can be of any script. `_` alone is a wildcard that discards a value. Reserved words are in
[Keywords](keywords.md).

Variables are lexically scoped: a binding is in scope from its line to the end of its block. Functions and types
can be used before their declaration. A second binding of the same name shadows the first one, and in an inner
block only until that block ends:

```terium
n = 1
if n == 1 do
  n = 2
  io.print(n)      # => 2
end
io.print(n)        # => 1
```

An unused variable does not compile, unless its line ends with `# --ignore`. A reason can follow. Unused
parameters are allowed.

## Literals

```terium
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

Strings have the escape sequences `\n`, `\t`, `\r`, `\0`, `\"`, `\\` and `\u{1f44b}`, and `\#{` is a literal
`#{`. In `b"..."`, `\xff` is any byte. An unknown escape sequence, a backslash before any other letter or digit,
is an error.

`r"..."` is a raw string, without escape sequences and interpolation. That suits regular expressions and Windows
paths. If it contains quotes, it is delimited by `r"""` and `"""`:

```terium
r"\d+ #{x}"             # => "\\d+ #{x}"
r"""say "hi"\n"""       # => "say \"hi\"\\n"
```

`html"..."` and `html"""..."""` are [HTML templates](../guide/web.md#html-templates), of the type `Html` in the
module `html`. Every value interpolated with `#{...}` is escaped, unless it is an `Html` itself:

```terium
html"<b>#{"1 < 2"}</b>"  # => Html("<b>1 &lt; 2</b>")
```

A multi-line string is delimited by `"""`. The common indentation of its lines is removed:

```terium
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

# Comments and documentation

| Comment | Purpose |
| --- | --- |
| `# text` | an ordinary line comment |
| `## text` | a doc comment for the declaration right below it |
| `# text` at the top of a file | documents the module, if an empty line follows |
| `# --ignore: reason` | allows an unused variable on this line |

```terium
## What several of the same cost. `price` is in cents.
##
## ```terium
## 10 * 3      # => 30
## ```
pub fn total(price: Int, count: Int) Int, do: price * count
```

Doc comments are Markdown. Editors show them on hover, `reflection` can read those of types and fields, and
`terium docs` generates pages from them. A function with several clauses has one doc comment, above the first.

## Documentation pages

`terium docs --serve` serves them at `http://localhost:4400`, and rebuilds them when a file has changed.
`terium docs [folder] [to]` writes them into a folder, and `terium docs --check` only reports problems.

- Every module gets a page with its public API.
- `README.md` is the first page. With a `docs/contents.md`, the pages listed there come instead.
- `docs/contents.md` starts with `# Name`. Each `## Title` begins a section of the site with its own sidebar,
  `### Title` a group in there, and `- [Title](guide/start.md)` is a page in `docs/`.
- `### [Title](guide/start.md)` is a chapter: a page with a number, like *3.*, and the pages below it
  are *3.1.*, *3.2.* and so on.
- `- [sqlite](library/sqlite.md)` is the page of a module of the library. If there is such a line, the site only has the modules that
  are listed, and links lead to this site for the others. Without one, it has the whole library.
- `- [pg](modules/pg.md)` does the same for the main module of a package that the project depends on.
- The page of a module has a summary of its declarations, and `</>` next to a name links to the source.
- `docs/home.md` is a full-width landing page, before all others. `docs/home.css` and `docs/home.js`
  belong to it. It can contain HTML, as every page can, and its code blocks are checked like any other.
- Projects in `examples/` are shown with their full source code.
- A name in `` `backticks` `` links to its documentation, like `lists.map` does here.

## Code blocks

A code block with the language `terium` is compiled like a program, and errors are reported. So
examples cannot go stale unnoticed:

- Imports of the library can be omitted. Statements outside of a declaration belong to `main`, and `?` works there.
- `# => value` at the end of a line is the expected value of the expression, or its output. The program is run to
  compare it. A block with the language `output` that follows is compared with everything that is printed.
- `# error: message` expects a compile error on that line, with this message.
- A line that starts with `#| ` is compiled, but hidden on the page.
- Tests in a block are run.

A block without a language, or with another one, is only shown. Two of those have a style of their own: `sh` is a
terminal session, where a line that starts with `$ ` is a command, and `shown` is Tetramorium code that cannot be checked
in isolation, as it needs other files.

The language can be followed by a file name and a caption in quotes. The block then becomes a numbered listing, and
the numbers continue through all pages of a chapter:

~~~text
```terium src/main.terium "Says hello"
~~~

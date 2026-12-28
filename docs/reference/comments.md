# Comments and documentation

| Comment | What it is for |
| --- | --- |
| `# text` | whoever reads the code |
| `## text` | describes the declaration right below it |
| `# text` at the top of a file | describes the module, if an empty line follows |
| `# --ignore: reason` | allows a name on this line that nobody uses |

```swarm
## What several of the same cost. `price` is in cents.
##
## ```swarm
## 10 * 3      # => 30
## ```
pub fn total(price: Int, count: Int) Int, do: price * count
```

What stands after `##` is Markdown. Editors show it, `reflection` can read that of types and fields, and
`swarm docs` makes pages of it. A function with several versions is described once, above the first.

## Pages of a project

`swarm docs --serve` shows them at `http://localhost:4400`, and makes them anew when a file has changed.
`swarm docs [folder] [to]` writes them into a folder, and `swarm docs --check` only says what is wrong.

- Every module gets a page with all that is `pub`.
- `README.md` is the first page. With a `docs/contents.md`, the pages listed there come instead.
- `docs/contents.md` starts with `# Name`. Each `## Title` begins a part of the site with a menu of its own,
  `### Title` a group in there, and `- [Title](guide/start.md)` is a page in `docs/`.
- `### [Title](guide/start.md)` is a chapter: a page of its own with a number, like *3.*, and the pages below it
  are *3.1.*, *3.2.* and so on.
- A module comes with a summary of what is in it, and `</>` next to a name leads to its code.
- `docs/home.md` is a front page over the whole width, before all others. `docs/home.css` and `docs/home.js`
  belong to it. HTML can stand in there as in every page, and its code is checked like any other.
- Projects in `examples/` are shown with all of their code.
- A name in `` `backticks` `` leads to its description, like `lists.map` does here.

## Code in a text

A block of code that is marked as `swarm` is checked like a program, and pages say so if it is wrong. So
examples cannot get old without anybody noticing:

- Imports of the library can be left out. What is no declaration belongs to `main`, and `?` works there.
- `# => value` at the end of a line says what comes out of it. The program is run then, to compare. So it
  is with a block marked as `output` that follows, for everything that is printed.
- `# error: message` says that the line does not compile, and why.
- A line that starts with `#| ` belongs to the program, and is not shown.
- Tests in a block are run.

A block without a mark, or with another one, is only shown. Two of those look different: `sh` is for a terminal, where a line that
starts with `$ ` was typed, and `shown` is code of swarm that cannot be checked alone, as it needs other files.

Behind the mark can stand the name of a file, and a sentence between quotes. The block then becomes a listing, with a number that goes on
through all pages of a chapter:

~~~text
```swarm src/main.swr "Asks for a guess"
~~~

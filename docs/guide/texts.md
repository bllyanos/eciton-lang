# Translations

Your shop speaks English, and now it should speak Indonesian too. Somebody translates the texts, and has never seen your code.
Next week a new text comes in, and one of the two files does not get it.

In Tetramorium the compiler finds that. The texts are in the folder `locales`, beside `src`, with a YAML file for each language:

```yaml
# locales/en.yaml
welcome: "Hello, {name}!"
cart:
  zero: "Your cart is empty"
  one: "{count} item"
  other: "{count} items"
```

```yaml
# locales/id.yaml
welcome: "Halo, {name}!"
cart: "{count} barang"
```

`import texts` gives you a module with a function for every text:

```text
import io
import locales
import texts

fn main() do
  indonesian = locales.Locale(tag: "id-ID")
  io.print(texts.welcome(indonesian, name: "Ana"))   # Halo, Ana!
  io.print(texts.cart(indonesian, count: 1500))      # 1.500 barang
end
```

These are functions like any other. Your editor completes them, and *go to definition* leads to the text.

## What the compiler checks

- A text that is missing in one of the languages: `locales/id.yaml: this has no welcome, and locales/en.yaml does`
- A value that a translation forgot, or wrote in another way, like `{nama}` for `{name}`
- A name in your code that no text has, and a value that you did not pass

So a program that compiles has all of its texts, in all of its languages. They are a part of the program, and `terium build` puts them
into its file.

## Values

Every value is passed with its name, because languages put them in different orders. A value is a `String`: how a price or a date looks
depends on the language too, so format it with [`locales`](locales.md) first:

```text
texts.total(locale, price: locales.money(locale, price, "IDR"))
```

A brace that belongs to the text is written twice: `{{`.

## Singular and plural

`{count}` is special. It is an `Int`, it is written like numbers are in that language, and it chooses the form of the text:

| Form | When |
| --- | --- |
| `zero` | for 0, if you write it |
| `one` | for one thing, by the rules of the language |
| `other` | for everything else |

English has another form for one thing, so the compiler asks for `one`. Indonesian, Thai and Vietnamese have not, and a single text is
enough. In Filipino `one` also stands for 2, 3 and 5, and the module knows that.

## Which languages?

A file has the name of a language, like `id.yaml`, or of a [locale](locales.md), like `en-GB.yaml`. `texts.offered()` returns all that
your program has, which is what `locales.choose` needs to find the one that a browser asks for:

```text
fn locale_of(request: Request) Locale do
  wanted = maps.get(request.headers, "accept-language") |> options.unwrap_or("")
  locales.choose(wanted, texts.offered())
end
```

Somebody with a locale that has no file gets the nearest one, so `en.yaml` is also for Singapore. If there is none in that language,
it is the first of `texts.offered()`: English, or else the first by the alphabet.

A package can have a folder `locales` of its own, and its `import texts` leads there.

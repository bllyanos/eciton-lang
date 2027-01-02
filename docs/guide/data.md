# JSON, YAML, CSV and validation

Inside of your program, everything has a type. Outside of it, nothing has. A request comes from a browser, or from somebody who only pretends to be one, and all you get is a string. This chapter is about the boundary between the two: how to decode
input into typed values, how to validate it, and where to [store it](storage.md).

There is one idea behind all of it. **Validate once, at the boundary, and make a type of it.** This is also known as *parse, don't validate*. After that, no other code has to check again whether the age is really a number.

## Decoding into types

`json.read` and `yaml.read` decode (*deserialize*) a string into a type that is known at compile time. What
does not match the type is an `Err` that says where:

```eciton
struct User do
  @json.Name("userName")
  name: String
  age: Int
  email: Option[String]
  role: String = "member"
end

fn user_of(text: String) Result[User, String], do: json.read(text)

fn main() do
  io.print(user_of("""{"userName": "Ada", "age": 36}""") |> results.is_ok)      # => true
  io.print(user_of("""{"userName": "Ada", "age": "x"}"""))                      # => Err("age: expected an integer, got \"x\"")
  io.print(json.write(User(name: "Ada", age: 36, email: None)))                      # => {"userName":"Ada","age":36,"email":null,"role":"member"}
end
```

- A missing field gets its default value, or `None` if it is an `Option`. Otherwise it is an error.
- Fields that the type does not have are ignored.
- A `Decimal` keeps every digit, and a number that overflows a `U8` is an error.
- `Bytes` are a base64 string there, as neither JSON nor YAML has a type for binary data.
- `@json.Name` and `@yaml.Name` give a field or a variant another name there, for decoding and encoding.
- A sum type has the name of its variant in `type`: `{"type":"Paid","amount":5}`. A variant
  without fields is only its name.

### Missing or null

For an `Option[String]`, a missing field and `null` are both `None`. Mostly that is what a program wants. A
`PATCH` request has to tell them apart: a missing field stays as it is, and `null` removes the value. For this,
the field is an `Option[Option[String]]`:

```eciton
struct User do
  name: String
  email: Option[String]
end

struct Changes do
  name: Option[String]
  email: Option[Option[String]]
end

fn apply(user: User, changes: Changes) User do
  User(name: options.unwrap_or(changes.name, user.name), email: options.unwrap_or(changes.email, user.email))
end

fn patch(user: User, body: String) Result[User, String] do
  changes: Changes = json.read(body)?
  Ok(apply(user, changes))
end

fn main() do
  ada = User(name: "Ada", email: Some("ada@example.com"))
  io.print(patch(ada, """{"name": "Ada L."}"""))      # => Ok(User { name: "Ada L.", email: Some("ada@example.com") })
  io.print(patch(ada, """{"email": null}"""))         # => Ok(User { name: "Ada", email: None })
  io.print(json.write(Changes(name: None, email: None)))        # => {"name":null}
  io.print(json.write(Changes(name: None, email: Some(None))))  # => {"name":null,"email":null}
end
```

| The field in JSON or YAML | `Option[String]` | `Option[Option[String]]` |
| --- | --- | --- |
| is missing | `None` | `None` |
| is `null` | `None` | `Some(None)` |
| is `"x"` | `Some("x")` | `Some(Some("x"))` |

- Encoding follows the same rule: `None` of an `Option[Option[A]]` leaves the field out, and `Some(None)` writes `null`. So
  a value that is written and read again is the same. A default value other than `None` would break that, as it takes the
  place of a missing field.
- The rule is about the fields of structs and variants. An item of a list cannot be missing, so there `null` always is `None`.
- In a form, an empty field and a missing one are both `None`.

## Validation

A type says what is in a value, and a validation rule says which values are valid:

```eciton
@validations.Email
newtype Email = String

struct SignUp do
  @validations.Min(Fixed(3))
  @validations.Max(Config("MAX_NAME_LENGTH"))
  name: String
  email: Email
end

fn main() do
  look = key -> if key == "MAX_NAME_LENGTH" do Some(20) else None end
  data: Result[SignUp, List[Problem]] = validations.json("""{"name": "Al", "email": "nobody"}""", look)
  match data do
    Ok(found) -> io.print("welcome", found.name)
    Err(problems) -> problems |> lists.for_each(p -> io.print(p.path, "-", p.message))
  end
end
```

```output
name - needs at least 3 characters, and has 2
email - is no email address
```

- **The error has all problems**, not only the first one. The rules are checked once
  every field has the right type.
- `Min` and `Max` limit a number, or the length of a string, list, map or `Bytes`. `Email` and `Url`
  are for strings. A rule on a type that it does not support does not compile.
- **`Config(key)` is a limit from the configuration.** The function `look` is called for every key, each time
  a value is validated. It can call an actor. If it returns no number, the rule fails, and is not skipped.
- `@validations.Pattern(r"[a-z0-9-]+", "only has small letters, digits and `-`")` requires the whole string to
  match a [regular expression](values.md#regular-expressions), and has the message for people who do not know those.
- `validations.check` validates a value that exists already, and `validations.form` decodes a form.
- `json.read` does not check the rules, and neither does constructing a value.

### Custom validation rules

What no annotation can express, a type expresses with an implementation of the trait `Rules`: a list of
conditions, each with its error message.

```eciton
newtype Username = String

impl Rules for Username do
  fn of(Username(name)), do: [Holds(regex.matches(name, "[a-z0-9_]*"), "only has small letters, digits and `_`")]
end

struct SignUp do
  name: Username
  @validations.Min(Fixed(10))
  password: String
  repeated: String
  from: Int
  to: Int
end

impl Rules for SignUp do
  fn of(form) do
    [
      At("repeated", form.password == form.repeated, "is not the same as the password"),
      At("to", form.from <= form.to, "is before the start"),
      Holds(form.password != "password12", "is too easy to guess"),
    ]
  end
end

fn main() do
  text = """{"name": "Ada L", "password": "hello", "repeated": "hallo", "from": 5, "to": 1}"""
  data: Result[SignUp, List[Problem]] = validations.json(text)
  match data do
    Ok(found) -> io.print("welcome", found.name)
    Err(problems) -> problems |> lists.for_each(p -> io.print(p.path, "-", p.message))
  end
end
```

```output
name - only has small letters, digits and `_`
password - needs at least 10 characters, and has 5
repeated - is not the same as the password
to - is before the start
```

- `At(field, is_true, message)` reports a problem at a field, and `Holds(is_true, message)` at the whole value.
  A field that the type does not have does not compile, if its name is a literal.
- A rule for one field is a rule of its type. So either it gets a `newtype`, and the rule holds wherever
  that is used, or the struct has it, with `At`.
- **They are checked wherever the type is nested**: in lists, maps, options and other structs, also by `form`,
  `check` and `args`. The path is the full path to the field, with the names of `@json.Name` in JSON.
- `At("lines[#{i}]", ...)` points to one item of a field.
- **All of them are evaluated each time**, also if others fail. So a rule cannot rely on another one: a
  list that needs an item can still be empty here, and a rule that crashes takes down the actor that validates.
- `Rules.of(value)` returns the rules by themselves, for tests.
- A date that is not in the past is a rule like any other: `[Holds(day >= today(), "is over")]`.

### Validation that needs a lookup

Whether a name is taken is no rule of a value, as only the database knows. A check in advance would be a
*race condition*: the answer can be another one a moment later. So the code that saves the value has to find
out anyway, and returns it as a `Problem` too:

```eciton
struct Guest do
  name: String
end

fn add(db: Address[Database], new: Guest) Result[Void, List[Problem]] do
  added = call Run("insert into guests (name) values (?) on conflict (name) do nothing", new.name) on db
  match added do
    Ok(1) -> Ok()
    Ok(_) -> Err([validations.Problem(path: "name", message: "is taken")])
    Err(_) -> Err([validations.Problem(path: "", message: "nothing could be saved")])
  end
end

fn sign_up(db: Address[Database], body: String) Result[Void, List[Problem]] do
  new: Guest = validations.json(body)?
  add(db, new)
end
```

## Dynamic JSON

If the structure is not known at compile time, both formats are parsed into the same dynamic type, `Json`, so a
program accesses them in the same way:

```eciton
fn port_of(config: Json) Option[Int] do
  config |> json.get("server")? |> json.get("port")? |> json.as_int
end

fn main() do
  match yaml.parse("server: {port: 8080}") do
    Ok(config) -> io.print(port_of(config))      # => Some(8080)
    Err(reason) -> io.print(reason)
  end
end
```

- `toml.parse` and `toml.read` do the same for TOML 1.0. Dates in it are strings.
- YAML is version 1.2, so `no` is a string. Custom tags, like `!Ref`, are errors.
- An integer that overflows an `Int` is an error, and so is input that is nested deeper than
  128 levels.

## XML

XML has no fixed relation to structs and lists, so `xml.parse` returns the tree as it is, and a few functions find what is
needed:

```eciton
feed = xml.parse("<rss><item id='7'><title>Tea &amp; cake</title></item></rss>")?
for item in xml.all(feed, "item") do
  io.print(xml.attribute(item, "id"), options.map(xml.first(item, "title"), xml.text))      # => Some("7") Some("Tea & cake")
end
```

`xml.write` writes an `Element`, and escapes every text. A document that declares entities of its own is an `Err`, as
such declarations are only used for attacks nowadays.

## CSV

Spreadsheets, banks and accounting programs exchange CSV. `csv.read` decodes the rows into structs, and the first line says which column
is which field:

```eciton
struct Payment do
  name: String
  @csv.Name("Amount due")
  amount: Decimal
  note: Option[String]
end

fn payments(text: String) Result[List[Payment], String], do: csv.read(text)

fn main() do
  text = "name,Amount due,note\n\"Lovelace, Ada\",12.50,\nBob,7.25,late\n"
  all = payments(text) |> results.unwrap
  io.print(all |> lists.map(p -> p.name))             # => ["Lovelace, Ada", "Bob"]
  io.print(all |> lists.map(p -> p.amount) |> lists.sum)  # => 19.75
  io.print(payments("name,Amount due\nBob,much\n"))   # => Err("line 2, Amount due: expected a number, got \"much\"")
  io.print(csv.write(lists.drop(all, 1)) |> strings.lines)  # => ["name,Amount due,note", "Bob,7.25,late"]
end
```

- `csv.read` stops at the first mistake. `csv.read_each` decodes every row on its own, and returns each with the number of its line: a file
  from somebody else often has one broken row in thousands.
- `csv.parse` returns the cells as strings, for files without a header.
- Many countries write `2,50`, and separate the cells with `;`. Every function takes the separator as its last argument: `csv.read(text, ";")`.
- For large files, `csv.fold` reads one row after the other, and `csv.line` encodes a single one. For an upload over HTTP there are
  `csv.reader`, `csv.feed` and `csv.finish`, which take the pieces of `http.fold_body`.
- One row can have 1 MB at most.

## Reflection

`json`, `args` and `sqlite` are built on `reflection`, which inspects a type at runtime.
With a custom annotation, a program can do the same:

```eciton
annotation Column(name: String, width: Int)

struct User do
  @Column("Name", 20)
  name: String
  ## How old they are.
  age: Int
end

fn main() do
  for field in reflection.fields(User) do
    match reflection.note(field, Column) do
      Some((title, width)) -> io.print(field.name, "is", title, "with", width)      # => name is Name with 20
      None -> io.print(field.name, "has no column:", field.docs)                    # => age has no column: How old they are.
    end
  end
end
```

A reference to a field is written like a field of a value, with the type in front: `User.age`. It is a
`FieldOf[User, Int]`, so a library can ask for a field and a value of the matching type, and the compiler
finds a wrong name or a type mismatch. Editors complete, find and rename it like any other field:

```eciton
struct User do
  name: String
  age: Option[Int]
end

struct Rule[A] do
  text: String
end

fn equals[A, B](field: FieldOf[A, B], value: B) Rule[A], do: Rule(text: "#{field.name} = #{value}")

fn main() do
  io.print((User.age |> equals(36)).text)      # => age = 36
  io.print(User.age |> equals("old"))          # error: `value` in `equals` expects Int, got String
  io.print(User.nmae)                          # error: User has no field `nmae`
end
```

The type of a field that is an `Option[Int]` says only `Int` there, because that is what one compares it
with. Its `kind` still is `Option[Int]`.

A function that passes a type on takes a `Type[A]`. `reflection.build` constructs a value from its fields,
and checks the type of each one as `json.read` does.

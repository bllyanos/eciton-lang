# JSON, YAML and rules

## Right into types

`json.read` and `yaml.read` make a value of a type that is known. What does not fit is an `Err` that
says where:

```swarm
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
  io.print(user_of("""{"userName": "Ada", "age": "x"}"""))                      # => Err("age: expected a whole number, got \"x\"")
  io.print(json.write(User(name: "Ada", age: 36, email: None)))                      # => {"userName":"Ada","age":36,"email":null,"role":"member"}
end
```

- A field that is missing is its default value, or `None` if it is an `Option`. Else it is a mistake.
- What the type does not have is left out.
- A `Decimal` keeps every digit, and a `U8` has to fit.
- `Bytes` are a text in base64 there, as neither JSON nor YAML has a place for them.
- `@json.Name` and `@yaml.Name` give a field or a shape another name there, for reading and writing.
- A type with several shapes has the name of its shape in `type`: `{"type":"Paid","amount":5}`. A shape
  without fields is only its name.

## Rules

A type says what is in a value, and a rule says which of them are fine:

```swarm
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

- **An error has everything that is wrong**, not only the first thing. The rules are looked at once
  every field has the right type.
- `Min` and `Max` are about a number, or how long a text, list, map or `Bytes` is. `Email` and `Url`
  are about texts. A rule before something it cannot look at does not compile.
- **`Config(key)` is a number from elsewhere.** `look` is asked for every key, each time something is
  checked. It can ask an actor. If it has no number, the rule counts as broken, and is not skipped.
- `@validations.Pattern(r"[a-z0-9-]+", "only has small letters, digits and `-`")` wants all of a text to
  fit a [pattern](values.md#patterns), and has the message for whoever does not know patterns.
- `validations.check` looks at a value that is there already, and `validations.form` reads a form.
- `json.read` does not look at rules, and neither does making a value.

## As a tree

Where no type fits, both give the same one, `Json`, so a program looks into them in the same way:

```swarm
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

- YAML is version 1.2, so `no` is a text. Tags of your own, like `!Ref`, are mistakes.
- A whole number that does not fit in an `Int` is a mistake, and so is a text that goes deeper than
  128 levels.

## Looking at types yourself

`json`, `args` and `sqlite` are built on `reflection`, which looks at a type while the program runs.
With an annotation of its own, a program can do the same:

```swarm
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

A function that passes a type on takes a `Type[A]`. `reflection.build` makes a value from its parts,
and checks every one as `json.read` does.

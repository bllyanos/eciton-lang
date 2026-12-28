# JSON, YAML and rules

Inside of your program, everything has a type. Outside of it, nothing has. A request comes from a browser, or from somebody who only pretends to be one, and all you get is a text. This chapter is about the border between the two: how to make
values of what comes in, how to say what is allowed, and where to put it so that it is still there tomorrow.

There is one idea behind all of it. **Check it once, at the border, and make a type of it.** After that, nobody has to ask again whether the age is really a number.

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
  fit a [pattern](values.md#patterns-in-texts), and has the message for whoever does not know patterns.
- `validations.check` looks at a value that is there already, and `validations.form` reads a form.
- `json.read` does not look at rules, and neither does making a value.

### Rules of your own

What no annotation can say, a type says with the trait `Rules`: a list of what has to be true, and what
to say if it is not.

```swarm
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

- `At(field, is_true, message)` stands at a field, and `Holds(is_true, message)` at the whole value.
  A field that the type does not have does not compile, if its name is written out.
- A rule for one field is a rule of its type. So either it gets a `newtype`, and the rule holds wherever
  that is used, or the struct has it, with `At`.
- **They are found wherever the type is**: in lists, maps, options and other structs, also by `form`,
  `check` and `args`. The path is the whole way there, with the names of `@json.Name` in JSON.
- `At("lines[#{i}]", ...)` leads to a part of a field.
- **All of them are asked each time**, also if others are broken. So a rule cannot rely on another one: a
  list that needs an item can still be empty here, and a rule that crashes takes along whoever checks.
- `Rules.of(value)` gives the rules by themselves, for tests.
- A date that is not in the past is a rule like any other: `[Holds(day >= today(), "is over")]`.

### Whether a name is taken

What a database knows is no rule of a value. The answer can be another one a moment later, so whoever
saves the value has to find out anyway, and says it as a problem too:

```swarm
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

One field on its own is written like a field of a value, with the type in front: `User.age`. It is a
`FieldOf[User, Int]`, so a library can ask for a field and a value that fits, and the compiler
finds a wrong name or a mix-up. Editors complete, find and rename it like any other field:

```swarm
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

A function that passes a type on takes a `Type[A]`. `reflection.build` makes a value from its parts,
and checks every one as `json.read` does.

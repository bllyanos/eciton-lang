# Databases and jobs

What is in a state is gone when the program ends, and also when a server crashes. What has to stay needs another place. For most programs that is a database.

SQLite is a part of `swarm`, so there is nothing to install. It keeps everything in one file, and is good for much more than people think.

## SQL

```swarm
struct User do
  id: Int
  name: String
  age: Option[Int]
end

fn work() Result[Void, String] do
  db = sqlite.open(":memory:")?
  call Run("create table users (id integer primary key, name text, age integer)") on db?
  call Run("insert into users (name, age) values (?, ?)", ("ada", 36)) on db?

  adults: List[User] = call Query("select * from users where age >= ?", 18) on db?
  count: Option[Int] = call First("select count(*) from users") on db?
  io.print(adults |> lists.map(user -> user.name), count)      # => ["ada"] Some(1)
  Ok()
end

fn main() do
  match work() do
    Ok() -> io.print("done")      # => done
    Err(why) -> io.print(why)
  end
end
```

- **Values go in places**, never into the text of a statement. A tuple or a list fills every `?` in its
  order, one value alone fills the only one, and a struct or a map fills places with names:
  `values (:name, :age)`.
- **Rows become types.** A struct takes the columns by name, a tuple by their order, and where there is
  one column a row is that value. An `Option` takes NULL. `@sqlite.Name("created_at")` gives a field
  another name in tables.
- **Structs in a tuple** are for two tables at once: `select u.id as "0.id", p.id as "1?.id", p.title as "1?.title" from ...`
  is a `(User, Option[Post])`. The number says to which part a column belongs, and with a `?` the part
  is `None` if all of its columns are NULL.
- **A database is an actor**, which only hands the work on. Any actor can use its address, and a slow
  statement holds up nobody else. It closes when the actor that opened it ends.
- **One connection writes, and up to four read at the same time.** What one actor sends is done in its
  order, so it always sees what it has written.
- **Who waits too long gets an `Err`**, and the statement is not done at all. `within 60_000` waits
  longer.
- After a power cut the last changes can be missing, but the file is fine.
  `call Run("pragma synchronous = full") on db` waits for the disk each time.
- `":memory:"` is a database without a file, which is good for tests.

### Transactions

A transaction is a function. What it changes counts if it gives an `Ok`. After an `Err` or a crash
nothing has happened, and other actors never see it half done:

```swarm
fn move(db: Address[Database], from: Int, to: Int) Result[Int, String] do
  sqlite.transaction(db, tx -> do
    call Run("update accounts set sum = sum - ? where id = ?", (10, from)) on tx?
    call Run("update accounts set sum = sum + ? where id = ?", (10, to)) on tx
  end)
end
```

Only what is sent to `tx` belongs to it. `sqlite.transaction(tx, ...)` is one inside of another, which
can fail on its own.

## Keys and values

`kv` is for what needs no tables of its own: settings, sessions, carts, counters. The values stand in
a database of `sqlite`, and are typed:

```swarm
struct Cart do
  items: List[String]
end

fn work() Result[Void, String] do
  db = sqlite.open(":memory:")?
  carts: Store[(String, Int), Cart] = kv.store(db, "carts")?
  visits: Store[String, Int] = kv.store(db, "visits")?

  kv.put(carts, ("ada", 1), Cart(items: ["tea"]))?
  kv.put(carts, ("ada", 2), Cart(items: []))?
  io.print(kv.list(carts, "ada")? |> lists.length)                               # => 2

  kv.update(visits, "/home", n -> options.unwrap_or(n, 0) + 1)?
  io.print(kv.get(visits, "/home")?)                                             # => Some(1)
  Ok()
end

fn main() do
  match work() do
    Ok() -> io.print("done")      # => done
    Err(why) -> io.print(why)
  end
end
```

- **A key** is a text, a whole number, a Bool, Bytes, or a tuple of them. `kv.list` takes the first
  parts of it, and the compiler knows whether they fit.
- **`kv.update` is one step**: nobody else can change the value between reading and writing.
- **`kv.put_for`** keeps a value for some time, like a session, and `kv.update_for` counts how often
  something happened in a while, like tries to log in.
- **Several changes at once** are a transaction, with `kv.within(carts, tx)` as the store in there. SQL
  and jobs can be a part of it too.
- **A value is JSON.** A type can get another field later if that has a default value or is an Option.

### Watching

`kv.watch` tells an actor what changes, in the whole store, below the first parts of a key, or at one key:

```swarm
server Page(visits: Store[String, Int]) do
  state watch: Result[Address[Watch], String] = follow(visits, self)

  on Changed(visit: Change[String, Int]), do: io.print(visit.key, visit.value)
  on IsWatching Bool, do: results.is_ok(watch)
end

fn follow(visits: Store[String, Int], page: Address[Page]) Result[Address[Watch], String] do
  kv.watch(visits, "/home", visit -> page |> cast Changed(visit))
end

fn work() Result[Void, String] do
  db = sqlite.open(":memory:")?
  visits: Store[String, Int] = kv.store(db, "visits")?
  page = spawn Page(visits)
  io.print(call IsWatching on page)      # => true
  kv.put(visits, "/home", 1)?
  time.sleep(1000)                       # => /home Some(1)
  Ok()
end

fn main() do
  match work() do
    Ok() -> io.print("done")             # => done
    Err(why) -> io.print(why)
  end
end
```

- **`None` as the value** means that there is none any more, because it was removed or its time is over. The
  latter is told right when it happens.
- **A transaction** is told when it counts, and never if it is taken back.
- **Whoever is slow** misses values in between, and never the last one: a key that changed several times is
  told once, with what it has by then. So nothing piles up, and it is no list of all that happened.
- **It hears what this program does with the same open database**, also with SQL of its own. What another program
  does with the file, or another `sqlite.open`, nobody hears here.
- What was there before is not told, so read it after `kv.watch` has begun.
- It ends with the actor that called it, or with `cast Close on` what it gives.

`tables` is for values in memory, which are gone when the program ends. This one is for the disk.

## Jobs

`jobs` is for work that must not get lost: mails, invoices, calls to other servers.

```swarm
struct Email do
  to: String
  text: String
end

fn send(email: Email) Result[Void, String] do
  http.post_json("https://mail.example.com/send", email)?
  Ok()
end

supervisor App(work: Work) do
  restart one
  child jobs.Worker(work, 4)      # at most 4 jobs at once
end

fn work(db: Address[Database]) Result[Void, String] do
  emails: Queue[Email] = jobs.queue(db, "emails")?
  jobs.add(emails, Email(to: "ada@example.com", text: "Welcome"))?
  spawn App(jobs.work(emails, send))
  Ok()
end
```

- **What gives an `Err` or crashes is tried again**, after 1, 2, 4 seconds and so on. After 10 times
  `jobs.failed` shows it, and `jobs.retry` starts it anew.
- **A job can happen twice**, if the program ends in the middle of it. So make it for that, for example
  with a number that the other side knows again.
- **A job and its data go together**: `jobs.add(jobs.within(emails, tx), ...)` in a transaction only
  counts if the rest does.
- `jobs.repeat` does something again and again, like a report every day.

### On several machines

A SQLite file belongs to one machine. With the package `pg`, the same jobs stand in a Postgres that several
machines share, and nothing else changes:

```
db = pg.connect("postgres://app:secret@localhost/shop")?
emails: Queue[Email] = jobs.queue(db, "emails")?
```

- **Each job goes to one worker**, on whatever machine it runs. If that one is gone in the middle of a job,
  another worker takes it half a minute later.
- **What `jobs.repeat` adds is there once**, however many machines say so, and each time only one does it.
- The clock of the database counts, so those of the machines need not agree.
- A worker looks for jobs four times a second, so one that is added starts within about 250 ms.

## Passwords and secrets

```swarm
stored = crypto.hash_password("correct horse")
crypto.is_password("correct horse", stored)      # => true
crypto.is_password("wrong", stored)              # => false
```

- `crypto.hash_password` gives another text every time, and takes time and memory on purpose: about
  20 ms and 19 MB.
- `crypto.is_outdated(stored)` says whether it was made with less than what is used today. Then store a
  new one when its owner logs in, as only then the password is there:

```swarm
struct User do
  id: Int
  password: String
end

fn login(user: User, password: String, db: Address[Database]) Result[Bool, String] do
  if not crypto.is_password(password, user.password) do
    return Ok(false)
  end
  if crypto.is_outdated(user.password) do
    call Run("update users set password = ? where id = ?", (crypto.hash_password(password), user.id)) on db?
  end
  Ok(true)
end
```

- `crypto.token()` is for links and API keys: nobody can guess it. For a log in there is the [module
  `sessions`](web-apps.md#who-is-logged-in).
- `crypto.is_hmac(key, body, signature)` says whether a webhook really comes from them.
- `crypto.seal(key, data)` makes something that only those with the key can read.

With `hmac`, whoever can check a code can also make one. **A signature has two keys**: the secret one
signs, and with the public one anybody can check it, like an app that looks whether an update is ours.

```swarm
keys = crypto.new_keys()                                # once, and `keys.secret` stays with us
signature = results.unwrap(crypto.sign(keys.secret, b"version 2"))
crypto.is_signed(keys.public, b"version 2", signature)  # => true
crypto.is_signed(keys.public, b"version 3", signature)  # => false
```

Both keys are `Bytes`. In a file or a variable they stand as `bytes.to_base64(keys.secret)`.

Nothing of this is made by swarm itself. Passwords use Argon2id with the numbers of OWASP, from the
crate `argon2`. The rest is the crate `ring`: signatures are Ed25519, and `seal` is AES-256-GCM.

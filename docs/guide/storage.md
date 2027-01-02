# Databases and background jobs

The state of an actor is only in memory. It is gone when the program ends, and also when the actor crashes. Persistent data needs another place. For most programs that is a database.

SQLite is embedded in `eciton`, so there is nothing to install. It keeps everything in one file, and is good for much more than people think.

If you prefer structs over SQL, there is an [ORM](https://eciton.editiano.com/orm/) for SQLite and PostgreSQL, with a documentation of its own. It also shows [how a sum type is stored in a table](https://eciton.editiano.com/orm/guide/sum-types.html).

## SQL

```eciton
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

- **Values are bound to placeholders**, and never belong in the string of a statement. That would allow SQL
  injection. A tuple or a list fills every `?` in its order, one value alone fills the only one, and a struct or
  a map fills named placeholders: `values (:name, :age)`.
- **Rows are decoded into types.** A struct takes the columns by name, a tuple by their order, and with only
  one column a row is that value. NULL needs an `Option`. `@sqlite.Name("created_at")` gives a field
  another name in tables.
- **Structs in a tuple** are for joins: `select u.id as "0.id", p.id as "1?.id", p.title as "1?.title" from ...`
  is a `(User, Option[Post])`. The number says to which element of the tuple a column belongs, and with a `?` that element
  is `None` if all of its columns are NULL.
- **A database is an actor**, which only hands the work on. Any actor can use its address, and a slow
  statement blocks nobody else. It closes when the actor that opened it ends.
- **One connection writes, and up to four read at the same time.** What one actor sends is executed in
  order, so it always reads its own writes.
- **A timeout is an `Err`**, and the statement is not executed at all. `within 60_000` waits
  longer.
- After a power failure the last changes can be missing, but the file is not corrupt.
  `call Run("pragma synchronous = full") on db` waits for the disk each time.
- `":memory:"` is an in-memory database, which is good for tests.

### Transactions

A transaction is a function. It is committed if the function returns an `Ok`. After an `Err` or a crash
it is rolled back, and other actors never see partial changes:

```eciton
fn move(db: Address[Database], from: Int, to: Int) Result[Int, String] do
  sqlite.transaction(db, tx -> do
    call Run("update accounts set sum = sum - ? where id = ?", (10, from)) on tx?
    call Run("update accounts set sum = sum + ? where id = ?", (10, to)) on tx
  end)
end
```

Only what is sent to `tx` belongs to it. `sqlite.transaction(tx, ...)` is a nested transaction, which
can be rolled back on its own.

## Key-value store

`kv` is a persistent key-value store for data that needs no tables of its own: settings, sessions, carts,
counters. The values are stored in a database of `sqlite`, and are typed:

```eciton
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

- **A key** is a string, an integer, a Bool, Bytes, or a tuple of them. `kv.list` takes a prefix of the
  tuple, and the compiler checks its type.
- **New keys** come from the module [`ids`](../library/ids.md): `ids.v7().value` begins with the time, so `kv.list` returns the entries in
  the order in which they were made, to the millisecond.
- **`kv.update` is atomic**: nobody else can change the value between reading and writing.
- **`kv.put_for`** stores a value that expires, like a session, and `kv.update_for` counts how often
  something happened in a time window, like log-in attempts.
- **Several changes at once** are a transaction, with `kv.within(carts, tx)` as the store in there. SQL
  and jobs can be a part of it too.
- **A value is stored as JSON.** A type can get another field later if that has a default value or is an Option.

### Watching keys

`kv.watch` notifies an actor of changes, in the whole store, below a prefix of the key, or at one key:

```eciton
actor Page(visits: Store[String, Int]) do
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

- **`None` as the value** means that the key was removed or has expired. An expiry
  is reported right when it happens.
- **A transaction** is reported when it is committed, and never if it is rolled back.
- **A slow subscriber** misses values in between, and never the last one: a key that changed several times is
  reported once, with its current value. So nothing piles up, and it is not a complete log of all changes.
- **It sees all changes that this program makes through the same open database**, also with SQL. Changes by another
  program, or through another `sqlite.open`, are not reported.
- Existing values are not reported, so read them after `kv.watch` has begun.
- It ends with the actor that called it, or with `cast Close on` what it returns.

`tables` is for values in memory, which are gone when the program ends. `kv` is persistent.

## Jobs

`jobs` is a persistent queue for background work that must not get lost: mails, invoices, calls to other servers.

```eciton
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

- **A job that returns an `Err` or crashes is retried** with exponential backoff, after 1, 2, 4 seconds and so
  on. After 10 attempts `jobs.failed` shows it, and `jobs.retry` starts it anew.
- **A job can run twice**, if the program ends in the middle of it. So make it *idempotent*: running it twice
  has the same effect as once, for example with an ID that the other side recognizes.
- **A job and its data are committed together**: `jobs.add(jobs.within(emails, tx), ...)` is a part of the
  transaction.
- `jobs.repeat` schedules a recurring job with an interval, like every ten minutes. `jobs.schedule` does it with a
  [cron expression](timers.md) and a time zone:

```eciton
#| struct Report do
#|   kind: String
#| end
#| db = sqlite.open(":memory:")?
reports: Queue[Report] = jobs.queue(db, "reports")?
jobs.schedule(reports, "weekly", cron.parse("0 8 * * mon")?, time.zone("Asia/Jakarta")?, Report(kind: "sales"))?
```

The next run is stored in the database. If the program is down on Monday at eight, the report runs once when it is up
again.

In a test with [`time.pause`](projects.md#testing-with-time), the worker sleeps until the next job of an SQLite database, so a week of a
schedule passes in well under a second.

### Jobs in a cluster

A SQLite file belongs to one machine. With the package `pg`, the same jobs are stored in a Postgres that several
machines share, and nothing else changes:

```
db = pg.connect("postgres://app:secret@localhost/shop")?
emails: Queue[Email] = jobs.queue(db, "emails")?
```

- **Each job goes to one worker**, on whatever machine it runs. If that one is gone in the middle of a job,
  another worker takes it half a minute later.
- **A recurring job exists once**, however many machines schedule it, and each time only one runs it.
- The clock of the database counts, so those of the machines need not be synchronized. Only the times of `jobs.schedule`
  are computed by the machine that ran the job last.
- A worker polls for jobs four times a second, so one that another program added starts within about 250 ms. A job
  that the program itself adds starts at once, unless its transaction is still open.

## Passwords and secrets

```eciton
stored = crypto.hash_password("correct horse")
crypto.is_password("correct horse", stored)      # => true
crypto.is_password("wrong", stored)              # => false
```

- `crypto.hash_password` returns a different hash every time, and takes time and memory on purpose: about
  20 ms and 19 MB.
- Only as many hashes are computed at the same time as there are cores. The others wait, and if a client goes away
  meanwhile, its request ends there, without a hash, and nothing behind that line runs. So
  do not hash in the middle of changes that belong together.
- `crypto.is_outdated(stored)` says whether the hash was made with weaker parameters than those of today. Then
  store a new one when the user logs in, as only then the password is known:

```eciton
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

- **If nobody has that name, hash the password all the same**: `crypto.hash_password(password)`. Otherwise the faster response reveals
  who has an account. And limit the attempts, as in the [launch checklist](trouble.md#launch-checklist).
- `crypto.token()` generates a random token for links and API keys, which nobody can guess. For
  authentication there is the [module `sessions`](web-apps.md#sessions-and-authentication).
- `crypto.is_hmac(key, body, signature)` verifies that a webhook really comes from its sender.
- `crypto.seal(key, data)` encrypts data, so only those with the key can read it. Use a key of its own for each purpose: with
  the same one, somebody could hand in a sealed cookie where a sealed link belongs.

An HMAC has one shared key, so everybody who can verify a code can also create one. **A signature has a key
pair**: the secret key signs, and with the public key anybody can verify it, like an app that checks whether an
update is ours.

```eciton
keys = crypto.new_keys()                                # once, and `keys.secret` stays with us
signature = results.unwrap(crypto.sign(keys.secret, b"version 2"))
crypto.is_signed(keys.public, b"version 2", signature)  # => true
crypto.is_signed(keys.public, b"version 3", signature)  # => false
```

Both keys are `Bytes`. In a file or an environment variable, store them as `bytes.to_base64(keys.secret)`.

### Keys of other systems

Google, Apple and GitHub have keys of their own kinds, in the PEM format: `crypto.sign_rsa` and `crypto.sign_ecdsa` sign with
them. Mostly that is for a *JSON Web Token*, and the module `jwt` makes and verifies those:

```eciton
#| import jwt
struct Claims do
  iss: String
  exp: Int
end

fn token(key: String) Result[String, String] do
  jwt.sign(Claims(iss: "1234", exp: time.now() / 1000 + 600), Rs256(key))
end

fn claims(token: String, keys: Map[String, SigningKey]) Result[Claims, String] do
  key = options.then(jwt.key_id(token), id -> maps.get(keys, id)) |> options.ok_or("this key is unknown")?
  jwt.verify(token, [key])
end
#| fn main(), do: io.print(results.is_err(token("")), results.is_err(claims("", {})))
```

`jwt.read_keys` reads the public keys that a provider publishes. For the log-in of your own pages, use
[sessions](web-apps.md#sessions-and-authentication): they can be ended at once.

### Log-in with two steps

`totp` makes and checks the six digits that apps like Google Authenticator show:

```eciton
secret = totp.new_secret()                         # once for each user, stored with `crypto.seal`
address = totp.url(secret, "Tea shop", "ada")      # what the QR code has to say
#| assert.is_true(strings.starts_with(address, "otpauth://totp/Tea%20shop:ada"))
step = totp.check(secret, totp.code(secret, time.now()), None)
options.is_some(step)                              # => true
totp.check(secret, totp.code(secret, time.now()), step)      # => None
```

`check` returns the number of the time step. Store it, and hand it in the next time, so nobody can use a code twice.

Eciton implements none of this cryptography itself. Passwords use Argon2id with the parameters of OWASP, from the
crate `argon2`. The rest is the crate `ring`: signatures are Ed25519, RSA and ECDSA, and `seal` is AES-256-GCM.

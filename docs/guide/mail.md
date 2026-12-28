# Mail

Somebody has forgotten a password, or bought a ticket. Then a program has to write a mail.

The module `mail` hands mails to a mail server, which brings them to everybody. Every provider of mail has one,
and says which address, user and password it takes:

```swarm
#| import html
#| import mail
fn receipt(name: String, email: String, items: List[String]) Mail do
  rows = lists.map(items, item -> html"<li>#{item}</li>")
  mail.Mail(
    from: "Tea shop <shop@example.com>",
    to: ["#{name} <#{email}>"],
    subject: "Your tea, #{name}",
    text: "You bought: #{lists.join(items, ", ")}",
    html: Some(html"<p>You bought:</p><ul>#{rows}</ul>"),
  )
end

fn main() do
  through = results.unwrap(mail.from_url("smtp://shop:secret@mail.example.com:587"))
#|   if false do
  match mail.send(receipt("Ada", "ada@example.com", ["Assam"]), through) do
    Ok(_) -> io.print("sent")
    Err(problem) -> io.print("not sent:", problem)
  end
#|   end
end
```

- **Names, subjects and texts can be anything**, in any language. A line break in a header becomes a space, so
  nobody can add a header or somebody to send it to. An address that is none is an `Err`.
- **With `text` and `html`**, a program for mails shows the one that it can. [Pages](web.md#pages) are safe by
  themselves, and most programs only take styles from `style="..."` and no scripts.
- **`cc`, `bcc`, `reply_to`** are lists like `to`, and nobody sees who is in `bcc`. `headers` takes others, like
  `("List-Unsubscribe", "<https://example.com/stop>")`.
- **Files** go into `attachments`: `[mail.Attachment(name: "receipt.pdf", data:)]`. All of a mail is in memory, and
  a server has its own limit, often 10 to 25 MB. A mail that is larger is refused before it is sent.
- Addresses with other letters than those of English before or after the `@` do not work yet. For a domain there
  is the form `xn--...`.

## The server

| Address | Port without one | |
| --- | --- | --- |
| `smtp://user:password@host` | 587 | begins without TLS, and goes on with it before the log in |
| `smtps://user:password@host` | 465 | TLS from the start |
| `smtp://localhost` | 587 | no TLS, as nobody is in between |

- Without TLS nothing is sent, also if the server does not offer it. `through with (security: mail.Unprotected)` is
  for a network of your own.
- `http.encode` makes a password fit for the address. It is a secret, so the address stands in the
  [configuration](command-line.md) and not in the program.
- Each mail has a connection of its own, and each answer a minute, which `with (timeout: 10_000)` changes.

## Later, and again

A mail takes a second, and a server can be gone for an hour. So a request does not wait for it, but makes a
[job](storage.md#jobs), in the same transaction as everything else:

```swarm
#| import jobs
#| import mail
fn deliver(letter: Mail, through: MailServer) Result[Void, String] do
  match mail.send(letter, through) do
    Ok(_) -> Ok()
    Err(mail.NotNow(reason)) -> Err(reason)
    Err(mail.Refused(reason)) -> do
      log.error("nobody can deliver this mail", {"to": lists.join(letter.to, ", "), "reason": reason})
      Ok()
    end
  end
end

supervisor App(mails: Queue[Mail], through: MailServer) do
  restart one
  child jobs.Worker(jobs.work(mails, letter -> deliver(letter, through)), 4)
end
#| fn main() do
#| end
```

- **`NotNow`** can work later: the server is gone, busy, or does not take the password. With an `Err` the job is
  tried again.
- **`Refused`** will not: there is no such address, or the mail is too large. So the job is done.
- If the connection breaks at the very end, nobody knows whether the server has the mail. Then it can arrive
  twice, but it does not get lost.

## Trying it out

A program like [Mailpit](https://mailpit.axllent.org) takes every mail, sends none, and shows them in a browser:

```sh
docker run --rm -p 127.0.0.1:1025:1025 -p 127.0.0.1:8025:8025 axllent/mailpit
```

The address is `smtp://localhost:1025`, and the page `http://localhost:8025`. In tests, `mail.to_bytes(letter)` gives a
mail as it would go out.

# Dates, numbers and languages

Your shop opens in Bangkok. An order from December 29 says `12/29/26`, and half of the customers wonder which month that is.
In Jakarta somebody reads a price of `1.500` as fifteen hundred, and in Singapore as one and a half.

The value is the same everywhere, only its text is different. So a program keeps a moment as a timestamp and an amount as a
`Decimal`, and formats them where somebody reads them. That is what the module `locales` is for:

```terium
import io
import locales
import results
import time

fn main() do
  zone = results.unwrap(time.zone("Asia/Jakarta"))
  ordered = 1798531200000
  for tag in ["en-US", "id-ID", "th-TH", "vi-VN"] do
    locale = results.unwrap(locales.get(tag))
    io.print(locales.date(locale, ordered, zone, Full))
    io.print(locales.number(locale, 1234567.891))
  end
end
```

```text
Tuesday, December 29, 2026
1,234,567.891
Selasa, 29 Desember 2026
1.234.567,891
วันอังคารที่ 29 ธันวาคม พ.ศ. 2569
1,234,567.891
Thứ Ba, 29 tháng 12, 2026
1.234.567,891
```

A **locale** is a language and a country, like `id-ID` for Indonesian in Indonesia. Thailand is an example of how far the
differences go: its calendar is 543 years ahead. In Myanmar even the digits are others.

There is English for four countries, and the languages of all countries in Southeast Asia. `locales.all()` returns them. The
data comes from the [CLDR](https://cldr.unicode.org) of Unicode, which browsers and phones use too.

## Dates and times

A style says how much is written:

| | `en-US` | `id-ID` |
| --- | --- | --- |
| `Full` | Tuesday, December 29, 2026 | Selasa, 29 Desember 2026 |
| `Long` | December 29, 2026 | 29 Desember 2026 |
| `Medium` | Dec 29, 2026 | 29 Des 2026 |
| `Short` | 12/29/26 | 29/12/26 |

`locales.date_time` adds the time of day, and `locales.time_of_day` writes only that. Both need a [time
zone](timers.md#schedules), as a locale does not say where somebody is: people read Indonesian in Tokyo as well.

For what just happened, a distance says more than a date:

```terium
#| import locales
#| fn main() do
indonesian = locales.Locale(tag: "id-ID")
now = 1798531200000
io.print(locales.relative(indonesian, now - 2 * 86_400_000, now))   # => 2 hari yang lalu
io.print(locales.relative(indonesian, now + 5 * 60_000, now))       # => dalam 5 menit
#| end
```

In a program, `now` is `time.now()`.

## Money

```terium
#| import locales
#| fn main() do
price = Decimal("1234.5")
io.print(locales.money(locales.Locale(tag: "en-US"), price, "USD"))   # => $1,234.50
io.print(locales.money(locales.Locale(tag: "id-ID"), price, "USD"))   # => US$1.234,50
#| end
```

The currency belongs to the price and not to the reader, so it is always written out: a price of 5 dollars does not become 5
rupiah because somebody in Jakarta looks at it. It also says how many decimals there are. A yen, a dong and a rupiah have none.

Between a symbol like `Rp` and the number is a non-breaking space, so a line never ends there. In a test, write it as
`"Rp\u{a0}15.000"`.

## Which locale?

Browsers send what somebody prefers. `locales.choose` compares it with what your program offers, and takes the first one if
nothing fits:

```terium
#| import locales
#| import options
OFFERED = [locales.Locale(tag: "en-US"), locales.Locale(tag: "id-ID")]

fn locale_of(request: Request) Locale, do: locales.choose(options.unwrap_or(maps.get(request.headers, "accept-language"), ""), OFFERED)
#|
#| fn main() do
#|   io.print(locale_of(http.Request(method: "GET", path: [], query: {}, headers: {"accept-language": "id,en;q=0.5"}, peer: "")).tag)
#| end
```

Let people change it as well, and keep that in their [session](web-apps.md#sessions-and-authentication): somebody can sit at the computer of
another person.

The texts of your program have [a chapter of their own](texts.md). `locales` does not sort words by the rules of a language.

#!/usr/bin/env python3
"""Writes the data in src/library/locales.terium: how people of a country write dates, numbers and money.

    ci/locales.py             after a change of LOCALES or VERSION, and then `terium format` on that file

It comes from the CLDR of Unicode, out of https://github.com/unicode-org/cldr-json, and is only fetched for this.
Everything below the line `# ---- data` in that file is replaced.
"""
import json, os, re, sys, urllib.request

HOME = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FILE = os.path.join(HOME, 'src', 'library', 'locales.terium')
VERSION = '49.1.0'
# English, and the countries of Southeast Asia: how the locale is called here, and there.
LOCALES = {'en-US': 'en', 'en-GB': 'en-GB', 'en-SG': 'en-SG', 'en-PH': 'en-PH', 'id-ID': 'id', 'ms-MY': 'ms', 'ms-BN': 'ms-BN', 'fil-PH': 'fil', 'th-TH': 'th', 'vi-VN': 'vi', 'km-KH': 'km', 'lo-LA': 'lo', 'my-MM': 'my', 'pt-TL': 'pt-TL'}
UNITS = ['second', 'minute', 'hour', 'day', 'week', 'month', 'year']
FIELDS = {
    'EEEE': '{weekday}', 'MMMM': '{month}', 'MMM': '{mon}', 'MM': '{0m}', 'M': '{m}', 'dd': '{0d}', 'd': '{d}', 'y': '{year}', 'yy': '{yy}',
    'HH': '{0H}', 'H': '{H}', 'h': '{h}', 'mm': '{min}', 'a': '{half}',
}


def fetch(path):
    with urllib.request.urlopen(f'https://raw.githubusercontent.com/unicode-org/cldr-json/{VERSION}/cldr-json/{path}.json', timeout=60) as r: return json.load(r)


def plain(text):
    """A pattern like `d MMMM 'de' y`, with names for its fields."""
    out = ''
    for quoted, field, other in re.findall(r"'([^']*)'|([A-Za-z]+)|([^A-Za-z']+)", text):
        out += quoted or (FIELDS[field] if field else other)
    return out


def of(name, there):
    calendar = lambda path, kind: fetch(path)['main'][there]['dates']['calendars'][kind]
    g = calendar(f'cldr-dates-full/main/{there}/ca-gregorian', 'gregorian')
    fields = fetch(f'cldr-dates-full/main/{there}/dateFields')['main'][there]['dates']['fields']
    n = fetch(f'cldr-numbers-full/main/{there}/numbers')['main'][there]['numbers']
    money = fetch(f'cldr-numbers-full/main/{there}/currencies')['main'][there]['numbers']['currencies']
    system = n['defaultNumberingSystem']
    signs, amounts = n[f'symbols-numberSystem-{system}'], n[f'currencyFormats-numberSystem-{system}']
    # What the module takes for granted.
    assert signs['minusSign'] == '-' and signs['percentSign'] == '%' and n[f'decimalFormats-numberSystem-{system}']['standard'] == '#,##0.###', name
    assert n[f'percentFormats-numberSystem-{system}']['standard'] == '#,##0%' and system in ('latn', 'mymr'), name
    dates, era = g['dateFormats'], 0
    if there == 'th':
        # Everybody there counts the years from the death of Buddha.
        b = calendar(f'cldr-cal-buddhist-full/main/{there}/ca-buddhist', 'buddhist')
        dates, era = {k: v.replace('G', "'" + b['eras']['eraAbbr']['0'] + "'") for k, v in b['dateFormats'].items()}, 543
    names = lambda kind, keys: '|'.join(kind[k] for k in keys)
    months, days = g['months']['format'], g['days']['format']['wide']
    count = lambda word, n: '|'.join(fields[u][f'relativeTime-type-{word}'].get(f'relativeTimePattern-count-{n}', fields[u][f'relativeTime-type-{word}']['relativeTimePattern-count-other']) for u in UNITS)
    join = lambda kind, size: plain(g[kind].get('standard', g[kind])[size]).replace('{1}', '{date}').replace('{0}', '{time}')
    pattern, _, minus = amounts['standard'].partition(';')
    clean = lambda p: re.sub(r'#,##0\.00', '{n}', p).replace('¤', '{c}')
    # The CLDR has thin spaces before AM and PM, which few fonts know. Others write a common one as well.
    clock = plain(g['timeFormats'].get('short-alt-ascii' if there in ('en', 'en-SG', 'en-PH') else 'short')).replace('\u202f', ' ')
    return {
        'tag': name,
        'months': names(months['wide'], map(str, range(1, 13))),
        'short_months': names(months['abbreviated'], map(str, range(1, 13))),
        'weekdays': names(days, ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']),
        'halves': names(g['dayPeriods']['format']['abbreviated'], ['am', 'pm']),
        'dates': '|'.join(plain(dates[s]) for s in ('full', 'long', 'medium', 'short')),
        'clock': clock,
        'both': '|'.join(join('dateTimeFormats-atTime' if s in ('full', 'long') else 'dateTimeFormats', s) for s in ('full', 'long', 'medium', 'short')),
        'era': era,
        'group': signs['group'],
        'point': signs['decimal'],
        # In some countries a number with four digits is written in one piece.
        'least': 10 ** (2 + int(n['minimumGroupingDigits'])),
        'digits': '' if system == 'latn' else fetch('cldr-core/supplemental/numberingSystems')['supplemental']['numberingSystems'][system]['_digits'],
        'money': clean(pattern),
        'debt': clean(minus) if minus else '-' + clean(pattern),
        'symbols': ' '.join(f'{code}={m["symbol"]}' for code, m in sorted(money.items()) if code != 'XXX' and m.get('symbol', code) != code and ' ' not in m['symbol'] and '\xa0' not in m['symbol']),
        'now': fields['second']['relative-type-0'],
        'one_ago': count('past', 'one'), 'ago': count('past', 'other'),
        'in_one': count('future', 'one'), 'in_some': count('future', 'other'),
    }


def text(value): return str(value) if isinstance(value, int) else json.dumps(value, ensure_ascii=False).replace('\xa0', '\\u{a0}').replace('\u202f', '\\u{202f}').replace('\u200b', '\\u{200b}')


every = {name: of(name, there) for name, there in LOCALES.items()}
digits = {code: int(v['_digits']) for code, v in fetch('cldr-core/supplemental/currencyData')['supplemental']['currencyData']['fractions'].items() if code != 'DEFAULT'}
out = ['# ---- data', '# Written by ci/locales.py, from the CLDR of Unicode. See THIRD-PARTY-LICENSES.txt.', '', f'TAGS = [{", ".join(map(text, LOCALES))}]', '']
out += ['# Amounts in these have no decimals, and in those three. All others have two.', f'WHOLE = {text(" ".join(sorted(c for c, n in digits.items() if n == 0)))}', f'THREE = {text(" ".join(sorted(c for c, n in digits.items() if n == 3)))}', '']
out += ['fn data(tag: String) Data do', '  match tag do']
called = lambda name: name.lower().replace('-', '_')
for name in LOCALES: out.append(f'    {text(name)} -> {called(name)}()')
out += ['    _ -> panic("there is no locale `#{tag}`. `locales.get` finds one")', '  end', 'end', '']
for name, all in every.items():
    # A variant only says what is different.
    base = next((b for b in every if b != name and b.split('-')[0] == name.split('-')[0] and list(every).index(b) < list(every).index(name)), None)
    own = all if base is None else {k: v for k, v in all.items() if v != every[base][k]}
    out += [f'fn {called(name)}() Data do', '  Data(' if base is None else f'  {called(base)}() with (', *(f'    {k}: {text(v)},' for k, v in own.items()), '  )', 'end', '']
head = open(FILE).read().split('# ---- data')[0]
open(FILE, 'w').write(head + '\n'.join(out).rstrip() + '\n')
print(f'{len(every)} locales, {os.path.getsize(FILE)} bytes')

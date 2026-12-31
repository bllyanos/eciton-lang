#!/usr/bin/env python3
"""Writes THIRD-PARTY-LICENSES.txt: the licenses of all crates that are compiled into Eciton.

    ci/licenses.py            writes the file. Run it whenever Cargo.lock changes
    ci/licenses.py --check    fails if the file is out of date, or if a license is not on the list below

Everybody who passes on Eciton, or a program made with `eciton build`, has to include these texts.
"""
import glob, json, os, re, subprocess, sys

HOME = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FILE = os.path.join(HOME, 'THIRD-PARTY-LICENSES.txt')
# Permissive ones only. For anything else, somebody has to decide first.
FINE = {'MIT', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'ISC', 'Zlib', 'BSD-3-Clause', 'Unlicense'}
SYSTEMS = ['x86_64-unknown-linux-gnu', 'aarch64-unknown-linux-gnu']

crates = {}
for system in SYSTEMS:
    said = subprocess.run(['cargo', 'metadata', '--locked', '--format-version=1', f'--filter-platform={system}'], cwd=HOME, check=True, capture_output=True, text=True).stdout
    data = json.loads(said)
    packages = {p['id']: p for p in data['packages']}
    nodes = {n['id']: n for n in data['resolve']['nodes']}
    # What is only needed to build or to test is not in the program.
    waiting, seen = [data['resolve']['root']], set()
    while waiting:
        at = waiting.pop()
        if at in seen: continue
        seen.add(at)
        waiting += [d['pkg'] for d in nodes[at]['deps'] if any(k['kind'] is None for k in d['dep_kinds'])]
    for i in seen - {data['resolve']['root']}: crates[i] = packages[i]

texts, odd = {}, []
for p in sorted(crates.values(), key=lambda p: (p['name'], p['version'])):
    name, terms = f"{p['name']} {p['version']}", p['license'] or ''
    if not terms or not set(re.split(r'\s+(?:OR|AND)\s+|\s*/\s*', terms.replace('(', '').replace(')', ''))) <= FINE: odd.append(f'{name}: {terms or "no license"}')
    folder = os.path.dirname(p['manifest_path'])
    files = sorted(f for f in glob.glob(folder + '/*') if re.match(r'(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)', os.path.basename(f), re.I) and os.path.isfile(f))
    if not files: texts.setdefault('(The crate has no file with its license. See its repository.)', []).append(f"{name} ({terms}) {p['repository'] or ''}".strip())
    for f in files: texts.setdefault(open(f, encoding='utf-8', errors='replace').read().strip(), []).append(f'{name} ({terms})')
texts.setdefault(open(os.path.join(HOME, 'ci', 'LICENSE-UNICODE'), encoding='utf-8').read().strip(), []).append('CLDR and the character database of Unicode, the data in src/library/locales.etn and src/rt/unicode_data.rs (Unicode-3.0)')
if odd: sys.exit('licenses that nobody has looked at yet:\n  ' + '\n  '.join(odd))

line = '=' * 80
out = ['eciton itself is licensed under MIT or Apache-2.0. These are the licenses of the crates in it.\nSQLite, which `libsqlite3-sys` brings, is in the public domain.\n']
for text, names in sorted(texts.items(), key=lambda t: t[1]): out.append(f'{line}\n' + '\n'.join(dict.fromkeys(names)) + f'\n{line}\n\n{text}\n')
new = '\n'.join(out)
old = open(FILE).read() if os.path.exists(FILE) else ''
if '--check' in sys.argv:
    if new != old: sys.exit('THIRD-PARTY-LICENSES.txt is out of date: run ci/licenses.py')
elif new != old: open(FILE, 'w').write(new)
print(f'{len(crates)} crates, {len(texts)} texts')

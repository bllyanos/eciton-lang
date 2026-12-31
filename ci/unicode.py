#!/usr/bin/env python3
"""Writes src/rt/unicode_data.rs: how wide characters are in a terminal, and which are the same but for how they are written.

    ci/unicode.py             with the Unicode of this Python
    ci/unicode.py --js        the same widths for the simulator of PL Studio, to the output

`strings.width` and `strings.normalize` need it.
"""
import os, sys, unicodedata as u

FILE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'src', 'rt', 'unicode_data.rs')
ALL = [c for c in range(0x110000) if not 0xd800 <= c < 0xe000]


def ranges(of, nothing):
    """(first, last, value) for all characters that have another value than `nothing`."""
    out = []
    for c in ALL:
        v = of(chr(c))
        if v == nothing: continue
        if out and out[-1][1] == c - 1 and out[-1][2] == v: out[-1][1] = c
        else: out.append([c, c, v])
    return out


def width(char):
    c = ord(char)
    if c == 0xad: return 1
    # The later parts of a Korean syllable stand in the first one.
    if u.category(char) in ('Mn', 'Me', 'Cf') or 0x1160 <= c <= 0x11ff: return 0
    # Planes 2 and 3 are only for Chinese characters, also those that do not exist yet.
    return 2 if u.east_asian_width(char) in 'WF' or 0x20000 <= c <= 0x2fffd or 0x30000 <= c <= 0x3fffd else 1


def parts():
    """Every character that is written as one or two others, and whether those become it again."""
    for c in ALL:
        if 0xac00 <= c <= 0xd7a3: continue # Korean syllables are worked out
        d = u.decomposition(chr(c))
        if not d or d[0] == '<': continue
        a, *b = (int(x, 16) for x in d.split())
        yield c, a, b[0] if b else 0, u.normalize('NFC', chr(c)) == chr(c)


wide = ranges(width, 1)
if '--js' in sys.argv:
    print('export const WIDTHS = [' + ', '.join(f'[{a}, {b}, {v}]' for a, b, v in wide) + '];')
    sys.exit()
rows = lambda all: ''.join('    ' + ' '.join(all[i:i + 8]) + '\n' for i in range(0, len(all), 8))
text = f"""//! Made by ci/unicode.py from Unicode {u.unidata_version}. Not edited by hand.

/// From one character to another, and how many columns they take in a terminal. All others take one.
#[rustfmt::skip]
pub const WIDTHS: &[(u32, u32, u8)] = &[
{rows([f'({a}, {b}, {v}),' for a, b, v in wide])}];

/// In which order marks on a letter stand. All others have 0.
#[rustfmt::skip]
pub const CLASSES: &[(u32, u32, u8)] = &[
{rows([f'({a}, {b}, {v}),' for a, b, v in ranges(u.combining, 0)])}];

/// A character, the one or two others that mean the same, and whether these become it again.
#[rustfmt::skip]
pub const PARTS: &[(u32, u32, u32, bool)] = &[
{rows([f'({a}, {b}, {c}, {str(d).lower()}),' for a, b, c, d in parts()])}];
"""
open(FILE, 'w').write(text)
print(f'written    {FILE}')

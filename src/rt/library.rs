//! What compiled code calls. Everything is a word. Unless it says otherwise, a
//! function leaves its arguments with the caller and gives a value of its own.

use crate::rt::actors::{self, crash, processes::{self, Heard}, sockets, Place, Plan, Restart};
use crate::rt::decimal::Decimal;
use crate::rt::heap::*;
use crate::rt::values::{self, base, compare, equal, quote, release, shapes, show, shown, ty, Form};
use crate::rt::{archive, bytes, c, client, crypto, data::{self, filled}, database, dial, folders, guests, gzip, html as page, http, json, key, list, log, map, metrics, net, otlp, regex, rules, sort, system, table, terminal, text, unicode, url, watching, websocket, world, yaml, zone};
use std::cmp::Ordering;
use std::sync::Mutex;

fn words(p: i64, n: i64) -> &'static [i64] {
    if n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p as *const i64, n as usize) } }
}

fn float(w: i64) -> f64 {
    f64::from_bits(w as u64)
}

fn of_float(x: f64) -> i64 {
    x.to_bits() as i64
}

// ---- numbers

fn limits(t: usize) -> (i128, i128) {
    match ty(t).form {
        Form::Sized { bits, signed: false, .. } => (0, (1 << bits) - 1),
        Form::Sized { bits, .. } => (-(1 << (bits - 1)), (1 << (bits - 1)) - 1),
        _ => (i64::MIN as i128, i64::MAX as i128),
    }
}

/// The number that a word stands for.
fn whole(w: i64, t: usize) -> i128 {
    if let Form::Sized { signed: false, .. } = ty(t).form { w as u64 as i128 } else { w as i128 }
}

fn too_big(n: String, t: usize) -> ! {
    let why = match &ty(t).form {
        Form::Sized { name, bits, .. } => {
            let (low, high) = limits(t);
            format!("{n} does not fit in {} {name}, which goes from {low} to {high}", if *bits == 8 { "a" } else { "an" })
        }
        _ => format!("{n} does not fit in an Int, which has 64 bits"),
    };
    drop(n);
    crash(why)
}

fn fit(n: i128, t: usize) -> i64 {
    let (low, high) = limits(t);
    if n < low || n > high { too_big(n.to_string(), t) }
    n as i64
}

/// Something went wrong with a whole number: says what.
extern "C" fn bad_number(op: i64, a: i64, b: i64, t: i64) -> i64 {
    let t = base(t as usize);
    let (x, y) = (whole(a, t), whole(b, t));
    let n = match op as u8 {
        b'+' => x + y,
        b'-' => x - y,
        b'*' => match x.checked_mul(y) {
            Some(n) => n,
            None => too_big((x as u128 * y as u128).to_string(), t),
        },
        _ if y == 0 => crash("division by zero"),
        b'/' => x / y,
        _ => x % y,
    };
    fit(n, t)
}

extern "C" fn no_division() -> i64 {
    crash("division by zero")
}

extern "C" fn float_rest(a: i64, b: i64) -> i64 {
    of_float(float(a) % float(b))
}

extern "C" fn decimal(op: i64, a: i64, b: i64) -> i64 {
    if matches!(op as u8, b'/' | b'%') && Decimal::read(b).is_zero() { crash("division by zero") }
    let (a, b) = (Decimal::read(a), Decimal::read(b));
    match op as u8 { b'+' => a.add(&b), b'-' => a.add(&b.neg()), b'*' => a.mul(&b), b'/' => a.div(&b), _ => a.rem(&b) }.write()
}

extern "C" fn decimal_negative(a: i64) -> i64 {
    Decimal::read(a).neg().write()
}

extern "C" fn decimal_of(w: i64, t: i64) -> i64 {
    Decimal::parse(&shown(w, base(t as usize), false)).unwrap().write()
}

fn to_int(x: f64) -> i64 {
    if !x.is_finite() { crash(format!("{} has no whole number", { let mut s = String::new(); values::show_float(x, &mut s); s })) }
    let x = x.trunc();
    if !(-9223372036854775808.0..9223372036854775808.0).contains(&x) { too_big(format!("{x:.0}"), 0) }
    x as i64
}

fn decimal_to_int(d: Decimal) -> i64 {
    let s = d.whole().show();
    drop(d);
    match s.parse() { Ok(n) => n, Err(_) => too_big(s, 0) }
}

fn code(o: Option<Ordering>) -> i64 {
    o.map_or(2, |o| o as i64)
}

extern "C" fn equals(a: i64, b: i64, t: i64) -> i64 {
    equal(a, b, t as usize) as i64
}

/// -1, 0 or 1, and 2 for nan, which is in no order.
extern "C" fn compares(a: i64, b: i64, t: i64) -> i64 {
    code(compare(a, b, t as usize))
}

/// An Int and a Float, by value.
extern "C" fn compares_mixed(a: i64, b: i64) -> i64 {
    let b = float(b);
    if b.is_nan() { return 2 }
    if b >= 9223372036854775808.0 { return -1 }
    if b < -9223372036854775808.0 { return 1 }
    code(Some(a.cmp(&(b.trunc() as i64)).then_with(|| 0.0.partial_cmp(&b.fract()).unwrap())))
}

fn add(a: i64, b: i64, t: usize) -> i64 {
    match ty(t).form {
        Form::Float => of_float(float(a) + float(b)),
        Form::Decimal => Decimal::read(a).add(&Decimal::read(b)).write(),
        _ => fit(whole(a, t) + whole(b, t), t),
    }
}

// ---- values with parts

pub extern "C" fn make(n: i64, t: i64, tag: i64) -> i64 {
    new(Kind::Parts, t as usize, tag as usize, n as usize * 8)
}

/// The end of an object whose parts went to somebody else.
extern "C" fn end_shell(w: i64) {
    drop_shell(w)
}

extern "C" fn list_of(t: i64, p: i64, n: i64) -> i64 {
    list::make(t as usize, words(p, n))
}

extern "C" fn no_item(i: i64, len: i64) -> i64 {
    crash(format!("index {i} is out of range (length {len})"))
}

extern "C" fn new_map(t: i64, n: i64) -> i64 {
    map::empty(t as usize, n as usize)
}

/// The value stays with the map.
extern "C" fn at_key(w: i64, key: i64, t: i64) -> i64 {
    map::find(w, key).unwrap_or_else(|| crash(format!("there is no {} in this map", shown(key, t as usize, true))))
}

extern "C" fn key_at(w: i64, i: i64) -> i64 {
    word(w, 4 + i as usize * 3)
}

extern "C" fn value_at(w: i64, i: i64) -> i64 {
    word(w, 5 + i as usize * 3)
}

// ---- text

extern "C" fn template(p: i64, types: i64, n: i64) -> i64 {
    let mut out = String::new();
    for (v, t) in words(p, n).iter().zip(words(types, n)) { show(*v, *t as usize, false, &mut out) }
    text::make(&out)
}

/// The first value says what each of the others is.
extern "C" fn html(p: i64, types: i64, n: i64) -> i64 {
    let (values, types) = (words(p, n), words(types, n));
    text::make(&page::make(text::str(values[0]), &values[1..], &types[1..]))
}

extern "C" fn print(p: i64, types: i64, n: i64) -> i64 {
    let mut out = String::new();
    for (i, (v, t)) in words(p, n).iter().zip(words(types, n)).enumerate() {
        if i > 0 { out.push(' ') }
        show(*v, *t as usize, false, &mut out);
    }
    actors::print(&out);
    0
}

// ---- actors

extern "C" fn turn() -> i64 {
    actors::turn();
    0
}

extern "C" fn grow(thunk: i64, code: i64, args: i64) -> i64 {
    actors::grow(unsafe { std::mem::transmute::<i64, actors::Thunk>(thunk) }, code, args as *const i64)
}

extern "C" fn no_branch() -> i64 {
    crash("no branch fits, which the checker should have found")
}

extern "C" fn stop() -> i64 {
    actors::stop()
}

extern "C" fn next_state(i: i64, v: i64) -> i64 {
    actors::next_state(i, v);
    0
}

extern "C" fn set_global(i: i64, v: i64) -> i64 {
    actors::set_global(i as usize, v);
    0
}

extern "C" fn later_mark() -> i64 {
    actors::later_mark() as i64
}

extern "C" fn put_off(f: i64) -> i64 {
    actors::put_off(f);
    0
}

extern "C" fn run_later(mark: i64) -> i64 {
    actors::run_later(mark as usize);
    0
}

extern "C" fn own_address() -> i64 {
    actors::own_address()
}

/// Takes the name.
extern "C" fn address(reg: i64, name: i64) -> i64 {
    actors::address_at(reg, name)
}

extern "C" fn registered(reg: i64, t: i64) -> i64 {
    list::make(t as usize, &actors::registered(reg as usize))
}

extern "C" fn plan(spec: i64, p: i64, n: i64) -> i64 {
    Box::into_raw(Box::new(actors::plan(spec as usize, words(p, n)))) as i64
}

fn place(at: i64) -> Option<Place> {
    if at == 0 { None } else { actors::place(at) }
}

extern "C" fn plan_child(plan: i64, child: i64, at: i64, restart: i64) -> i64 {
    let (plan, child) = unsafe { (&mut *(plan as *mut Plan), Box::from_raw(child as *mut Plan)) };
    let restart = [Restart::Always, Restart::OnCrash, Restart::Never][restart as usize];
    plan.children.push((*child, place(at), restart));
    0
}

/// Takes the plan.
extern "C" fn spawn(plan: i64, at: i64, under: i64, unless_taken: i64) -> i64 {
    let plan = unsafe { Box::from_raw(plan as *mut Plan) };
    actors::spawn(*plan, place(at), (under != 0).then_some(under), unless_taken != 0)
}

/// Takes the function.
extern "C" fn spawn_function(f: i64, name: i64) -> i64 {
    actors::spawn_function(f, text::str(name))
}

/// Takes the function too.
extern "C" fn delegate(f: i64, name: i64, t: i64) -> i64 {
    actors::delegate(f, text::str(name), t as usize);
    0
}

extern "C" fn send(to: i64, spec: i64, tag: i64, p: i64, n: i64, delay: i64) -> i64 {
    actors::send(to, spec as usize, tag as usize, words(p, n), delay);
    0
}

/// The limit is below zero if there is none of its own.
extern "C" fn ask(to: i64, spec: i64, tag: i64, p: i64, n: i64, limit: i64) -> i64 {
    actors::ask(to, spec as usize, tag as usize, words(p, n), (limit >= 0).then_some(limit))
}

extern "C" fn watch(at: i64, link: i64) -> i64 {
    actors::watch(at, link != 0);
    0
}

extern "C" fn receive(limit: i64) -> i64 {
    actors::receive(limit)
}

// ---- the standard library

/// Up to three arguments, the type of the result, and the type of the first argument.
type Std = extern "C" fn(i64, i64, i64, i64, i64) -> i64;

/// Some, or Ok, with a value that it takes; or None.
fn option(v: Option<i64>, t: i64) -> i64 {
    let Some(v) = v else { return 2 };
    let w = make(1, t, 0);
    set(w, 0, v);
    w
}

fn result(v: Result<i64, String>, t: i64) -> i64 {
    let (tag, v) = match v { Ok(v) => (0, v), Err(e) => (1, text::make(&e)) };
    let w = make(1, t, tag);
    set(w, 0, v);
    w
}

/// An answer from another server.
fn response(page: &client::Page, t: usize) -> i64 {
    let w = make(7, t as i64, 0);
    set(w, 0, page.status);
    set(w, 1, pairs(&page.headers, shapes(t)[0].fields[1].1));
    set(w, 2, bytes::make(&page.body));
    set(w, 3, text::make(&page.url));
    set(w, 4, option(None, 0));
    set(w, 5, option(None, 0));
    set(w, 6, option(None, 0));
    w
}

/// The number of an answer that is still coming, and what is there of it.
fn opened(number: i64, page: &client::Page, t: usize) -> i64 {
    let w = make(2, t as i64, 0);
    set(w, 0, number);
    set(w, 1, response(page, shapes(t)[0].fields[1].1));
    w
}

/// A `regex.Match`.
fn matched(r: &regex::Regex, text: &str, found: &[usize], t: usize) -> i64 {
    let field = |i: usize| shapes(t)[0].fields[i].1;
    let (all, one) = (field(1), list::item_type(field(1)) as i64);
    let part = |g: usize| regex::part(found, g).map(|(a, b)| &text[a..b]);
    let names: Vec<_> = r.groups.iter().enumerate().filter_map(|(g, name)| Some((name.clone()?, part(g)?.to_string()))).collect();
    let w = make(3, t as i64, 0);
    set(w, 0, text::make(&text[found[0]..found[1]]));
    set(w, 1, list::make(all, &(1..r.groups.len()).map(|g| option(part(g).map(text::make), one)).collect::<Vec<_>>()));
    set(w, 2, map_of(&names, field(2)));
    w
}

fn pattern(p: i64, whole: bool) -> std::rc::Rc<regex::Regex> {
    or_crash(careful(|| regex::kept(text::str(p), whole)))
}

/// The zone of a `time.Zone`.
fn zone_of(z: i64) -> std::sync::Arc<zone::Zone> {
    or_crash(zone::find(text::str(word(z, 0))))
}

/// Something worked, and there is nothing to say about it.
fn done(v: Result<(), String>, t: i64) -> i64 {
    result(v.map(|()| 0), t)
}

fn kept(v: i64, t: usize) -> i64 {
    if ty(t).counted { keep(v) } else { v }
}

fn or_crash<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|e| crash(e))
}

/// A number with an exact value, to work on its digits. Not `nan` or `inf`.
fn digits_of(v: i64, t: usize) -> Option<Decimal> {
    match ty(t).form {
        // Without an exponent, and with the digits that somebody sees who prints it.
        Form::Float => Decimal::parse(&format!("{}", float(v))),
        Form::Decimal => Some(Decimal::read(v)),
        _ => Decimal::parse(&whole(v, t).to_string()),
    }
}

/// The whole number next to a number, on the side where it has something after the point.
fn beside(d: Decimal, side: Ordering, step: &str) -> Decimal {
    let whole = d.whole();
    if d.cmp(&whole) == side { whole.add(&Decimal::parse(step).unwrap()) } else { whole }
}

fn decimals(n: i64) -> usize {
    if !(0..=1000).contains(&n) { crash(format!("a number can be rounded to 0 up to 1000 decimals, and not to {n}")) }
    n as usize
}

/// Works on the bits of a whole number, and drops what goes beyond its width.
fn bits_of(t: usize, n: i64) -> i64 {
    match ty(t).form {
        Form::Sized { bits: 64, .. } => n,
        Form::Sized { bits, signed, .. } => {
            let by = 64 - bits as u32;
            if signed { n << by >> by } else { ((n as u64) << by >> by) as i64 }
        }
        _ => n,
    }
}

/// How far to shift: 64 and more is the same.
fn shift(by: i64) -> u32 {
    if by < 0 { crash(format!("bits cannot be shifted by {by}: use the other direction")) }
    by.min(64) as u32
}

/// More digits than anybody needs, and few enough that nobody has to wait for them.
const POWER: usize = 10_000;

fn power(a: i64, b: i64, t: usize) -> i64 {
    if let Form::Float = ty(t).form { return of_float(float(a).powf(float(b))) }
    if let Form::Decimal = ty(t).form {
        if b < 0 && Decimal::read(a).is_zero() { crash("division by zero") }
        let times = b.unsigned_abs();
        let Some(n) = Decimal::read(a).pow(times, POWER) else { crash(format!("this power has more than {POWER} digits")) };
        if b >= 0 { return n.write() }
        return Decimal::parse("1").unwrap().div(&n).write();
    }
    if b < 0 { crash("a negative power of an integer is no integer: use a Float or a Decimal") }
    let n = whole(a, t);
    // Only these stay small, however large the exponent is.
    if n.abs() <= 1 { return fit(if n == -1 && b % 2 == 0 { 1 } else if b == 0 { 1 } else { n }, t) }
    match n.checked_pow(b.min(200) as u32) {
        Some(n) => fit(n, t),
        None => too_big(format!("{n} to the power of {b}"), t),
    }
}

/// What is left of a text after so many characters.
fn after(s: &str, count: i64) -> &str {
    if count <= 0 { return s }
    s.char_indices().nth(count as usize).map_or("", |(i, _)| &s[i..])
}

/// A mistake in a number should end one actor, and not the program for want of memory.
fn repeated(s: &str, times: i64) -> String {
    let times = times.max(0) as usize;
    if s.len().saturating_mul(times) > 1 << 32 { crash("this text would be longer than 4 GB") }
    s.repeat(times)
}

/// What a text lacks to be so many characters wide.
fn padding(s: i64, width: i64, with: i64) -> String {
    let (s, with) = (text::str(s), text::str(with));
    let (lacks, each) = (width.saturating_sub(s.chars().count() as i64), with.chars().count() as i64);
    if lacks <= 0 || each == 0 { return String::new() }
    repeated(with, lacks / each) + &with[..with.len() - after(with, lacks % each).len()]
}

fn blank(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn texts<'a>(parts: impl Iterator<Item = &'a str>, t: i64) -> i64 {
    list::make(t as usize, &parts.map(text::make).collect::<Vec<_>>())
}

fn map_of(all: &[(String, String)], t: usize) -> i64 {
    all.iter().fold(map::empty(t, all.len()), |m, (k, v)| map::put(m, text::make(k), text::make(v)))
}

/// A list of pairs of texts.
fn pairs(all: &[(String, String)], t: usize) -> i64 {
    let pair = list::item_type(t) as i64;
    list::make(t, &all.iter().map(|(a, b)| {
        let w = make(2, pair, 0);
        set(w, 0, text::make(a));
        set(w, 1, text::make(b));
        w
    }).collect::<Vec<_>>())
}

/// The headers of a response that a program made.
/// What a route gets. `number` is not 0 if its body is still to come.
fn request(fd: i32, q: &http::Request, number: i64, t: usize) -> i64 {
    let field = |i: usize| shapes(t)[0].fields[i].1;
    let peer = actors::http_peer(fd);
    let body = make(1, field(4) as i64, 0);
    set(body, 0, bytes::make(&q.body));
    let w = make(8, t as i64, 0);
    set(w, 0, text::make(if q.method == "HEAD" { "GET" } else { &q.method }));
    set(w, 1, texts(q.path.iter().map(String::as_str), field(1) as i64));
    set(w, 2, map_of(&q.query, field(2)));
    set(w, 3, map_of(&q.headers, field(3)));
    set(w, 4, body);
    set(w, 5, text::make(&peer));
    set(w, 6, text::make(&q.target));
    set(w, 7, number);
    w
}

/// The same response, for somebody who can read gzip or not. What is made piece by piece is packed on its way.
fn packed(response: i64, headers: &[(&str, &str)], packs: bool, is_made: bool) -> i64 {
    let mut headers: Vec<(String, String)> = headers.iter().map(|(name, value)| {
        // The tag is no longer one for exactly these bytes.
        let is_strong = packs && name.eq_ignore_ascii_case("etag") && value.starts_with('"');
        (name.to_string(), if is_strong { format!("W/{value}") } else { value.to_string() })
    }).collect();
    headers.push(("vary".into(), "accept-encoding".into()));
    let mut body = word(response, 2);
    if packs {
        headers.push(("content-encoding".into(), "gzip".into()));
        if !is_made { body = bytes::make(&packed_body(body)) } else { keep(body); }
    } else { keep(body); }
    let t = head(response).ty as usize;
    let w = make(7, t as i64, 0);
    set(w, 0, word(response, 0));
    set(w, 1, pairs(&headers, shapes(t)[0].fields[1].1));
    set(w, 2, body);
    for i in 3..7 { set(w, i, keep(word(response, i))) }
    w
}

/// Files and texts of the program itself are packed once, as they never change.
fn packed_body(body: i64) -> std::sync::Arc<Vec<u8>> {
    static PACKED: Mutex<std::collections::BTreeMap<i64, std::sync::Arc<Vec<u8>>>> = Mutex::new(std::collections::BTreeMap::new());
    let data = bytes::data(body);
    if !lasts(body) { return with_large(data, LARGE, gzip::pack).into() }
    if let Some(found) = PACKED.lock().unwrap().get(&body) { return found.clone() }
    let made = std::sync::Arc::new(with_large(data, LARGE, gzip::pack));
    PACKED.lock().unwrap().insert(body, made.clone());
    made
}

/// Works on data, and from `large` bytes on in another thread, so the other actors do not wait for it.
fn with_large<T: Send + 'static>(data: &[u8], large: i64, f: impl FnOnce(&[u8]) -> T + Send + 'static) -> T {
    if data.len() < large as usize { return f(data) }
    let data = data.to_vec();
    actors::elsewhere("a lot of data to be packed", move || f(&data))
}

type Files = Vec<(String, Vec<u8>)>;

/// Files by their names become one archive.
fn archived(files: i64, make: fn(&[(String, Vec<u8>)]) -> Result<Vec<u8>, String>, r: i64) -> i64 {
    let mut all: Files = map::entries(files).map(|(name, data)| (text::str(name).into(), bytes::data(data).to_vec())).collect();
    all.sort();
    result(actors::elsewhere("files to be packed", move || make(&all)).map(|b| bytes::make(&b)), r)
}

fn unarchived(data: i64, most: i64, open: fn(&[u8], u64) -> Result<std::collections::BTreeMap<String, Vec<u8>>, String>, r: i64) -> i64 {
    let (data, most) = (bytes::data(data), most.max(0) as u64);
    // The other thread has all of this by itself.
    let found = if data.len() < LARGE as usize / 16 {
        actors::with_room(|| careful(|| open(data, most)))
    } else {
        let data = data.to_vec();
        actors::elsewhere("an archive to be unpacked", move || open(&data, most))
    };
    result(found.map(|all| {
        let t = shapes(r as usize)[0].fields[0].1;
        all.iter().fold(map::empty(t, all.len()), |m, (k, v)| map::put(m, text::make(k), bytes::make(v)))
    }), r)
}

/// How many bytes the body has that is made piece by piece, if that is known.
fn size_of(response: i64) -> Option<u64> {
    let size = word(response, 6);
    is_object(size).then(|| word(size, 0) as u64)
}

/// A tag for exactly these bytes. For files of the program itself it is only made once.
fn tag_of(body: i64) -> String {
    static TAGS: Mutex<std::collections::BTreeMap<i64, String>> = Mutex::new(std::collections::BTreeMap::new());
    let make = || format!("\"{}\"", bytes::hex(&with_large(bytes::data(body), 16 * LARGE, crypto::sha256)[..16]));
    if !lasts(body) { return make() }
    if let Some(found) = TAGS.lock().unwrap().get(&body) { return found.clone() }
    let made = make();
    TAGS.lock().unwrap().insert(body, made.clone());
    made
}

fn headers_of(response: i64) -> Vec<(&'static str, &'static str)> {
    headers_in(word(response, 1))
}

fn headers_in(all: i64) -> Vec<(&'static str, &'static str)> {
    list::items(all).iter().map(|p| (text::str(word(*p, 0)), text::str(word(*p, 1)))).collect()
}

/// The request that an `Outgoing` describes.
fn asked(request: i64) -> client::Asked {
    client::Asked {
        method: text::str(word(request, 0)).into(),
        url: text::str(word(request, 1)).into(),
        headers: headers_in(word(request, 2)).into_iter().map(|(a, b)| (a.into(), b.into())).collect(),
        body: client::Body::Whole(bytes::data(word(request, 3)).to_vec()),
        timeout: std::time::Duration::from_millis(word(request, 4).max(0) as u64),
        follows: word(request, 5) != 0,
    }
}

fn logged(level: log::Level, message: i64, values: Option<(i64, i64)>, module: i64) -> i64 {
    if !log::is_heard(level) { return 0 }
    let fields = values.map(|(v, t)| or_crash(actors::with_room(|| data::read(v, t as usize, data::JSON))));
    log::write(level, text::str(message), fields.map_or(vec![], otlp::fields), text::str(module), actors::context());
    0
}

/// What stands behind a number or a span.
fn about(v: i64, t: i64) -> otlp::Fields {
    otlp::fields(or_crash(actors::with_room(|| data::read(v, t as usize, data::JSON))).owned())
}

/// In the order of their keys, which are of type t. What most lists have does not ask for the type each time.
fn sorted<T: Copy + Send + 'static>(all: Vec<T>, key: impl Fn(&T) -> i64, t: usize) -> Vec<T> {
    match ty(values::base(t)).form {
        Form::Int => actors::sorted(all, |a, b| key(a).cmp(&key(b))),
        Form::Text if all.len() <= sort::PART => actors::sorted(all, |a, b| text::raw(key(a)).cmp(text::raw(key(b)))),
        Form::Text => {
            // The first bytes after what all have in common mostly decide, and with those at hand nobody has to look
            // at each text again and again.
            let first = text::raw(key(&all[0]));
            let same = all.iter().fold(first.len(), |n, x| first[..n].iter().zip(text::raw(key(x))).take_while(|(a, b)| a == b).count());
            let start = |s: &[u8]| {
                let s = &s[same..];
                let n = s.len().min(8);
                let mut first = [0; 8];
                first[..n].copy_from_slice(&s[..n]);
                u64::from_be_bytes(first)
            };
            let all = all.into_iter().map(|x| (start(text::raw(key(&x))), x)).collect();
            let all = actors::sorted(all, |a: &(u64, T), b| a.0.cmp(&b.0).then_with(|| text::raw(key(&a.1)).cmp(text::raw(key(&b.1)))));
            all.into_iter().map(|x| x.1).collect()
        }
        _ => actors::sorted(all, |a, b| values::order(key(a), key(b), t)),
    }
}

/// Reads a text and makes a Result of it.
/// For what works on data of strangers. A mistake of Eciton itself there should end one actor, and not everything.
fn careful<T>(f: impl FnOnce() -> T) -> T {
    // Whoever crashes in there never comes back, so this only sees such mistakes. The hook said already where.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| crash("Eciton itself made a mistake with this data"))
}

fn parsed(s: i64, r: i64, make: impl Fn(&str, usize) -> Result<i64, String>) -> i64 {
    let s = text::str(s);
    let plain = if s.contains('\r') { s.replace("\r\n", "\n").replace('\r', "\n").into() } else { std::borrow::Cow::Borrowed(s) };
    result(actors::with_room(|| careful(|| make(&plain, shapes(r as usize)[0].fields[0].1))), r)
}

fn only_document(s: &str) -> Result<data::Data<'_>, String> {
    let mut all = yaml::parse(s).map_err(|e| e.shown(s))?;
    if all.len() > 1 { return Err(format!("there are {} documents in this text, and `yaml.parse_all` reads them", all.len())) }
    Ok(all.pop().unwrap_or(data::Data::Null))
}

/// What annotations say, by the place where they stand and which one it is.
static NOTES: Mutex<Vec<(i64, i64, usize)>> = Mutex::new(Vec::new());

pub fn set_notes(all: Vec<(i64, i64, usize)>) {
    *NOTES.lock().unwrap() = all;
}

/// A Result with a value made of its fields, which are a map of `Json`.
fn built(fields: i64, t: i64, r: i64, format: usize) -> i64 {
    let to = shapes(r as usize)[0].fields[0].1;
    result(actors::with_room(|| data::fit(&data::read(fields, t as usize, data::PLAIN)?, to, format)), r)
}

/// What takes long enough to read or write that others should go on.
const LARGE: i64 = 1 << 20;

fn put(i: i64, data: Vec<u8>) -> Result<(), String> {
    actors::with_file(i, data.len() as i64 > LARGE, move || world::put(i, &data))
}

/// A list of what is wrong, of the type t.
fn problems(all: &[rules::Problem], t: usize) -> i64 {
    let of = base(list::item_type(t));
    list::make(t, &all.iter().map(|p| problem(p, of)).collect::<Vec<_>>())
}

fn problem((path, message): &rules::Problem, t: usize) -> i64 {
    let w = make(2, t as i64, 0);
    set(w, 0, text::make(path));
    set(w, 1, text::make(message));
    w
}

/// What `validations` does with a part of a value, as a `Step` of the type t.
fn step(s: &rules::Step, t: usize) -> i64 {
    let field = |shape: usize, i: usize| shapes(t)[shape].fields[i].1;
    match s {
        rules::Step::Broken(p) => {
            let w = make(1, t as i64, 0);
            set(w, 0, problem(p, base(field(0, 0))));
            w
        }
        rules::Step::Ask { path, renamed, rules, value } => {
            let mut names = map::empty(field(1, 1), 0);
            for (i, (own, _)) in renamed.iter().flat_map(|s| s.fields.iter().enumerate()) {
                names = map::put(names, text::make(own), text::make(renamed.unwrap().field_in(data::JSON, i)));
            }
            // The constant is this function without its value.
            let plain = actors::global(*rules);
            let ask = make(2, head(plain).ty as i64, 0);
            set(ask, 0, word(plain, 0));
            set(ask, 1, kept(*value, shapes(head(plain).ty as usize)[0].fields[1].1));
            let w = make(3, t as i64, 1);
            set(w, 0, text::make(path));
            set(w, 1, names);
            set(w, 2, ask);
            w
        }
    }
}

/// A `processes.Command`.
fn order(command: i64) -> processes::Order {
    let string = |w: i64| text::str(w).to_string();
    let folder = word(command, 2);
    processes::Order {
        program: string(word(command, 0)),
        args: list::items(word(command, 1)).iter().map(|a| string(*a)).collect(),
        folder: is_object(folder).then(|| string(word(folder, 0))),
        variables: map::entries(word(command, 3)).map(|(k, v)| (string(k), string(v))).collect(),
        inherits: word(command, 4) != 0,
        has_input: !bytes::data(word(command, 5)).is_empty() || word(command, 6) != 0,
    }
}

/// A `files.Info`.
fn about_file(i: &folders::Info, t: usize) -> i64 {
    filled(t, 0, &[text::make(&i.path), i.kind as i64 + 1, i.size, i.changed, text::make(&i.mode)])
}

/// Works on one or two paths where that can take long.
fn at_files<T: Send + 'static>(a: i64, b: i64, f: impl FnOnce(&str, &str) -> T + Send + 'static) -> T {
    let (a, b) = (text::str(a).to_string(), text::str(b).to_string());
    actors::elsewhere("a file", move || f(&a, &b))
}

fn values_for(v: i64, t: i64) -> Result<database::Given, String> {
    actors::with_room(|| database::given(data::read(v, t as usize, data::SQLITE)?))
}

/// The rows of a query, in a list of the type l.
fn rows(turn: i64, sql: i64, given: Result<database::Given, String>, limit: usize, item: usize) -> Result<Vec<i64>, String> {
    let found = database::query(turn, text::str(sql), given, limit)?;
    let mut out = Vec::with_capacity(found.rows.len());
    for (i, row) in found.rows.into_iter().enumerate() {
        match actors::with_room(|| data::fit_row(&found.names, row, item)) {
            Ok(w) => out.push(w),
            Err(e) => {
                if ty(item).counted { out.into_iter().for_each(release) }
                return Err(format!("row {}: {e}", i + 1));
            }
        }
    }
    Ok(out)
}

fn queried(db: i64, sql: i64, given: Result<database::Given, String>, r: i64) -> i64 {
    let l = shapes(r as usize)[0].fields[0].1;
    result(rows(db, sql, given, usize::MAX, list::item_type(l)).map(|all| list::make(l, &all)), r)
}

fn first_row(db: i64, sql: i64, given: Result<database::Given, String>, r: i64) -> i64 {
    let o = shapes(r as usize)[0].fields[0].1;
    let found = rows(db, sql, given, 1, shapes(o)[0].fields[0].1);
    result(found.map(|mut all| option(all.pop(), o as i64)), r)
}

/// Any value as a text.
fn written(v: i64, t: i64, format: usize, write: impl Fn(&data::Data, &mut String) -> Result<(), String>) -> i64 {
    let mut out = String::new();
    or_crash(actors::with_room(|| data::read(v, t as usize, format).and_then(|d| write(&d, &mut out))));
    text::make(&out)
}

fn number_of(task: i64) -> usize {
    word(word(task, 0), 0) as usize
}

fn awaited(task: i64, limit: i64, t: i64) -> i64 {
    result(actors::outcome(number_of(task), limit, shapes(t as usize)[0].fields[0].1), t)
}

/// How the functions begin that are not in the small runtime. They need SQLite or TLS, or send what somebody sets from
/// outside to an address that may need TLS.
const ONLY_WHOLE: &[&str] = &["sqlite_", "http_", "tcp_", "cluster_", "log_", "traces_", "metrics_"];

/// Whether the small runtime has a function too. The linker leaves out whatever only leads to the others.
pub const fn is_in_small(name: &str) -> bool {
    let (name, mut i) = (name.as_bytes(), 0);
    while i < ONLY_WHOLE.len() {
        let (start, mut same) = (ONLY_WHOLE[i].as_bytes(), 0);
        while same < start.len() && same < name.len() && name[same] == start[same] { same += 1 }
        if same == start.len() { return false }
        i += 1;
    }
    true
}

const fn is_here(name: &str) -> bool { !cfg!(feature = "small") || is_in_small(name) }

macro_rules! library {
    ($($name:literal ($a:pat, $b:pat, $c:pat, $r:pat, $t:pat) $body:block)*) => {
        /// The functions that are written here and not in Eciton, by their name.
        pub fn find(name: &str) -> Option<Std> {
            match name {
                $($name if const { is_here($name) } => {
                    extern "C" fn f($a: i64, $b: i64, $c: i64, $r: i64, $t: i64) -> i64 $body
                    Some(f)
                })*
                _ => None,
            }
        }

        /// The same name, as it stands here.
        pub fn name(name: &str) -> Option<&'static str> {
            match name { $($name => Some($name),)* _ => None }
        }
    };
}

library! {
    "str" (v, _, _, _, t) { text::make(&shown(v, t as usize, false)) }
    "inspect" (v, label, _, _, t) {
        let mut out = String::new();
        if label != 0 { out = format!("{}: ", text::str(label)) }
        let before = out.chars().count();
        values::inspect(v, t as usize, before, 0, &mut out);
        actors::print(&out);
        kept(v, t as usize)
    }
    "assert" (ok, _, _, _, _) { if ok == 0 { crash("assertion failed") } 0 }
    "assert_equal" (a, b, _, _, t) {
        let t = t as usize;
        if !equal(a, b, t) { crash(format!("expected {}, got {}", shown(b, t, true), shown(a, t, true))) }
        0
    }
    "panic" (v, _, _, _, t) { crash(shown(v, t as usize, false)) }

    "to_float" (v, _, _, _, t) {
        let t = t as usize;
        of_float(match ty(t).form {
            Form::Float => float(v),
            Form::Decimal => Decimal::read(v).show().parse().unwrap(),
            _ => whole(v, t) as f64,
        })
    }
    "to_int" (v, _, _, _, t) {
        let t = t as usize;
        match ty(t).form {
            Form::Float => to_int(float(v)),
            Form::Decimal => decimal_to_int(Decimal::read(v)),
            _ => fit(whole(v, t), 0),
        }
    }
    "round" (v, _, _, _, t) {
        match ty(t as usize).form {
            Form::Float => {
                let (x, down) = (float(v), float(v).floor());
                to_int(if x - down >= 0.5 { down + 1.0 } else { down })
            }
            Form::Decimal => decimal_to_int(Decimal::read(v).round()),
            _ => v,
        }
    }
    "round_to" (v, n, _, _, t) {
        let t = t as usize;
        let n = decimals(n);
        match digits_of(v, t).map(|d| d.round_to(n)) {
            None => v, // nan and inf
            Some(d) => match ty(t).form {
                Form::Float => of_float(d.show().parse().unwrap()),
                Form::Decimal => d.write(),
                _ => v,
            }
        }
    }
    "math_format" (v, n, _, _, t) {
        let n = decimals(n);
        text::make(&digits_of(v, t as usize).map_or_else(|| shown(v, t as usize, false), |d| d.round_to(n).show()))
    }
    "floor" (v, _, _, _, t) {
        match ty(t as usize).form {
            Form::Float => to_int(float(v).floor()),
            Form::Decimal => decimal_to_int(beside(Decimal::read(v), Ordering::Less, "-1")),
            _ => fit(whole(v, t as usize), 0),
        }
    }
    "ceil" (v, _, _, _, t) {
        match ty(t as usize).form {
            Form::Float => to_int(float(v).ceil()),
            Form::Decimal => decimal_to_int(beside(Decimal::read(v), Ordering::Greater, "1")),
            _ => fit(whole(v, t as usize), 0),
        }
    }
    "sqrt" (v, _, _, _, _) { of_float(float(v).sqrt()) }
    "pow" (a, b, _, _, t) { power(a, b, t as usize) }
    "exp" (v, _, _, _, _) { of_float(float(v).exp()) }
    "math_log" (v, _, _, _, _) { of_float(float(v).ln()) }
    "log2" (v, _, _, _, _) { of_float(float(v).log2()) }
    "log10" (v, _, _, _, _) { of_float(float(v).log10()) }
    "sin" (v, _, _, _, _) { of_float(float(v).sin()) }
    "cos" (v, _, _, _, _) { of_float(float(v).cos()) }
    "tan" (v, _, _, _, _) { of_float(float(v).tan()) }
    "asin" (v, _, _, _, _) { of_float(float(v).asin()) }
    "acos" (v, _, _, _, _) { of_float(float(v).acos()) }
    "atan" (v, _, _, _, _) { of_float(float(v).atan()) }
    "atan2" (y, x, _, _, _) { of_float(float(y).atan2(float(x))) }
    "bit_and" (a, b, _, _, _) { a & b }
    "bit_or" (a, b, _, _, _) { a | b }
    "bit_xor" (a, b, _, _, _) { a ^ b }
    "bit_not" (a, _, _, _, t) { bits_of(t as usize, !a) }
    "shift_left" (a, by, _, _, t) { bits_of(t as usize, a.checked_shl(shift(by)).unwrap_or(0)) }
    "shift_right" (a, by, _, _, t) {
        // An unsigned number of 64 bits can look like a negative one.
        if let Form::Sized { signed: false, .. } = ty(t as usize).form { return (a as u64).checked_shr(shift(by)).unwrap_or(0) as i64 }
        a >> shift(by).min(63)
    }
    "bit_count" (a, _, _, _, t) {
        match ty(t as usize).form {
            Form::Sized { bits, .. } if bits < 64 => (a & ((1 << bits) - 1)).count_ones() as i64,
            _ => a.count_ones() as i64,
        }
    }
    "parse_int" (s, _, _, r, _) {
        option(text::str(s).trim_matches(blank).parse().ok(), r)
    }
    "parse_int_in" (s, base, _, r, _) {
        if !(2..=36).contains(&base) { crash(format!("a base goes from 2 to 36, and not to {base}")) }
        option(i64::from_str_radix(text::str(s).trim_matches(blank), base as u32).ok(), r)
    }
    "parse_float" (s, _, _, r, _) {
        // Rust also reads `inf`, `.5` and `5.`.
        let s = text::str(s).trim_matches(blank);
        let is_like_one = s.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-')) && s.split(['e', 'E', '.']).all(|part| part.ends_with(|c: char| c.is_ascii_digit()));
        option(s.parse().ok().filter(|x: &f64| is_like_one && x.is_finite()).map(of_float), r)
    }
    "parse_decimal" (s, _, _, r, _) { option(Decimal::parse(text::str(s).trim_matches(blank)).map(|d| d.write()), r) }
    "abs" (v, _, _, _, t) {
        let t = t as usize;
        match ty(t).form {
            Form::Float => of_float(float(v).abs()),
            Form::Decimal => Decimal::read(v).abs().write(),
            _ => fit(whole(v, t).abs(), t),
        }
    }
    "min" (a, b, _, _, t) { kept(if compare(a, b, t as usize) == Some(Ordering::Greater) { b } else { a }, t as usize) }
    "max" (a, b, _, _, t) { kept(if compare(a, b, t as usize) == Some(Ordering::Less) { b } else { a }, t as usize) }
    "Decimal" (v, _, _, _, t) {
        if let Form::Text = ty(t as usize).form {
            let s = text::str(v);
            return Decimal::parse(s).unwrap_or_else(|| {
                let mut q = String::new();
                quote(s, &mut q);
                crash(format!("{q} is no decimal number"))
            }).write();
        }
        decimal_of(v, t)
    }
    "size" (v, _, _, r, t) { fit(whole(v, t as usize), r as usize) }

    "length" (v, _, _, _, t) {
        match ty(t as usize).form {
            Form::Text => text::str(v).chars().count() as i64,
            Form::Map(..) => map::len(v),
            _ => word(v, list::LEN),
        }
    }
    "is_empty" (v, _, _, _, t) {
        (match ty(t as usize).form {
            Form::Text => text::str(v).is_empty(),
            Form::Map(..) => map::len(v) == 0,
            _ => word(v, list::LEN) == 0,
        }) as i64
    }
    "range" (a, b, _, r, _) {
        if b.saturating_sub(a) > 1 << 32 { crash("this range is too long for a list") }
        list::make(r as usize, &(a..=b).collect::<Vec<_>>())
    }
    "sum" (l, _, _, r, _) {
        let r = r as usize;
        let zero = if let Form::Decimal = ty(r).form { Decimal::parse("0").unwrap().write() } else { 0 }; // also 0.0
        list::items(l).iter().fold(zero, |sum, x| {
            let next = add(sum, *x, r);
            if ty(r).counted { release(sum) }
            next
        })
    }
    "sort" (l, _, _, r, _) {
        let item = list::item_type(r as usize);
        list::of(r as usize, &sorted(list::items(l).to_vec(), |x| *x, item))
    }
    "sort_with" (l, keys, _, r, _) {
        let item = list::item_type(head(keys).ty as usize);
        let all: Vec<(i64, i64)> = list::items(keys).iter().copied().zip(list::items(l).iter().copied()).collect();
        list::of(r as usize, &sorted(all, |x| x.0, item).iter().map(|p| p.1).collect::<Vec<_>>())
    }
    "reverse" (l, _, _, r, _) { list::of(r as usize, &list::items(l).iter().rev().copied().collect::<Vec<_>>()) }
    "contains" (l, x, _, _, t) {
        match ty(t as usize).form {
            Form::Text => text::str(l).contains(text::str(x)) as i64,
            _ => list::items(l).iter().any(|y| equal(x, *y, list::item_type(t as usize))) as i64,
        }
    }
    "get" (l, key, _, r, t) {
        let item = shapes(r as usize)[0].fields[0].1;
        let found = match ty(t as usize).form {
            Form::Map(..) => map::find(l, key),
            _ => usize::try_from(key).ok().and_then(|i| list::items(l).get(i)).copied(),
        };
        option(found.map(|v| kept(v, item)), r)
    }
    "has_key" (m, key, _, _, _) { map::find(m, key).is_some() as i64 }
    "keys" (m, _, _, r, _) { list::of(r as usize, &map::entries(m).map(|e| e.0).collect::<Vec<_>>()) }
    "values" (m, _, _, r, _) { list::of(r as usize, &map::entries(m).map(|e| e.1).collect::<Vec<_>>()) }

    "tables_new" (_, _, _, r, _) { table::new_table(r as usize) }
    "tables_get" (w, key, _, r, _) { option(table::get(w, key), r) }
    "tables_has_key" (w, key, _, _, _) { table::has(w, key) as i64 }
    "tables_length" (w, _, _, _, _) { table::len(w) }
    "tables_put" (w, key, value, _, _) { table::put(w, key, value); 0 }
    "tables_remove" (w, key, _, _, _) { table::remove(w, key); 0 }
    "tables_add" (w, key, amount, r, _) {
        let r = r as usize;
        let mut old = 0;
        // Nothing may crash before the table is free again.
        let new = table::change(w, key, |now| match (now, &ty(r).form) {
            (None, _) => Some(kept(amount, r)),
            (Some(now), Form::Float | Form::Decimal) => Some(add(now, amount, r)),
            (Some(now), _) => {
                old = now;
                let (low, high) = limits(r);
                Some(whole(now, r) + whole(amount, r)).filter(|n| (low..=high).contains(n)).map(|n| n as i64)
            }
        });
        new.unwrap_or_else(|| add(old, amount, r))
    }

    "join" (l, sep, _, _, t) {
        let item = list::item_type(t as usize);
        let mut out = String::new();
        for (i, x) in list::items(l).iter().enumerate() {
            if i > 0 { out.push_str(text::str(sep)) }
            show(*x, item, false, &mut out);
        }
        text::make(&out)
    }
    "split" (s, sep, _, r, _) {
        let (s, sep) = (text::str(s), text::str(sep));
        if sep.is_empty() { return texts(s.char_indices().map(|(i, c)| &s[i..i + c.len_utf8()]), r) }
        texts(s.split(sep), r)
    }
    "words" (s, _, _, r, _) { texts(text::str(s).split(blank).filter(|w| !w.is_empty()), r) }
    "code_points" (s, _, _, r, _) { list::make(r as usize, &text::str(s).chars().map(|c| c as i64).collect::<Vec<_>>()) }
    "from_code_points" (l, _, _, r, _) {
        let all: Option<String> = list::items(l).iter().map(|n| u32::try_from(*n).ok().and_then(char::from_u32)).collect();
        option(all.map(|s| text::make(&s)), r)
    }
    "chars" (s, _, _, r, _) {
        let s = text::str(s);
        texts(s.char_indices().map(|(i, c)| &s[i..i + c.len_utf8()]), r)
    }
    "trim" (s, _, _, _, _) { text::make(text::str(s).trim_matches(blank)) }
    "trim_start" (s, _, _, _, _) { text::make(text::str(s).trim_start_matches(blank)) }
    "trim_end" (s, _, _, _, _) { text::make(text::str(s).trim_end_matches(blank)) }
    "lines" (s, _, _, r, _) { texts(text::str(s).lines(), r) }
    "repeat" (s, times, _, _, _) { text::make(&repeated(text::str(s), times)) }
    "pad_start" (s, width, with, _, _) { text::make(&(padding(s, width, with) + text::str(s))) }
    "pad_end" (s, width, with, _, _) { text::make(&(text::str(s).to_string() + &padding(s, width, with))) }
    "replace" (s, old, by, _, _) { text::make(&text::str(s).replace(text::str(old), text::str(by))) }
    "starts_with" (s, start, _, _, _) { text::str(s).starts_with(text::str(start)) as i64 }
    "ends_with" (s, end, _, _, _) { text::str(s).ends_with(text::str(end)) as i64 }
    "find" (s, part, _, r, _) {
        let s = text::str(s);
        option(s.find(text::str(part)).map(|i| s[..i].chars().count() as i64), r)
    }
    "find_last" (s, part, _, r, _) {
        let s = text::str(s);
        option(s.rfind(text::str(part)).map(|i| s[..i].chars().count() as i64), r)
    }
    "slice" (v, from, to, _, t) {
        let Form::Text = ty(t as usize).form else { return list::slice(v, from, to) };
        let (s, from) = (text::str(v), from.max(0));
        let rest = after(s, from);
        text::make(&rest[..rest.len() - after(rest, to.saturating_sub(from)).len()])
    }
    "upper" (s, _, _, _, _) { text::make(&text::str(s).to_uppercase()) }
    "lower" (s, _, _, _, _) { text::make(&text::str(s).to_lowercase()) }
    "strings_width" (s, _, _, _, _) { unicode::width(text::str(s)) as i64 }
    "strings_take_width" (s, width, _, _, _) { text::make(unicode::fitting(text::str(s), width.max(0) as usize)) }
    "strings_normalize" (s, _, _, _, _) { text::make(&unicode::normalized(text::str(s))) }
    "bytes" (s, _, _, _, _) { bytes::of_text(s) }
    "from_bytes" (b, _, _, r, _) { result(bytes::to_text(b).map_err(|at| format!("these bytes are no text in UTF-8, from position {at} on")), r) }

    "bytes_length" (b, _, _, _, _) { bytes::data(b).len() as i64 }
    "bytes_is_empty" (b, _, _, _, _) { bytes::data(b).is_empty() as i64 }
    "bytes_at" (b, i, _, r, _) { option(usize::try_from(i).ok().and_then(|i| bytes::data(b).get(i)).map(|b| *b as i64), r) }
    "bytes_slice" (b, from, to, _, _) { bytes::slice(b, from, to) }
    "bytes_find" (b, part, _, r, _) { option(bytes::find(bytes::data(b), bytes::data(part)).map(|i| i as i64), r) }
    "bytes_find_last" (b, part, _, r, _) { option(bytes::find_last(bytes::data(b), bytes::data(part)).map(|i| i as i64), r) }
    "bytes_starts_with" (b, start, _, _, _) { bytes::data(b).starts_with(bytes::data(start)) as i64 }
    "bytes_join" (l, _, _, _, _) { bytes::make(&list::items(l).iter().map(|b| bytes::data(*b)).collect::<Vec<_>>().concat()) }
    "bytes_from_list" (l, _, _, _, _) { bytes::make(&list::items(l).iter().map(|b| *b as u8).collect::<Vec<_>>()) }
    "bytes_to_list" (b, _, _, r, _) { list::make(r as usize, &bytes::data(b).iter().map(|b| *b as i64).collect::<Vec<_>>()) }
    "bytes_to_base64" (b, _, _, _, _) { text::make(&bytes::base64(bytes::data(b))) }
    "bytes_from_base64" (s, _, _, r, _) { result(bytes::from_base64(text::str(s)).map(|b| bytes::make(&b)).ok_or("this is no Base64".into()), r) }
    "bytes_gzip" (b, _, _, _, _) { bytes::make(&with_large(bytes::data(b), LARGE, gzip::pack)) }
    "bytes_gunzip" (b, most, _, r, _) {
        let most = usize::try_from(most).unwrap_or(0);
        result(with_large(bytes::data(b), LARGE / 16, move |b| gzip::unpack(b, most)).map(|b| bytes::make(&b)), r)
    }
    "bytes_deflate" (b, _, _, _, _) { bytes::make(&with_large(bytes::data(b), LARGE, gzip::deflate)) }
    "bytes_inflate" (b, most, _, r, _) {
        let most = usize::try_from(most).unwrap_or(0);
        result(with_large(bytes::data(b), LARGE / 16, move |b| gzip::inflate(b, most)).map(|b| bytes::make(&b)), r)
    }
    "bytes_to_hex" (b, _, _, _, _) { text::make(&bytes::hex(bytes::data(b))) }
    "bytes_from_hex" (s, _, _, r, _) { result(bytes::from_hex(text::str(s)).map(|b| bytes::make(&b)).ok_or("bytes have two digits each, from 0 to f".into()), r) }

    "log_debug" (v, message, module, _, t) { logged(log::Level::Debug, message, Some((v, t)), module) }
    "log_debug_plain" (message, module, _, _, _) { logged(log::Level::Debug, message, None, module) }
    "log_info" (v, message, module, _, t) { logged(log::Level::Info, message, Some((v, t)), module) }
    "log_info_plain" (message, module, _, _, _) { logged(log::Level::Info, message, None, module) }
    "log_warn" (v, message, module, _, t) { logged(log::Level::Warn, message, Some((v, t)), module) }
    "log_warn_plain" (message, module, _, _, _) { logged(log::Level::Warn, message, None, module) }
    "log_error" (v, message, module, _, t) { logged(log::Level::Error, message, Some((v, t)), module) }
    "log_error_plain" (message, module, _, _, _) { logged(log::Level::Error, message, None, module) }

    "metrics_add" (labels, name, amount, _, t) { or_crash(metrics::count(text::str(name), amount, about(labels, t))); 0 }
    "metrics_set" (labels, name, value, _, t) { or_crash(metrics::gauge(text::str(name), f64::from_bits(value as u64), about(labels, t))); 0 }
    "metrics_keep" (labels, name, value, _, t) { or_crash(metrics::record(text::str(name), f64::from_bits(value as u64), about(labels, t))); 0 }
    "metrics_clock" (_, _, _, _, _) { metrics::clock().to_bits() as i64 }
    "metrics_text" (_, _, _, _, _) { text::make(&metrics::as_text()) }

    "traces_begin" (name, _, _, _, _) { actors::begin_span(text::str(name)) }
    "traces_finish" (number, _, _, _, _) { actors::finish_span(number); 0 }
    "traces_note" (v, _, _, _, t) {
        if let Some(c) = actors::context() { c.note(about(v, t)) }
        0
    }
    "traces_rename" (name, _, _, _, _) {
        if let Some(c) = actors::context() { c.rename(text::str(name)) }
        0
    }
    "traces_id" (_, _, _, r, _) { option(actors::context().map(|c| text::make(&format!("{:032x}", c.trace))), r) }

    "crypto_sha256" (data, _, _, _, _) { bytes::make(&crypto::sha256(bytes::data(data))) }
    "crypto_sha512" (data, _, _, _, _) { bytes::make(&crypto::sha512(bytes::data(data))) }
    "crypto_hmac" (key, data, _, _, _) { bytes::make(&crypto::hmac(bytes::data(key), bytes::data(data))) }
    "crypto_hmac_sha1" (key, data, _, _, _) { bytes::make(&crypto::hmac_sha1(bytes::data(key), bytes::data(data))) }
    "crypto_sha1" (data, _, _, _, _) { bytes::make(&crypto::sha1(bytes::data(data))) }
    "crypto_rsa_sign" (key, data, _, r, _) {
        let (key, data) = (bytes::data(key).to_vec(), bytes::data(data).to_vec());
        result(actors::elsewhere("a signature", move || crypto::rsa_sign(&key, &data)).map(|b| bytes::make(&b)), r)
    }
    "crypto_rsa_is_signed" (key, data, signature, _, _) { crypto::rsa_is_signed(bytes::data(key), bytes::data(data), bytes::data(signature)) as i64 }
    "crypto_p256_sign" (secret, public, data, r, _) { result(crypto::p256_sign(bytes::data(secret), bytes::data(public), bytes::data(data)).map(|b| bytes::make(&b)), r) }
    "crypto_p256_is_signed" (public, data, signature, _, _) { crypto::p256_is_signed(bytes::data(public), bytes::data(data), bytes::data(signature)) as i64 }
    "crypto_is_hmac" (key, data, code, _, _) { crypto::is_hmac(bytes::data(key), bytes::data(data), bytes::data(code)) as i64 }
    "crypto_is_same" (a, b, _, _, _) { crypto::is_same(bytes::data(a), bytes::data(b)) as i64 }
    "crypto_hash_password" (password, _, _, _, _) {
        let password = text::str(password).to_string();
        text::make(&actors::hashing("a hash", move || crypto::hash_password(&password)))
    }
    "crypto_derive_key" (password, salt, rounds, _, _) {
        let rounds = or_crash(crypto::rounds(rounds));
        let (password, salt) = (text::str(password).to_string(), bytes::data(salt).to_vec());
        bytes::make(&actors::hashing("a key", move || crypto::derived(&password, &salt, rounds)))
    }
    "crypto_is_password" (password, hash, _, _, _) {
        let (password, hash) = (text::str(password).to_string(), text::str(hash).to_string());
        actors::hashing("a hash", move || crypto::is_password(&password, &hash)) as i64
    }
    "crypto_is_outdated" (hash, _, _, _, _) { crypto::is_outdated(text::str(hash)) as i64 }
    "crypto_public_key" (secret, _, _, r, _) { result(crypto::public_key(bytes::data(secret)).map(|b| bytes::make(&b)), r) }
    "crypto_sign" (secret, data, _, r, _) { result(crypto::sign(bytes::data(secret), bytes::data(data)).map(|b| bytes::make(&b)), r) }
    "crypto_is_signed" (public, data, signature, _, _) { crypto::is_signed(bytes::data(public), bytes::data(data), bytes::data(signature)) as i64 }
    "crypto_token" (_, _, _, _, _) { text::make(&crypto::token()) }
    "crypto_seal" (key, data, _, r, _) { result(crypto::seal(bytes::data(key), bytes::data(data)).map(|b| bytes::make(&b)), r) }
    "crypto_open" (key, data, _, r, _) { result(crypto::open(bytes::data(key), bytes::data(data)).map(|b| bytes::make(&b)), r) }

    "kv_write_key" (key, _, _, _, t) {
        let mut out = vec![];
        key::write(key, t as usize, &mut out);
        bytes::make(&out)
    }
    "kv_opener" (_, _, _, _, _) { own_address() }
    "kv_read_key" (data, _, _, r, _) { result(key::read(bytes::data(data), shapes(r as usize)[0].fields[0].1).ok_or("a key does not fit its type".into()), r) }

    "json_parse" (s, _, _, r, _) { parsed(s, r, |s, t| json::read_value(s, t, false).map_or_else(|| data::build(&json::parse(s).map_err(|e| e.shown(s))?, t), Ok)) }
    "json_read" (s, _, _, r, _) { parsed(s, r, |s, t| json::read_value(s, t, true).map_or_else(|| data::fit(&json::parse_exactly(s).map_err(|e| e.shown(s))?, t, data::JSON), Ok)) }
    "json_from" (v, _, _, r, t) { or_crash(actors::with_room(|| data::build(&data::read(v, t as usize, data::JSON)?, r as usize))) }
    "json_write" (v, _, _, _, t) {
        let mut out = String::new();
        if json::write_value(v, t as usize, &mut out) { return text::make(&out) }
        written(v, t, data::JSON, |d, out| json::write(d, None, out))
    }
    "json_pretty" (v, _, _, _, t) { written(v, t, data::JSON, |d, out| json::write(d, Some(0), out)) }
    "validations_read" (s, _, _, r, _) {
        let all = &shapes(r as usize);
        let (s, t) = (text::str(s), all[0].fields[0].1);
        let read = actors::with_room(|| careful(|| json::read_value(s, t, true).map_or_else(|| match json::parse_exactly(s) {
            Ok(d) => data::fit_or_all(&d, t, data::JSON),
            Err(e) => Err(vec![(String::new(), e.shown(s))]),
        }, Ok)));
        let (tag, v) = match read { Ok(w) => (0, w), Err(e) => (1, problems(&e, all[1].fields[0].1)) };
        let w = make(1, r, tag);
        set(w, 0, v);
        w
    }
    "validations_read_form" (s, _, _, r, _) {
        let all = &shapes(r as usize);
        let t = all[0].fields[0].1;
        let read = match careful(|| http::form(text::str(s))) {
            Ok(fields) => data::fit_or_all(&data::of_form(fields, t), t, data::TEXTS),
            Err(why) => Err(vec![(String::new(), why)]),
        };
        let (tag, v) = match read { Ok(w) => (0, w), Err(e) => (1, problems(&e, all[1].fields[0].1)) };
        let w = make(1, r, tag);
        set(w, 0, v);
        w
    }
    "validations_keys" (_, _, _, r, t) { list::make(r as usize, &rules::keys(t as usize).iter().map(|k| text::make(k)).collect::<Vec<_>>()) }
    "validations_steps" (v, limits, is_json, r, t) {
        let limit = |key: &str| map::entries(limits).find(|(k, _)| text::str(*k) == key).map(|e| e.1);
        let mut look = rules::Look { limits: &limit, is_json: is_json != 0, found: vec![] };
        look.at(v, t as usize, "");
        let of = base(list::item_type(r as usize));
        list::make(r as usize, &look.found.iter().map(|s| step(s, of)).collect::<Vec<_>>())
    }
    "validations_placed" (path, at, names, _, _) {
        let name = |own: &str| map::entries(names).find(|(k, _)| text::str(*k) == own).map(|e| text::str(e.1));
        text::make(&rules::placed(text::str(path), text::str(at), name))
    }
    "reflection_find" (place, id, _, r, _) {
        let at = NOTES.lock().unwrap().iter().find(|n| (n.0, n.1) == (place, id)).map(|n| n.2);
        option(at.map(|at| kept(actors::global(at), shapes(r as usize)[0].fields[0].1)), r)
    }
    "csv_build" (header, cells, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        result(careful(|| data::fit_cells(list::items(header), list::items(cells), t)), r)
    }
    "csv_header" (_, _, _, r, t) { texts(data::columns(list::item_type(t as usize)).iter().map(String::as_str), r) }
    "csv_cells" (v, _, _, r, t) { texts(or_crash(data::cells(v, t as usize)).iter().map(String::as_str), r) }

    "reflection_build" (fields, _, _, r, t) { built(fields, t, r, data::PLAIN) }
    "args_fit" (fields, _, _, r, t) { built(fields, t, r, data::TEXTS) }
    "yaml_parse" (s, _, _, r, _) { parsed(s, r, |s, t| data::build(&only_document(s)?, t)) }
    "yaml_read" (s, _, _, r, _) { parsed(s, r, |s, t| data::fit(&only_document(s)?, t, data::YAML)) }
    "yaml_parse_all" (s, _, _, r, _) {
        parsed(s, r, |s, t| {
            let all = yaml::parse(s).map_err(|e| e.shown(s))?;
            Ok(list::make(t, &all.iter().map(|d| data::build(d, list::item_type(t))).collect::<Result<Vec<_>, _>>()?))
        })
    }
    "yaml_write" (v, _, _, _, t) { written(v, t, data::YAML, |d, out| { yaml::write(d, 0, out); Ok(()) }) }

    "sqlite_connect" (path, _, _, r, _) { result(database::open(text::str(path)), r) }
    "sqlite_is_conflict" (error, _, _, _, _) { database::is_conflict(text::str(error)) as i64 }
    "sqlite_is_busy" (error, _, _, _, _) { database::is_busy(text::str(error)) as i64 }
    "sqlite_own" (door, _, _, _, _) { actors::own_database(door); 0 }
    "sqlite_opener" (_, _, _, _, _) { own_address() }
    "sqlite_line_up" (door, _, _, _, _) { database::line_up(door) }
    "sqlite_shut" (door, _, _, _, _) { database::close(door); 0 }
    "sqlite_run" (db, sql, v, r, t) { result(database::run(db, text::str(sql), values_for(v, t)), r) }
    "sqlite_run_plain" (db, sql, _, r, _) { result(database::run(db, text::str(sql), Ok(database::Given::None)), r) }
    "sqlite_query" (db, sql, v, r, t) { queried(db, sql, values_for(v, t), r) }
    "sqlite_query_plain" (db, sql, _, r, _) { queried(db, sql, Ok(database::Given::None), r) }
    "sqlite_first" (db, sql, v, r, t) { first_row(db, sql, values_for(v, t), r) }
    "sqlite_first_plain" (db, sql, _, r, _) { first_row(db, sql, Ok(database::Given::None), r) }
    "sqlite_begin" (turn, _, _, r, _) { result(database::begin(turn), r) }
    "sqlite_finish" (turn, keeps, _, r, _) { done(database::end(turn, keeps != 0), r) }

    "sqlite_next_news" (door, watch, limit, r, _) { result(database::next_news(door, watch, limit).map(i64::from), r) }

    "tasks_start" (f, _, _, _, _) { actors::start_errand(f) as i64 }
    "tasks_done" (v, _, _, _, t) { actors::errand_is_done(v, t as usize); 0 }
    "tasks_await_soon" (task, _, _, r, _) { awaited(task, actors::PATIENCE, r) }
    "tasks_await" (task, limit, _, r, _) { awaited(task, limit, r) }

    "sleep" (ms, _, _, _, _) { actors::sleep(ms); 0 }
    "address_as" (who, spec, _, r, t) { option(actors::is_kind(who, spec as usize).then(|| kept(who, t as usize)), r) }
    "limit_memory" (bytes, _, _, _, _) { actors::limit_memory(bytes); 0 }
    "limit_time" (ms, _, _, _, _) { actors::limit_time(ms); 0 }
    "caller" (_, _, _, r, _) { actors::caller(r as usize) }
    "answers_later" (_, _, _, _, _) { actors::answers_later(); 0 }
    "reply_caller" (to, value, _, _, _) { actors::reply(to, value) as i64 }
    "reply_nothing" (to, _, _, _, _) { actors::reply(to, 0) as i64 }
    "address_caller" (to, _, _, _, _) { actors::address_of_caller(to) }
    "alive" (who, _, _, _, _) { actors::alive(who) as i64 }
    "name" (who, _, _, _, _) { keep(word(who, 2)) }

    "http_exchange" (request, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        result(actors::fetch(asked(request)).map(|p| response(&p, t)), r)
    }
    "http_open_answer" (request, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        result(actors::open_answer(asked(request)).map(|(number, page)| opened(number, &page, t)), r)
    }
    "http_begin_request" (request, size, _, r, _) {
        let size = (size >= 0).then_some(size as u64);
        result(actors::begin_request(client::Asked { body: client::Body::Pieces(size), ..asked(request) }), r)
    }
    "http_makes_body" (number, _, _, _, _) { actors::makes_body(number) as i64 }
    "http_send_piece" (number, data, _, _, _) { actors::send_piece(number, bytes::data(data), false); 0 }
    "http_end_body" (number, _, _, _, _) { actors::send_piece(number, b"", true); 0 }
    "http_end_request" (number, why, is_whole, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        let of = shapes(t)[0].fields[0].1;
        result(actors::end_request(number, text::str(why), is_whole != 0).map(|found| option(found.map(|(number, page)| opened(number, &page, of)), t as i64)), r)
    }
    "http_next_of_answer" (number, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1 as i64;
        result(actors::next_of_answer(number).map(|p| option(p.map(|p| bytes::make(&p)), t)), r)
    }
    "http_close_answer" (number, _, _, _, _) { actors::close_answer(number); 0 }
    "http_length_of" (b, _, _, _, _) { bytes::data(b).len() as i64 }
    "http_joined" (l, _, _, _, _) { bytes::make(&list::items(l).iter().map(|b| bytes::data(*b)).collect::<Vec<_>>().concat()) }
    "http_is_timeout" (error, _, _, _, _) { dial::is_late(text::str(error)) as i64 }
    "http_is_unreachable" (error, _, _, _, _) { client::is_unreachable(text::str(error)) as i64 }
    "http_dial" (request, _, _, r, _) { result(actors::dial_socket(asked(request)).map(i64::from), r) }
    "urls_split" (s, _, _, r, _) {
        let split = careful(|| url::split(text::str(s))).map(|p| {
            let (user, port) = (p.user.map(String::from), p.port.map(|p| p.to_string()));
            let l = shapes(r as usize)[0].fields[0].1;
            let one = list::item_type(l) as i64;
            let all = [Some(p.scheme), user, Some(p.host), port, Some(p.path), p.query, p.fragment];
            list::make(l, &all.map(|part| option(part.map(|s| text::make(&s)), one)))
        });
        result(split, r)
    }
    "urls_join" (base, to, _, r, _) { result(careful(|| url::join(text::str(base), text::str(to))).map(|s| text::make(&s)), r) }
    "urls_pairs" (s, _, _, r, _) { result(careful(|| http::form(text::str(s))).map(|all| pairs(&all, shapes(r as usize)[0].fields[0].1)), r) }
    "urls_encode" (s, _, _, _, _) { text::make(&http::encoded(text::str(s))) }
    "urls_decode" (s, _, _, _, _) { text::make(&http::plain(text::str(s))) }
    "http_phrase" (status, _, _, _, _) { text::make(u16::try_from(status).map_or("", http::phrase)) }
    "http_begin" (fd, _, _, _, _) { actors::begin_http(fd as i32); 0 }
    "http_read" (fd, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        option(careful(|| actors::read_request(fd as i32)).map(|q| request(fd as i32, &q, actors::upload_of(fd as i32, &q), t)), r)
    }
    "http_is_many" (fd, _, _, _, _) { actors::is_many(fd as i32) as i64 }
    "http_begin_many" (fd, _, _, _, _) { careful(|| actors::begin_many(fd as i32)); 0 }
    "http_hear_many" (fd, _, _, _, _) { careful(|| actors::hear_many(fd as i32)); 0 }
    "http_await_many" (fd, _, _, _, _) { actors::await_many(fd as i32); 0 }
    "http_next_of_many" (fd, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        option(careful(|| actors::next_of_many(fd as i32)).map(|(number, q)| {
            let w = make(2, t as i64, 0);
            set(w, 0, number);
            set(w, 1, request(fd as i32, &q, if q.has_more { number } else { 0 }, shapes(t)[0].fields[1].1));
            w
        }), r)
    }
    "http_works_on" (fd, number, who, _, _) { actors::works_on(fd as i32, number, who, false); 0 }
    "http_hands_on" (fd, number, who, _, _) { actors::works_on(fd as i32, number, who, true); 0 }
    "http_ended_one" (fd, who, status, _, _) { actors::ended_one(fd as i32, who, status as u16); 0 }
    "http_answers" (fd, _, _, _, _) { actors::answers(fd as i32); 0 }
    "http_write_one" (fd, number, response, _, _) { actors::write_one(fd as i32, number, word(response, 0) as u16, &headers_of(response), bytes::data(word(response, 2))); 0 }
    "http_begin_one" (fd, number, response, _, _) { actors::begin_one(fd as i32, number, word(response, 0) as u16, &headers_of(response), size_of(response)) as i64 }
    "http_has_maker" (fd, number, maker, _, _) { actors::has_maker(fd as i32, number, maker); 0 }
    "http_write_part" (fd, number, data, _, _) { actors::write_part(fd as i32, number, bytes::data(data)); 0 }
    "http_end_one" (fd, number, _, _, _) { actors::end_one(fd as i32, number); 0 }
    "http_has_room" (fd, number, _, r, _) { option(actors::has_room(fd as i32, number).map(i64::from), r) }
    "http_part_of" (fd, number, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1 as i64;
        let piece = shapes(t as usize)[0].fields[0].1 as i64;
        option(actors::part_of(fd as i32, number).map(|p| result(p.map(|p| option(p.map(|p| bytes::make(&p)), piece)), t)), r)
    }
    "http_flush_many" (fd, _, _, _, _) { actors::flush_many(fd as i32); 0 }
    "http_rest_of_many" (fd, _, _, _, _) { actors::rest_of_many(fd as i32); 0 }
    "http_drain_many" (fd, _, _, _, _) { actors::drain_many(fd as i32); 0 }
    "http_look_at_many" (fd, _, _, _, _) { actors::look_at_many(fd as i32); 0 }
    "http_check" (response, _, _, _, _) {
        let mistake = http::mistake(word(response, 0), &headers_of(response));
        if let Some(why) = mistake { crash(why) }
        if size_of(response).is_some_and(|n| n > i64::MAX as u64) { crash("a body cannot have less than no bytes") }
        0
    }
    "http_tag_of" (data, _, _, _, _) { text::make(&tag_of(data)) }
    "http_visitor_of" (peer, _, _, _, _) { text::make(&http::visitor_of(text::str(peer))) }
    "http_crypto_sum" (data, _, _, _, _) { text::make(&bytes::hex(&crypto::sha256(bytes::data(data)))) }
    "http_cut_out" (data, from, to, _, _) { bytes::slice(data, from, to) }
    "http_look_at" (path, _, _, r, _) {
        let path = text::str(path);
        let t = shapes(r as usize)[0].fields[0].1 as i64;
        result(world::look_at(path).map(|found| option(found.map(|(size, tag)| {
            let w = make(2, shapes(t as usize)[0].fields[0].1 as i64, 0);
            set(w, 0, size as i64);
            set(w, 1, text::make(&tag));
            w
        }), t)), r)
    }
    "http_cut" (who, _, _, _, _) { actors::cut(who); 0 }
    "http_pack" (accepts, response, _, r, _) {
        let headers = headers_of(response);
        let is_made = word(response, 5) != 2;
        let body = word(response, 2);
        let body = if is_made { Err(size_of(response)) } else { Ok(bytes::data(body)) };
        let is_text = word(response, 4) == 2 && http::can_be_packed(word(response, 0) as u16, &headers, body);
        let packs = is_text && http::accepts_gzip(text::str(accepts));
        let w = make(2, r, 0);
        set(w, 0, if is_text { packed(response, &headers, packs, is_made) } else { keep(response) });
        set(w, 1, (packs && is_made) as i64);
        w
    }
    "http_pack_more" (known, pieces, is_last, r, _) {
        let all = list::items(pieces).iter().rev().map(|b| bytes::data(*b)).collect::<Vec<_>>().concat();
        let (known, mut out) = gzip::pack_more(bytes::data(known), &all);
        if is_last != 0 { out.extend(gzip::pack_end(&known)) }
        let w = make(2, r, 0);
        set(w, 0, bytes::make(&known));
        set(w, 1, bytes::make(&out));
        w
    }
    "http_write" (fd, response, _, _, _) {
        let is_there = actors::write_response(fd as i32, word(response, 0) as u16, &headers_of(response), bytes::data(word(response, 2)));
        if !is_there { actors::hang_up() }
        0
    }
    "http_first_look" (fd, _, _, _, _) { actors::first_look(fd as i32) }
    "http_show" (fd, certificate, key, _, _) { or_crash(actors::show_papers(fd as i32, text::str(certificate), text::str(key), &[b"h2", b"http/1.1"])); 0 }
    "http_drain" (_, _, _, _, _) { actors::drain() }
    "http_is_last" (fd, _, _, _, _) { actors::is_last(fd as i32) as i64 }
    "http_is_idle" (fd, _, _, _, _) { actors::is_idle(fd as i32) as i64 }
    "http_is_stale" (fd, _, _, _, _) { actors::is_stale(fd as i32) as i64 }
    "http_upgrade" (fd, response, _, _, _) { actors::upgrade(fd as i32, &headers_of(response)) as i64 }
    "http_begin_pieces" (fd, response, _, _, _) { actors::begin_pieces(fd as i32, word(response, 0) as u16, &headers_of(response), size_of(response)) as i64 }
    "http_next_piece" (fd, request, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1 as i64;
        result(actors::next_piece(fd as i32, request).map(|p| option(p.map(|p| bytes::make(&p)), t)), r)
    }
    "http_hold_limit" (_, _, _, _, _) { actors::hold_limit() }
    "http_go_on_with_limit" (held, _, _, _, _) { actors::go_on_with_limit(held); 0 }
    "http_write_piece" (fd, data, maker, _, _) { actors::write_piece(fd as i32, bytes::data(data), maker); 0 }
    "http_end_pieces" (fd, maker, _, _, _) { actors::end_pieces(fd as i32, maker); 0 }
    "http_listen_for_end" (fd, maker, _, _, _) { actors::listen_for_end(fd as i32, maker) as i64 }
    "http_take_over" (fd, _, _, _, _) { actors::take_over(fd as i32); 0 }
    "http_hear" (fd, owner, _, r, _) { option(careful(|| actors::read_socket(fd as i32, owner)).map(|s| text::make(&s)), r) }
    "http_send_bytes" (fd, b, owner, _, _) { actors::write_socket(fd as i32, websocket::binary(bytes::data(b)), owner, false); 0 }
    "http_send_text" (fd, s, owner, _, _) { actors::write_socket(fd as i32, websocket::text(text::str(s)), owner, false); 0 }
    "http_ping" (fd, owner, _, _, _) { actors::write_socket(fd as i32, websocket::ping(), owner, false); 0 }
    "http_close" (fd, code, owner, _, _) { actors::write_socket(fd as i32, websocket::close(code as u16, ""), owner, true); 0 }
    "http_is_over" (fd, _, _, _, _) { actors::is_done(fd as i32) as i64 }
    "tcp_bind" (port, _, _, _, _) { or_crash(net::bind(port)) as i64 }
    "tcp_accept" (fd, _, _, r, _) { option(actors::accept(fd as i32, false).map(i64::from), r) }
    "http_accept" (fd, _, _, r, _) { option(actors::accept(fd as i32, true).map(i64::from), r) }
    "limit_connections" (all, each, _, _, _) { or_crash(guests::limit(all, each)); 0 }
    "tcp_dial" (host, port, _, r, _) { result(actors::dial(text::str(host), port).map(i64::from), r) }
    "tcp_bind_at" (address, port, _, _, _) { or_crash(sockets::bind_at(text::str(address), port)) as i64 }
    "tcp_bind_unix" (path, _, _, _, _) { or_crash(sockets::bind_unix(text::str(path))) as i64 }
    "tcp_dial_unix" (path, _, _, r, _) { result(sockets::dial_unix(text::str(path)).map(i64::from), r) }
    "tcp_pull_line" (fd, limit, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1 as i64;
        result(sockets::pull_line(fd as i32, limit).map(|l| option(l.map(|l| text::make(&l)), t)), r)
    }
    "tcp_leave_because" (owner, reason, _, _, _) { actors::leave(owner, text::str(reason).into()) }
    "udp_bind" (address, port, _, _, _) { or_crash(sockets::bind_udp(text::str(address), port)) as i64 }
    "udp_port_of" (fd, _, _, _, _) { sockets::udp_port(fd as i32) }
    "udp_next_packet" (fd, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        option(sockets::receive_packet(fd as i32).map(|(data, from, port)| {
            let from = filled(base(shapes(t)[0].fields[1].1), 0, &[text::make(&from), port]);
            filled(t, 0, &[bytes::make(&data), from])
        }), r)
    }
    "udp_send" (fd, data, to, r, _) { done(sockets::send_packet(fd as i32, bytes::data(data), text::str(word(to, 0)), word(to, 1)), r) }
    "udp_exchange" (to, data, limit, r, _) { result(sockets::ask_packet(text::str(word(to, 0)), word(to, 1), bytes::data(data), limit).map(|b| bytes::make(&b)), r) }
    "dns_addresses" (host, _, _, r, _) {
        result(sockets::addresses(text::str(host)).map(|all| texts(all.iter().map(String::as_str), shapes(r as usize)[0].fields[0].1 as i64)), r)
    }
    "archives_zip" (files, _, _, r, _) { archived(files, archive::zip, r) }
    "archives_tar" (files, _, _, r, _) { archived(files, archive::tar, r) }
    "archives_unzip" (data, most, _, r, _) { unarchived(data, most, archive::unzip, r) }
    "archives_untar" (data, most, _, r, _) { unarchived(data, most, archive::untar, r) }
    "archives_pack" (folder, path, _, r, _) {
        let (folder, path) = (text::str(folder).to_string(), text::str(path).to_string());
        done(actors::elsewhere("a folder to be packed", move || archive::pack(&folder, &path)), r)
    }
    "archives_unpack" (path, folder, most, r, _) {
        let (path, folder) = (text::str(path).to_string(), text::str(folder).to_string());
        done(actors::elsewhere("an archive to be unpacked", move || archive::unpack(&path, &folder, most.max(0) as u64)), r)
    }
    "tcp_own" (fd, _, _, _, _) { actors::own_connection(fd as i32); 0 }
    "tcp_await" (fd, _, _, _, _) { actors::await_connection(fd as i32); 0 }
    "tcp_look_again" (fd, _, _, _, _) { actors::look_again(fd as i32); 0 }
    "tcp_let_go" (fd, _, _, _, _) { actors::let_go_of(fd as i32); 0 }
    "tcp_port_of" (fd, _, _, _, _) { net::port(fd as i32) }
    "tcp_peer" (fd, _, _, _, _) { text::make(&net::peer(fd as i32)) }
    "tcp_read" (fd, owner, _, r, _) { option(actors::read(fd as i32, owner).map(|s| bytes::make(&s)), r) }
    "tcp_write" (fd, data, owner, _, _) { actors::write(fd as i32, bytes::data(data), owner); 0 }
    "http_opener" (_, _, _, _, _) { own_address() }
    "tcp_opener" (_, _, _, _, _) { own_address() }
    "tcp_pull_forever" (fd, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1 as i64;
        result(actors::pull(fd as i32, actors::FOR_EVER).map(|p| option(p.map(|p| bytes::make(&p)), t)), r)
    }
    "tcp_pull" (fd, limit, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1 as i64;
        result(actors::pull(fd as i32, limit).map(|p| option(p.map(|p| bytes::make(&p)), t)), r)
    }
    "tcp_push" (fd, data, _, r, _) { result(actors::push(fd as i32, bytes::data(data)).map(|()| 0), r) }
    "tcp_is_quiet" (fd, _, _, _, _) { actors::is_quiet(fd as i32) as i64 }
    "tcp_secure" (fd, host, file, r, _) { result(actors::secure(fd as i32, text::str(host), text::str(file)).map(|()| 0), r) }
    "tcp_show" (fd, certificate, key, _, _) { or_crash(actors::show_papers(fd as i32, text::str(certificate), text::str(key), &[])); 0 }
    "tcp_welcome" (fd, _, _, _, _) { actors::welcome(fd as i32); 0 }
    "tcp_say_end" (fd, _, _, _, _) { actors::say_end(fd as i32); 0 }
    "tcp_with_receipt" (_, _, _, _, _) { actors::with_receipt(); 0 }
    "tcp_tell_end" (owner, _, _, _, _) { actors::tell_end(owner); 0 }
    "tcp_watch" (owner, _, _, _, _) { actors::watch(owner, false); 0 }
    "tcp_leave" (owner, _, _, _, _) { actors::leave(owner, "normal".into()) }

    "files_read" (path, _, _, r, _) { result(actors::read_file(text::str(path)).map(|s| text::make(&s)), r) }
    "files_read_bytes" (path, _, _, r, _) { result(actors::read_bytes(text::str(path)).map(|b| bytes::make(&b)), r) }
    "files_lines" (path, _, _, r, _) {
        result(actors::read_file(text::str(path)).map(|s| texts(s.lines(), shapes(r as usize)[0].fields[0].1 as i64)), r)
    }
    "files_write" (path, s, _, r, _) { done(actors::write_file(text::str(path), text::str(s).as_bytes(), false), r) }
    "files_write_bytes" (path, data, _, r, _) { done(actors::write_file(text::str(path), bytes::data(data), false), r) }
    "files_append" (path, s, _, r, _) { done(actors::write_file(text::str(path), text::str(s).as_bytes(), true), r) }
    "files_attach" (path, access, _, r, _) { result(actors::attach_file(text::str(path), access), r) }
    "files_own" (i, _, _, _, _) { actors::owns_file(i); 0 }
    "files_opener" (_, _, _, _, _) { own_address() }
    "files_next_line" (i, _, _, r, _) {
        let line = actors::with_file(i, false, move || world::next_line(i));
        result(line.map(|l| option(l.map(|s| text::make(&s)), shapes(r as usize)[0].fields[0].1 as i64)), r)
    }
    "files_next_bytes" (i, most, _, r, _) {
        if most < 1 { return result(Err(format!("nobody can read {most} bytes")), r) }
        let data = actors::with_file(i, most > LARGE, move || world::next_bytes(i, most as usize));
        result(data.map(|d| option(d.map(|b| bytes::make(&b)), shapes(r as usize)[0].fields[0].1 as i64)), r)
    }
    "files_put" (i, data, _, r, _) { done(put(i, bytes::data(data).to_vec()), r) }
    "files_put_line" (i, line, _, r, _) { done(put(i, format!("{}\n", text::str(line)).into_bytes()), r) }
    "files_move" (i, position, _, r, _) { done(world::seek(i, position), r) }
    "files_size" (i, _, _, r, _) { result(world::size(i), r) }
    "files_exists" (path, _, _, _, _) { std::fs::exists(text::str(path)).unwrap_or(false) as i64 }
    "files_is_missing" (error, _, _, _, _) { world::is_missing(text::str(error)) as i64 }
    "files_is_denied" (error, _, _, _, _) { world::is_denied(text::str(error)) as i64 }
    "files_delete" (path, _, _, r, _) { done(world::delete(text::str(path)), r) }
    "files_list" (path, _, _, r, _) {
        result(world::list(text::str(path)).map(|l| texts(l.iter().map(String::as_str), shapes(r as usize)[0].fields[0].1 as i64)), r)
    }
    "processes_attach" (command, _, _, r, _) { result(processes::attach(order(command)), r) }
    "processes_launch" (command, _, _, r, _) { result(processes::launch(order(command)), r) }
    "processes_hand_over" (number, _, _, _, _) { processes::hand_over(number); 0 }
    "processes_own" (number, _, _, _, _) { processes::own(number); 0 }
    "processes_next_heard" (number, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        option(processes::next(number).map(|heard| {
            let (tag, part) = match heard { Heard::Output(b) => (0, bytes::make(&b)), Heard::Errors(b) => (1, bytes::make(&b)), Heard::End(code) => (2, code) };
            filled(t, tag, &[part])
        }), r)
    }
    "processes_signal" (number, signal, _, _, _) { processes::signal(number, signal); 0 }
    "processes_id" (number, _, _, _, _) { processes::id(number) }
    "processes_take_input" (number, _, _, _, _) { processes::take_input(number) }

    "files_info" (path, _, _, r, _) { result(folders::info(text::str(path), true).map(|i| about_file(&i, shapes(r as usize)[0].fields[0].1)), r) }
    "files_link_info" (path, _, _, r, _) { result(folders::info(text::str(path), false).map(|i| about_file(&i, shapes(r as usize)[0].fields[0].1)), r) }
    "files_entries" (path, _, _, r, _) {
        let l = shapes(r as usize)[0].fields[0].1;
        let found = at_files(path, path, |path, _| folders::entries(path));
        result(found.map(|all| list::make(l, &all.iter().map(|i| about_file(i, base(list::item_type(l)))).collect::<Vec<_>>())), r)
    }
    "files_delete_all" (path, _, _, r, _) { done(at_files(path, path, |path, _| folders::delete_all(path)), r) }
    "files_copy" (from, to, _, r, _) { done(at_files(from, to, folders::copy), r) }
    "files_copy_all" (from, to, _, r, _) { done(at_files(from, to, folders::copy_all), r) }
    "files_rename" (from, to, _, r, _) { done(folders::rename(text::str(from), text::str(to)), r) }
    "files_write_atomic" (path, s, _, r, _) { done(at_files(path, s, |path, s| folders::write_atomic(path, s.as_bytes())), r) }
    "files_write_bytes_atomic" (path, data, _, r, _) {
        let (path, data) = (text::str(path).to_string(), bytes::data(data).to_vec());
        done(actors::elsewhere("a file", move || folders::write_atomic(&path, &data)), r)
    }
    "files_temp_folder" (_, _, _, r, _) { result(folders::temp(true).map(|p| text::make(&p)), r) }
    "files_temp_file" (_, _, _, r, _) { result(folders::temp(false).map(|p| text::make(&p)), r) }
    "files_link" (path, target, _, r, _) { done(folders::link(text::str(path), text::str(target)), r) }
    "files_link_target" (path, _, _, r, _) { result(folders::link_target(text::str(path)).map(|p| text::make(&p)), r) }
    "files_resolve" (path, _, _, r, _) { result(folders::resolve(text::str(path)).map(|p| text::make(&p)), r) }
    "files_set_mode" (path, mode, _, r, _) { done(folders::set_mode(text::str(path), text::str(mode)), r) }
    "files_make_folder" (path, _, _, r, _) { done(world::make_folder(text::str(path)), r) }
    "files_begin_watch" (path, _, _, r, _) {
        result(watching::begin(text::str(path)).map(|(fd, hold)| {
            actors::own_connection(fd);
            actors::hold_on(hold);
            fd as i64
        }), r)
    }
    "files_changed" (fd, _, _, r, _) {
        let all = if actors::may_come(fd as i32) { watching::changed(fd as i32) } else { vec![] };
        texts(all.iter().map(String::as_str), r)
    }
    "terminal_is_there" (_, _, _, _, _) { terminal::is_there() as i64 }
    "terminal_size" (_, _, _, r, _) { option(terminal::size().map(|(rows, columns)| filled(shapes(r as usize)[0].fields[0].1, 0, &[rows, columns])), r) }
    "terminal_take" (has_screen, mouse, has_releases, r, _) {
        // What was printed before belongs on the usual screen.
        actors::flush();
        result(terminal::take(has_screen != 0, mouse, has_releases != 0).map(|(hold, keys, bell)| {
            actors::own_connection(keys);
            actors::own_connection(bell);
            actors::hold_on(hold);
            let w = make(2, shapes(r as usize)[0].fields[0].1 as i64, 0);
            set(w, 0, keys as i64);
            set(w, 1, bell as i64);
            w
        }), r)
    }
    "terminal_release" (_, _, _, _, _) { actors::forget_held::<terminal::Hold>(|_| true); 0 }
    "terminal_read" (keys, _, _, r, _) { option(actors::read_keys(keys as i32).map(|b| bytes::make(&b)), r) }
    "terminal_is_resized" (bell, _, _, _, _) { actors::read_keys(bell as i32).is_some() as i64 }
    "terminal_read_hidden" (question, _, _, r, _) {
        let question = text::str(question).to_string();
        let line = actors::elsewhere("somebody to type", move || {
            let _hold = terminal::hide()?;
            actors::write_out(&question);
            world::read_input_line()
        });
        result(line.and_then(|l| l.ok_or("nobody typed anything".into())).map(|l| text::make(&l)), r)
    }
    "io_write" (s, _, _, _, _) { actors::write_out(text::str(s)); 0 }
    "io_print_error" (s, _, _, _, _) { actors::print_error(text::str(s)); 0 }
    "io_program" (_, _, _, _, _) { text::make(crate::rt::otlp::NAME.get().map_or("", |n| n)) }
    "io_read_line" (_, _, _, r, _) { option(or_crash(actors::read_input_line()).map(|s| text::make(&s)), r) }
    "io_read_all" (_, _, _, _, _) { text::make(&or_crash(actors::read_input())) }

    "system_args" (_, _, _, r, _) { texts(system::ARGS.get().map_or(&[][..], |a| a).iter().map(String::as_str), r) }
    "system_environment" (_, _, _, r, _) { map_of(&system::environment(), r as usize) }
    "system_current_folder" (_, _, _, _, _) { text::make(&std::env::current_dir().map_or("/".into(), |p| p.to_string_lossy().into_owned())) }
    "system_host_name" (_, _, _, _, _) { text::make(&system::host_name()) }
    "system_cores" (_, _, _, _, _) { std::thread::available_parallelism().map_or(1, |n| n.get() as i64) }
    "system_process_id" (_, _, _, _, _) { std::process::id() as i64 }
    "system_env" (name, _, _, r, _) { option(system::env(text::str(name)).map(|s| text::make(&s)), r) }
    "jobs_is_paused" (_, _, _, _, _) { actors::paused_now().is_some() as i64 }
    "main_failed" (text, _, _, _, _) {
        eprintln!("{}", text::str(text));
        actors::exit(1)
    }
    "system_exit" (code, _, _, _, _) {
        if !(0..=255).contains(&code) { crash(format!("a program ends with a number from 0 to 255, not {code}")) }
        actors::exit(code as i32)
    }
    "regex_contains" (s, p, _, _, _) { pattern(p, false).find(text::str(s), 0, true).is_some() as i64 }
    "regex_matches" (s, p, _, _, _) { pattern(p, true).find(text::str(s), 0, true).is_some() as i64 }
    "regex_find" (s, p, _, r, _) {
        let (p, s) = (pattern(p, false), text::str(s));
        option(p.find(s, 0, false).map(|f| matched(&p, s, &f, shapes(r as usize)[0].fields[0].1)), r)
    }
    "regex_find_all" (s, p, _, r, _) {
        let (p, s) = (pattern(p, false), text::str(s));
        list::make(r as usize, &p.all(s).iter().map(|f| matched(&p, s, f, list::item_type(r as usize))).collect::<Vec<_>>())
    }
    "regex_replace" (s, p, by, _, _) {
        let (p, s, by) = (pattern(p, false), text::str(s), text::str(by));
        let (mut out, mut at) = (String::with_capacity(s.len()), 0);
        for f in p.all(s) {
            out.push_str(&s[at..f[0]]);
            or_crash(p.fill(by, s, &f, &mut out));
            at = f[1];
        }
        text::make(&(out + &s[at..]))
    }
    "regex_split" (s, p, _, r, _) {
        let (p, s) = (pattern(p, false), text::str(s));
        let mut at = 0;
        let mut parts: Vec<&str> = p.all(s).iter().map(|f| &s[std::mem::replace(&mut at, f[1])..f[0]]).collect();
        parts.push(&s[at..]);
        texts(parts.into_iter(), r)
    }
    "regex_parts" (s, p, _, r, _) {
        let (p, s) = (pattern(p, false), text::str(s));
        let field = |i: usize| shapes(r as usize)[0].fields[i].1;
        let pair = list::item_type(field(0));
        let mut at = 0;
        let all: Vec<i64> = p.all(s).iter().map(|f| {
            let w = make(2, pair as i64, 0);
            set(w, 0, text::make(&s[std::mem::replace(&mut at, f[1])..f[0]]));
            set(w, 1, matched(&p, s, f, shapes(pair)[0].fields[1].1));
            w
        }).collect();
        let w = make(2, r, 0);
        set(w, 0, list::make(field(0), &all));
        set(w, 1, text::make(&s[at..]));
        w
    }
    "regex_escape" (s, _, _, _, _) { text::make(&regex::escaped(text::str(s))) }
    "regex_check" (p, _, _, r, _) { done(careful(|| regex::kept(text::str(p), false)).map(|_| ()), r) }
    "time_now" (_, _, _, _, _) { system::now() }
    "time_ticks" (_, _, _, _, _) { system::ticks() }
    "time_pause" (_, _, _, _, _) { actors::pause_clock(); 0 }
    "time_date" (ms, _, _, r, _) {
        let w = make(7, r, 0);
        for (i, part) in system::parts(ms).into_iter().enumerate() { set(w, i, part) }
        w
    }
    "time_moment" (date, _, _, _, _) {
        system::moment(std::array::from_fn(|i| word(date, i))).unwrap_or_else(|| crash("this date is too far away for an Int"))
    }
    "time_weekday" (ms, _, _, _, _) { system::weekday(ms) }
    "time_to_iso" (ms, _, _, _, _) { text::make(&system::to_iso(ms)) }
    "time_parse_iso" (s, _, _, r, _) { option(system::parse_iso(text::str(s)), r) }
    "time_zone" (name, _, _, r, _) {
        let t = shapes(r as usize)[0].fields[0].1;
        result(zone::find(text::str(name)).map(|_| {
            let w = make(1, t as i64, 0);
            set(w, 0, keep(name));
            w
        }), r)
    }
    "time_local_name" (_, _, _, _, _) { text::make(&zone::local()) }
    "time_offset" (ms, z, _, _, _) { zone_of(z).ahead(ms.div_euclid(1000)) * 1000 }
    "time_in_zone" (shown, z, _, _, _) { zone_of(z).moment(shown.div_euclid(1000)) * 1000 + shown.rem_euclid(1000) }
    "time_iso_in_zone" (ms, z, _, _, _) { text::make(&system::to_iso_ahead(ms, zone_of(z).ahead(ms.div_euclid(1000)))) }
    "cluster_begin" (settings, _, _, r, _) {
        let part = |i| text::str(word(settings, i)).to_string();
        done(actors::far::join(part(3), word(settings, 2), part(1), word(settings, 4) != 0, word(settings, 5) != 0), r)
    }
    "cluster_become_hub" (_, _, _, _, _) { actors::far::become_hub(); 0 }
    "cluster_hub" (_, _, _, r, _) { option(actors::far::hub(), r) }
    "cluster_seek" (all, _, _, _, _) { actors::far::seek(list::items(all).iter().map(|w| text::str(*w).into()).collect()); 0 }
    "cluster_addresses" (host, _, _, r, _) {
        result(actors::far::addresses(text::str(host)).map(|all| texts(all.iter().map(String::as_str), shapes(r as usize)[0].fields[0].1 as i64)), r)
    }
    "cluster_all_nodes" (_, _, _, r, _) { list::make(r as usize, &actors::far::nodes().iter().map(|n| node(n, list::item_type(r as usize))).collect::<Vec<_>>()) }
    "cluster_home" (w, _, _, r, _) { option(actors::far::home_of(w).map(|n| node(&n, shapes(r as usize)[0].fields[0].1)), r) }
    "cluster_is_heard" (topic, _, _, _, _) { actors::topics::has_listeners(text::str(topic), true) as i64 }
    "cluster_numbers" (_, _, _, _, _) { text::make(&metrics::report()) }
    "topics_opener" (_, _, _, _, _) { own_address() }
    "topics_begin" (topic, _, _, r, _) {
        let none = shapes(r as usize)[0].fields[0].1;
        result(actors::topics::listen(text::str(word(topic, 0)), word(topic, 1) != 0, shapes(none)[0].fields[0].1).map(|()| option(None, none as i64)), r)
    }
    "topics_take" (_, _, _, r, _) { option(actors::topics::next(shapes(r as usize)[0].fields[0].1), r) }
    "topics_send" (value, topic, _, _, t) { actors::topics::publish(text::str(word(topic, 0)), word(topic, 1) != 0, value, t as usize); 0 }
    "random_int" (from, to, _, _, _) {
        if from > to { crash(format!("there is no number from {from} to {to}")) }
        system::random_int(from, to)
    }
    "random_float" (_, _, _, _, _) { of_float(system::random_float()) }
    "bytes_pack" (parts, how, _, _, t) {
        let no_sign = |t: usize| matches!(ty(base(t)).form, Form::Sized { signed: false, .. });
        let values = shapes(t as usize)[0].fields.iter().enumerate().map(|(i, f)| (word(parts, i), no_sign(f.1)));
        let how = unsafe { std::slice::from_raw_parts(how as *const i64, shapes(t as usize)[0].fields.len()) };
        bytes::pack(values, how).unwrap_or_else(|why| crash(why))
    }
    "random_bytes" (n, _, _, _, _) {
        if !(0..=1 << 30).contains(&n) { crash(format!("cannot make {n} bytes")) }
        bytes::make(&system::random_bytes(n as usize))
    }
}

fn node((name, id): &(String, String), t: usize) -> i64 {
    let w = make(2, t as i64, 0);
    set(w, 0, text::make(name));
    set(w, 1, text::make(id));
    w
}

// For a processor that cannot round on its own.
unsafe extern "C" {
    fn ceil(x: f64) -> f64;
    fn floor(x: f64) -> f64;
    fn trunc(x: f64) -> f64;
    fn rint(x: f64) -> f64;
}

/// Name, address, and how many words it takes. All give one back.
pub fn functions() -> Vec<(&'static str, *const u8, usize)> {
    macro_rules! table { ($($f:path, $n:literal;)*) => { vec![$((stringify!($f), $f as *const u8, $n)),*] } }
    table! {
        turn, 0; grow, 3; no_branch, 0; stop, 0; no_division, 0; no_item, 2;
        values::destroy, 1; values::unique, 1; make, 3; end_shell, 1; equals, 3; compares, 3; compares_mixed, 2;
        bad_number, 4; float_rest, 2; decimal, 3; decimal_negative, 1; decimal_of, 2;
        text::concat, 2; bytes::concat, 2; bytes::is_around, 2; bytes::between, 2; bytes::part, 3; bytes::skip, 3; bytes::is_at, 3; bytes::length, 3; bytes::number, 4; template, 3; html, 3; print, 3;
        list_of, 3; list::append, 2; list::concat, 2; list::prepend, 3; list::rest, 2; list::into_rest, 2;
        new_map, 2; map::put, 3; map::remove, 2; list::put, 3; map::next, 2; at_key, 3; key_at, 2; value_at, 2;
        next_state, 2; set_global, 2; later_mark, 0; put_off, 1; run_later, 1;
        own_address, 0; address, 2; registered, 2; plan, 3; plan_child, 4; spawn, 4; spawn_function, 2; delegate, 3;
        ceil, 1; floor, 1; trunc, 1; rint, 1;
        send, 6; ask, 6; watch, 2; receive, 1; c::call, 3;
    }
}

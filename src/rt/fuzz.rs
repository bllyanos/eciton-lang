//! What `src/fuzz.rs` throws its inputs at, and what has to be so after each of them.

use super::data::Data;
use super::http::{self, Pulled};
use super::values::{Form, Shape};
use super::{archive, decimal::Decimal, gzip, hpack, http2, json, key, regex, text, url, values, websocket, wire, yaml};
use crate::fuzz::{Random, Target};
use std::sync::Once;

pub fn targets() -> Vec<Target> {
    vec![
        ("http", http1, &[
            b"\x00GET /a%20b?x=1&y=+2 HTTP/1.1\r\nhost: a\r\n\r\nGET / HTTP/1.1\r\nHost: b:80\r\nConnection: close\r\n\r\n",
            b"\x05POST /a HTTP/1.1\r\nhost: a\r\ncontent-length: 5\r\n\r\nhelloGET / HTTP/1.0\r\n\r\n",
            b"\x0bPOST /a HTTP/1.1\r\nhost: [::1]:80\r\ntransfer-encoding: chunked\r\nexpect: 100-continue\r\n\r\n5;a=b\r\nhello\r\n1f\r\n0123456789012345678901234567890\r\n0\r\na: b\r\n\r\nGET http://a/b HTTP/1.1\r\nhost: c\r\n\r\n",
            b"\x01GET /ws HTTP/1.1\r\nhost: a\r\nupgrade: websocket\r\nconnection: upgrade\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n\x81\x83\x01\x02\x03\x04\x60\x60\x60",
        ], &[b"\r\n", b"\r\n\r\n", b"\n", b"\0", b": ", b"content-length: ", b"transfer-encoding: chunked\r\n", b"host: a\r\n", b"0\r\n\r\n", b"%2e%2e", b"%", b"/", b"?", b"ffffffffffffffff", b"99999999999999999999", b"HTTP/1.1", b"connection: close\r\n", b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"]),
        ("http2", http2, &[
            b"\x04\0\0\0\0\x01\x05\x01\x0f\x82\x84\x86\x41\x8a\xa0\xe4\x1d\x13\x9d\x09\xb8\xf0\x1e\x07\x40\x01",
            b"\x04\0\0\0\0\x01\x04\x01\x04\x83\x84\x86\x41\0\x01\x01\x05hello\x42\x01\x43\x02\x44\x01\x03\0\x01\x04\0\0\0\x08",
            b"\x04\0\0\x06\0\x04\0\0\0\x01\x01\x05\x01\x04\x82\x84\x86\x41\x45\x01\x46\x01\xff\x47\x01\x08\0\0\x04\0\0\0\x05\x48\x49\x4a",
        ], &[b"\x82", b"\x84", b"\x86", b"\x41", b"\x88", b"\x40", b"\x3f\xe1\x1f", b"\x20", b"\x7f\xff\xff\xff", b"\0\0\0\0"]),
        ("hpack", hpack, &[b"\x82\x86\x84\x41\x0f\x77\x77\x77\x2e\x65\x78\x61\x6d\x70\x6c\x65\x2e\x63\x6f\x6d", b"\x82\x86\x84\x41\x8c\xf1\xe3\xc2\xe5\xf2\x3a\x6b\xa0\xab\x90\xf4\xff", b"\x3f\xe1\x1f\x40\x01a\x01b\xbe"], &[b"\xbe", b"\xff\xff\xff\xff\x0f", b"\x20", b"\x3f\xe1\x1f"]),
        ("websocket", socket, &[b"\x00\x81\x05hello\x89\0\x01\x01a\x80\x01b\x88\x02\x03\xe8", b"\x01\x81\x83\x01\x02\x03\x04\x60\x60\x60\x88\x82\0\0\0\0\x03\xe8", b"\x02\x81\x7e\0\x80", b"\x02\x82\x7f\0\0\0\0\0\0\0\x05hello"], &[b"\x81\x7f\xff\xff\xff\xff\xff\xff\xff\xff", b"\x88\x02\x03\xe8", b"\x80\x80\0\0\0\0"]),
        ("gzip", unpack, &[b"\x03\x1f\x8b\x08\0\0\0\0\0\0\x03\x4b\x4c\x4c\x04\0\x45\xe5\x98\x0b\x03\0\0\0\0\0", b"\x01\x1f\x8b\x08\x1e\0\0\0\0\0\x03\x02\0ab name\0say\0\0\0\x4b\x4c\x4c\x04\0", b"\x07aaaaaaaaaaaaabcabcabcabc"], &[b"\x1f\x8b\x08", b"\0\0\xff\xff"]),
        ("archive", open_archive, &[
            b"\x00PK\x03\x04\x14\0\0\x08\0\0\0\0\x21\0\x83\x16\xdc\x8c\x01\0\0\0\x01\0\0\0\x01\0\0\0axPK\x01\x02\x14\x03\x14\0\0\x08\0\0\0\0\x21\0\x83\x16\xdc\x8c\x01\0\0\0\x01\0\0\0\x01\0\0\0\0\0\0\0\0\0\0\0\xa4\x81\0\0\0\0aPK\x05\x06\0\0\0\0\x01\0\x01\0\x2f\0\0\0\x20\0\0\0\0\0",
            b"\x03a:0:some data", b"\x07a/b:x:12 path=../c\n",
        ], &[b"PK\x01\x02", b"PK\x03\x04", b"PK\x05\x06", b"PK\x06\x06", b"PK\x06\x07", b"\xff\xff\xff\xff", b"../", b"/", b":0:", b":1:", b":2:", b":5:", b":x:", b":L:", b":K:", b"11 size=99\n", b"12 path=a/b\n"]),
        ("json", read_json, &[br#"{"a": [1, -2.5e+3, true, null], "b\u00e9\ud83d\ude00": {"c": "x\ny"}, "d": [], "e": {}}"#, br#"{"n":1,"x":2.5,"s":"a","all":[1,2],"map":{"a":{"n":1,"x":1,"s":"","all":[],"map":{},"d":1.50}},"d":12345678901234567890.1}"#], &[b"\\u", b"\\ud800", b"1e999", b"-0", b"9223372036854775808", b"null", b"\"", b"[[[[", b"]]]]", b"{\"\":", b"\"n\":", b"\"map\":"]),
        ("yaml", read_yaml, &[b"# c\n--- &a\nx: &b [1, 'it''s', {k: v}]\ny: *b\nz:\n- |+2\n   t\n\n- >-\n  a\n  b\n- ? k\n  : \"q\\x41\\\n   r\"\n<<: {m: !!str 1}\n...\n%YAML 1.2\n---\nplain\n more\n"], &[b"- ", b": ", b"? ", b"&a ", b"*a", b"|", b">", b"\n", b"  ", b"---\n", b"...\n", b"<<: ", b"!!str ", b"{", b"}", b"[", b"]", b"\"", b"'", b"\\", b"#"]),
        ("regex", find_all, &[b"(a|b)*c?[^x-z\\d]{2,5}$\nabacus 12", b"(?i)(\\w+)@(\\w+)\\.com\nana@example.com", b"^(a+)+$\naaaaaaaaaaaaaaaaaaaaaaaaaaaa!"], &[b"(", b")", b"*", b"+", b"?", b"{1000}", b"{0,1000}", b"[^", b"]", b"\\b", b"(?i)", b"(?:", b"|", b"\\p", b"\\x{", b"\n"]),
        ("client", super::client::fuzz, &[b"\x00HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhello", b"\x05HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nx: a\r\n b\r\n\r\n5;x\r\nhello\r\n0\r\n\r\n", b"\x01HTTP/1.1 302 Found\r\nlocation: ../a/./b?x#y\r\ncontent-length: 0\r\n\r\n", b"\x03HTTP/1.0 200\r\n\r\nall of it", b"\x00https://user.example.com:8443/a/b?c=d#e\n//other/x"], &[b"\r\n", b"\n", b"transfer-encoding: chunked\r\n", b"content-length: 5\r\n", b"location: ", b"/", b"../", b"./", b"//", b"?", b"ffffffffffffffff\r\n", b"http://", b"[::1]"]),
        ("address", address, &[b"/a%20b/c?x=1&y=%F0%9F%98%80", b"a=1&b=+2", b"[::1]:80", b"gzip;q=0.5, *;q=0", b"https://a:b%40@c.d:81/e/../f?g=h#i"], &[b"%2e", b"%00", b"/", b"&", b"=", b"+", b"%"]),
        ("numbers", numbers, &[b"12.50", b"-1e-20", b"\x82\x04\x06", b"\x02a\0\xff\0\0"], &[b"e", b".", b"-", b"e999999999", b"0000000000", b"\0\xff", b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\x01"]),
        ("source", source, &[
            b"import io\n\nstruct A do\n  x: Int = 1\nend\n\nfn main() do\n  a = [1, 2] |> lists.map(x -> x * 2)\n  io.print(\"a #{a} b\", A(x: 1) with (x: 2))\nend\n",
            b"actor Counter(start: Int) do\n  state n: Int = start\n  on Add(by: Int) Int, do: reply n + by with (n: n + by)\n  on Down(_, why), do: stop\nend\n",
            b"fn f(n: Int) Int\nfn f(0), do: 1\nfn f(n) when n > 1 do\n  match n do\n    2 -> if true do 1 else 2 end\n    _ -> do\n      n\n    end\n  end\nend\n",
        ], &[b"do\n", b"end\n", b"fn ", b"\"", b"\"\"\"", b"#{", b"}", b"(", b")", b"[", b"|>", b"->", b", do: ", b"with (", b"\n", b"  ", b"match ", b"if ", b"else ", b"#", b"0x", b"1_000", b"on ", b"server ", b"import ", b"html\"\"\"", b"<div>"]),
    ]
}

/// `data` in pieces, or all at once.
fn cut<'a>(data: &'a [u8], how: u8) -> Vec<&'a [u8]> {
    let mut r = Random(how as u64);
    let most = match how % 4 { 0 => return vec![data], 1 => 1, 2 => 7, _ => 700 };
    // Byte by byte is for what is short.
    let most = most.max(data.len() / 2000);
    let (mut rest, mut all) = (data, vec![]);
    while !rest.is_empty() {
        let (one, more) = rest.split_at((1 + r.next(most)).min(rest.len()));
        all.push(one);
        rest = more;
    }
    all
}

fn http1(data: &[u8]) {
    let Some((how, data)) = data.split_first() else { return };
    let small = if how & 16 != 0 { 10 } else { http::SMALL_BODY };
    let read = |how: u8| {
        let mut r = http::Reader::new(small);
        let mut said: Vec<String> = vec![];
        let mut heard = vec![]; // once it is a WebSocket
        let mut body: Option<Vec<u8>> = None;
        let mut socket: Option<websocket::Reader> = None;
        for part in cut(data, how) {
            if let Some(s) = &mut socket {
                s.add(part);
                hear(s, &mut heard);
                continue;
            }
            r.add(part);
            loop {
                if let Some(sent) = &mut body {
                    match r.pull() {
                        Ok(Pulled::Some(piece)) => { assert!(!piece.is_empty()); sent.extend(piece) }
                        Ok(Pulled::Later) => break,
                        Ok(Pulled::End) => {
                            said.push(format!("{sent:?}"));
                            body = None;
                            r.answer(200, &[], b"");
                        }
                        Err(e) => { said.push(format!("{e:?}")); return (said, heard) }
                    }
                    if r.is_over { return (said, heard) }
                    continue;
                }
                match r.next() {
                    Ok(Some(mut q)) => {
                        assert!(q.path.iter().all(|p| p != ".." && !p.contains('\0')), "{:?}", q.path);
                        assert!(q.headers.iter().all(|h| http::is_token(&h.0) && http::is_plain(&h.1)));
                        assert!(q.headers.iter().filter(|h| h.0 == "content-length" || h.0 == "transfer-encoding").count() < 2);
                        let sent = std::mem::take(&mut q.body);
                        let is_large = std::mem::take(&mut q.has_more);
                        said.push(format!("{q:?}"));
                        if is_large { body = Some(sent); continue }
                        said.push(format!("{sent:?}"));
                        if let Some((_, rest)) = r.upgrade(&[]) {
                            let mut s = websocket::Reader::new(rest, 1000, false);
                            hear(&mut s, &mut heard);
                            socket = Some(s);
                            break;
                        }
                        r.answer(200, &[], b"");
                        if r.is_over { return (said, heard) }
                    }
                    Ok(None) => break,
                    Err(e) => { said.push(format!("{e:?}")); return (said, heard) }
                }
            }
            if r.is_other { said.push("h2".into()); return (said, heard) }
        }
        (said, heard)
    };
    assert_eq!(read(0), read(how | 1), "in pieces it says something else");
}

/// The first byte of each part says what happens: a frame comes, or the program does something.
fn http2(data: &[u8]) {
    let mut s = http2::Session::new(1000, "1.2.3.4:5".into());
    let mut at = data;
    let mut out = vec![];
    let mut actor = 1;
    s.add(http2::PREFACE);
    while let Some((what, rest)) = at.split_first() {
        at = rest;
        let mut byte = || at.split_first().map_or(0, |(b, rest)| { at = rest; *b });
        match what {
            0x00..=0x3f => {
                let (flags, stream) = (byte(), byte() as u32);
                let most = byte() as usize * if what & 0x20 != 0 { 64 } else { 1 };
                let n = most.min(at.len());
                let mut frame = (n as u32).to_be_bytes()[1..].to_vec();
                frame.extend([what & 15, flags]);
                frame.extend(stream.to_be_bytes());
                frame.extend(&at[..n]);
                at = &at[n..];
                if what & 0x10 != 0 { for b in &frame { s.add(&[*b]) } } else { s.add(&frame) }
            }
            0x40 | 0x41 => if let Some((id, q)) = s.next() {
                assert!(q.headers.iter().all(|h| http::is_token(&h.0) && http::is_plain(&h.1)));
                actor += 1;
                s.works_on(id, actor, false);
            },
            0x42 => { let id = byte() as u32; s.pull(id).ok(); }
            0x43 => { let id = byte() as u32; s.answer(id, 200, &[("a", "b"), ("set-cookie", "c")], &[7; 3000]) }
            0x44 => { let id = byte() as u32; if s.begin_pieces(id, 200, &[], None) { actor += 1; s.works_on(id, actor, true); s.has_maker(id, actor) } }
            0x45 => { let id = byte() as u32; if s.has_room(id) == Some(true) { s.piece(id, &[1; 9000]) } }
            0x46 => { let id = byte() as u32; s.end_pieces(id) }
            0x47 => { let who = byte() as usize; s.ended(who); }
            0x48 => s.look(byte() & 1 != 0),
            0x49 => s.drain(),
            0x4a => s.hang_up(),
            _ => out.extend(s.take_out()),
        }
        s.unwanted.clear();
        if out.len() > 1 << 20 { out.clear() }
    }
    let rest = s.take_out();
    assert!(rest.len() < 40 << 20, "{} bytes wait", rest.len());
    if out.is_empty() { out = rest } else { return }
    // Whole frames, none too long.
    let mut at = &out[..];
    while let Some((head, rest)) = at.split_at_checked(9) {
        let n = u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize;
        assert!(n <= 16 * 1024 && head[3] <= 9);
        at = &rest[n..];
    }
    assert!(at.is_empty());
}

fn hpack(data: &[u8]) {
    let mut d = hpack::Decoder::new();
    let (mut e, mut back) = (hpack::Encoder::new(), hpack::Decoder::new());
    for block in data.split(|b| *b == 0xaa) {
        let mut all: Vec<(String, String)> = vec![];
        let mut size = 0;
        let is_fine = d.read(block, |n, v| {
            size += n.len() + v.len() + 32;
            if size < 1 << 16 && let (Ok(n), Ok(v)) = (std::str::from_utf8(n), std::str::from_utf8(v)) { all.push((n.into(), v.into())) }
        });
        if is_fine.is_err() { return }
        e.limit(block.len() * 37 % 5000);
        let mut out = vec![];
        all.iter().for_each(|(n, v)| e.write(n, v, &mut out));
        let mut again = vec![];
        assert!(back.read(&out, |n, v| again.push((String::from_utf8(n.to_vec()).unwrap(), String::from_utf8(v.to_vec()).unwrap()))).is_ok());
        assert_eq!(all, again);
    }
}

/// All that is there, with pongs next to each other as one: how many go out together depends on what came together.
fn hear(s: &mut websocket::Reader, all: &mut Vec<websocket::News>) {
    while let Some(news) = s.next() {
        match (all.last_mut(), news) {
            (Some(websocket::News::Reply(before)), websocket::News::Reply(more)) => before.extend(more),
            (_, news) => all.push(news),
        }
    }
}

fn socket(data: &[u8]) {
    let Some((how, data)) = data.split_first() else { return };
    let read = |cuts: u8| {
        let mut s = websocket::Reader::new(vec![], 1000, how & 1 == 0);
        let mut said = vec![];
        for part in cut(data, cuts) {
            s.add(part);
            hear(&mut s, &mut said);
        }
        if s.is_client { said.iter_mut().for_each(|news| if let websocket::News::Reply(pongs) = news { *pongs = unmasked(pongs) }) }
        said
    };
    assert_eq!(read(0), read(how | 1));
}

/// Pongs of a client, without the bytes of chance that each is mixed with.
fn unmasked(mut pongs: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    while let [0x8a, size, a, b, c, d, rest @ ..] = pongs {
        assert!(*size >= 0x80, "a client has to mask");
        let (data, more) = rest.split_at((*size & 0x7f) as usize);
        out.extend([0x8a, size & 0x7f]);
        out.extend(data.iter().zip([a, b, c, d].into_iter().cycle()).map(|(x, mask)| x ^ mask));
        pongs = more;
    }
    assert!(pongs.is_empty(), "this is no pong: {pongs:?}");
    out
}

/// A zip as it is, or a tar whose blocks have the right sums: each has a name, a kind and data.
fn open_archive(data: &[u8]) {
    const MOST: u64 = 1 << 20;
    let Some((how, data)) = data.split_first() else { return };
    let found = if how & 1 == 0 {
        archive::unzip(data, MOST)
    } else {
        let mut parts = data.splitn(3, |b| *b == b':');
        let (name, kind, data) = (parts.next().unwrap_or(b""), parts.next().and_then(|k| k.first()).unwrap_or(&b'0'), parts.next().unwrap_or(b""));
        let mut all = archive::block(name, *kind, data);
        if how & 2 != 0 { all.extend(archive::block(b"next", if how & 4 != 0 { b'0' } else { b'1' }, name)) }
        archive::untar(&all, MOST)
    };
    let Ok(found) = found else { return };
    assert!(found.values().map(|v| v.len() as u64).sum::<u64>() <= MOST);
    assert!(found.keys().all(|k| !k.starts_with('/') && !k.split('/').any(|p| p == "..")), "{:?}", found.keys());
    let files: Vec<_> = found.clone().into_iter().collect();
    assert!(archive::unzip(&archive::zip(&files).unwrap(), MOST).unwrap() == found);
    assert!(archive::untar(&archive::tar(&files).unwrap(), MOST).unwrap() == found);
}

fn unpack(data: &[u8]) {
    const MOST: usize = 1 << 20;
    let Some((how, data)) = data.split_first() else { return };
    // Byte by byte, much more would take long here and nowhere else.
    let data = &data[..data.len().min(50_000)];
    let whole = gzip::unpack(data, MOST);
    if let Ok(raw) = gzip::inflate(data, MOST) { assert!(gzip::inflate(&gzip::deflate(&raw), MOST).unwrap() == raw) }
    let mut u = gzip::Unpacker::new();
    let mut out = vec![];
    let mut failed = None;
    'all: for part in cut(data, *how) {
        u.add(part);
        loop {
            match u.next(5000) {
                Ok(more) if more.is_empty() => break,
                Ok(more) => out.extend(more),
                Err(e) => { failed = Some(e); break 'all }
            }
            if out.len() > MOST { break 'all }
        }
    }
    if out.len() <= MOST {
        match &whole {
            Ok(all) => assert!(failed.is_none() && *all == out, "{failed:?}"),
            Err(why) => assert!(failed.is_some() || !u.is_done(), "{why}"),
        }
    }
    assert_eq!(gzip::unpack(&gzip::pack(data), data.len()).as_deref(), Ok(data));
    let (mut known, mut packed) = (vec![], vec![]);
    for part in cut(data, how | 3) {
        let (now, more) = gzip::pack_more(&known, part);
        packed.extend(more);
        known = now;
    }
    if known.is_empty() { return }
    packed.extend(gzip::pack_end(&known));
    assert_eq!(gzip::unpack(&packed, data.len()).as_deref(), Ok(data));
}

const INT: usize = 0;
const TEXT: usize = 3;
const DECIMAL: usize = 4;
const PART: usize = 7;

/// Some types, as a program has them.
fn types() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let field = |n: &str, t| (n.to_string(), t);
        let fields = vec![field("n", INT), field("x", 1), field("s", TEXT), field("all", 5), field("map", 6), field("d", DECIMAL)];
        let part = Shape { name: "Part".into(), fields, names: Default::default(), rules: vec![], defaults: vec![] };
        let pair = Shape { name: "Pair".into(), fields: vec![field("0", TEXT), field("1", INT), field("2", 2)], names: Default::default(), rules: vec![], defaults: vec![] };
        values::set_types(vec![
            Form::Int, Form::Float, Form::Bool, Form::Text, Form::Decimal, Form::List(INT), Form::Map(TEXT, PART),
            Form::Shapes { name: "Part".into(), is_struct: true, shapes: vec![part] },
            Form::Shapes { name: "Pair".into(), is_struct: true, shapes: vec![pair] },
            Form::Sized { name: "I8".into(), bits: 8, signed: true }, Form::Bytes,
        ], &[]);
        super::heap::use_heap(Box::leak(Box::new(super::heap::Heap::new())));
        text::set_type(TEXT);
        super::decimal::set_type(DECIMAL);
    });
}

fn let_go(w: i64, t: usize) { if values::ty(t).counted { values::release(w) } }

fn read_json(data: &[u8]) {
    types();
    let Ok(s) = std::str::from_utf8(data) else { return };
    let ours = json::parse(s);
    let theirs = serde_json::from_str::<serde_json::Value>(s);
    if !ours.as_ref().is_err_and(|e| e.message.contains("does not fit")) && s.matches(['[', '{']).count() < 100 { assert_eq!(ours.is_ok(), theirs.is_ok(), "{ours:?}\n{theirs:?}") }
    if let Ok(data) = &ours {
        let mut again = String::new();
        json::write(data, None, &mut again).unwrap();
        assert_eq!(json::parse(&again).as_ref(), Ok(data));
    }
    for t in 0..=PART {
        let Some(w) = json::read_value(s, t, t == DECIMAL) else { continue };
        assert!(ours.is_ok() || t == DECIMAL, "{t}: {ours:?}");
        let mut out = String::new();
        if json::write_value(w, t, &mut out) {
            let again = json::read_value(&out, t, t == DECIMAL).expect(&out);
            assert!(values::equal(w, again, t), "{t}: {out}");
            let_go(again, t);
        }
        let_go(w, t);
    }
    if let Ok(data) = &ours { fit(data, super::data::JSON) }
}

/// Reads data into all types.
fn fit(d: &Data, format: usize) {
    for t in 0..11 {
        let one = super::data::fit(d, t, format);
        let all = super::data::fit_or_all(d, t, format);
        assert_eq!(one.is_ok(), all.is_ok());
        for w in [one.ok(), all.ok()].into_iter().flatten() { let_go(w, t) }
    }
}

fn read_yaml(data: &[u8]) {
    let Ok(s) = std::str::from_utf8(data) else { return };
    let Ok(all) = yaml::parse(s) else { return };
    types();
    for one in all {
        fit(&one, super::data::YAML);
        // nan is not equal to itself
        if format!("{one:?}").contains("Float(NaN)") { continue }
        let mut out = String::new();
        yaml::write(&one, 0, &mut out);
        // Aliases can make it deeper than a text may be.
        match yaml::parse(&out) { Ok(again) => assert_eq!(again, [one], "{out}"), Err(e) => assert!(depth(&one) >= super::data::DEEPEST - 1, "{} in {out}", e.message) }
    }
}

fn depth(d: &Data) -> usize {
    match d {
        Data::List(all) => 1 + all.iter().map(depth).max().unwrap_or(0),
        Data::Map(all) => 1 + all.iter().map(|x| depth(&x.1)).max().unwrap_or(0),
        _ => 0,
    }
}

fn find_all(data: &[u8]) {
    let Ok(s) = std::str::from_utf8(data) else { return };
    let (pattern, text) = s.split_once('\n').unwrap_or((s, "aab"));
    // The program writes the pattern, and others the text. One with thousands of steps is as slow as it looks.
    let pattern: String = pattern.chars().take(60).collect();
    let Ok(r) = regex::Regex::new(&pattern) else { return };
    let text = if r.length() > 500 { text.get(..200).unwrap_or("") } else { text };
    let least = r.find(text, 0, true).is_some();
    let first = r.find(text, 0, false);
    assert_eq!(least, first.is_some());
    // Where nothing fits until the end, each place looks at all of the rest, with as many steps as the pattern has.
    let text: String = text.chars().take(3000.min(150_000 / r.length())).collect();
    for found in r.all(&text) { assert!(text.get(found[0]..found[1]).is_some()) }
    assert!(regex::Regex::whole(&regex::escaped(&text.chars().take(50).collect::<String>())).unwrap().find(&text.chars().take(50).collect::<String>(), 0, true).is_some());
}

fn address(data: &[u8]) {
    let s = http::readable(data);
    http::is_host(&s);
    http::form(&s).ok();
    if let Ok(p) = url::split(&s) {
        assert!(http::is_host(&url::place(&p.host, p.port)) && !p.path.contains([' ', '\n', '?', '#']));
        // Whoever looks at a link again sees the same host.
        let again = url::join(&s, "").expect("an address leads to itself");
        let q = url::split(&again).expect("what it made itself");
        assert_eq!((q.scheme, q.user, q.host, q.port), (p.scheme, p.user, p.host, p.port));
    }
    if let Ok(to) = url::join("http://a.b/c/d?e", &s) { url::split(&to).expect("what it made itself"); }
    http::accepts_gzip(&s);
    http::visitor_of(&s);
    websocket::is_key(&s);
    if let Ok((path, _)) = http::parts_of(&s, "GET") { assert!(path.iter().all(|p| p != ".." && !p.contains('\0') && !p.is_empty())) }
    assert_eq!(http::plain(&http::encoded(&s)), s);
    let mut out = String::new();
    super::html::escape(&s, &mut out);
    assert!(!out.contains(['<', '>', '"', '\'']));
    assert_eq!(super::bytes::from_base64(&super::bytes::base64(data)).as_deref(), Some(data));
    assert_eq!(super::bytes::from_hex(&super::bytes::hex(data)).as_deref(), Some(data));
    super::bytes::from_base64(&s);
    super::bytes::from_hex(&s);
}

fn numbers(data: &[u8]) {
    types();
    if let Some(d) = std::str::from_utf8(data).ok().and_then(Decimal::parse) {
        assert_eq!(Decimal::parse(&d.show()).expect("what it shows").cmp(&d), std::cmp::Ordering::Equal);
        assert!(!d.round().show().contains('.'));
        d.whole().show();
        d.trimmed().show();
    }
    for t in 0..11 {
        if let Ok(w) = wire::read(t, &mut wire::Reader(data), 0, &|_| Err(wire::Bad("no address"))) {
            let mut out = vec![];
            wire::write(w, t, &mut out, &|_, _| ());
            let again = wire::read(t, &mut wire::Reader(&out), 0, &|_| Err(wire::Bad("no address"))).ok().expect("what it wrote");
            let mut second = vec![];
            wire::write(again, t, &mut second, &|_, _| ());
            assert_eq!(out, second);
            let_go(w, t);
            let_go(again, t);
        }
    }
    for t in [INT, 2, TEXT, 8, 9, 10] {
        let Some(w) = key::read(data, t) else { continue };
        let mut out = vec![];
        key::write(w, t, &mut out);
        assert_eq!(out, data);
        let_go(w, t);
    }
}

fn source(data: &[u8]) {
    use crate::syntax;
    // Texts of programs stay in memory for ever.
    let Ok(s) = std::str::from_utf8(&data[..data.len().min(20_000)]) else { return };
    let s = syntax::keep(s.into());
    syntax::pieces(s);
    let parsed = syntax::parse(s);
    let Ok(out) = syntax::format(s) else { return };
    assert!(parsed.is_ok());
    let out = syntax::keep(out);
    assert_eq!(syntax::format(out).expect("what it wrote"), out, "formatting again changes it");
}

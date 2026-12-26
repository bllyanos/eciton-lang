//! Puts a page together from the parts of an `html"..."`. The compiler knows where each of them
//! stands and says it with a letter, see `check::html`.

use super::heap::word;
use super::values::{shapes, show, tag, ty, Form};
use super::{list, text};

/// Text as it can stand between tags, and in the quotes of an attribute.
pub fn escape(text: &str, out: &mut String) {
    let mut from = 0;
    for (i, b) in text.bytes().enumerate() {
        let to = match b { b'&' => "&amp;", b'<' => "&lt;", b'>' => "&gt;", b'"' => "&quot;", b'\'' => "&#39;", _ => continue };
        out.push_str(&text[from..i]);
        out.push_str(to);
        from = i + 1;
    }
    out.push_str(&text[from..]);
}

/// Whether nothing happens with an address but that a browser goes there. Without a scheme it is on
/// the same site. A browser leaves out some characters before it looks.
fn is_harmless(address: &str, is_image: bool) -> bool {
    let start: String = address.trim_start_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    let Some(i) = start.find([':', '/', '?', '#']).filter(|i| start[*i..].starts_with(':')) else { return true };
    let scheme = start[..i].to_ascii_lowercase();
    ["http", "https", "mailto", "tel", "sms"].contains(&scheme.as_str()) || is_image && start.to_ascii_lowercase().starts_with("data:image/")
}

/// Takes back an address that is not harmless.
fn check(out: &mut String, address: &mut String, start: usize, is_image: bool) {
    if is_harmless(address, is_image) { return }
    out.truncate(start);
    out.push_str("about:invalid#");
    *address = "#".into();
}

fn plain(w: i64, t: usize) -> String {
    let mut out = String::new();
    show(w, t, false, &mut out);
    out
}

pub fn make(plan: &str, values: &[i64], types: &[i64]) -> String {
    let mut out = String::new();
    // Where an attribute began that may go away again, and whether it did.
    let (mut attribute, mut is_gone) = (0, false);
    // An address, as it is and where in the page it began.
    let (mut address, mut start, mut is_image) = (String::new(), 0, false);
    for ((how, w), t) in plan.chars().zip(values).zip(types) {
        let (w, t) = (*w, *t as usize);
        let literal = || text::str(w);
        // What is in a `Some`.
        let some = || match &ty(t).form {
            Form::Shapes { .. } if tag(w) == 0 => Some((word(w, 0), shapes(t)[0].fields[0].1)),
            _ => None,
        };
        match how {
            'r' | 'h' => out.push_str(literal()),
            'l' => list::items(w).iter().for_each(|x| out.push_str(text::str(*x))),
            'o' => if let Some((v, _)) = some() { out.push_str(text::str(v)) },
            's' => {
                (address, start) = (literal().into(), out.len());
                out.push_str(literal());
            }
            'a' => {
                (attribute, is_gone) = (out.len(), false);
                out.push_str(literal());
            }
            'z' => if !std::mem::take(&mut is_gone) { out.push_str(literal()) },
            'c' => {
                address.push_str(literal());
                out.push_str(literal());
                check(&mut out, &mut address, start, is_image);
            }
            'b' => if w == 0 { (is_gone, _) = (true, out.truncate(attribute)) },
            'n' | 'v' | 'w' => match some() {
                None => (is_gone, _) = (true, out.truncate(attribute)),
                Some((v, t)) => {
                    let text = plain(v, t);
                    if how == 'n' || is_harmless(&text, how == 'w') { escape(&text, &mut out) } else { out.push_str("about:invalid#") }
                }
            },
            'u' | 'i' => {
                is_image = how == 'i';
                let text = plain(w, t);
                address.push_str(&text);
                escape(&text, &mut out);
                check(&mut out, &mut address, start, is_image);
            }
            _ => escape(&plain(w, t), &mut out),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes() {
        let mut out = String::new();
        escape("<b class=\"a\">Tom & 'Jerry' 猫</b>", &mut out);
        assert_eq!(out, "&lt;b class=&quot;a&quot;&gt;Tom &amp; &#39;Jerry&#39; 猫&lt;/b&gt;");
    }

    #[test]
    fn knows_addresses_that_run() {
        for ok in ["", "/a", "a", "a/b:c", "?a=b:c", "#a:b", "https://a.b", "HTTP://a", "mailto:a@b", "tel:+1", "//a.b", "a b/c:"] { assert!(is_harmless(ok, false), "{ok}") }
        for not in ["javascript:a", "JavaScript:a", " \u{1}javascript:a", "java\nscript:a", "java\tscript\r:a", "vbscript:a", "data:text/html,a", "data:image/png,a", ":", "ftp://a", "x:/a"] {
            assert!(!is_harmless(not, false), "{not}");
        }
        assert!(is_harmless("data:image/png;base64,a", true) && !is_harmless("data:text/html,a", true));
    }
}

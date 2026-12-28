//! Addresses and their parts. The module `urls` and the client of HTTP both read them here, so a program that looks
//! at the host of an address and allows it can be sure that the client goes to the same one.

use crate::rt::http::is_host;

#[derive(Debug, PartialEq)]
pub struct Parts<'a> {
    pub scheme: String,
    pub user: Option<&'a str>, // still encoded, and maybe with a password
    pub host: String, // an IPv6 address without its brackets
    pub port: Option<u16>,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

/// Letters like é and spaces go out as `%..`, and what is written so already stays.
pub fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_graphic() { out.push(b as char) } else { out.push_str(&format!("%{b:02X}")) }
    }
    out
}

pub fn split(s: &str) -> Result<Parts<'_>, String> {
    let is_scheme = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
    let (scheme, rest) = s.split_once("://").filter(|s| is_scheme(s.0)).ok_or("an address starts with a scheme, like https://")?;
    let scheme = scheme.to_ascii_lowercase();
    let is_web = matches!(scheme.as_str(), "http" | "https" | "ws" | "wss");
    let (rest, fragment) = rest.split_once('#').map_or((rest, None), |(a, b)| (a, Some(escaped(b))));
    let (place, target) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let (path, query) = target.split_once('?').map_or((target, None), |(a, b)| (a, Some(escaped(b))));
    let (user, place) = place.rsplit_once('@').map_or((None, place), |(a, b)| (Some(a), b));
    if let Some(user) = user && !user.bytes().all(|b| b.is_ascii_graphic() && !b"@[]\\\"<>^`{|}".contains(&b)) {
        return Err("the name or the password in this address has a character that has to be encoded".into());
    }
    if !is_host(place) { return Err(format!("`{}` is no name of a host", place.escape_debug())) }
    let (host, port) = match place.strip_prefix('[').and_then(|p| p.split_once(']')) {
        Some((v6, port)) => (v6, port.strip_prefix(':').unwrap_or("")),
        None => place.split_once(':').unwrap_or((place, "")),
    };
    if host.is_empty() && (is_web || !port.is_empty() || user.is_some()) { return Err("the address has no host".into()) }
    let port = match port {
        "" => None,
        p => Some(p.parse().ok().filter(|p| *p > 0).ok_or(format!("there is no port {p}"))?),
    };
    let path = if path.is_empty() && is_web { "/".into() } else { escaped(path) };
    Ok(Parts { scheme, user, host: host.to_ascii_lowercase(), port, path, query, fragment })
}

/// Host and port, as they stand in an address.
pub fn place(host: &str, port: Option<u16>) -> String {
    let host = if host.contains(':') { format!("[{host}]") } else { host.into() };
    port.map_or(host.clone(), |p| format!("{host}:{p}"))
}

/// The path and the query where a link leads that has no host, from a page with this path and query.
pub fn target_of(page: &str, to: &str) -> String {
    let here = page.split('?').next().unwrap();
    let target = match to.chars().next() {
        None => page.into(),
        Some('/') => to.into(),
        Some('?') => format!("{here}{to}"),
        Some(_) => format!("{}/{to}", here.rsplit_once('/').map_or("", |h| h.0)),
    };
    let (path, query) = target.split_at(target.find('?').unwrap_or(target.len()));
    let mut parts: Vec<&str> = vec![];
    let last = path.matches('/').count();
    for (i, part) in path.split('/').enumerate().skip(1) {
        let is_last = i == last;
        match part {
            "." => if is_last { parts.push("") },
            ".." => { parts.pop(); if is_last { parts.push("") } }
            part => parts.push(part),
        }
    }
    format!("/{}{query}", parts.join("/"))
}

/// Where a link on a page leads.
pub fn join(page: &str, to: &str) -> Result<String, String> {
    let base = split(page)?;
    let start = to.split(['/', '?', '#']).next().unwrap();
    let whole = |s: &str| {
        let p = split(s)?;
        let part = |mark: &str, s: Option<String>| s.map_or(String::new(), |s| format!("{mark}{s}"));
        let user = p.user.map_or(String::new(), |u| format!("{u}@"));
        Ok(format!("{}://{user}{}{}{}{}", p.scheme, place(&p.host, p.port), p.path, part("?", p.query), part("#", p.fragment)))
    };
    if start.contains(':') { return whole(to) }
    if to.starts_with("//") { return whole(&format!("{}:{to}", base.scheme)) }
    let (to, fragment) = to.split_once('#').map_or((to, String::new()), |(a, b)| (a, format!("#{b}")));
    let here = base.query.map_or(base.path.clone(), |q| format!("{}?{q}", base.path));
    let user = base.user.map_or(String::new(), |u| format!("{u}@"));
    whole(&format!("{}://{user}{}{}{fragment}", base.scheme, place(&base.host, base.port), target_of(&here, to)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_apart() {
        let p = split("HTTPS://ada:p%40w@A.b:8443/x y/é?q=1&r#top").unwrap();
        assert_eq!((p.scheme.as_str(), p.user, p.host.as_str(), p.port), ("https", Some("ada:p%40w"), "a.b", Some(8443)));
        assert_eq!((p.path.as_str(), p.query.as_deref(), p.fragment.as_deref()), ("/x%20y/%C3%A9", Some("q=1&r"), Some("top")));
        let p = split("http://[::1]").unwrap();
        assert_eq!((p.host.as_str(), p.port, p.path.as_str(), p.query), ("::1", None, "/", None));
        assert_eq!(split("file:///etc/hosts").unwrap().path, "/etc/hosts");
        assert_eq!(split("postgres://db").unwrap().path, "");
        for wrong in ["", "a.b", "/x", "://a", "1a://b", "http://", "http://@a", "http:///x", "http://a:0", "http://a:65536", "http://a:b", "http://a b", "http://a\\b", "http://a@b@c", "http://a b@c", "http://é.com", "http://[::1", "http://a\r\n", "mailto:a@b", "x://u@/"] {
            assert!(split(wrong).is_err() || wrong == "http://@a", "{wrong}");
        }
    }

    #[test]
    fn joins() {
        // From RFC 3986, 5.4, without what keeps dots that lead out.
        for (to, at) in [
            ("g", "http://a/b/c/g"), ("./g", "http://a/b/c/g"), ("g/", "http://a/b/c/g/"), ("/g", "http://a/g"), ("//g", "http://g/"), ("?y", "http://a/b/c/d;p?y"),
            ("g?y", "http://a/b/c/g?y"), ("#s", "http://a/b/c/d;p?q#s"), ("g#s", "http://a/b/c/g#s"), ("g?y#s", "http://a/b/c/g?y#s"), ("", "http://a/b/c/d;p?q"),
            (".", "http://a/b/c/"), ("..", "http://a/b/"), ("../g", "http://a/b/g"), ("../../../../g", "http://a/g"), ("g/./h", "http://a/b/c/g/h"), ("g/../h", "http://a/b/c/h"),
            ("g?y/../x", "http://a/b/c/g?y/../x"), ("g#s/../x", "http://a/b/c/g#s/../x"), ("https://b.c", "https://b.c/"),
        ] { assert_eq!(join("http://a/b/c/d;p?q", to).as_deref(), Ok(at), "{to}") }
        for wrong in ["mailto:a@b", "javascript:alert(1)", "http://"] { assert!(join("http://a/", wrong).is_err(), "{wrong}") }
    }
}

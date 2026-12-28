//! `html"..."`: finds where in a page each value stands, so that none of them can become
//! anything but text there.

use super::*;
use syntax::HtmlPart;

/// Where in a page something stands.
#[derive(Clone, Copy, PartialEq, Debug)]
enum At {
    Text,
    /// In an element whose text has no other elements in it, like `<title>`.
    Raw,
    /// In `<script>` or `<style>`.
    Code,
    Comment,
    /// Behind a `<`.
    Open,
    /// In `</div>` or `<!doctype html>`.
    Mark,
    TagName,
    /// Between the attributes of a tag.
    Tag,
    Name,
    /// Behind the `=`.
    Equals,
    Bare,
    Quoted(char),
}

const RAW: &[&str] = &["title", "textarea", "xmp", "iframe", "noembed", "noframes", "plaintext"];
const ADDRESSES: &[&str] = &["href", "src", "action", "formaction", "xlink:href", "data", "poster", "cite", "background", "manifest", "ping", "codebase", "longdesc"];
/// Attributes for which `false` is a word like any other.
const WORDS: &[&str] = &["contenteditable", "draggable", "spellcheck", "translate", "autocapitalize", "autocorrect", "writingsuggestions"];

/// What stands before a value.
struct Reader {
    at: At,
    tag: String,
    /// The name of the attribute, and what is written out of its value so far.
    name: String,
    value: String,
    /// Whether there is a value of the program in it already.
    has_value: bool,
}

impl Reader {
    /// Reads on, and says where in the text the last attribute and its value began.
    fn read(&mut self, text: &str) -> (usize, usize) {
        let (mut attribute, mut value) = (0, 0);
        let mut i = 0;
        while let Some(c) = text[i..].chars().next() {
            let rest = &text[i..];
            let mut step = c.len_utf8();
            let ends_tag = |tag: &str| {
                let after = rest.strip_prefix("</").filter(|r| r.get(..tag.len()).is_some_and(|t| t.eq_ignore_ascii_case(tag)));
                after.is_some_and(|r| r[tag.len()..].starts_with(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>'))
            };
            match self.at {
                At::Text if rest.starts_with("<!--") => (self.at, step) = (At::Comment, 4),
                At::Text if c == '<' => self.at = At::Open,
                At::Text => {}
                At::Raw | At::Code if self.tag != "plaintext" && ends_tag(&self.tag) => (self.at, step) = (At::Mark, 2),
                At::Raw | At::Code => {}
                At::Comment if rest.starts_with("-->") => (self.at, step) = (At::Text, 3),
                At::Comment => {}
                At::Open if c == '/' || c == '!' || c == '?' => self.at = At::Mark,
                At::Open if c.is_ascii_alphabetic() => {
                    self.tag = c.to_ascii_lowercase().into();
                    self.at = At::TagName;
                }
                // `1 < 2`
                At::Open => (self.at, step) = (At::Text, 0),
                At::Mark if c == '>' => self.at = At::Text,
                At::Mark => {}
                _ if c == '>' && !matches!(self.at, At::Quoted(_)) => {
                    self.at = match self.tag.as_str() { "script" | "style" => At::Code, tag if RAW.contains(&tag) => At::Raw, _ => At::Text };
                }
                At::TagName if c.is_ascii_whitespace() || c == '/' => self.at = At::Tag,
                At::TagName => self.tag.push(c.to_ascii_lowercase()),
                At::Tag if c.is_ascii_whitespace() || c == '/' => {}
                At::Tag => {
                    attribute = text[..i].trim_end().len();
                    self.name = c.to_ascii_lowercase().into();
                    self.at = At::Name;
                }
                At::Name if c == '=' => self.at = At::Equals,
                At::Name if c == '/' => self.at = At::Tag,
                // There can be spaces before the `=`.
                At::Name if c.is_ascii_whitespace() => {
                    if !rest.trim_start().starts_with('=') { self.at = At::Tag }
                }
                At::Name => self.name.push(c.to_ascii_lowercase()),
                At::Equals if c.is_ascii_whitespace() => {}
                At::Equals => {
                    self.value.clear();
                    self.has_value = false;
                    value = i + step;
                    self.at = if c == '"' || c == '\'' { At::Quoted(c) } else { At::Bare };
                }
                At::Bare if c.is_ascii_whitespace() => self.at = At::Tag,
                At::Bare => {}
                At::Quoted(quote) if c == quote => self.at = At::Tag,
                At::Quoted(_) => self.value.push(c),
            }
            i += step;
        }
        (attribute, value)
    }

    fn is_address(&self) -> bool {
        ADDRESSES.contains(&self.name.as_str()) || matches!(self.tag.as_str(), "animate" | "set") && ["to", "from", "by", "values"].contains(&self.name.as_str())
    }
}

/// Whether the start of an address settles what kind of address it is.
fn is_settled(start: &str) -> bool {
    start.contains([':', '/', '?', '#'])
}

/// Whether a script comes from where the text says, whatever follows.
fn has_place(start: &str) -> bool {
    let after = start.strip_prefix("https://").or_else(|| start.strip_prefix("http://")).or_else(|| start.strip_prefix("//"));
    match after {
        Some(rest) => rest.find('/').is_some_and(|i| i > 0),
        None => start.strip_prefix('/').is_some_and(|r| !r.is_empty() && !r.starts_with(['/', '\\'])) || start.starts_with("./") && start.len() > 2,
    }
}

impl Checker<'_> {
    /// `html"..."`. The first part of what comes out says for each other one what it is. See `rt::html`.
    pub fn html(&mut self, parts: &[HtmlPart], loc: Loc) -> Expr {
        let module = self.library("html").expect("the module `html`");
        let own = module.types.borrow()["Html"];
        let html = of(Head::Def(own), vec![]);
        let is_html = |t: Ty| t.now().def() == Some(own);
        let mut reader = Reader { at: At::Text, tag: String::new(), name: String::new(), value: String::new(), has_value: false };
        let mut plan = String::new();
        let mut out: Vec<Expr> = vec![];
        let plain = |out: &mut Vec<Expr>, plan: &mut String, how: char, s: &str| {
            if s.is_empty() && how == 'r' { return }
            plan.push(how);
            out.push(Expr { loc, ty: basic(Head::Text), kind: Kind::Text(syntax::keep(s.into())) });
        };
        // What was written out and is not in `out` yet, and where its last attribute and the value of it begin.
        let (mut pending, mut attribute, mut value) = ("", 0, 0);
        // Whether the quote that comes next goes away with the attribute, and whether an address goes on.
        let (mut closes, mut goes_on) = (false, false);
        for (i, part) in parts.iter().enumerate() {
            let hole = match part {
                HtmlPart::Plain(text) => {
                    let before = reader.at;
                    pending = text;
                    if std::mem::take(&mut closes) {
                        plain(&mut out, &mut plan, 'z', &text[..1]);
                        pending = &text[1..];
                    } else if std::mem::take(&mut goes_on) && let At::Quoted(quote) = before {
                        let end = text.find(quote).unwrap_or(text.len());
                        plain(&mut out, &mut plan, 'c', &text[..end]);
                        pending = &text[end..];
                    }
                    let cut = text.len() - pending.len();
                    (attribute, value) = reader.read(text);
                    (attribute, value) = (attribute.saturating_sub(cut), value.saturating_sub(cut));
                    continue;
                }
                HtmlPart::Value(n) => *n,
            };
            let e = self.known(hole);
            let t = e.ty.now();
            let at = hole.loc;
            if t.is(Head::Invalid) { out.push(e); plan.push('e'); continue }
            let name = reader.name.clone();
            let inner = matches!(t.head, Head::Option | Head::List).then(|| t.args[0].now());
            let is_in_attribute = matches!(reader.at, At::Quoted(_));
            let next_ends = |quote: char| matches!(parts.get(i + 1), Some(HtmlPart::Plain(s)) if s.starts_with(quote));
            let is_whole = matches!(reader.at, At::Quoted(quote) if reader.value.is_empty() && !reader.has_value && next_ends(quote));
            let wrong = match reader.at {
                At::Code if reader.tag == "script" => Some("a value cannot stand in a `<script>`, where it could become a part of the program. `html.data(\"id\", value)` puts it into the page for a script to read".into()),
                At::Code => Some("a value cannot stand in a `<style>`, where it could change the whole page. A class for each case can, or a number in `style=\"width: #{n}%\"`".into()),
                At::Open | At::TagName => Some("the name of a tag has to be written out".into()),
                At::Mark => Some("no value can stand in here".into()),
                At::Tag | At::Name => Some("attributes have to be written out: a value stands in their quotes. With `checked=\"#{is_done}\"` a Bool says whether there is one, and an Option too".into()),
                At::Equals | At::Bare => Some(format!("this value needs quotes around it, as it could have a space in it: `{name}=\"#{{...}}\"`")),
                At::Quoted(_) if name.starts_with("on") && name.len() > 2 || name.starts_with("hx-on") => Some(format!("`{name}` is a script, and a value could become a part of it. Put it into an attribute like `data-id=\"#{{...}}\"`, where the script reads it")),
                At::Quoted(_) if name == "srcdoc" => Some("`srcdoc` is a page of its own, and a value could be anything in there".into()),
                At::Quoted(_) if name == "style" && !t.is_number() => Some(format!("only numbers can stand in `style`, as a string could change more than you mean, and this is {t}. A class for each case works")),
                At::Quoted(_) if is_html(t) || inner.is_some_and(is_html) => Some("`Html` cannot stand in an attribute, only a string or a number".into()),
                At::Quoted(_) if t.head == Head::Option && !is_whole => Some(format!("only a whole attribute can be missing, like in `{name}=\"#{{...}}\"`. Say what stands here for `None`, with `options.unwrap_or`")),
                At::Quoted(_) if t.head == Head::Option && matches!(inner.unwrap().head, Head::Option | Head::List | Head::Map | Head::Result | Head::Unit) => Some(format!("{t} is no text for a page")),
                At::Quoted(_) if t.head == Head::Option => None,
                At::Raw if is_html(t) || inner.is_some_and(is_html) => Some(format!("in `<{}>` there are no other elements, so it takes a string and no `Html`", reader.tag)),
                At::Text if inner.is_some_and(is_html) => None,
                _ if t.def().is_some_and(|d| d.is_new()) && !(reader.at == At::Text && is_html(t)) && reader.at != At::Comment => Some(format!("a page would show this like `{}(...)`. Take the value out: `#{{x.value}}`", t.def().unwrap().name)),
                _ if t.head == Head::Option => Some("say what stands in the page for `None`, with `match` or `options.unwrap_or`. Only an `Option[Html]` leaves nothing there".into()),
                _ if matches!(t.head, Head::List) => Some(format!("a page would show this like `[1, 2]`. Make {t} a string, or a List[Html] with `lists.map`")),
                _ if matches!(t.head, Head::Map | Head::Result | Head::Unit) => Some(format!("{t} is no text for a page")),
                _ => None,
            };
            let start = reader.value.trim_start().to_ascii_lowercase();
            let wrong = wrong.or_else(|| {
                if !is_in_attribute || !reader.is_address() { return None }
                if matches!((reader.tag.as_str(), name.as_str()), ("script", "src" | "href" | "xlink:href") | ("base", "href")) {
                    return (!has_place(&start)).then(|| format!("whoever chooses this address can run a script in the page. Write out where it is, like `{name}=\"/assets/#{{...}}\"`"));
                }
                let is_script = ["javascript:", "vbscript:"].iter().any(|s| start.starts_with(s)) || start.starts_with("data:") && !start.starts_with("data:image/");
                is_script.then(|| format!("a value cannot stand in an address with `{}:`, where it could become a part of a program", start.split(':').next().unwrap()))
            });
            if let Some(message) = wrong {
                out.push(self.report(at, message));
                plan.push('e');
                reader.has_value = true;
                pending = "";
                continue;
            }
            let is_word = name.starts_with("aria-") || name.starts_with("data-") || WORDS.contains(&name.as_str());
            let may_miss = is_whole && (t.head == Head::Option || t.head == Head::Bool && !is_word);
            let is_open = is_in_attribute && reader.is_address() && !is_settled(&reader.value);
            let image = reader.tag == "img" && name == "src";
            if may_miss {
                plain(&mut out, &mut plan, 'r', &pending[..attribute]);
                plain(&mut out, &mut plan, 'a', &pending[attribute..]);
                closes = true;
            } else if is_open && !reader.has_value {
                plain(&mut out, &mut plan, 'r', &pending[..value]);
                plain(&mut out, &mut plan, 's', &pending[value..]);
            } else {
                plain(&mut out, &mut plan, 'r', pending);
            }
            pending = "";
            goes_on = is_open && !may_miss;
            reader.has_value = true;
            plan.push(match t.head {
                Head::Option if !is_in_attribute => 'o',
                Head::List => 'l',
                Head::Bool if may_miss => 'b',
                Head::Option => if !is_open { 'n' } else if image { 'w' } else { 'v' },
                _ if reader.at == At::Text && is_html(t) => 'h',
                _ if is_open => if image { 'i' } else { 'u' },
                _ => 'e',
            });
            out.push(e);
        }
        plain(&mut out, &mut plan, 'r', pending);
        let open = match reader.at {
            At::Text => None,
            At::Open => Some("ends with a `<`. As a string, that is `&lt;`".to_string()),
            At::Raw | At::Code => Some(format!("ends inside of `<{0}>`, so `</{0}>` is missing", reader.tag)),
            At::Comment => Some("ends inside of a comment, so `-->` is missing".into()),
            At::Quoted(q) => Some(format!("ends inside of `{}`, so a `{q}` is missing", reader.name)),
            _ => Some("ends inside of a tag, so a `>` is missing".into()),
        };
        if let Some(open) = open { return self.report(loc, format!("this HTML {open}. Whatever stands behind it in the page would get into it")) }
        out.insert(0, Expr { loc, ty: basic(Head::Text), kind: Kind::Text(syntax::keep(plan)) });
        Expr { loc, ty: html, kind: Kind::Html(out) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_where_it_is() {
        let at = |text: &str| {
            let mut r = Reader { at: At::Text, tag: String::new(), name: String::new(), value: String::new(), has_value: false };
            r.read(text);
            (r.at, r.tag, r.name)
        };
        let is = |text: &str, place: At, tag: &str, name: &str| assert_eq!(at(text), (place, tag.into(), name.into()), "{text}");
        is("<p>a < b <", At::Open, "p", "");
        is("<!doctype html><P>", At::Text, "p", "");
        is("<!-- <a href=\"", At::Comment, "", "");
        is("<!-- --><Title>a <b> </titles>", At::Raw, "title", "");
        is("<script>if (a < b) \"</div>\"", At::Code, "script", "");
        is("<script>1</SCRIPT >", At::Text, "script", "");
        is("<a href = '", At::Quoted('\''), "a", "href");
        is("<a HREF=\"/\" hidden class=\"a>b", At::Quoted('"'), "a", "class");
        is("<a href=/x", At::Bare, "a", "href");
        is("<a href=", At::Equals, "a", "href");
        is("<br/><img src=\"x\"/", At::Tag, "img", "src");
        is("<input checked><b", At::TagName, "b", "checked");
        is("</p", At::Mark, "", "");
    }

    #[test]
    fn knows_whose_scripts_run() {
        for ok in ["/assets/", "https://cdn.example.com/", "//cdn.example.com/x", "./a"] { assert!(has_place(ok), "{ok}") }
        for not in ["", "/", "//", "https://", "https://cdn", "https:///", "/\\", "a", "./"] { assert!(!has_place(not), "{not}") }
    }
}

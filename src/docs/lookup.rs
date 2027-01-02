//! `eciton help lists.map`: the docs of the library and of the packages of a project, in a terminal and without a network.

use super::snippets::Home;
use super::{library, package_modules};
use crate::check::library_modules;
use std::path::Path;

/// The whole language on one page.
const LANGUAGE: &str = include_str!("../../docs/reference/language.md");

/// A function, a type or something else that a module has for others.
struct Entry {
    module: String,
    name: String,
    call: String, // how it is called, like `map(list, by)`
    text: String,
}

impl Entry {
    fn full(&self) -> String { format!("{}{}", self.module, self.name) }
    fn line(&self) -> String {
        let about = library::first_sentence(self.text.splitn(3, "```").nth(2).and_then(|t| t.split("```").next()).unwrap_or("")).replace("\\|", "|");
        format!("{}{}{}{about}\n", self.module, self.call, if about.is_empty() { "" } else { ": " })
    }
}

/// Markdown as somebody reads it who does not see a page: without links, anchors and lines that are hidden there.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines().filter(|l| !l.starts_with("#| ") && *l != "#|" && !l.starts_with("<div class=\"source\"") && !l.starts_with("<!--")) {
        let line = if line.starts_with('#') { line.split(" {#").next().unwrap() } else { line };
        let line = if line == "```eciton signature" { "```eciton" } else { line };
        let mut rest = line;
        // `[text](page.md)` is only its text here.
        while let Some((before, after)) = rest.split_once('[') {
            let link = after.split_once("](").and_then(|(text, to)| Some((text, to.split_once(')')?))).filter(|(text, (to, _))| !text.contains('[') && !to.contains(' ') && (to.contains(".md") || to.starts_with('#')));
            out += before;
            match link {
                Some((text, (_, behind))) => {
                    out += text;
                    rest = behind;
                }
                None => {
                    out.push('[');
                    rest = after;
                }
            }
        }
        out += rest;
        out.push('\n');
    }
    while out.contains("\n\n\n") { out = out.replace("\n\n\n", "\n\n") }
    out
}

/// What a page of a module has, one after the other, and what it says at its top.
fn taken_apart(module: &str, page: &str) -> (String, Vec<Entry>) {
    let is_outside = |at: usize| page[..at].matches("```").count() % 2 == 0;
    let starts: Vec<usize> = page.match_indices("\n### ").map(|(i, _)| i).filter(|i| is_outside(*i)).collect();
    let about = page.split("\n## ").next().unwrap().to_string();
    let entries = starts.iter().enumerate().filter_map(|(i, at)| {
        let text = &page[at + 1..starts.get(i + 1).copied().unwrap_or(page.len())];
        // The heading of the next part is not about this one.
        let text = text.match_indices("\n## ").map(|(i, _)| i).find(|i| text[..*i].matches("```").count() % 2 == 0).map_or(text, |end| &text[..end]);
        let (call, rest) = text[4..].split_once(" {#")?;
        Some(Entry { module: module.into(), name: rest.split_once('}')?.0.to_string(), call: call.to_string(), text: text.to_string() })
    }).collect();
    (about, entries)
}

/// What is known about a name, or what has these words in it. Nothing if there is nothing.
pub fn lookup(asked: &str, root: Option<&Path>) -> Option<String> {
    if asked == "language" { return Some(plain(LANGUAGE)) }
    let mut modules: Vec<(String, String)> = library_modules().into_iter().map(|m| (m.name.to_string(), library::markdown(m, m.name, m.name))).collect();
    if let Some(root) = root {
        let home = Home { root: root.into(), name: crate::name_of(root) };
        modules.extend(package_modules(&home).into_iter().map(|(_, path, m)| {
            let name = path.replace('/', ".");
            let page = library::markdown(m, &name, &path);
            (name, page)
        }));
    }
    if let Some((name, page)) = modules.iter().find(|(name, _)| name == asked) {
        let (about, all) = taken_apart(&format!("{name}."), page);
        let list: String = all.iter().map(Entry::line).collect();
        return Some(format!("{}\n{}\n`eciton help {name}.<name>` says more about one of them.\n", plain(&about).trim_end(), format_args!("\n{list}")));
    }
    let mut all: Vec<Entry> = taken_apart("", &library::builtins()).1;
    for (name, page) in &modules { all.extend(taken_apart(&format!("{name}."), page).1) }
    let whole = |found: &[&Entry]| found.iter().map(|e| plain(&e.text.replacen("### ", &format!("# {}", e.module), 1))).collect::<Vec<_>>().join("\n");
    let exact: Vec<&Entry> = all.iter().filter(|e| e.full() == asked).collect();
    if !exact.is_empty() { return Some(whole(&exact)) }
    let named: Vec<&Entry> = all.iter().filter(|e| e.name == asked).collect();
    if named.len() == 1 { return Some(whole(&named)) }
    let words: Vec<String> = asked.to_lowercase().split_whitespace().map(str::to_string).collect();
    let mut found: Vec<(usize, &Entry)> = all.iter().filter_map(|e| {
        let (name, text) = (e.full().to_lowercase(), e.text.to_lowercase());
        if !words.iter().all(|w| text.contains(w.as_str()) || name.contains(w.as_str())) { return None }
        let in_name = words.iter().filter(|w| name.contains(w.as_str())).count();
        let in_line = e.line().to_lowercase();
        Some((words.len() * 4 - in_name * 2 - words.iter().filter(|w| in_line.contains(w.as_str())).count() - (e.name == asked) as usize, e))
    }).collect();
    if found.is_empty() { return None }
    found.sort_by_key(|(far, e)| (*far, e.full()));
    let more = found.len().saturating_sub(20);
    let mut out: String = found.iter().take(20).map(|(_, e)| e.line()).collect();
    if more > 0 { out += &format!("and {more} more: another word makes it shorter\n") }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_the_library_has() {
        std::thread::Builder::new().stack_size(crate::STACK).spawn(|| {
            let map = lookup("lists.map", None).unwrap();
            assert!(map.starts_with("# lists.map(") && map.contains("fn map[") && !map.contains("lists.filter(") && !map.contains("{#") && !map.contains("<div"), "{map}");
            let lists = lookup("lists", None).unwrap();
            assert!(lists.starts_with("# lists\n") && lists.contains("\nlists.sort_by("), "{lists}");
            assert!(lookup("json number", None).unwrap().contains("json."));
            assert!(lookup("Option", None).unwrap().contains("Option"));
            assert_eq!(lookup("nothing_like_that", None), None);
            assert!(lookup("language", None).unwrap().starts_with("# The whole language"));
        }).unwrap().join().unwrap();
    }

    #[test]
    fn leaves_out_what_only_a_page_needs() {
        assert_eq!(plain("# a {#b}\n#| import x\nsee [lists](../lists.md#map) and [1, 2], `a[0]`"), "# a\nsee lists and [1, 2], `a[0]`\n");
    }
}

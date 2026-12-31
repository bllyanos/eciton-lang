//! Talks to editors: the Language Server Protocol over stdin and stdout.
//!
//! The compiler never gives memory back, as it normally runs once. So every look at a
//! program happens in a copy of this process (`apart`), which ends right after. If
//! something goes wrong in there, the editor only misses one answer.

use crate::check::{self, Look, Module, Project, Ref, Thing, HERE};
use crate::syntax::{self, Kind, Loc, Str};
use crate::names;
use crate::suggest::{self, Editor};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// In place of a result: why a request was refused.
const PROBLEM: &str = "$problem";
/// Marks an answer to a request that this server does not have.
const UNKNOWN: &str = "$unknown";
const PAUSE: std::time::Duration = std::time::Duration::from_millis(40);
const SECONDS: u32 = 10; // for one look at a program

/// A file that is open in the editor.
struct Doc {
    uri: String,
    text: String,
    /// What is known about it from the last time it could be read.
    known: Value,
    /// The names in it from the last time that all of it could be read.
    whole: Value,
    /// The mistakes that an import would mend: what they say, and what to import.
    lacks: Vec<(Value, String)>,
    problems: Vec<Value>,
}

struct Server {
    docs: BTreeMap<PathBuf, Doc>,
    shown: HashSet<String>, // files with problems on the screen
    is_stale: bool,
    editor: Editor,
}

/// Runs until the editor says that it is enough.
pub fn serve() -> i32 {
    let (send, messages) = mpsc::channel();
    std::thread::spawn(move || while let Some(m) = read(&mut io::stdin().lock()) {
        if send.send(m).is_err() { break }
    });
    let mut s = Server { docs: BTreeMap::new(), shown: HashSet::new(), is_stale: false, editor: Editor::default() };
    let mut is_over = false;
    loop {
        // Looks again once there is nothing left to read, so fast typing costs nothing.
        let m = match messages.try_recv() {
            Ok(m) => m,
            Err(mpsc::TryRecvError::Disconnected) => return !is_over as i32,
            Err(mpsc::TryRecvError::Empty) => {
                // Editors ask what fits right after a change. That should not have to wait for a look at everything.
                let next = if s.is_stale { messages.recv_timeout(PAUSE) } else { Err(mpsc::RecvTimeoutError::Timeout) };
                if next.is_err() { s.refresh() }
                match next.or_else(|_| messages.recv()) { Ok(m) => m, Err(_) => return !is_over as i32 }
            }
        };
        let method = m["method"].as_str().unwrap_or("");
        match method {
            "exit" => return !is_over as i32,
            "shutdown" => is_over = true,
            _ => {}
        }
        let answer = s.handle(method, &m["params"]);
        if let Some(id) = m.get("id").filter(|_| !method.is_empty()) {
            write(match answer {
                Some(result) if result[PROBLEM].is_string() => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32803, "message": result[PROBLEM] } }),
                Some(result) if result[UNKNOWN] == true => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("Eciton does not know {method}") } }),
                // Nothing is there, which editors do not show as an error.
                found => json!({ "jsonrpc": "2.0", "id": id, "result": found }),
            });
        }
    }
}

fn read(from: &mut impl BufRead) -> Option<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).ok()? == 0 { return None }
        let line = line.trim();
        if line.is_empty() { break }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") { length = value.trim().parse::<usize>().ok() }
        }
    }
    let mut body = vec![0; length?];
    from.read_exact(&mut body).ok()?;
    // Something that is no JSON is answered like an unknown message.
    Some(serde_json::from_slice(&body).unwrap_or_default())
}

fn write(m: Value) {
    let body = m.to_string();
    let mut out = io::stdout().lock();
    // If nobody listens any more, stdin ends as well.
    let _ = write!(out, "Content-Length: {}\r\n\r\n{body}", body.len()).and_then(|_| out.flush());
}

/// Works something out in a copy of this process. Gives nothing if that crashes or
/// takes too long.
fn apart(work: impl FnOnce() -> Value) -> Option<Value> {
    begin(work)?.end()
}

/// A copy that is still at work.
struct Copy {
    child: i32,
    from: std::fs::File,
}

impl Copy {
    fn end(mut self) -> Option<Value> {
        let mut text = vec![];
        let _ = self.from.read_to_end(&mut text);
        unsafe { libc::waitpid(self.child, std::ptr::null_mut(), 0) };
        serde_json::from_slice(&text).ok()
    }
}

/// Does something for each of a list, in as many copies at once as there are cores. The answers are in the same order.
fn apart_each<T>(all: &[T], work: impl Fn(&T) -> Value) -> Vec<Option<Value>> {
    let most = std::thread::available_parallelism().map_or(1, |n| n.get());
    let (mut busy, mut done) = (std::collections::VecDeque::new(), vec![]);
    for one in all {
        if busy.len() == most { done.push(busy.pop_front().and_then(|c: Option<Copy>| c?.end())) }
        busy.push_back(begin(|| work(one)));
    }
    done.extend(busy.into_iter().map(|c| c?.end()));
    done
}

fn begin(work: impl FnOnce() -> Value) -> Option<Copy> {
    let mut ends = [0; 2];
    unsafe {
        if libc::pipe(ends.as_mut_ptr()) != 0 { return None }
        let child = libc::fork();
        if child == 0 {
            // Only this thread exists in the copy. It must not touch stdin or stdout.
            libc::close(ends[0]);
            libc::alarm(SECONDS);
            let mut out = <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(ends[1]);
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| out.write_all(work().to_string().as_bytes()).is_ok()));
            libc::_exit(!done.unwrap_or(false) as i32);
        }
        libc::close(ends[1]);
        let from = <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(ends[0]);
        if child < 0 { return None }
        Some(Copy { child, from })
    }
}

// ---- places

fn path_of(uri: &str) -> Option<PathBuf> {
    let coded = uri.strip_prefix("file://")?.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < coded.len() {
        let hex = (coded[i] == b'%').then(|| coded.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(coded[i]);
                i += 1;
            }
        }
    }
    let path = PathBuf::from(String::from_utf8(out).ok()?);
    // The compiler only knows real paths, without links.
    Some(path.canonicalize().unwrap_or(path))
}

pub fn uri_of(path: &Path) -> String {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"/-._~".contains(&b);
    let coded: String = path.to_string_lossy().bytes().map(|b| if safe(b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("file://{coded}")
}

pub fn width(name: &str) -> u32 {
    name.encode_utf16().count() as u32
}

pub fn range(from: Loc, wide: u32) -> Value {
    let (line, col) = (from.line.max(1) - 1, from.col.max(1) - 1);
    json!({ "start": { "line": line, "character": col }, "end": { "line": line, "character": col + wide } })
}

pub fn is_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The line, split at a column of the editor.
pub fn split(line: &str, col: u32) -> (&str, &str) {
    let mut at = 0;
    let end = line.char_indices().find(|(_, c)| {
        at += c.len_utf16() as u32;
        at > col
    });
    line.split_at(end.map_or(line.len(), |(i, _)| i))
}

/// The range of the word at a place, or of one character.
fn word_range(text: &str, loc: Loc) -> Value {
    let line = text.split('\n').nth(loc.line.max(1) as usize - 1).unwrap_or("");
    let rest = split(line, loc.col.max(1) - 1).1;
    range(loc, width(&rest[..rest.find(|c| !is_part(c)).unwrap_or(rest.len())]).max(1))
}

fn at(params: &Value) -> Option<(PathBuf, u32, u32)> {
    let place = &params["position"];
    Some((path_of(params["textDocument"]["uri"].as_str()?)?, place["line"].as_u64()? as u32, place["character"].as_u64()? as u32))
}

fn includes(range: &Value, line: u32, col: u32) -> bool {
    let of = |end: &str, what: &str| range[end][what].as_u64().unwrap_or(0) as u32;
    of("start", "line") == line && (of("start", "character")..=of("end", "character")).contains(&col)
}

impl Server {
    /// Answers a request. Gives nothing if nothing is there, like under a cursor on an empty line.
    fn handle(&mut self, method: &str, params: &Value) -> Option<Value> {
        let uri = || params["textDocument"]["uri"].as_str();
        Some(match method {
            "initialize" => {
                let item = &params["capabilities"]["textDocument"]["completion"]["completionItem"];
                self.editor.snippets = item["snippetSupport"] == true;
                self.editor.shows_calls = params["clientInfo"]["name"].as_str().is_some_and(|n| n.contains("Code"));
                // Every copy of this process has the library then, and need not read it.
                check::warm_up();
                json!({
                "capabilities": {
                    "textDocumentSync": { "openClose": true, "change": 1, "save": true },
                    "hoverProvider": true,
                    "definitionProvider": true,
                    "referencesProvider": true,
                    "documentHighlightProvider": true,
                    "renameProvider": { "prepareProvider": true },
                    "documentSymbolProvider": true,
                    "documentFormattingProvider": true,
                    "codeActionProvider": { "codeActionKinds": ["quickfix", ADD_ALL] },
                    "signatureHelpProvider": { "triggerCharacters": ["(", ","] },
                    "completionProvider": { "triggerCharacters": [".", "@", " "] },
                },
                "serverInfo": { "name": "eciton" },
                })
            }
            "shutdown" => Value::Null,
            "textDocument/didOpen" => {
                let doc = &params["textDocument"];
                let text = doc["text"].as_str()?.to_string();
                self.docs.insert(path_of(uri()?)?, Doc { uri: uri()?.into(), text, known: Value::Null, whole: Value::Null, lacks: vec![], problems: vec![] });
                self.is_stale = true;
                Value::Null
            }
            "textDocument/didChange" => {
                let text = params["contentChanges"].as_array()?.last()?["text"].as_str()?;
                self.docs.get_mut(&path_of(uri()?)?)?.text = text.into();
                self.is_stale = true;
                Value::Null
            }
            // Other files may have changed on the disk.
            "textDocument/didSave" => {
                self.is_stale = true;
                Value::Null
            }
            "textDocument/didClose" => {
                self.docs.remove(&path_of(uri()?)?);
                self.is_stale = true;
                Value::Null
            }
            "textDocument/hover" => self.mark_at(params).map_or(Value::Null, |m| {
                let mut text = format!("```eciton\n{}\n```", m["show"].as_str().unwrap_or(""));
                if let Some(from) = m["from"].as_str() { text += &format!("\n\nfrom `{from}`") }
                if let Some(about) = m["about"].as_str().filter(|a| !a.is_empty()) { text += &format!("\n\n{}", without_hidden(about)) }
                json!({ "contents": { "kind": "markdown", "value": text }, "range": m["range"] })
            }),
            "textDocument/definition" => self.mark_at(params).map_or(Value::Null, |m| {
                let mut place = m["declared"].clone();
                // Of the library only the name is known, as it may have no file yet.
                if let Some(name) = place["library"].as_str() {
                    let Some(file) = check::library_file(name) else { return Value::Null };
                    place = json!({ "uri": uri_of(&file), "range": place["range"] });
                }
                place
            }),
            "textDocument/references" => {
                let (path, line, col) = at(params)?;
                let with_own = params["context"]["includeDeclaration"] != false;
                let open = self.texts();
                apart(|| names::references(&path, &open, line, col, with_own)).unwrap_or_default()
            }
            "textDocument/documentHighlight" => {
                self.refresh();
                let (path, line, col) = at(params)?;
                let own = self.mark_at(params)?;
                let known = &self.docs.get(&path)?.known["marks"];
                let is_same = |m: &&Value| m["name"] == own["name"] && m["place"] == own["place"] && !own["place"].is_null();
                let all: Vec<Value> = known.as_array()?.iter().filter(is_same).map(|m| json!({ "range": m["range"] })).collect();
                if all.is_empty() && includes(&own["range"], line, col) { json!([{ "range": own["range"] }]) } else { all.into() }
            }
            // What a name leads to says whether it can have another one.
            "textDocument/prepareRename" => self.mark_at(params).filter(|m| m["is_own"] == true).map_or(Value::Null, |m| json!({ "range": m["range"], "placeholder": m["name"] })),
            "textDocument/rename" => {
                let (path, line, col) = at(params)?;
                let new = params["newName"].as_str()?;
                let open = self.texts();
                let done = apart(|| names::rename(&path, &open, line, col, new).unwrap_or_else(|why| json!({ PROBLEM: why })));
                done.unwrap_or_else(|| json!({ PROBLEM: "this took too long" }))
            }
            "textDocument/documentSymbol" => {
                self.refresh();
                self.docs.get(&path_of(uri()?)?)?.known["symbols"].clone()
            }
            "textDocument/codeAction" => self.actions(params).unwrap_or_default().into(),
            "textDocument/formatting" => self.format(params).unwrap_or_else(|| json!([])),
            "textDocument/signatureHelp" => self.signatures(params).unwrap_or_default(),
            "textDocument/completion" => self.complete(params).unwrap_or_default(),
            _ => json!({ UNKNOWN: true }),
        })
    }

    /// What the editor has of each file.
    fn texts(&self) -> HashMap<PathBuf, String> {
        self.docs.iter().map(|(p, d)| (p.clone(), d.text.clone())).collect()
    }

    /// Looks at everything that is open, and shows the problems.
    fn refresh(&mut self) {
        if !std::mem::take(&mut self.is_stale) { return }
        let open = self.texts();
        let mut problems: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let paths: Vec<PathBuf> = self.docs.keys().cloned().collect();
        let looks = apart_each(&paths, |path| look(path, &open));
        for ((path, doc), found) in self.docs.iter_mut().zip(looks) {
            problems.entry(doc.uri.clone()).or_default();
            let (mut lacks, mut own) = (vec![], vec![]);
            let Some(mut found) = found else {
                eprintln!("eciton lsp: could not check {}", path.display());
                continue;
            };
            for p in found["problems"].as_array_mut().map(std::mem::take).unwrap_or_default() {
                let import = check::missing_import(p["is"]["message"].as_str().unwrap_or(""));
                if let Some(import) = import.filter(|_| p["uri"] == doc.uri.as_str()) { lacks.push((p["is"].clone(), import.to_string())) }
                if p["uri"] == doc.uri.as_str() { own.push(p["is"].clone()) }
                let list = problems.entry(p["uri"].as_str().unwrap_or("").into()).or_default();
                if !list.contains(&p["is"]) { list.push(p["is"].clone()) }
            }
            doc.lacks = lacks;
            doc.problems = own;
            // A file that cannot be read keeps what was known, which is mostly still right.
            if found["is_whole"] == true { doc.whole = found["marks"].clone() }
            if found["is_read"] == true || doc.known.is_null() { doc.known = found }
        }
        for gone in self.shown.iter().filter(|uri| !problems.contains_key(*uri)) { publish(gone, &[]) }
        for (uri, list) in &problems { publish(uri, list) }
        self.shown = problems.into_keys().collect();
    }

    /// Offers to add the imports that are missing, one for each mistake and all at once, and
    /// to allow a name nobody uses.
    fn actions(&mut self, params: &Value) -> Option<Vec<Value>> {
        self.refresh();
        let doc = self.docs.get(&path_of(params["textDocument"]["uri"].as_str()?)?)?;
        let line = |end: &str| params["range"][end]["line"].as_u64().unwrap_or(0) as usize;
        let chosen: Vec<&str> = doc.text.split('\n').skip(line("start")).take(line("end").saturating_sub(line("start")) + 1).collect();
        let only: Option<Vec<&str>> = params["context"]["only"].as_array().map(|l| l.iter().filter_map(Value::as_str).collect());
        let wants = |kind: &str| only.as_ref().is_none_or(|l| l.iter().any(|o| kind == *o || kind.strip_prefix(o).is_some_and(|rest| rest.starts_with('.'))));
        let action = |title: String, kind: &str, lacks: &[(Value, String)]| {
            let imports: Vec<&str> = lacks.iter().map(|l| l.1.as_str()).collect();
            let problems: Vec<&Value> = lacks.iter().map(|l| &l.0).collect();
            json!({ "title": title, "kind": kind, "diagnostics": problems, "edit": { "changes": { &doc.uri: [import_edit(&doc.text, &imports)] } } })
        };
        let mut out = vec![];
        for p in doc.problems.iter().filter(|_| wants("quickfix")) {
            let at = p["range"]["start"]["line"].as_u64()? as usize;
            if !(line("start")..=line("end")).contains(&at) { continue }
            if let Some((title, edit)) = mended(&doc.text, p) {
                out.push(json!({ "title": title, "kind": "quickfix", "isPreferred": true, "diagnostics": [p], "edit": { "changes": { &doc.uri: [edit] } } }));
            }
            if !p["message"].as_str().is_some_and(|m| m.contains(check::UNUSED)) { continue }
            let Some(text) = doc.text.split('\n').nth(at) else { continue };
            let end = json!({ "line": at, "character": width(text.trim_end_matches('\r')) });
            let edit = json!({ "range": { "start": end, "end": end }, "newText": format!("  # {}", syntax::IGNORE) });
            out.push(json!({ "title": "Allow it with `# --ignore`", "kind": "quickfix", "diagnostics": [p], "edit": { "changes": { &doc.uri: [edit] } } }));
        }
        if doc.lacks.is_empty() { return Some(out) }
        if wants("quickfix") {
            // The mistake is only shown where a module is used first, but this helps everywhere.
            for one in &doc.lacks {
                let name = one.1.rsplit('.').next().unwrap();
                let is_used = one.0["range"]["start"]["line"].as_u64().is_some_and(|l| (line("start")..=line("end")).contains(&(l as usize)))
                    || chosen.iter().any(|l| l.match_indices(name).any(|(i, _)| !l[..i].ends_with(is_part) && l[i + name.len()..].starts_with('.')));
                if !is_used { continue }
                let mut a = action(format!("Add `import {}`", one.1), "quickfix", std::slice::from_ref(one));
                a["isPreferred"] = true.into();
                out.push(a);
            }
            if doc.lacks.len() > 1 && !out.is_empty() { out.push(action("Add all missing imports".into(), "quickfix", &doc.lacks)) }
        }
        if wants(ADD_ALL) { out.push(action("Add all missing imports".into(), ADD_ALL, &doc.lacks)) }
        Some(out)
    }

    fn mark_at(&mut self, params: &Value) -> Option<Value> {
        self.refresh();
        let (path, line, col) = at(params)?;
        let doc = self.docs.get(&path)?;
        // The text may have moved on since it could be read.
        let is_same = |m: &&Value| {
            let (Some(from), Some(name)) = (m["range"]["start"]["character"].as_u64(), m["name"].as_str()) else { return false };
            let text = split(doc.text.split('\n').nth(line as usize).unwrap_or(""), from as u32).1;
            text.strip_prefix(name).is_some_and(|rest| !rest.starts_with(is_part))
        };
        let of = |marks: &Value| marks.as_array()?.iter().find(|m| includes(&m["range"], line, col)).filter(is_same).cloned();
        of(&doc.known["marks"]).or_else(|| of(&doc.whole))
    }

    /// The lines that look different in the style of Eciton. A file with a mistake in it
    /// stays as it is: the mistake is shown anyway.
    fn format(&mut self, params: &Value) -> Option<Value> {
        let path = path_of(params["textDocument"]["uri"].as_str()?)?;
        let old = self.docs.get(&path)?.text.clone();
        let new = apart(|| syntax::format(syntax::keep(old.clone())).ok().into())?;
        let new = new.as_str()?;
        let (a, b): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
        if a == b { return None }
        let least = a.len().min(b.len());
        let start = a.iter().zip(&b).take_while(|(a, b)| a == b).count().min(least - 1);
        let end = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a == b).count().min(least - 1 - start);
        // Up to the end of the last line that is not the same, without its line break.
        let last = a.len() - 1 - end;
        Some(json!([{
            "range": { "start": { "line": start, "character": 0 }, "end": { "line": last, "character": width(a[last]) } },
            "newText": b[start..b.len() - end].join("\n"),
        }]))
    }

    /// What the call around the cursor takes, and which argument the cursor is at.
    fn signatures(&mut self, params: &Value) -> Option<Value> {
        self.refresh();
        let (path, line, col) = at(params)?;
        let doc = self.docs.get(&path)?;
        let lines: Vec<&str> = doc.text.split('\n').collect();
        let first = (line as usize).saturating_sub(30);
        let before = lines.get(first..line as usize)?.iter().map(|l| format!("{l}\n")).collect::<String>() + split(lines.get(line as usize)?, col).0;
        let own = lines[line as usize].trim_start();
        if own.starts_with("on ") && declares(&lines, line as usize) { return None }
        let (name, mut index) = call_around(&before)?;
        let mut known = doc.known["calls"].clone();
        if known.is_null() {
            // The file could never be read. Maybe it can be without this line, and if not,
            // what it imports can be.
            let mut open: HashMap<PathBuf, String> = self.docs.iter().map(|(p, d)| (p.clone(), d.text.clone())).collect();
            let without = lines.iter().enumerate().map(|(i, l)| if i == line as usize { "" } else { l }).collect::<Vec<_>>().join("\n");
            for text in [without, import_lines(&doc.text)] {
                open.insert(path.clone(), text);
                known = apart(|| look(&path, &open))?["calls"].take();
                if !known.is_null() { break }
            }
        }
        let all = known[&name.0].as_array()?;
        index += name.1 as usize;
        let mut signatures = vec![];
        for one in all {
            let label = one["label"].as_str()?;
            let parts: Vec<Value> = parameters(label).into_iter().map(|(from, to)| json!({ "label": [width(&label[..from]), width(&label[..to])] })).collect();
            signatures.push(json!({ "label": label, "documentation": { "kind": "markdown", "value": one["about"] }, "parameters": parts }));
        }
        let count = |s: &Value| s["parameters"].as_array().map_or(0, Vec::len);
        let active = signatures.iter().position(|s| count(s) > index).unwrap_or(signatures.len() - 1);
        // The last one of `print` stands for many.
        let index = if name.0 == "io.print" { index.min(1) } else { index };
        Some(json!({ "signatures": signatures, "activeSignature": active, "activeParameter": index }))
    }

    fn complete(&mut self, params: &Value) -> Option<Value> {
        let (path, line, col) = at(params)?;
        let open = self.texts();
        let is_space = params["context"]["triggerCharacter"] == " ";
        let editor = Editor { is_space, ..self.editor };
        let found = apart(|| suggest::complete(&path, &open, line, col, editor).unwrap_or(json!("unknown")))?;
        // What fits also depends on the word, so the editor asks again with the next letter.
        if found != "unknown" { return Some(if found.is_null() { found } else { json!({ "isIncomplete": true, "items": found }) }) }
        self.refresh();
        let list = self.docs.get(&path)?.known["names"].as_array().cloned().unwrap_or_default();
        Some(json!({ "isIncomplete": true, "items": list }))
    }
}

/// What would mend a mistake, if its message says that.
fn mended(text: &str, problem: &Value) -> Option<(String, Value)> {
    let message = problem["message"].as_str()?;
    let place = &problem["range"]["start"];
    let (line, col) = (place["line"].as_u64()? as usize, place["character"].as_u64()? as u32);
    let lines: Vec<&str> = text.split('\n').collect();
    if let Some(name) = message.split("Did you mean `").nth(1).and_then(|m| m.split('`').next()) {
        let (before, rest) = split(lines.get(line)?, col);
        // Behind a dot stands only the last part of it, and some mistakes are shown at the dot.
        let skip = rest.starts_with('.') as usize;
        let new = if skip > 0 || before.ends_with('.') { name.rsplit('.').next()? } else { name };
        let old = &rest[skip..][..rest[skip..].find(|c| !is_part(c)).unwrap_or(rest.len() - skip)];
        let at = |c: u32| json!({ "line": line, "character": c });
        let from = col + skip as u32;
        return (!old.is_empty()).then(|| (format!("Write `{new}`"), json!({ "range": { "start": at(from), "end": at(from + width(old)) }, "newText": new })));
    }
    let insert = |line: usize, new: String| json!({ "range": { "start": { "line": line, "character": 0 }, "end": { "line": line, "character": 0 } }, "newText": new });
    let (what, left) = message.split_once(" is not exhaustive: ").or_else(|| message.split_once("match is not exhaustive: ").map(|m| ("match", m.1)))?;
    let rows: Vec<String> = left.split('`').skip(1).step_by(2).map(|r| r.replace("(..)", "(_)")).collect();
    let todo = "panic(\"not implemented\")";
    if what == "match" {
        let own = lines.get(line)?;
        let indent = &own[..own.len() - own.trim_start().len()];
        let end = (line + 1..lines.len()).find(|i| lines[*i].strip_prefix(indent).is_some_and(|l| l.split(|c| !is_part(c)).next() == Some("end")))?;
        let new = rows.iter().map(|r| format!("{indent}  {r} -> {todo}\n")).collect();
        return Some(("Add the missing branches".into(), insert(end, new)));
    }
    let name = what.trim_matches('`');
    let is_clause = |l: &&str| l.trim_start().trim_start_matches("pub ").strip_prefix("fn ").and_then(|l| l.strip_prefix(name)).is_some_and(|l| l.starts_with(['(', '[']));
    let last = lines.iter().rposition(|l| is_clause(&l))?;
    // Only at the left edge, where the end of a clause is easy to find.
    if lines[last].starts_with(' ') { return None }
    let is_block = lines[last].trim_end().ends_with(" do") || lines[last].trim_end().ends_with('(');
    let end = if is_block { (last + 1..lines.len()).find(|i| lines[*i].starts_with("end"))? } else { last };
    let new = rows.iter().map(|r| format!("fn {r}, do: {todo}\n")).collect();
    Some(("Add the missing clauses".into(), insert(end + 1, new)))
}

/// Whether a line stands right in an actor or a protocol, where `on` declares a message.
pub fn declares(lines: &[impl AsRef<str>], at: usize) -> bool {
    let depth = |l: &str| l.len() - l.trim_start().len();
    let Some(own) = lines.get(at).map(|l| depth(l.as_ref())) else { return false };
    let around = lines[..at].iter().map(|l| l.as_ref()).rev().find(|l| !l.trim().is_empty() && depth(l) < own);
    around.is_some_and(|l| ["actor ", "protocol "].iter().any(|w| l.trim_start().trim_start_matches("pub ").starts_with(w)))
}

// ---- imports

/// Adds every import that a file needs. Editors can do this when a file is saved.
const ADD_ALL: &str = "source.addMissingImports";

fn import_lines(text: &str) -> String {
    text.lines().filter(|l| l.starts_with("import ")).map(|l| format!("{l}\n")).collect()
}

pub fn imports(text: &str, name: &str) -> bool {
    text.lines().any(|l| l.strip_prefix("import ").is_some_and(|l| l.trim() == name))
}

/// Puts imports below the others, or at the top, but below a comment about the file.
pub fn import_edit(text: &str, names: &[&str]) -> Value {
    let lines: Vec<&str> = text.lines().collect();
    let mut names = names.to_vec();
    names.sort();
    let mut new: String = names.iter().map(|n| format!("import {n}\n")).collect();
    let at = if let Some(last) = lines.iter().rposition(|l| l.starts_with("import ")) {
        // The last line of a file may have no end.
        if last + 1 == lines.len() && !text.ends_with('\n') {
            let end = json!({ "line": last, "character": width(lines[last]) });
            return json!({ "range": { "start": end, "end": end }, "newText": format!("\n{}", new.trim_end()) });
        }
        last + 1
    } else {
        let about = lines.iter().take_while(|l| l.starts_with('#') && !l.starts_with("##")).count();
        let at = if about > 0 && lines.get(about).is_some_and(|l| l.trim().is_empty()) { about + 1 } else { 0 };
        if lines.get(at).is_some_and(|l| !l.trim().is_empty()) { new.push('\n') }
        at
    };
    let place = json!({ "line": at, "character": 0 });
    json!({ "range": { "start": place, "end": place }, "newText": new })
}

// ---- calls

/// The call that is still open at the end of a text: its name, whether `|>` hands it
/// the first argument, and how many commas there are.
fn call_around(text: &str) -> Option<((String, bool), usize)> {
    let mut open: Vec<(usize, usize)> = vec![]; // where a bracket stands, and the commas since
    let mut quotes: Vec<&str> = vec![]; // `"` or `"""`, for each text around a `#{`
    let mut in_text = false;
    let mut i = 0;
    while let Some(c) = text[i..].chars().next() {
        let rest = &text[i..];
        i += c.len_utf8();
        if in_text {
            let end = quotes.last()?;
            if c == '\\' { i += text[i..].chars().next().map_or(0, char::len_utf8) }
            else if rest.starts_with("#{") {
                open.push((i, 0));
                i += 1;
                in_text = false;
            } else if rest.starts_with(end) {
                i += end.len() - 1;
                quotes.pop();
                in_text = false;
            }
            continue;
        }
        match c {
            '"' => {
                quotes.push(if rest.starts_with("\"\"\"") { "\"\"\"" } else { "\"" });
                i += quotes.last()?.len() - 1;
                in_text = true;
            }
            '#' => i += rest.find('\n').unwrap_or(rest.len()) - 1,
            '(' | '[' | '{' => open.push((i - 1, 0)),
            ')' | ']' => { open.pop(); }
            // That can be the end of a value inside a text.
            '}' => if open.pop().is_some_and(|(at, _)| text[..at].ends_with('#')) { in_text = !quotes.is_empty() },
            ',' => if let Some(last) = open.last_mut() { last.1 += 1 },
            _ => {}
        }
    }
    if in_text { return None }
    let (at, commas) = *open.last()?;
    if !text[at..].starts_with('(') { return None }
    let start = text[..at].trim_end_matches(|c| is_part(c) || c == '.');
    let name = &text[start.len()..at];
    // A declaration names what it takes itself.
    let word = start.trim_end().rsplit(|c| !is_part(c)).next()?;
    if name.is_empty() || ["fn", "actor", "supervisor"].contains(&word) { return None }
    Some(((name.into(), start.trim_end().ends_with("|>")), commas))
}

/// Where the parameters stand in `name[A](one: Int, two: fn(Int) Int) Int`.
pub fn parameters(label: &str) -> Vec<(usize, usize)> {
    let mut depth = 0;
    let mut out = vec![];
    let mut start = 0;
    for (i, c) in label.char_indices() {
        match c {
            '(' if depth == 0 => {
                depth = 1;
                start = i + 1;
            }
            // The brackets behind the name are not the ones that are looked for.
            '[' if depth == 0 => depth = -1,
            ']' if depth == -1 => depth = 0,
            '(' | '[' if depth > 0 => depth += 1,
            ')' | ']' if depth > 1 => depth -= 1,
            ',' | ')' if depth == 1 => {
                if i > start { out.push((start, i)) }
                start = i + 2;
                if c == ')' { return out }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn finds_the_call_around() {
    let of = |text: &str| call_around(text).map(|((name, is_step), n)| format!("{name} {is_step} {n}"));
    let cases = [
        ("lists.map(", Some("lists.map false 0")), ("x |> lists.map(", Some("lists.map true 0")), ("f(1, [2, 3], g(4, 5), ", Some("f false 3")),
        ("f(g(1, ", Some("g false 1")), ("f(1)", None), ("f([1, ", None), ("f(\"a(, #{g(1, \"b\", ", Some("g false 2")), ("f(\"a(, #{g(1)}, \", ", Some("f false 1")),
        ("f(\"a, ", None), ("f(\"\"\"a \"b\", \"\"\", ", Some("f false 1")), ("f(1, # g(\n 2, ", Some("f false 2")), ("fn f(a: Int, ", None), ("  cast Add(", Some("Add false 0")), ("f({\"a\": 1}, ", Some("f false 1")),
    ];
    for (text, want) in cases { assert_eq!(of(text).as_deref(), want, "{text}") }
    let of = |label: &str| parameters(label).into_iter().map(|(a, b)| label[a..b].to_string()).collect::<Vec<_>>();
    assert_eq!(of("f[A: X, B](a: Map[A, B], f: fn(A, B) A) (A, B)"), ["a: Map[A, B]", "f: fn(A, B) A"]);
    assert_eq!(of("f() Int"), Vec::<String>::new());
}

fn publish(uri: &str, list: &[Value]) {
    write(json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": uri, "diagnostics": list } }));
}

// ---- in the copy of the process

/// The project that a file belongs to, with this file as its start.
pub fn project(path: &Path, open: &HashMap<PathBuf, String>) -> Project {
    let (root, file) = crate::home_of(path);
    let is_test = file.starts_with("tests/");
    let (main, tests) = if is_test { (None, vec![file]) } else { (Some(file), vec![]) };
    let mut p = Project { name: crate::name_of(root), root: root.into(), main, tests, is_part: true, calls_c: crate::packages::may_call_c(root), ..Project::default() };
    p.open = open.iter().flat_map(|(path, text)| p.names_of(path).into_iter().map(|name| (name, text.clone()))).collect();
    p
}

pub fn kind_of(thing: &Thing) -> u32 {
    match thing {
        Thing::Func(_) | Thing::Builtin(_) => 3,
        Thing::Field(..) => 5,
        Thing::Var(_) | Thing::State(_) => 6,
        Thing::Actor(a) => if a.is_protocol() { 8 } else { 7 },
        Thing::Trait(_) | Thing::Annotation(_) => 8,
        Thing::Module(_) => 9,
        Thing::Shape(_) => 20,
        Thing::Global(..) => 21,
        Thing::BuiltinType(_) | Thing::Type(_) | Thing::Alias(_) | Thing::Registry(_) => 22,
        Thing::Handler(_) => 23,
    }
}

fn offered(list: &[(Str, Thing)], m: Option<Ref<Module>>) -> Vec<Value> {
    let mut seen = HashSet::new();
    let mut out: Vec<Value> = vec![];
    // Names of the innermost block come last, and hide others.
    for (name, thing) in list.iter().rev().filter(|(n, _)| !HERE.contains(n)) {
        if !seen.insert(*name) { continue }
        let mut item = json!({ "label": name, "kind": kind_of(thing), "detail": thing.show() });
        if let Some(about) = m.map(|m| thing.about(m)).filter(|a| !a.is_empty()) { item["documentation"] = json!({ "kind": "markdown", "value": about }) }
        out.push(item);
    }
    out.sort_by(|a, b| a["label"].as_str().cmp(&b["label"].as_str()));
    out
}

/// Pieces of code can have lines that only `eciton docs` needs, to check them.
pub fn without_hidden(about: &str) -> String {
    about.lines().filter(|l| !l.starts_with("#| ")).collect::<Vec<_>>().join("\n")
}

/// The module something comes from, as an import says it, if that is another one.
fn source_of(thing: &Thing, used_in: Ref<Module>, project: &str) -> Option<String> {
    let (home, ..) = thing.declared(used_in).filter(|d| d.0 != used_in && !matches!(thing, Thing::Module(_)))?;
    // The functions of a trait have a module of their own, at the same place.
    if home.name.is_empty() || !home.is_library && home.file == used_in.file { return None }
    let is_it = |m: &Ref<Module>| m.is_library == home.is_library && m.file == home.file && (!m.is_library || m.name == home.name);
    let imported = used_in.imports.borrow().iter().find(|(_, m)| is_it(m)).map(|(name, _)| *name);
    let said = used_in.program.get().body.iter().find_map(|n| match n.kind {
        Kind::Import(path) if imported.is_some() && path.rsplit('.').next() == imported => Some(path.to_string()),
        _ => None,
    });
    // A field can have a type from a module that is not imported here.
    said.or_else(|| Some(if home.is_library { home.name.into() } else { home.file.trim_end_matches(".etn").replacen("src/", &format!("{project}/"), 1).replace('/', ".") }))
}

fn look(path: &Path, open: &HashMap<PathBuf, String>) -> Value {
    let mut p = project(path, open);
    p.is_mended = true;
    let Look { errors, warnings, modules, marks, is_whole, .. } = check::look(&p);
    let uri = |file: &str| uri_of(&p.place(file));
    let text = |file: &str| p.open.get(file).cloned().unwrap_or_else(|| std::fs::read_to_string(p.place(file)).unwrap_or_default());
    let problems: Vec<Value> = errors.iter().map(|e| (e, 1)).chain(warnings.iter().map(|w| (w, 2))).map(|(p, severity)| {
        let range = word_range(&text(p.file), p.error.loc);
        // Editors show it dimmed.
        let tags: &[u32] = if p.error.message.contains(check::UNUSED) { &[1] } else { &[] };
        json!({ "uri": uri(p.file), "is": { "range": range, "severity": severity, "source": "eciton", "message": p.error.message, "tags": tags } })
    }).collect();
    let own = p.main.as_ref().or(p.tests.first()).unwrap();
    let Some(m) = modules.iter().copied().find(|m| m.file == own) else { return json!({ "problems": problems, "is_read": false }) };
    let mut seen = HashSet::new();
    let marks: Vec<Value> = marks.iter().filter(|k| k.module == m).filter_map(|k| {
        let place = m.place(k.loc, k.name)?;
        if !seen.insert(place) { return None }
        let declared = k.thing.declared(m).and_then(|(m, loc, name)| Some((m, m.place(loc, name)?, name)));
        let declared = declared.map(|(m, place, name)| {
            let range = range(place, width(name));
            if m.file.is_empty() { json!({ "library": m.name, "range": range }) } else { json!({ "uri": uri(m.file), "range": range }) }
        });
        Some(json!({ "name": k.name, "range": range(place, width(k.name)), "is_own": names::is_own(&k.thing, m), "show": k.thing.show(), "about": k.thing.about(m), "from": source_of(&k.thing, m, &p.name), "declared": declared, "place": names::place(&k.thing, m) }))
    }).collect();
    let near = modules.iter().copied().filter(|o| *o == m || o.is_library || m.imports.borrow().values().any(|i| i == o));
    let actors: Vec<_> = near.flat_map(|o| o.all_actors.borrow().iter().filter(|a| a.is_pub || o == m).copied().collect::<Vec<_>>()).collect();
    let messages = actors.iter().flat_map(|a| a.handlers.all()).filter(|h| !h.is_news);
    let messages = offered(&messages.map(|h| (h.func.name, Thing::Handler(*h))).collect::<Vec<_>>(), Some(m));
    let mut names = vec![];
    for (name, all) in m.funcs.borrow().iter() { names.push((*name, Thing::Func(all[0]))) }
    for (name, t) in m.types.borrow().iter() { names.push((*name, Thing::Type(*t))) }
    json!({ "problems": problems, "is_read": true, "is_whole": is_whole, "marks": marks, "symbols": symbols(m.program.get(), m.code), "names": offered(&names, Some(m)), "calls": calls(m, &modules), "messages": messages })
}

/// Everything that can be called in a file, by how it is written there. A name can have
/// several, like the versions of a function with other numbers of arguments.
fn calls(m: Ref<Module>, modules: &[Ref<Module>]) -> Value {
    let mut all: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut add = |name: String, thing: Thing| {
        let show = thing.show();
        let label = show.lines().next().unwrap_or("");
        let label = label.strip_prefix("fn ").unwrap_or(label);
        if label.contains('(') { all.entry(name).or_default().push(json!({ "label": label, "about": thing.about(m) })) }
    };
    for name in ["panic", "Some", "Ok", "Err", "Decimal", "U8", "U16", "U32", "U64", "I8", "I16", "I32", "I64"] { add(name.into(), Thing::Builtin(name)) }
    let near = |o: &Ref<Module>| *o == m || o.is_library || m.imports.borrow().values().any(|i| i == o);
    for o in modules.iter().filter(|o| near(o)) {
        let is_seen = |is_pub: bool| is_pub || *o == m;
        let full = |name: &str| if *o == m { name.to_string() } else { format!("{}.{name}", o.name) };
        for f in o.all_funcs.borrow().iter().filter(|f| is_seen(f.is_pub)) { add(full(f.name), Thing::Func(*f)) }
        for t in o.traits.borrow().values().filter(|t| is_seen(t.is_pub)) { for f in t.funcs() { add(format!("{}.{}", t.name, f.name), Thing::Func(f)) } }
        for s in o.shapes.borrow().values().filter(|s| is_seen(s.def.is_pub)) {
            add(s.name.into(), Thing::Shape(*s));
            if *o != m { add(full(s.name), Thing::Shape(*s)) }
        }
        for a in o.all_actors.borrow().iter().filter(|a| is_seen(a.is_pub)) {
            add(a.name.into(), Thing::Actor(*a));
            for h in a.handlers.all().iter().filter(|h| !h.is_news) { add(h.func.name.into(), Thing::Handler(*h)) }
        }
    }
    json!(all)
}

/// What a file declares, for the outline of an editor.
fn symbols(p: &syntax::Program, code: &str) -> Vec<Value> {
    let lines = code.split('\n').count() as u32;
    let ends = p.body.iter().skip(1).map(|n| n.loc.line).chain([lines + 1]);
    let one = |name: &str, kind: u32, loc: Loc, end: u32, inside: Vec<Value>| {
        let whole = json!({ "start": { "line": loc.line - 1, "character": 0 }, "end": { "line": end.max(loc.line + 1) - 1, "character": 0 } });
        json!({ "name": name, "kind": kind, "range": whole, "selectionRange": range(loc, 1), "children": inside })
    };
    p.body.iter().zip(ends).filter_map(|(n, end)| Some(match &n.kind {
        Kind::Fn(f) => one(f.name, 12, n.loc, end, vec![]),
        Kind::Type(t) => {
            let inside = if t.form == syntax::TypeForm::Shapes { t.shapes.iter().map(|s| one(s.name, 22, n.loc, end, vec![])).collect() } else { vec![] };
            one(t.name, if inside.is_empty() { 23 } else { 10 }, n.loc, end, inside)
        }
        Kind::Alias(a) => one(a.name, 23, n.loc, end, vec![]),
        Kind::Registry(name, ..) => one(name, 19, n.loc, end, vec![]),
        Kind::Server(s) => {
            let state = s.state.iter().map(|v| one(v.name, 8, v.loc, v.loc.line + 1, vec![]));
            let ends = s.handlers.iter().skip(1).map(|h| h.f.loc.line).chain([end]);
            let handlers = s.handlers.iter().zip(ends).map(|(h, end)| one(h.f.name, 6, h.f.loc, end, vec![]));
            one(s.name, 5, n.loc, end, state.chain(handlers).collect())
        }
        Kind::Protocol(p) => {
            let messages = p.messages.iter().map(|h| one(h.f.name, 6, h.f.loc, h.f.loc.line + 1, vec![])).collect();
            one(p.name, 11, n.loc, end, messages)
        }
        Kind::C(c) => one(c.library, 2, n.loc, end, c.functions.iter().map(|(f, _)| one(f.name, 12, f.loc, f.loc.line + 1, vec![])).collect()),
        Kind::Trait(t) => one(t.name, 11, n.loc, end, t.functions.iter().map(|f| one(f.name, 6, f.loc, f.loc.line + 1, vec![])).collect()),
        Kind::Impl(i) => {
            let ends = i.functions.iter().skip(1).map(|f| f.loc.line).chain([end]);
            let inside = i.functions.iter().zip(ends).map(|(f, end)| one(f.name, 6, f.loc, end, vec![])).collect();
            one(&format!("{} for {}", i.of, i.target), 19, n.loc, end, inside)
        }
        Kind::Supervisor(s) => one(s.name, 5, n.loc, end, vec![]),
        Kind::Test(name, _) => one(if name.is_empty() { "test" } else { name }, 6, n.loc, end, vec![]),
        Kind::Let(l) => one(&l.names.join(", "), 14, n.loc, end, vec![]),
        _ => return None,
    })).collect()
}

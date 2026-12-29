//! `terium docs --serve`: the pages on this computer only, made anew when a file has changed.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const PORT: u16 = 4400;

struct Pages {
    root: PathBuf,
    to: PathBuf,
    made_from: Option<(usize, SystemTime)>,
}

pub fn serve(root: &Path) -> i32 {
    let (listener, port) = match (PORT..PORT + 20).find_map(|p| Some((TcpListener::bind(("127.0.0.1", p)).ok()?, p))) {
        Some(found) => found,
        None => {
            eprintln!("the ports from {PORT} on are all taken");
            return 1;
        }
    };
    let mut pages = Pages { root: root.into(), to: std::env::temp_dir().join(format!("terium-docs-{}", std::process::id())), made_from: None };
    pages.refresh();
    println!("http://localhost:{port}  (Ctrl+C ends it)");
    for stream in listener.incoming().flatten() { let _ = pages.answer(stream); }
    0
}

/// How many files there are, and when the last one changed.
fn state_of(path: &Path, out: &mut (usize, SystemTime)) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if path.is_dir() {
        if name.starts_with(['.', '_']) || matches!(name.as_ref(), "target" | "node_modules") { return }
        for entry in path.read_dir().into_iter().flatten().flatten() { state_of(&entry.path(), out) }
    } else if name.ends_with(".terium") || name.ends_with(".md") || name.ends_with(".css") || name.ends_with(".js") || name == "terium.toml" {
        out.0 += 1;
        if let Ok(time) = path.metadata().and_then(|m| m.modified()) { out.1 = out.1.max(time) }
    }
}

impl Pages {
    /// The compiler never gives memory back, so another process does the work.
    fn refresh(&mut self) {
        let mut state = (0, SystemTime::UNIX_EPOCH);
        for entry in self.root.read_dir().into_iter().flatten().flatten() { state_of(&entry.path(), &mut state) }
        // A new Tetramorium can have another library.
        if let Ok(time) = std::env::current_exe().and_then(|f| f.metadata()).and_then(|m| m.modified()) { state.1 = state.1.max(time) }
        if self.made_from == Some(state) { return }
        self.made_from = Some(state);
        let exe = std::env::current_exe().unwrap_or("terium".into());
        let _ = Command::new(exe).arg("docs").arg(&self.root).arg(&self.to).stdout(std::process::Stdio::null()).status();
    }

    fn answer(&mut self, mut stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut from = BufReader::new(stream.try_clone()?.take(16 << 10));
        let mut first = String::new();
        from.read_line(&mut first)?;
        let mut line = String::new();
        while from.read_line(&mut line)? > 2 { line.clear() }
        let path = first.split(' ').nth(1).unwrap_or("/").split(['?', '#']).next().unwrap().trim_start_matches('/').to_string();
        let path = if path.is_empty() || path.ends_with('/') { format!("{path}index.html") } else { path };
        if path.ends_with(".html") { self.refresh() }
        let is_inside = Path::new(&path).components().all(|c| matches!(c, Component::Normal(_)));
        let found = if is_inside { std::fs::read(self.to.join(&path)).ok() } else { None };
        let (status, body) = match found {
            Some(body) => ("200 OK", body),
            None => ("404 Not Found", b"There is no such page.".to_vec()),
        };
        let kind = match path.rsplit('.').next() {
            Some("html") if status.starts_with("200") => "text/html",
            Some("css") => "text/css",
            Some("js") => "text/javascript",
            _ => "text/plain",
        };
        write!(stream, "HTTP/1.1 {status}\r\ncontent-type: {kind}; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-cache\r\nconnection: close\r\n\r\n", body.len())?;
        stream.write_all(&body)
    }
}

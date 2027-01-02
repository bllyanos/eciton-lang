//! What is behind the runtime in a file from `eciton build`: the program as machine code, and its scripts. Both
//! `eciton`, which writes it, and `eciton-rt`, which runs it, have this.

use crate::image::{Compiled, Whole};
use crate::pack::{Data, Pack, Pool, Reader, Writer};
use crate::{fail, packs, rt};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::AsRawFd;

/// What the file ends with, after the length of the pool and of what describes it.
pub const MARK: &[u8; 16] = b"eciton bundle 4\n";
const END: usize = 16 + MARK.len();

/// Stands in every runtime, so Eciton can tell whether it understands what is put behind it. Names of functions and
/// the numbers of shapes have to be the same on both sides.
pub const TAKES: &str = concat!("eciton ", env!("CARGO_PKG_VERSION"), " takes programs 4");

pub struct Script {
    pub name: String,
    pub about: String, // the first line of its first comment
    whole: Data,
}

/// Only the one that is going to run is read.
pub struct Bundle {
    pub name: String,
    whole: Data,
    pub scripts: Vec<Script>,
}

packs! {
    struct Script { name, about, whole }
    struct Bundle { name, whole, scripts }
}

/// Puts a program and its scripts together. What several of them have is only there once.
pub fn bytes(name: &str, main: Whole, scripts: Vec<(String, String, Whole)>) -> Vec<u8> {
    fn packed(whole: &Whole, pool: &mut Pool) -> Data {
        let mut w = Writer { out: vec![], pool };
        whole.put(&mut w);
        w.out.leak()
    }
    let mut pool = Pool::default();
    let bundle = Bundle {
        name: name.into(),
        whole: packed(&main, &mut pool),
        scripts: scripts.into_iter().map(|(name, about, whole)| Script { name, about, whole: packed(&whole, &mut pool) }).collect(),
    };
    let mut w = Writer { out: vec![], pool: &mut pool };
    bundle.put(&mut w);
    let (head, mut all) = (w.out, pool.data);
    let lengths = [all.len() as u64, head.len() as u64];
    all.extend(head);
    lengths.iter().for_each(|n| all.extend(n.to_le_bytes()));
    all.extend(MARK);
    all
}

/// Where a program stands in a file, and the lengths of its two parts.
fn place(file: &mut File) -> std::io::Result<Option<(u64, usize, usize)>> {
    let size = file.seek(SeekFrom::End(0))?;
    if size < END as u64 { return Ok(None) }
    let mut end = [0; END];
    file.seek(SeekFrom::End(-(END as i64)))?;
    file.read_exact(&mut end)?;
    if end[16..] != MARK[..] { return Ok(None) }
    let length = |at: usize| u64::from_le_bytes(end[at..at + 8].try_into().unwrap());
    Ok(size.checked_sub(END as u64 + length(0) + length(8)).map(|start| (start, length(0) as usize, length(8) as usize)))
}

impl Bundle {
    /// The program behind the one that runs. Nothing of it is in the memory before somebody reads it, and the system can
    /// forget it again, as it is still in the file.
    pub fn inside() -> std::io::Result<Option<Bundle>> {
        // On Linux this also works if somebody has replaced the file.
        let mut file = File::open("/proc/self/exe")?;
        let Some((start, pool, head)) = place(&mut file)? else { return Ok(None) };
        let size = start as usize + pool + head;
        let all = unsafe { libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ, libc::MAP_PRIVATE, file.as_raw_fd(), 0) };
        if all == libc::MAP_FAILED { return Err(std::io::Error::last_os_error()) }
        let all: Data = &unsafe { std::slice::from_raw_parts(all as *const u8, size) }[start as usize..];
        let (pool, rest) = all.split_at(pool);
        let bundle = Bundle::get(&mut Reader { rest, pool });
        POOL.set(pool).unwrap();
        Ok(Some(bundle))
    }

    /// Itself, or one of its scripts if somebody asks for one. Without any scripts, `do` is a word like all others.
    fn asked(self, args: &mut Vec<String>) -> (String, Data) {
        if self.scripts.is_empty() || args.first().is_none_or(|a| a != "do") { return (self.name, self.whole) }
        let Some(name) = args.get(1) else {
            println!("{}", listed(&self.scripts.into_iter().map(|s| (s.name, s.about)).collect::<Vec<_>>()));
            std::process::exit(0)
        };
        // It does not start the program instead: that is not what somebody wanted.
        let Some(script) = self.scripts.iter().find(|s| s.name == *name) else {
            fail(unknown(name, &self.scripts.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), "This program"))
        };
        args.drain(..2);
        (self.name, script.whole)
    }

    pub fn run(self, mut args: Vec<String>) -> i32 {
        let (name, whole) = self.asked(&mut args);
        rt::system::ARGS.set(args).unwrap();
        let threads = match std::env::var("ECITON_THREADS").map(|t| t.parse()) {
            Err(_) => cores(),
            Ok(Ok(n @ 1..=1024)) => n,
            Ok(_) => fail("ECITON_THREADS has to be a number from 1 to 1024"),
        };
        let whole = Whole::get(&mut Reader { rest: whole, pool: POOL.get().unwrap() });
        start(name, whole.load().unwrap_or_else(|why| fail(why)), threads)
    }
}

static POOL: std::sync::OnceLock<Data> = std::sync::OnceLock::new();

/// Names, and what each is for.
pub fn listed(all: &[(String, String)]) -> String {
    let width = all.iter().map(|s| s.0.len()).max().unwrap_or(0);
    all.iter().map(|(name, about)| format!("  {name:width$}  {about}").trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

pub fn unknown(name: &str, names: &[&str], place: &str) -> String {
    let rest = if names.is_empty() { "no scripts".into() } else { names.join(", ") };
    format!("there is no script `{name}`. {place} has {rest}")
}

pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

pub fn start(name: String, program: Compiled, threads: usize) -> i32 {
    rt::otlp::NAME.set(name).unwrap();
    rt::metrics::start();
    let (code, problem) = rt::actors::run(program.main.unwrap(), false, threads);
    if !problem.is_empty() { rt::actors::say_why(&problem) }
    crate::profile::report();
    // What is left has a few seconds to go out.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    rt::traces::close(until);
    rt::log::close(until);
    rt::metrics::close(until);
    code
}

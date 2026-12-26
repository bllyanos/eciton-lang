//! `swarm build`: a program as a file of its own. It is this program again, with the sources of
//! the other one behind it, which it compiles when it starts, and the files it has in `assets`.

use crate::check::{Assets, Project};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// What the file ends with, after the length of what is behind the program.
const MARK: &[u8; 16] = b"swarm program 2\n";
const END: usize = 8 + MARK.len();

/// Where this program itself is. On Linux that also works if somebody has replaced the file.
fn own_file() -> std::io::Result<File> {
    if cfg!(target_os = "linux") { File::open("/proc/self/exe") } else { File::open(std::env::current_exe()?) }
}

/// The sources behind a program, if there are any.
fn behind(file: &mut File) -> std::io::Result<Option<Vec<u8>>> {
    let size = file.seek(SeekFrom::End(0))?;
    if size < END as u64 { return Ok(None) }
    let mut end = [0; END];
    file.seek(SeekFrom::End(-(END as i64)))?;
    file.read_exact(&mut end)?;
    // Those of an older swarm start with the same words, and can be written over.
    if end[8..22] != MARK[..14] { return Ok(None) }
    let length = u64::from_le_bytes(end[..8].try_into().unwrap());
    let Some(start) = (size - END as u64).checked_sub(length) else { return Ok(None) };
    file.seek(SeekFrom::Start(start))?;
    let mut data = vec![0; length as usize];
    file.read_exact(&mut data)?;
    Ok(Some(data))
}

/// The program that is in this file, if it was made by `swarm build`.
pub fn inside() -> Option<Project> {
    let mut rest: &'static [u8] = behind(&mut own_file().ok()?).ok()??.leak();
    let mut next = || {
        let (length, after) = rest.split_at_checked(8)?;
        let (data, after) = after.split_at_checked(u64::from_le_bytes(length.try_into().ok()?) as usize)?;
        rest = after;
        Some(data)
    };
    let text = |data: &[u8]| String::from_utf8(data.into()).ok();
    let (name, main) = (text(next()?)?, text(next()?)?);
    let (mut open, mut assets) = (std::collections::HashMap::new(), Assets::new());
    // Two lists, with nothing between them.
    while let Some(file) = next().filter(|f| !f.is_empty()) { open.insert(text(file)?, text(next()?)?); }
    while let Some(file) = next() { assets.insert(text(file)?, next()?); }
    // Nothing can be in this folder, so no file from outside gets into the program.
    Some(Project { root: "/dev/null/swarm".into(), name, main: Some(main), open, assets: Some(assets), ..Project::default() })
}

/// Writes a program into a file that needs nothing else to run.
pub fn write(project: &Project, files: &[(&str, &str)], assets: &Assets, to: &Path) -> Result<u64, String> {
    if let Ok(mut old) = File::open(to) {
        let is_ours = to.is_file() && behind(&mut old).is_ok_and(|b| b.is_some());
        if !is_ours { return Err(format!("{} is there already, and not from `swarm build`. Give another name: swarm build <program> <file>", to.display())) }
    }
    let mut data = vec![];
    own_file().and_then(|mut f| f.read_to_end(&mut data)).map_err(|e| format!("cannot read swarm itself: {e}"))?;
    strip(&mut data);
    let start = data.len();
    let mut put = |part: &[u8]| { data.extend((part.len() as u64).to_le_bytes()); data.extend(part) };
    put(project.name.as_bytes());
    put(project.main.as_deref().unwrap_or("").as_bytes());
    for (file, code) in files { put(file.as_bytes()); put(code.as_bytes()) }
    put(b"");
    for (file, data) in assets { put(file.as_bytes()); put(data) }
    let length = (data.len() - start) as u64;
    data.extend(length.to_le_bytes());
    data.extend(MARK);
    // Under another name first, so nobody ever sees half a program, and one that runs goes on.
    let mut part = to.as_os_str().to_owned();
    part.push(format!(".part{}", std::process::id()));
    let done = (|| {
        let mut options = File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
        options.open(&part)?.write_all(&data)?;
        std::fs::rename(&part, to)
    })();
    if let Err(e) = done {
        let _ = std::fs::remove_file(&part);
        return Err(format!("cannot write {}: {e}", to.display()));
    }
    Ok(data.len() as u64)
}

/// Leaves out what only a debugger reads. In an ELF file that stands behind everything that
/// gets loaded, so the file can end there. Other kinds of files stay as they are.
fn strip(data: &mut Vec<u8>) {
    if !data.starts_with(b"\x7fELF\x02\x01") || data.len() < 64 { return }
    let word = |at: usize| Some(u64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?) as usize);
    let half = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]) as usize;
    let (table, size, count) = (word(32), half(54), half(56));
    let end = (0..count).try_fold(64, |end, i| {
        let at = table?.checked_add(i * size)?;
        Some(end.max(at + size).max(word(at + 8)?.checked_add(word(at + 32)?)?))
    });
    let Some(end) = end.filter(|end| *end <= data.len()) else { return };
    data.truncate(end);
    data[40..48].fill(0); // there is no table of sections any more
    data[60..64].fill(0);
}

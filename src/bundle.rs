//! `terium build`: a program as a file of its own. It is this program again, with the sources of
//! the other one behind it, which it compiles when it starts, and the files it has in `assets`.

use crate::check::{Assets, Project};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// What the file ends with, after the length of what is behind the program.
const MARK: &[u8; 16] = b"terium bundle 3\n";
const END: usize = 8 + MARK.len();

/// Stands in every Tetramorium, so another one can tell whether it understands what is put behind it.
const TAKES: &str = concat!("terium ", env!("CARGO_PKG_VERSION"), " takes programs 3");
/// The systems there can be a Tetramorium for, and their numbers in an ELF file.
const SYSTEMS: &[(&str, u8)] = &[("x86_64-linux", 62), ("aarch64-linux", 183)];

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
    // Those of an older Tetramorium start with the same words, and can be written over.
    if end[8..22] != MARK[..14] { return Ok(None) }
    let length = u64::from_le_bytes(end[..8].try_into().unwrap());
    let Some(start) = (size - END as u64).checked_sub(length) else { return Ok(None) };
    file.seek(SeekFrom::Start(start))?;
    let mut data = vec![0; length as usize];
    file.read_exact(&mut data)?;
    Ok(Some(data))
}

/// The program that is in this file, if it was made by `terium build`, and the files of its scripts.
pub fn inside() -> Option<(Project, Vec<String>)> {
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
    // Three lists, with nothing between them.
    let mut scripts = vec![];
    while let Some(file) = next().filter(|f| !f.is_empty()) { scripts.push(text(file)?); }
    while let Some(file) = next().filter(|f| !f.is_empty()) { open.insert(text(file)?, text(next()?)?); }
    while let Some(file) = next() { assets.insert(text(file)?, next()?); }
    // Nothing can be in this folder, so no file from outside gets into the program.
    Some((Project { root: "/dev/null/terium".into(), name, main: Some(main), open, assets: Some(assets), ..Project::default() }, scripts))
}

/// The Tetramorium that a program for this system starts with. For its own system that is this one, unless
/// there is another, which can be made for older computers.
pub fn terium_for(system: Option<&str>) -> Result<Vec<u8>, String> {
    let own = || {
        let mut data = vec![];
        own_file().and_then(|mut f| f.read_to_end(&mut data)).map_err(|e| format!("cannot read Tetramorium itself: {e}"))?;
        Ok(data)
    };
    let Some(system) = system else { return own() };
    let Some((_, machine)) = SYSTEMS.iter().find(|s| s.0 == system) else {
        return Err(format!("Tetramorium cannot build for `{system}`, only for {}", SYSTEMS.iter().map(|s| s.0).collect::<Vec<_>>().join(" and ")));
    };
    let version = crate::release::own();
    let file = crate::release::shelf().ok_or("there is no folder for other versions of Tetramorium: set HOME or XDG_DATA_HOME")?.join(format!("{version}/terium-{system}"));
    let data = match std::fs::read(&file) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && system == format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS) => return own(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(format!("a program for {system} needs the Tetramorium {version} of that system, and there is none at {}. In the sources of Tetramorium, `ci/dist.py --install {system}` makes it", file.display())),
        Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
    };
    if !data.starts_with(b"\x7fELF\x02\x01") || data.get(18..20) != Some(&[*machine, 0]) { return Err(format!("{} is no program for {system}", file.display())) }
    // Seen through, the compiler would take it apart, and it would stand nowhere.
    let takes = std::hint::black_box(TAKES).as_bytes();
    if !data.windows(takes.len()).any(|w| w == takes) || data.ends_with(MARK) { return Err(format!("{} is not Tetramorium {version}. `ci/dist.py --install {system}` in its sources makes the right one", file.display())) }
    Ok(data)
}

/// Writes a program into a file that needs nothing else to run. It begins with this Tetramorium.
pub fn write(project: &Project, scripts: &[String], files: &[(&str, &str)], assets: &Assets, mut data: Vec<u8>, to: &Path) -> Result<u64, String> {
    if let Ok(mut old) = File::open(to) {
        let is_ours = to.is_file() && behind(&mut old).is_ok_and(|b| b.is_some());
        if !is_ours { return Err(format!("{} is there already, and not from `terium build`. Give another name: terium build <program> <file>", to.display())) }
    }
    strip(&mut data);
    let start = data.len();
    let mut put = |part: &[u8]| { data.extend((part.len() as u64).to_le_bytes()); data.extend(part) };
    put(project.name.as_bytes());
    put(project.main.as_deref().unwrap_or("").as_bytes());
    for file in scripts { put(file.as_bytes()) }
    put(b"");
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

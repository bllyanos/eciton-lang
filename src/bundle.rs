//! `eciton build`: a program as a file of its own. It is a small runtime with the machine code of the program behind it.
//!
//! The runtime is in `eciton` itself: `ci/dist.py` puts it behind the released one. In development it lies beside it.

use crate::program::{MARK, TAKES};
use crate::rt::gzip;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// What an Eciton ends with that has its two runtimes behind it: the whole one and the small one, both packed with
/// gzip, and then their lengths.
const HAS: &[u8; 16] = b"eciton runtime 1";

/// The systems there can be a runtime for, and their numbers in an ELF file.
const SYSTEMS: &[(&str, u8)] = &[("x86_64-linux", 62), ("aarch64-linux", 183)];

pub fn own_system() -> String { format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS) }

/// One of the runtimes behind an Eciton.
fn packed_in(data: &[u8], is_small: bool) -> Option<&[u8]> {
    let (rest, small) = data.strip_suffix(HAS)?.split_last_chunk::<8>()?;
    let (rest, whole) = rest.split_last_chunk::<8>()?;
    let (rest, small) = rest.split_at_checked(rest.len().checked_sub(u64::from_le_bytes(*small) as usize)?)?;
    if is_small { return Some(small) }
    rest.get(rest.len().checked_sub(u64::from_le_bytes(*whole) as usize)?..)
}

fn own_runtime(is_small: bool) -> Result<Vec<u8>, String> {
    // On Linux this also works if somebody has replaced the file.
    let data = std::fs::read("/proc/self/exe").map_err(|e| format!("cannot read Eciton itself: {e}"))?;
    if let Some(packed) = packed_in(&data, is_small) { return unpacked(packed) }
    let beside = std::env::current_exe().map_err(|e| format!("cannot tell where Eciton is: {e}"))?;
    if is_small && let Ok(data) = std::fs::read(beside.with_file_name("eciton-rt-small")) { return Ok(data) }
    let place = beside.with_file_name("eciton-rt");
    std::fs::read(&place).map_err(|e| format!("this Eciton has no runtime for programs inside, and {} cannot be read: {e}. `cargo build --release` makes both", place.display()))
}

fn unpacked(data: &[u8]) -> Result<Vec<u8>, String> {
    gzip::unpack(data, 1 << 30).map_err(|why| format!("the runtime in Eciton is damaged: {why}"))
}

/// The runtime that a program for this system starts with. The small one has no SQLite and no TLS.
pub fn runtime_for(system: Option<&str>, is_small: bool) -> Result<Vec<u8>, String> {
    let version = crate::release::own();
    let (is_asked, system) = (system.is_some(), system.map_or_else(own_system, str::to_string));
    let Some((_, machine)) = SYSTEMS.iter().find(|s| s.0 == system) else {
        return Err(format!("Eciton cannot build for `{system}`, only for {}", SYSTEMS.iter().map(|s| s.0).collect::<Vec<_>>().join(" and ")));
    };
    let shelf = crate::release::shelf().map(|s| s.join(format!("{version}/eciton-{system}")));
    // Another one for the same system can be made for older computers.
    let is_own = system == own_system() && !(is_asked && shelf.as_ref().is_some_and(|s| s.is_file()));
    let (data, place) = if is_own { (own_runtime(is_small)?, "the runtime beside it".to_string()) } else {
        let file = shelf.ok_or("there is no folder for other versions of Eciton: set HOME or XDG_DATA_HOME")?;
        let data = match std::fs::read(&file) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(format!("a program for {system} needs the Eciton {version} of that system, and there is none at {}. In the sources of Eciton, `ci/dist.py --install {system}` makes it", file.display())),
            Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
        };
        let packed = packed_in(&data, is_small).ok_or_else(|| format!("{} has no runtime for programs in it. `ci/dist.py --install {system}` in the sources of Eciton makes the right one", file.display()))?;
        (unpacked(packed)?, file.display().to_string())
    };
    if !data.starts_with(b"\x7fELF\x02\x01") || data.get(18..20) != Some(&[*machine, 0]) { return Err(format!("{place} is no program for {system}")) }
    if !data.windows(TAKES.len()).any(|w| w == TAKES.as_bytes()) { return Err(format!("{place} is not of Eciton {version}")) }
    Ok(data)
}

/// Whether a file is from `eciton build`, also from an older one.
fn is_built(file: &mut File) -> std::io::Result<bool> {
    let mut end = [0; MARK.len()];
    if file.seek(SeekFrom::End(0))? < end.len() as u64 { return Ok(false) }
    file.seek(SeekFrom::End(-(end.len() as i64)))?;
    file.read_exact(&mut end)?;
    Ok(end[..14] == MARK[..14])
}

/// Writes a program into a file that needs nothing else to run.
pub fn write(mut data: Vec<u8>, program: &[u8], to: &Path) -> Result<u64, String> {
    if let Ok(mut old) = File::open(to) {
        let is_ours = to.is_file() && is_built(&mut old).unwrap_or(false);
        if !is_ours { return Err(format!("{} is there already, and not from `eciton build`. Give another name: eciton build <program> <file>", to.display())) }
    }
    strip(&mut data);
    data.extend(program);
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

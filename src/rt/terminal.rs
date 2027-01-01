//! The terminal of this program: every key at once, and how it was before when somebody is done, however that ends.

use crate::rt::net;
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

type Failing<T> = Result<T, String>;

/// How it was before. Only written while nobody has the terminal, and read once by whoever gives it back.
static mut BEFORE: std::mem::MaybeUninit<libc::termios> = std::mem::MaybeUninit::uninit();
/// Somebody has it.
static IS_TAKEN: AtomicBool = AtomicBool::new(false);
/// It is not as it was before.
static IS_CHANGED: AtomicBool = AtomicBool::new(false);
/// What it was told to do has to be taken back too.
static HAS_SCREEN: AtomicBool = AtomicBool::new(false);
/// The program has a screen of its own, and what was there before comes back after it.
static IS_ALONE: AtomicBool = AtomicBool::new(false);
/// It says when a key goes up.
static HAS_RELEASES: AtomicBool = AtomicBool::new(false);
/// Rings when the window gets another size.
static BELL: AtomicI32 = AtomicI32::new(-1);

/// Colours, the mouse, what is pasted, the cursor, and the screen for programs.
const BACK: &[u8] = b"\x1b[0m\x1b[?1006l\x1b[?1003l\x1b[?1000l\x1b[?2004l\x1b[?25h";
/// Takes only back what this program asked for, as a shell may have asked for the same.
const KEYS: &[u8] = b"\x1b[<u";
const LEAVE: &[u8] = b"\x1b[?1049l";

pub fn is_there() -> bool { unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 } }

/// Rows and columns.
pub fn size() -> Option<(i64, i64)> {
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    let is_known = unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut size) } == 0 && size.ws_row > 0 && size.ws_col > 0;
    is_known.then_some((size.ws_row as i64, size.ws_col as i64))
}

fn failed() -> String { net::reason(&std::io::Error::last_os_error()) }

/// Whoever has the terminal. It goes back with this.
pub struct Hold(());

impl Drop for Hold {
    fn drop(&mut self) {
        // The number of the bell may soon belong to something else.
        BELL.store(-1, Ordering::SeqCst);
        give_back();
        IS_TAKEN.store(false, Ordering::SeqCst);
    }
}

/// Gives it back, if anybody has it. A signal can come at any time, so this only does what is allowed then.
pub fn give_back() {
    if !IS_CHANGED.swap(false, Ordering::SeqCst) { return }
    unsafe {
        if HAS_SCREEN.swap(false, Ordering::SeqCst) {
            if HAS_RELEASES.swap(false, Ordering::SeqCst) { libc::write(1, KEYS.as_ptr().cast(), KEYS.len()); }
            libc::write(1, BACK.as_ptr().cast(), BACK.len());
            if IS_ALONE.swap(false, Ordering::SeqCst) { libc::write(1, LEAVE.as_ptr().cast(), LEAVE.len()); }
        }
        #[allow(static_mut_refs)]
        libc::tcsetattr(0, libc::TCSAFLUSH, BEFORE.as_ptr());
    }
}

fn change(how: impl FnOnce(&mut libc::termios)) -> Failing<Hold> {
    extern "C" fn at_exit() { give_back() }
    static ONCE: std::sync::Once = std::sync::Once::new();
    if IS_TAKEN.swap(true, Ordering::SeqCst) { return Err("another actor has the terminal".into()) }
    let hold = Hold(());
    unsafe {
        let mut now: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(0, &mut now) != 0 { return Err(format!("the terminal does not answer: {}", failed())) }
        #[allow(static_mut_refs)]
        BEFORE.write(now);
        ONCE.call_once(|| { libc::atexit(at_exit); });
        how(&mut now);
        IS_CHANGED.store(true, Ordering::SeqCst);
        if libc::tcsetattr(0, libc::TCSAFLUSH, &now) != 0 { return Err(format!("the terminal does not answer: {}", failed())) }
    }
    Ok(hold)
}

/// Until the end of this, nobody sees what is typed. Lines still come as a whole, and Ctrl-C still ends the program. None if
/// nobody types, as the input comes from a file. Where the output goes does not matter.
pub fn hide() -> Failing<Option<Hold>> {
    if unsafe { libc::isatty(0) } != 1 { return Ok(None) }
    change(|t| {
        t.c_lflag &= !libc::ECHO;
        t.c_lflag |= libc::ECHONL;
    }).map(Some)
}

/// Every key comes at once, and nothing happens by itself. `mouse` is 0 for none, 1 for its buttons, and 2 for its moves
/// too. Gives what the keys come from, and what rings at another size.
pub fn take(has_screen: bool, mouse: i64, has_releases: bool) -> Failing<(Hold, RawFd, RawFd)> {
    if !is_there() { return Err("there is no terminal here".into()) }
    // The usual input belongs to other programs too, and those would not expect that nothing waits any more. So this one
    // is opened again.
    let open = |path: &std::ffi::CStr| unsafe { libc::open(path.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC | libc::O_NOCTTY) };
    let keys = match open(c"/proc/self/fd/0") { -1 => open(c"/dev/tty"), fd => fd };
    if keys < 0 { return Err(format!("the terminal cannot be read: {}", failed())) }
    let keys = unsafe { OwnedFd::from_raw_fd(keys) };
    let bell = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if bell < 0 { return Err(failed()) }
    let bell = unsafe { OwnedFd::from_raw_fd(bell) };
    let hold = change(|t| {
        t.c_iflag &= !(libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON);
        t.c_lflag &= !(libc::ECHO | libc::ICANON | libc::IEXTEN | libc::ISIG);
        (t.c_cc[libc::VMIN], t.c_cc[libc::VTIME]) = (1, 0);
    })?;
    BELL.store(bell.as_raw_fd(), Ordering::SeqCst);
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = resized as *const () as usize;
        action.sa_flags = libc::SA_RESTART;
        libc::sigaction(libc::SIGWINCH, &action, std::ptr::null_mut());
    }
    IS_ALONE.store(has_screen, Ordering::SeqCst);
    HAS_RELEASES.store(has_releases, Ordering::SeqCst);
    HAS_SCREEN.store(true, Ordering::SeqCst);
    let start = [if has_screen { "\x1b[?1049h\x1b[2J\x1b[H" } else { "" }, "\x1b[?2004h", match mouse {
        0 => "",
        1 => "\x1b[?1000h\x1b[?1006h",
        _ => "\x1b[?1000h\x1b[?1003h\x1b[?1006h",
    // The keyboard protocol of kitty: all keys with their text, and when they go up. Other terminals ignore it.
    }, if has_releases { "\x1b[>27u" } else { "" }].concat();
    unsafe { libc::write(1, start.as_ptr().cast(), start.len()) };
    Ok((hold, keys.into_raw_fd(), bell.into_raw_fd()))
}

extern "C" fn resized(_: libc::c_int) {
    unsafe {
        let errno = *libc::__errno_location();
        let one = 1u64;
        libc::write(BELL.load(Ordering::SeqCst), (&raw const one).cast(), 8);
        *libc::__errno_location() = errno;
    }
}

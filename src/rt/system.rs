//! What a program finds around it: its arguments, the environment, the clock and chance.

use std::sync::{LazyLock, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// What stands behind the program on the command line.
pub static ARGS: OnceLock<Vec<String>> = OnceLock::new();

pub fn env(name: &str) -> Option<String> {
    // Names like these make the standard library panic, and nobody has them.
    if name.is_empty() || name.contains(['=', '\0']) { return None }
    std::env::var_os(name).map(|v| v.to_string_lossy().into_owned())
}

/// All variables, without those that are no text.
pub fn environment() -> Vec<(String, String)> {
    std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect()
}

pub fn host_name() -> String {
    let mut name = [0u8; 256];
    // Always ends with a zero, as the last place is not given away.
    if unsafe { libc::gethostname(name.as_mut_ptr().cast(), 255) } != 0 { return "localhost".into() }
    std::ffi::CStr::from_bytes_until_nul(&name).map_or("localhost".into(), |n| n.to_string_lossy().into_owned())
}

/// How much memory the program may have: what the environment says, what its container allows, or all that there is.
pub fn memory() -> usize {
    if let Some(n) = env("ECITON_MEMORY").and_then(|n| n.parse().ok()).filter(|n| *n > 0) { return n }
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
    let all = read("/proc/meminfo").lines().find_map(|l| l.strip_prefix("MemTotal:")?.trim().strip_suffix(" kB")?.parse::<usize>().ok()).map_or(usize::MAX, |kb| kb * 1024);
    // A group can allow less than the one around it, or more, which means nothing.
    let own = read("/proc/self/cgroup").lines().find_map(|l| l.strip_prefix("0::").map(String::from)).unwrap_or_default();
    std::path::Path::new(&own).ancestors().filter_map(|p| read(&format!("/sys/fs/cgroup{}/memory.max", p.display())).trim().parse().ok()).fold(all, usize::min)
}

// ---- the clock

/// Milliseconds since 1970. Clocks can be wrong, even that much.
pub fn now() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(e) => -(e.duration().as_millis() as i64),
    }
}

/// Milliseconds since somebody asked first. It never goes back.
pub fn ticks() -> i64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_millis() as i64
}

const DAY: i64 = 86_400_000;

/// The day after 1970-01-01, in the calendar of today for all times. After Howard Hinnant.
pub fn days_of(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// Year, month and day.
fn date_of(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let y = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * y + y / 4 - y / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (y + era * 400 + (month <= 2) as i64, month, of_year - (153 * m + 2) / 5 + 1)
}

/// Year, month, day, hour, minute, second and millisecond, in UTC.
pub fn parts(ms: i64) -> [i64; 7] {
    let (year, month, day) = date_of(ms.div_euclid(DAY));
    let t = ms.rem_euclid(DAY);
    [year, month, day, t / 3_600_000, t / 60_000 % 60, t / 1000 % 60, t % 1000]
}

/// 1 is Monday.
pub fn weekday(ms: i64) -> i64 {
    (ms.div_euclid(DAY) + 3).rem_euclid(7) + 1
}

/// The other way. Whatever is too much goes on: the 13th month is January, and the 32nd day
/// of it the first of February. Gives nothing if that is further away than an Int goes.
pub fn moment(p: [i64; 7]) -> Option<i64> {
    let months = (p[0] as i128) * 12 + p[1] as i128 - 1;
    let year = i64::try_from(months.div_euclid(12)).ok().filter(|y| y.abs() < 400_000_000)?;
    let days = days_of(year, months.rem_euclid(12) as i64 + 1, 1) as i128 + p[2] as i128 - 1;
    let ms = days * DAY as i128 + p[3] as i128 * 3_600_000 + p[4] as i128 * 60_000 + p[5] as i128 * 1000 + p[6] as i128;
    i64::try_from(ms).ok()
}

/// `2026-12-24T07:27:35.599Z`. Years with more than four digits have a sign, as in JavaScript.
pub fn to_iso(ms: i64) -> String {
    let [year, month, day, h, m, s, ms] = parts(ms);
    let year = if (0..10_000).contains(&year) { format!("{year:04}") } else { format!("{}{:06}", if year < 0 { '-' } else { '+' }, year.abs()) };
    format!("{year}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{ms:03}Z")
}

/// The same by clocks that are so many seconds ahead: `2026-12-24T14:27:35.599+07:00`.
pub fn to_iso_ahead(ms: i64, ahead: i64) -> String {
    // Long ago some places had odd seconds, which cannot be written.
    let minutes = (ahead + 30).div_euclid(60);
    let shown = to_iso(ms.saturating_add(minutes * 60_000));
    format!("{}{}{:02}:{:02}", &shown[..shown.len() - 1], if minutes < 0 { '-' } else { '+' }, minutes.abs() / 60, minutes.abs() % 60)
}

/// Takes so many digits from the start.
fn digits(s: &mut &str, n: usize) -> Option<i64> {
    let (a, b) = s.split_at_checked(n)?;
    if !a.bytes().all(|c| c.is_ascii_digit()) { return None }
    *s = b;
    a.parse().ok()
}

fn eat(s: &mut &str, sign: &[char]) -> bool {
    let Some(rest) = s.strip_prefix(sign) else { return false };
    *s = rest;
    true
}

/// A day, or a day and a time, with or without a zone. Without one it is UTC.
pub fn parse_iso(text: &str) -> Option<i64> {
    let s = &mut &*text;
    let is_before = s.starts_with('-');
    let year = if eat(s, &['+', '-']) { digits(s, 6)? } else { digits(s, 4)? };
    if !eat(s, &['-']) { return None }
    let month = digits(s, 2)?;
    if !eat(s, &['-']) { return None }
    let day = digits(s, 2)?;
    let mut p = [if is_before { -year } else { year }, month, day, 0, 0, 0, 0];
    let mut zone = 0;
    if eat(s, &['T', 't', ' ']) {
        p[3] = digits(s, 2)?;
        if !eat(s, &[':']) { return None }
        p[4] = digits(s, 2)?;
        if eat(s, &[':']) {
            p[5] = digits(s, 2)?;
            if eat(s, &['.', ',']) {
                let len = s.bytes().take_while(u8::is_ascii_digit).count();
                if len == 0 { return None }
                p[6] = format!("{:0<3.3}", &s[..len]).parse().ok()?;
                *s = &s[len..];
            }
        }
        if !eat(s, &['Z', 'z']) && !s.is_empty() {
            let sign = if s.starts_with('-') { -1 } else { 1 };
            if !eat(s, &['+', '-']) { return None }
            let hours = digits(s, 2)?;
            eat(s, &[':']);
            let minutes = if s.is_empty() { 0 } else { digits(s, 2)? };
            if hours > 23 || minutes > 59 { return None }
            zone = sign * (hours * 60 + minutes) * 60_000;
        }
    }
    if !s.is_empty() || !(1..=12).contains(&month) || p[3] > 23 || p[4] > 59 || p[5] > 59 { return None }
    let ms = moment(p)?;
    // There is no 30th of February.
    if parts(ms)[..3] != p[..3] { return None }
    Some(ms - zone)
}

// ---- chance

/// Bytes nobody can guess, from the system.
pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n];
    for part in out.chunks_mut(256) {
        // So few at once always come as a whole.
        while unsafe { libc::getentropy(part.as_mut_ptr().cast(), part.len()) } != 0 { std::thread::yield_now() }
    }
    out
}

/// 64 bits, a few hundred of them fetched at once.
fn bits() -> u64 {
    thread_local! { static STOCK: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(vec![]) } }
    STOCK.with_borrow_mut(|stock| {
        if stock.len() < 8 { *stock = random_bytes(2048) }
        let rest = stock.len() - 8;
        let word = u64::from_ne_bytes(stock[rest..].try_into().unwrap());
        stock.truncate(rest);
        word
    })
}

/// Any whole number of these, each as likely as the others.
pub fn random_int(from: i64, to: i64) -> i64 {
    let many = to.wrapping_sub(from) as u64;
    if many == u64::MAX { return bits() as i64 }
    let many = many + 1;
    // What is left over at the end would make the first ones more likely.
    let fair = u64::MAX - (u64::MAX % many + 1) % many;
    loop {
        let x = bits();
        if x <= fair { return from.wrapping_add((x % many) as i64) }
    }
}

/// From 0 up to 1, but never 1.
pub fn random_float() -> f64 {
    (bits() >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_calendar() {
        for (ms, text) in [
            (0, "1970-01-01T00:00:00.000Z"), (-1, "1969-12-31T23:59:59.999Z"), (951_782_400_000, "2000-02-29T00:00:00.000Z"),
            (1_798_097_255_599, "2026-12-24T07:27:35.599Z"), (-62_135_596_800_000, "0001-01-01T00:00:00.000Z"),
            (253_402_300_800_000, "+010000-01-01T00:00:00.000Z"), (-62_198_755_200_000, "-000001-01-01T00:00:00.000Z"),
        ] {
            assert_eq!(to_iso(ms), text);
            assert_eq!(parse_iso(text), Some(ms), "{text}");
        }
        // Every day for some 2,700 years comes back, and is one after the last.
        let mut last = (0, 0, 0);
        for day in -500_000..500_000 {
            let d = date_of(day);
            assert_eq!(days_of(d.0, d.1, d.2), day);
            assert!(d > last || day == -500_000);
            last = d;
        }
        assert_eq!(moment(parts(i64::MAX)), Some(i64::MAX));
        assert_eq!(moment(parts(i64::MIN)), Some(i64::MIN));
        assert_eq!(moment([i64::MAX, 1, 1, 0, 0, 0, 0]), None);
        assert_eq!(to_iso(moment([2026, 14, 31, 25, 0, 0, 0]).unwrap()), "2027-03-04T01:00:00.000Z");
    }

    #[test]
    fn reads_times() {
        for (text, want) in [
            ("2026-12-24", "2026-12-24T00:00:00.000Z"), ("2026-12-24 07:27", "2026-12-24T07:27:00.000Z"), ("2026-12-24T07:27:35,5", "2026-12-24T07:27:35.500Z"),
            ("2026-12-24T07:27:35.599987Z", "2026-12-24T07:27:35.599Z"), ("2026-12-24T07:27+07:00", "2026-12-24T00:27:00.000Z"), ("2026-12-24T07:27:00-0130", "2026-12-24T08:57:00.000Z"),
        ] { assert_eq!(parse_iso(text).map(to_iso).as_deref(), Some(want), "{text}") }
        for text in ["", "2026", "2026-13-01", "2026-02-29", "2026-2-1", "2026-12-24T", "2026-12-24T24:00", "2026-12-24T07:27:35.", "2026-12-24Z", "2026-12-24T07:27x", "2026-12-24T07:27+", "2026-12-24T07:27+07:000", "é026-12-24", "2026-12-2é"] {
            assert_eq!(parse_iso(text), None, "{text}");
        }
    }

    #[test]
    fn is_fair() {
        let mut seen = [0; 6];
        for _ in 0..60_000 { seen[random_int(1, 6) as usize - 1] += 1 }
        assert!(seen.iter().all(|n| (9_400..10_600).contains(n)), "{seen:?}");
        assert_eq!(random_int(5, 5), 5);
        for _ in 0..1000 {
            random_int(i64::MIN, i64::MAX);
            assert!(random_int(i64::MIN, 0) <= 0);
            assert!((0.0..1.0).contains(&random_float()));
        }
        assert_eq!(random_bytes(1000).len(), 1000);
    }
}

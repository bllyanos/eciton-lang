//! Time zones, from the files that the system has about them (RFC 9636). They say when the
//! clocks of a place changed and how they will, for all times.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

/// How a place has its clocks: so many seconds ahead of UTC.
#[derive(Debug, Default)]
pub struct Zone {
    changes: Vec<(i64, i64)>, // from when on, and how far ahead then
    first: i64,               // before all of them
    rule: Option<Rule>,       // after all of them
}

/// What happens every year from then on.
#[derive(Debug)]
struct Rule {
    usual: i64,
    summer: Option<(i64, Day, Day)>, // from one day to another
}

/// A day in every year, and seconds after its midnight.
#[derive(Debug)]
enum Day {
    /// The so-manieth weekday of a month, where 5 is the last one, and 0 is Sunday.
    Week(i64, i64, i64, i64),
    /// From 1, where the 29th of February has no number.
    Counted(i64, i64),
    /// From 0, with that day.
    All(i64, i64),
}

const DAY: i64 = 86_400;

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && year % 100 != 0 || year % 400 == 0
}

/// The start of a day in seconds since 1970. Days go on after the end of a month.
fn start_of(year: i64, month: i64, day: i64) -> i64 {
    crate::rt::system::days_of(year, month, day) * DAY
}

impl Day {
    /// When this is, by the clocks of the place.
    fn of(&self, year: i64) -> i64 {
        match *self {
            Day::Week(month, week, weekday, time) => {
                let first = start_of(year, month, 1);
                let start = (first / DAY + 4).rem_euclid(7); // 1970 began on a Thursday
                let mut day = 1 + (weekday - start).rem_euclid(7) + (week - 1) * 7;
                let next = if month == 12 { start_of(year + 1, 1, 1) } else { start_of(year, month + 1, 1) };
                while first + (day - 1) * DAY >= next { day -= 7 }
                first + (day - 1) * DAY + time
            }
            Day::Counted(n, time) => start_of(year, 1, 1) + (n - 1 + (is_leap(year) && n >= 60) as i64) * DAY + time,
            Day::All(n, time) => start_of(year, 1, 1) + n * DAY + time,
        }
    }
}

impl Rule {
    fn ahead(&self, at: i64) -> i64 {
        let Some((summer, from, to)) = &self.summer else { return self.usual };
        let year = crate::rt::system::parts((at + self.usual) * 1000)[0];
        let (from, to) = (from.of(year) - self.usual, to.of(year) - summer);
        // In the south, summer goes over the end of the year.
        let is_summer = if from < to { (from..to).contains(&at) } else { !(to..from).contains(&at) };
        if is_summer { *summer } else { self.usual }
    }

    /// Something like `CET-1CEST,M3.5.0,M10.5.0/3`, where what is ahead has a minus.
    fn read(s: &str) -> Option<Rule> {
        let mut rest = s;
        name(&mut rest)?;
        let usual = -clock(&mut rest)?;
        if rest.is_empty() { return Some(Rule { usual, summer: None }) }
        name(&mut rest)?;
        let summer = if rest.starts_with(',') { usual + 3600 } else { -clock(&mut rest)? };
        let mut days = rest.strip_prefix(',')?.split(',').map(day);
        let (from, to) = (days.next()??, days.next()??);
        days.next().is_none().then_some(Rule { usual, summer: Some((summer, from, to)) })
    }
}

fn name(s: &mut &str) -> Option<()> {
    let end = if s.starts_with('<') { s.find('>')? + 1 } else { s.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(s.len()) };
    *s = &s[end..];
    (end >= 3).then_some(())
}

fn number(s: &mut &str) -> Option<i64> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let n = s[..end].parse().ok()?;
    *s = &s[end..];
    Some(n)
}

/// `-3:30:15` in seconds.
fn clock(s: &mut &str) -> Option<i64> {
    let sign = if let Some(r) = s.strip_prefix('-') { *s = r; -1 } else { *s = s.strip_prefix('+').unwrap_or(s); 1 };
    let mut all = number(s)? * 3600;
    for unit in [60, 1] {
        let Some(r) = s.strip_prefix(':') else { break };
        *s = r;
        all += number(s)? * unit;
    }
    Some(sign * all)
}

fn day(s: &str) -> Option<Day> {
    let (day, time) = s.split_once('/').unwrap_or((s, "2"));
    let mut time = time;
    let at = clock(&mut time).filter(|_| time.is_empty())?;
    if let Some(d) = day.strip_prefix('M') {
        let all: Vec<i64> = d.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let [month @ 1..=12, week @ 1..=5, weekday @ 0..=6] = all[..] else { return None };
        return Some(Day::Week(month, week, weekday, at));
    }
    match day.strip_prefix('J') {
        Some(n) => n.parse().ok().map(|n| Day::Counted(n, at)),
        None => day.parse().ok().map(|n| Day::All(n, at)),
    }
}

impl Zone {
    fn read(data: &[u8]) -> Option<Zone> {
        // First comes everything for old programs, with numbers that end in 2038, and then all of it again.
        let head = |at: usize| -> Option<(u8, [usize; 6])> {
            let h = data.get(at..at + 44)?;
            let n = |i: usize| u32::from_be_bytes(h[20 + i * 4..][..4].try_into().unwrap()) as usize;
            h.starts_with(b"TZif").then(|| (h[4], [n(0), n(1), n(2), n(3), n(4), n(5)]))
        };
        let (version, n) = head(0)?;
        let size = |[is_ut, is_std, leaps, times, types, chars]: [usize; 6], word: usize| times * (word + 1) + types * 6 + chars + leaps * (word + 4) + is_std + is_ut;
        let (at, word, n) = if version == 0 { (44, 4, n) } else { let at = 44 + size(n, 4); (at + 44, 8, head(at)?.1) };
        let body = data.get(at..at + size(n, word))?;
        let [_, _, _, times, types, _] = n;
        let ahead = |i: usize| (i < types).then(|| i32::from_be_bytes(body[times * (word + 1) + i * 6..][..4].try_into().unwrap()) as i64);
        let changes = (0..times).map(|i| {
            let b = &body[i * word..][..word];
            let time = if word == 4 { i32::from_be_bytes(b.try_into().unwrap()) as i64 } else { i64::from_be_bytes(b.try_into().unwrap()) };
            Some((time, ahead(body[times * word + i] as usize)?))
        }).collect::<Option<Vec<_>>>()?;
        let foot = std::str::from_utf8(data.get(at + size(n, word)..)?).ok()?.trim_matches('\n');
        Some(Zone { changes, first: ahead(0)?, rule: if foot.is_empty() { None } else { Some(Rule::read(foot)?) } })
    }

    /// How many seconds the clocks are ahead of UTC at a moment, in seconds since 1970.
    pub fn ahead(&self, at: i64) -> i64 {
        match self.changes.partition_point(|c| c.0 <= at) {
            n if n == self.changes.len() => match &self.rule {
                Some(rule) => rule.ahead(at),
                None => self.changes.last().map_or(self.first, |c| c.1),
            },
            0 => self.first,
            n => self.changes[n - 1].1,
        }
    }

    /// The moment when the clocks show this. If they show it twice, the first time counts, and if
    /// they never do because they were set forward, it is as much later as that.
    pub fn moment(&self, shown: i64) -> i64 {
        let (before, after) = (self.ahead(shown - DAY), self.ahead(shown + DAY));
        for ahead in [before, after] {
            if self.ahead(shown - ahead) == ahead { return shown - ahead }
        }
        shown - before
    }
}

/// The zone with a name like `Asia/Jakarta`.
pub fn find(name: &str) -> Result<Arc<Zone>, String> {
    static KEPT: LazyLock<Mutex<HashMap<String, Arc<Zone>>>> = LazyLock::new(Mutex::default);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(z) = kept.get(name) { return Ok(z.clone()) }
    let own = std::env::var("TZDIR").ok();
    let folders: Vec<&str> = own.as_deref().into_iter().chain(["/usr/share/zoneinfo", "/usr/lib/zoneinfo", "/usr/share/lib/zoneinfo"]).collect();
    // It becomes the name of a file, and may come from anywhere.
    let is_name = !name.is_empty() && name.split('/').all(|p| p.starts_with(|c: char| c.is_ascii_alphanumeric()) && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"_+-".contains(&b)));
    let zone = if name == "UTC" {
        Zone::default()
    } else {
        let data = folders.iter().filter(|_| is_name).find_map(|f| std::fs::read(format!("{f}/{name}")).ok());
        let Some(data) = data else {
            if !folders.iter().any(|f| std::path::Path::new(f).is_dir()) { return Err("this system knows no time zones: the package `tzdata` has them".into()) }
            return Err(format!("there is no time zone `{}`. They are called like `Asia/Jakarta`", name.escape_debug()));
        };
        Zone::read(&data).ok_or(format!("the file about the time zone `{name}` makes no sense"))?
    };
    let zone = Arc::new(zone);
    kept.insert(name.into(), zone.clone());
    Ok(zone)
}

/// The one that this computer is set to.
pub fn local() -> String {
    let own = std::env::var("TZ").ok().map(|t| t.trim_start_matches(':').to_string());
    let link = || std::fs::read_link("/etc/localtime").ok()?.to_str()?.split_once("zoneinfo/").map(|p| p.1.to_string());
    own.or_else(link).filter(|name| find(name).is_ok()).unwrap_or("UTC".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_rules() {
        let berlin = Rule::read("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        // 2030-03-31 and 2030-10-27, both at 01:00 UTC.
        for (at, ahead) in [(1_901_149_199, 3600), (1_901_149_200, 7200), (1_919_293_199, 7200), (1_919_293_200, 3600)] { assert_eq!(berlin.ahead(at), ahead, "{at}") }
        let sydney = Rule::read("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!((sydney.ahead(1_893_456_000), sydney.ahead(1_909_000_000)), (39_600, 36_000)); // January and June
        assert_eq!(Rule::read("<+0330>-3:30").unwrap().ahead(0), 12_600);
        assert_eq!(Day::Counted(60, 0).of(2024), Day::All(60, 0).of(2024));
        for wrong in ["", "A", "CET", "CET-1CEST", "CET-1CEST,M3.5.0", "CET-1CEST,M13.5.0,M1.1.1", "CET-1CEST,M3.5.0,M10.5.0,M1.1.1"] { assert!(Rule::read(wrong).is_none(), "{wrong}") }
    }

    #[test]
    fn knows_clocks_that_jump() {
        let zone = Zone { changes: vec![(1000 * DAY, 7200), (1100 * DAY, 3600)], first: 3600, rule: None };
        assert_eq!((zone.ahead(0), zone.ahead(1000 * DAY - 1), zone.ahead(1000 * DAY), zone.ahead(2000 * DAY)), (3600, 3600, 7200, 3600));
        // At 01:00 the clocks went to 02:00, so 01:30 was never there.
        assert_eq!(zone.moment(1000 * DAY + 5400), 1000 * DAY + 1800);
        // At 02:00 they went back to 01:00, so 01:30 was there twice.
        assert_eq!(zone.moment(1100 * DAY + 5400), 1100 * DAY - 1800);
        assert_eq!(zone.moment(1100 * DAY + 9000), 1100 * DAY + 5400);
    }

    #[test]
    fn reads_no_other_files() {
        assert_eq!(find("UTC").unwrap().ahead(5), 0);
        for name in ["", "../../../etc/passwd", "/etc/passwd", "Asia/..", "Nowhere/Land", "Asia", "a\0"] { assert!(find(name).is_err(), "{name}") }
        assert!(Zone::read(b"TZif").is_none() && Zone::read(&[0; 100]).is_none());
    }
}

//! Databases of SQLite. Each one has a connection that writes and a few that only read, and
//! every connection has a thread of its own. So actors wait for them as for a file, readers do
//! not wait for whoever writes, and writers wait for each other.
//!
//! Everything that is asked for takes its turn when the actor of the database hears about it.
//! What one actor sends is done in its order, so it always sees what it has written. What
//! different actors send does not wait for each other, as long as there is a connection.

use crate::rt::actors;
use crate::rt::data::Data;
use rusqlite::types::{Value, ValueRef};
use rusqlite::{ffi, Batch, Connection, Error, ErrorCode, OpenFlags, Statement, fallible_iterator::FallibleIterator};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

type Failing<T> = Result<T, String>;

/// So many connections read at the same time.
const READERS: usize = 4;

/// So long SQLite waits for other programs that have the file.
const PATIENCE: Duration = Duration::from_secs(4);

/// How somebody gets into a database: from anywhere, or in one transaction.
#[derive(Clone)]
struct Door {
    pool: Arc<Pool>,
    lease: Option<i64>,
}

static DOORS: Mutex<Option<HashMap<i64, Door>>> = Mutex::new(None);
static TURNS: Mutex<Option<HashMap<i64, Turn>>> = Mutex::new(None);
static COUNT: AtomicI64 = AtomicI64::new(1);

/// The place of something in the order that its sender asked for things.
#[derive(Clone)]
struct Turn {
    door: Door,
    sender: usize,
    /// Somebody waits for what comes out.
    is_heard: bool,
    /// Whoever waits has given up by then.
    until: Option<Instant>,
}

struct Pool {
    path: String,
    desk: Mutex<Desk>,
    writes: Condvar,
    reads: Condvar,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

#[derive(Default)]
struct Desk {
    /// What each sender asked for and is not done yet, in its order.
    lines: HashMap<(Option<i64>, usize), VecDeque<i64>>,
    /// What came in before its turn.
    early: HashMap<i64, Order>,
    writes: VecDeque<Order>,
    reads: VecDeque<Order>,
    /// The transactions that go on, each one in the one before it.
    leases: Vec<Lease>,
    /// Those whose actor is gone.
    abandoned: Vec<i64>,
    /// Those of `kv.watch` who wait for something that they watch to change.
    watchers: Vec<Watcher>,
    /// What changed since its watcher waited the last time. `None` as long as nobody watches.
    news: Option<Vec<i64>>,
    readers: usize,
    idle: usize,
    most: usize,
    is_closed: bool,
    /// The program ends, so nobody waits for anything.
    is_over: bool,
}

struct Watcher {
    number: i64,
    watch: i64,
    give: Box<dyn FnOnce(Failing<bool>) + Send>,
}

struct Lease {
    number: i64,
    /// What went wrong without anybody to hear it. Then the transaction must not count.
    failed: Option<String>,
}

enum What {
    Run,
    Read(usize),
    Begin,
    End(bool),
}

/// Something to do for an actor.
struct Order {
    number: i64,
    turn: Turn,
    what: What,
    sql: String,
    given: Given,
    give: Box<dyn FnOnce(Failing<Answer>) + Send>,
}

enum Answer {
    Count(i64),
    Found(Found),
}

/// What goes in the places of a statement.
pub enum Given {
    None,
    List(Vec<Value>),
    /// One that does not fit in a column is only a mistake if a place asks for it.
    Named(Vec<(String, Failing<Value>)>),
}

pub struct Found {
    pub names: Vec<String>,
    pub rows: Vec<Vec<Data<'static>>>,
}

// Programs ask with `sqlite.is_conflict` and `sqlite.is_busy` what an error is about. So these texts are only made
// here, and what a trigger says with `raise` cannot look like them.
const CONFLICT: &str = "UNIQUE constraint failed: ";
/// It was not the turn of a statement in this program, or another program has locked the file.
const BUSY: [&str; 2] = ["the database is busy: ", "database is locked: "];

pub fn is_conflict(error: &str) -> bool { error.starts_with(CONFLICT) }

pub fn is_busy(error: &str) -> bool { BUSY.iter().any(|b| error.starts_with(b)) }

fn shown(e: Error) -> String {
    match e {
        Error::SqliteFailure(why, _) if why.code == ErrorCode::DatabaseBusy => format!("{}another program is writing", BUSY[1]),
        Error::SqliteFailure(why, message) if matches!(why.extended_code.get(), ffi::SQLITE_CONSTRAINT_UNIQUE | ffi::SQLITE_CONSTRAINT_PRIMARYKEY | ffi::SQLITE_CONSTRAINT_ROWID) => {
            let message = message.unwrap_or_default();
            if is_conflict(&message) { message } else { format!("{CONFLICT}{message}") }
        }
        Error::SqliteFailure(_, Some(message)) | Error::SqlInputError { msg: message, .. } if is_conflict(&message) || is_busy(&message) => format!("the database says: {message}"),
        Error::SqliteFailure(_, Some(message)) | Error::SqlInputError { msg: message, .. } => message,
        Error::MultipleStatement => "these are several statements, and only `Run` without values takes them".into(),
        Error::Empty => "there is no statement in this text".into(),
        e => e.to_string(),
    }
}

fn new_number() -> i64 {
    COUNT.fetch_add(1, Ordering::Relaxed)
}

/// Opens a database, and gives the number of its door.
pub fn open(path: &str) -> Failing<i64> {
    let path = path.to_string();
    let pool = actors::handed_in("a database", |give| {
        std::thread::spawn(move || {
            let made = connect(&path, false).and_then(|conn| {
                // A file that is no database is only noticed when something is read.
                conn.query_row("pragma schema_version", [], |_| Ok(()))?;
                // Then nobody who reads waits for whoever writes. Not every place can have
                // that, and a database in memory has only the one connection.
                let mode: String = conn.query_row("pragma journal_mode = wal", [], |r| r.get(0)).unwrap_or_default();
                if mode == "wal" { conn.execute_batch("pragma synchronous = normal")? }
                Ok((conn, mode == "wal"))
            });
            match made {
                Ok((conn, is_shared)) => {
                    let desk = Desk { most: if is_shared { READERS } else { 0 }, ..Desk::default() };
                    let pool = Arc::new(Pool { path, desk: Mutex::new(desk), writes: Condvar::new(), reads: Condvar::new(), threads: Mutex::default() });
                    let own = pool.clone();
                    let writer = std::thread::spawn(move || own.write(conn));
                    pool.threads.lock().unwrap().push(writer);
                    give(Ok(pool));
                }
                Err(e) => give(Err(match shown(e) {
                    e if e.contains(&path) => e,
                    e => format!("{path}: {e}"),
                })),
            }
        });
    })?;
    Ok(door(Door { pool, lease: None }))
}

fn connect(path: &str, only_reads: bool) -> rusqlite::Result<Connection> {
    let conn = if only_reads {
        Connection::open_with_flags(path, OpenFlags::default() & !OpenFlags::SQLITE_OPEN_CREATE)?
    } else {
        Connection::open(path)?
    };
    conn.set_prepared_statement_cache_capacity(128);
    conn.busy_timeout(PATIENCE)?;
    if only_reads { conn.execute_batch("pragma query_only = 1")? }
    Ok(conn)
}

fn door(door: Door) -> i64 {
    let number = new_number();
    DOORS.lock().unwrap().get_or_insert_default().insert(number, door);
    number
}

/// Closes the door of an actor that is gone. What was asked for before is still done, but a
/// transaction without an end has not happened.
pub fn forget(number: i64) {
    let Some(door) = DOORS.lock().unwrap().get_or_insert_default().remove(&number) else { return };
    let mut desk = door.pool.desk();
    match door.lease {
        Some(lease) => desk.abandoned.push(lease),
        None => desk.is_closed = true,
    }
    drop(desk);
    door.pool.wake_all();
}

/// Closes a database, and waits until everything is done that was asked for before.
pub fn close(number: i64) {
    let Some(door) = DOORS.lock().unwrap().get_or_insert_default().get(&number).cloned() else { return };
    forget(number);
    if door.lease.is_some() { return }
    actors::handed_in("a database", |give| {
        std::thread::spawn(move || give(door.pool.join()));
    });
}

/// Closes everything, as the program ends. What runs right now has a moment to get done.
pub fn close_all() {
    if cfg!(feature = "small") { return }
    let doors = DOORS.lock().unwrap().take().unwrap_or_default();
    *TURNS.lock().unwrap() = None;
    let pools: Vec<Arc<Pool>> = doors.into_values().filter(|d| d.lease.is_none()).map(|d| d.pool).collect();
    for p in &pools {
        p.desk().is_over = true;
        p.wake_all();
    }
    let until = Instant::now() + Duration::from_secs(1);
    for t in pools.iter().flat_map(|p| std::mem::take(&mut *p.threads.lock().unwrap())) {
        while !t.is_finished() && Instant::now() < until { std::thread::sleep(Duration::from_micros(200)) }
    }
}

/// Takes a turn for the message that the running actor has now. 0 if the door is closed.
pub fn line_up(number: i64) -> i64 {
    let Some(door) = DOORS.lock().unwrap().get_or_insert_default().get(&number).cloned() else { return 0 };
    let (sender, is_heard, until) = actors::who_asks();
    let turn = new_number();
    door.pool.desk().lines.entry((door.lease, sender)).or_default().push_back(turn);
    TURNS.lock().unwrap().get_or_insert_default().insert(turn, Turn { door, sender, is_heard, until });
    turn
}

fn ask(number: i64, what: What, sql: &str, given: Failing<Given>) -> Failing<Answer> {
    let Some(turn) = TURNS.lock().unwrap().get_or_insert_default().remove(&number) else { return Err(CLOSED.into()) };
    let pool = turn.door.pool.clone();
    let given = given.inspect_err(|_| pool.clone().is_done(number, &turn))?;
    let (until, sql) = (turn.until, sql.to_string());
    // This answers a little before whoever waits gives up, so they hear why.
    let started = actors::clock();
    let until = until.map(|u| started + u.saturating_duration_since(started).mul_f64(0.8));
    let own = pool.clone();
    let made = actors::handed_in_until("a database", until, move |give| own.take(Order { number, turn, what, sql, given, give }), || pool.withdraw(number));
    made.unwrap_or_else(|| Err(format!("{}after {} ms it was still not the turn of this, so nothing was done. Inside of a transaction, use the address that it gives", BUSY[0], actors::clock().saturating_duration_since(started).as_millis())))
}

pub fn run(turn: i64, sql: &str, given: Failing<Given>) -> Failing<i64> {
    count(ask(turn, What::Run, sql, given))
}

/// The rows of a query, or only the first ones.
pub fn query(turn: i64, sql: &str, given: Failing<Given>, limit: usize) -> Failing<Found> {
    match ask(turn, What::Read(limit), sql, given)? {
        Answer::Found(found) => Ok(found),
        Answer::Count(_) => unreachable!("a query gives rows"),
    }
}

/// Begins a transaction, and gives its door. Whoever gets that has to own it.
pub fn begin(turn: i64) -> Failing<i64> {
    count(ask(turn, What::Begin, "", Ok(Given::None)))
}

pub fn end(turn: i64, keeps: bool) -> Failing<()> {
    count(ask(turn, What::End(keeps), "", Ok(Given::None))).map(|_| ())
}

/// Waits until there is news for a watch of `kv`, at most so many milliseconds, and says whether there
/// is. From the first time on the database looks for news, whatever the watch.
pub fn next_news(number: i64, watch: i64, limit: i64) -> Failing<bool> {
    let door = DOORS.lock().unwrap().get_or_insert_default().get(&number).cloned().ok_or(CLOSED)?;
    if door.lease.is_some() { return Err("a transaction cannot be watched, as nobody else sees what happens in there. Watch the store outside of it".into()) }
    let (pool, own, number) = (door.pool.clone(), door.pool, new_number());
    let until = actors::clock() + Duration::from_millis(limit.max(0) as u64);
    let found = actors::handed_in_until(actors::CHANGE, Some(until), move |give| {
        let mut desk = pool.desk();
        if desk.is_closed || desk.is_over {
            drop(desk);
            return give(Err(CLOSED.into()));
        }
        let news = desk.news.get_or_insert_default();
        let is_there = news.contains(&watch);
        news.retain(|w| *w != watch);
        if !is_there { return desk.watchers.push(Watcher { number, watch, give }) }
        drop(desk);
        give(Ok(true));
    }, || {
        let mut desk = own.desk();
        let before = desk.watchers.len();
        desk.watchers.retain(|w| w.number != number);
        desk.watchers.len() < before
    });
    found.unwrap_or(Ok(false))
}

fn count(a: Failing<Answer>) -> Failing<i64> {
    a.map(|a| match a { Answer::Count(n) => n, Answer::Found(_) => unreachable!("only a query gives rows") })
}

/// Whether only the connection that writes can say this: what it did last, and what it is set to.
fn is_about_writer(sql: &str) -> bool {
    let sql = sql.trim_start().to_ascii_lowercase();
    sql.starts_with("pragma") || sql.contains("last_insert_rowid") || sql.contains("changes(")
}

impl Pool {
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap()
    }

    fn wake_all(&self) {
        // Nobody misses this between looking and falling asleep.
        let _desk = self.desk();
        self.writes.notify_all();
        self.reads.notify_all();
    }

    fn join(&self) {
        // Those who read can only start another thread while they still have work.
        loop {
            let Some(t) = self.threads.lock().unwrap().pop() else { return };
            t.join().ok();
        }
    }

    /// Takes an order, which may have to wait for others of its sender.
    fn take(self: Arc<Pool>, order: Order) {
        let mut desk = self.desk();
        let line = &desk.lines[&(order.turn.door.lease, order.turn.sender)];
        if line.front() == Some(&order.number) {
            self.hand_on(&mut desk, order);
        } else {
            desk.early.insert(order.number, order);
        }
    }

    /// Gives an order to whoever can do it.
    fn hand_on(self: &Arc<Pool>, desk: &mut Desk, order: Order) {
        let is_read = matches!(order.what, What::Read(_)) && order.turn.door.lease.is_none();
        if !is_read || desk.most == 0 || is_about_writer(&order.sql) {
            desk.writes.push_back(order);
            return self.writes.notify_one();
        }
        desk.reads.push_back(order);
        if desk.reads.len() > desk.idle && desk.readers < desk.most {
            desk.readers += 1;
            let own = self.clone();
            self.threads.lock().unwrap().push(std::thread::spawn(move || own.read()));
        } else {
            self.reads.notify_one();
        }
    }

    /// The next one of this sender can go on.
    fn is_done(self: Arc<Pool>, number: i64, turn: &Turn) {
        self.has_done(&mut self.desk(), number, turn);
    }

    fn has_done(self: &Arc<Pool>, desk: &mut Desk, number: i64, turn: &Turn) {
        let key = (turn.door.lease, turn.sender);
        let line = desk.lines.get_mut(&key).expect("a line for every turn");
        line.retain(|n| *n != number);
        match line.front().copied() {
            Some(next) => if let Some(order) = desk.early.remove(&next) { self.hand_on(desk, order) },
            None => {
                desk.lines.remove(&key);
                // Those who wait for the end look again.
                if desk.is_closed && desk.lines.is_empty() {
                    self.writes.notify_all();
                    self.reads.notify_all();
                }
            }
        }
    }

    /// Takes an order back, if nobody has begun with it.
    fn withdraw(self: Arc<Pool>, number: i64) -> bool {
        let mut desk = self.desk();
        let from = |list: &mut VecDeque<Order>| list.iter().position(|o| o.number == number).and_then(|i| list.remove(i));
        let found = desk.early.remove(&number).or_else(|| from(&mut desk.writes)).or_else(|| from(&mut desk.reads));
        let Some(order) = found else { return false };
        self.has_done(&mut desk, number, &order.turn);
        true
    }

    fn answer(self: &Arc<Pool>, order: Order, made: Failing<Answer>) {
        let mut desk = self.desk();
        if let (Err(e), false, Some(lease)) = (&made, order.turn.is_heard, order.turn.door.lease) {
            if let Some(l) = desk.leases.iter_mut().find(|l| l.number == lease) { l.failed.get_or_insert_with(|| e.clone()); }
        }
        self.has_done(&mut desk, order.number, &order.turn);
        drop(desk);
        (order.give)(made);
    }

    /// What the thread of a connection does that only reads.
    fn read(self: Arc<Pool>) {
        self.read_with(connect(&self.path, true).ok());
        self.desk().readers -= 1;
        self.writes.notify_all();
    }

    fn read_with(self: &Arc<Pool>, conn: Option<Connection>) {
        loop {
            let mut desk = self.desk();
            let order = loop {
                if desk.is_over { return }
                if let Some(order) = desk.reads.pop_front() { break order }
                if desk.is_closed && desk.lines.is_empty() { return }
                desk.idle += 1;
                desk = self.reads.wait(desk).unwrap();
                desk.idle -= 1;
            };
            drop(desk);
            let What::Read(limit) = order.what else { unreachable!("only queries come here") };
            // It may write after all, or needs something that only the other connection has. That
            // one also knows best what is wrong.
            let mut order = order;
            let found = conn.as_ref().and_then(|c| {
                let mut s = c.prepare_cached(&order.sql).ok()?;
                if !s.readonly() || s.column_count() == 0 { return None }
                Some(found_by(&mut s, std::mem::replace(&mut order.given, Given::None), limit))
            });
            match found {
                Some(found) => self.answer(order, found.map(Answer::Found)),
                None => {
                    let mut desk = self.desk();
                    desk.writes.push_back(order);
                    if conn.is_none() { desk.most = 0 }
                    self.writes.notify_one();
                }
            }
        }
    }

    /// What the thread of the connection does that writes.
    fn write(self: Arc<Pool>, conn: Connection) {
        let mut changes = 0;
        loop {
            let mut desk = self.desk();
            let order = loop {
                for lease in std::mem::take(&mut desk.abandoned) {
                    if let Some(i) = desk.leases.iter().position(|l| l.number == lease) {
                        desk.leases.truncate(i);
                        undo(&conn, i);
                    }
                }
                if desk.is_closed || desk.is_over {
                    for w in std::mem::take(&mut desk.watchers) { (w.give)(Err(CLOSED.into())) }
                }
                // Whoever closes the file last cleans up behind all of them.
                let is_empty = desk.is_closed && desk.lines.is_empty() && desk.leases.is_empty();
                if (desk.is_over || is_empty) && desk.readers == 0 { return }
                let now = desk.leases.last().map(|l| l.number);
                let is_next = |o: &Order| o.turn.door.lease == now || o.turn.door.lease.is_some_and(|l| desk.leases.iter().all(|x| x.number != l));
                let next = desk.writes.iter().position(is_next);
                if let Some(order) = next.and_then(|i| desk.writes.remove(i)).filter(|_| !desk.is_over) { break order }
                desk = self.writes.wait(desk).unwrap();
            };
            let lease = order.turn.door.lease;
            let has_ended = lease.is_some() && desk.leases.last().map(|l| l.number) != lease;
            drop(desk);
            let mut order = order;
            let made = if has_ended { Err(ENDED.into()) } else { self.work(&conn, &mut order) };
            // What a transaction changes is only news when it counts.
            if conn.is_autocommit() && conn.total_changes() != changes {
                changes = conn.total_changes();
                self.tell_watchers(&conn);
            }
            self.answer(order, made);
        }
    }

    /// Wakes those whose watch has news, which triggers of `kv` write into a table.
    fn tell_watchers(&self, conn: &Connection) {
        if self.desk().news.is_none() { return }
        let find = || conn.prepare_cached("select distinct watch from temp._kv_news")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>();
        let mut news = find().unwrap_or_default();
        let mut desk = self.desk();
        let (told, waiting) = std::mem::take(&mut desk.watchers).into_iter().partition(|w| news.contains(&w.watch));
        desk.watchers = waiting;
        news.retain(|n| told.iter().all(|w: &Watcher| w.watch != *n));
        desk.news = Some(news);
        drop(desk);
        for w in told { (w.give)(Ok(true)) }
    }

    fn work(self: &Arc<Pool>, conn: &Connection, order: &mut Order) -> Failing<Answer> {
        let depth = self.desk().leases.len();
        if let What::End(keeps) = order.what {
            let lease = self.desk().leases.pop().expect("a transaction that goes on");
            return finish(conn, depth - 1, keeps, lease.failed).map(|()| Answer::Count(0));
        }
        // Some mistakes make SQLite end a transaction, and what comes then would stand alone.
        if depth > 0 && conn.is_autocommit() { return Err(ENDED.into()) }
        let given = std::mem::replace(&mut order.given, Given::None);
        let made = match order.what {
            What::Begin => {
                let sql = match depth {
                    // Whoever reads first and then writes would fail if another program came between.
                    0 if !conn.is_readonly("main").unwrap_or(false) => "begin immediate".into(),
                    0 => "begin".into(),
                    n => format!("savepoint s{n}"),
                };
                conn.execute_batch(&sql).map_err(shown)?;
                let number = new_number();
                self.desk().leases.push(Lease { number, failed: None });
                return Ok(Answer::Count(door(Door { pool: self.clone(), lease: Some(number) })));
            }
            What::Run => match given {
                Given::None => run_all(conn, &order.sql),
                given => conn.prepare_cached(&order.sql).map_err(shown).and_then(|mut s| {
                    bind(&mut s, given)?;
                    step(conn, &mut s).map_err(shown)
                }),
            }.map(Answer::Count),
            What::Read(limit) => conn.prepare_cached(&order.sql).map_err(shown).and_then(|mut s| {
                if s.column_count() == 0 { return Err("this statement gives no rows. `Run` is for those".into()) }
                found_by(&mut s, given, limit)
            }).map(Answer::Found),
            What::End(_) => unreachable!("that came first"),
        };
        // Nobody may leave a transaction open that nobody ends.
        if depth == 0 && !conn.is_autocommit() {
            undo(conn, 0);
            // If the SQL failed, that is what somebody has to know.
            made?;
            return Err("a transaction is a function here: `sqlite.transaction(db, tx -> ...)`".into());
        }
        made
    }
}

const CLOSED: &str = "this database is closed";
const ENDED: &str = "this transaction has already ended";

/// Takes back what a transaction did, and those in it. So many stand around it.
fn undo(conn: &Connection, depth: usize) {
    if conn.is_autocommit() { return }
    conn.execute_batch(&if depth == 0 { "rollback".into() } else { format!("rollback to s{depth}; release s{depth}") }).ok();
}

fn finish(conn: &Connection, depth: usize, keeps: bool, failed: Option<String>) -> Failing<()> {
    if conn.is_autocommit() { return if keeps { Err(ENDED.into()) } else { Ok(()) } }
    if !keeps || failed.is_some() {
        undo(conn, depth);
        return if keeps { Err(failed.unwrap()) } else { Ok(()) };
    }
    let done = conn.execute_batch(&if depth == 0 { "commit".into() } else { format!("release s{depth}") }).map_err(shown);
    if done.is_err() { undo(conn, depth) }
    done
}

fn found_by(s: &mut Statement, given: Given, limit: usize) -> Failing<Found> {
    bind(s, given)?;
    let rows = rows_of(s, limit)?;
    // Only known for sure now: a table may have changed since this was prepared.
    Ok(Found { names: s.column_names().into_iter().map(String::from).collect(), rows })
}

fn run_all(conn: &Connection, sql: &str) -> Failing<i64> {
    let mut changed = 0;
    let mut all = Batch::new(conn, sql);
    while let Some(mut s) = all.next().map_err(shown)? {
        if s.parameter_count() > 0 { bind(&mut s, Given::None)? }
        changed += step(conn, &mut s).map_err(shown)?;
    }
    Ok(changed)
}

/// Runs a statement to its end, and says how many rows it changed.
fn step(conn: &Connection, s: &mut Statement) -> rusqlite::Result<i64> {
    let before = conn.total_changes();
    let mut rows = s.raw_query();
    while rows.next()?.is_some() {}
    drop(rows);
    // What stands in `changes` may be from the statement before.
    Ok(if conn.total_changes() == before { 0 } else { conn.changes() as i64 })
}

fn bind(s: &mut Statement, given: Given) -> Failing<()> {
    let places = s.parameter_count();
    let counted = |n: usize| if n == 1 { "1 value".to_string() } else { format!("{n} values") };
    match given {
        Given::None if places == 0 => {}
        Given::None => return Err(format!("this statement needs {}, and there are none", counted(places))),
        Given::List(all) => {
            if all.len() != places { return Err(format!("this statement needs {}, got {}", counted(places), all.len())) }
            for (i, v) in all.into_iter().enumerate() { s.raw_bind_parameter(i + 1, v).map_err(shown)? }
        }
        Given::Named(mut all) => for i in 1..=places {
            let Some(name) = s.parameter_name(i).filter(|n| !n.starts_with('?')).map(String::from) else {
                return Err("a `?` takes its value from a list or a tuple. A place for a field has its name, like `:name`".into());
            };
            let Some(field) = all.iter_mut().rev().find(|f| f.0 == name[1..]) else { return Err(format!("there is no value for `{name}`")) };
            let v = std::mem::replace(&mut field.1, Ok(Value::Null)).map_err(|e| format!("`{name}`: {e}"))?;
            s.raw_bind_parameter(i, v).map_err(shown)?;
        }
    }
    Ok(())
}

fn rows_of(s: &mut Statement, limit: usize) -> Failing<Vec<Vec<Data<'static>>>> {
    let mut out = vec![];
    let mut rows = s.raw_query();
    while out.len() < limit && let Some(row) = rows.next().map_err(shown)? {
        out.push((0..row.as_ref().column_count()).map(|i| Ok(match row.get_ref(i).map_err(shown)? {
            ValueRef::Null => Data::Null,
            ValueRef::Integer(n) => Data::Int(n),
            ValueRef::Real(x) => Data::Float(x),
            ValueRef::Text(s) => Data::Text(String::from_utf8(s.to_vec()).map_err(|_| "a string in this database is not in UTF-8. Read it as bytes with `cast(... as blob)`")?.into()),
            ValueRef::Blob(b) => Data::Bytes(b.to_vec()),
        })).collect::<Failing<Vec<_>>>()?);
    }
    Ok(out)
}

/// Makes what goes into a statement: the parts of a list or a tuple in their order, those of a
/// struct or a map by name, and anything else on its own.
pub fn given(d: Data) -> Failing<Given> {
    Ok(match d {
        Data::List(all) => Given::List(all.into_iter().map(value).collect::<Failing<_>>()?),
        Data::Map(all) => Given::Named(all.into_iter().map(|(name, d)| (name.into_owned(), value(d))).collect()),
        d => Given::List(vec![value(d)?]),
    })
}

fn value(d: Data) -> Failing<Value> {
    Ok(match d {
        Data::Null => Value::Null,
        Data::Bool(b) => Value::Integer(b as i64),
        Data::Int(n) => Value::Integer(n),
        Data::Float(x) => Value::Real(x),
        // As a text, a Decimal keeps all of its digits.
        Data::Digits(s) if s.contains('.') => Value::Text(s.into_owned()),
        Data::Digits(s) => Value::Integer(s.parse().map_err(|_| format!("{s} does not fit in a column, which has 64 bits. Write it as a string"))?),
        Data::Text(s) => Value::Text(s.into_owned()),
        Data::Bytes(b) => Value::Blob(b),
        Data::List(_) | Data::Map(_) => return Err("a list, a map or a struct does not fit in a column. `json.write` makes a string of it".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real errors of SQLite, also those of triggers that try to look like others.
    #[test]
    fn tells_errors_apart() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("
            create table a (id integer primary key, name text unique, size int check (size > 0), code text not null default '');
            create table b (x text primary key, y int, unique (x, y)) without rowid;
            create unique index lower_name on a (lower(name));
            create table c (x text);
            create trigger t before insert on c begin select raise(abort, 'UNIQUE constraint failed: c.x'); end;
            create table d (x text);
            create trigger u before insert on d begin select raise(abort, 'database is locked: really'); end;
            insert into a (id, name) values (1, 'ada');
            insert into b values ('k', 1);
        ").unwrap();
        let why = |sql: &str| conn.execute_batch(sql).map_err(shown).unwrap_err();
        for sql in [
            "insert into a (id) values (1)", "insert into a (name) values ('ada')", "insert into a (name) values ('ADA')", "insert into b values ('k', 2)",
            "insert into a (id, name) values (2, 'bob'); update a set name = 'bob' where id = 1",
        ] {
            let why = why(sql);
            assert!(is_conflict(&why) && !is_busy(&why), "{sql}: {why}");
        }
        for sql in [
            "insert into a (size) values (0)", "insert into a (code) values (null)", "insert into c values ('x')", "insert into d values ('x')", "select \"UNIQUE constraint failed: \" from a where", "nonsense",
            "select * from \"UNIQUE constraint failed: a.id\"",
        ] {
            let why = why(sql);
            assert!(!is_conflict(&why) && !is_busy(&why), "{sql}: {why}");
        }
    }

    #[test]
    fn knows_a_locked_file() {
        let path = std::env::temp_dir().join(format!("eciton-locked-{}.db", std::process::id()));
        let (one, two) = (Connection::open(&path).unwrap(), Connection::open(&path).unwrap());
        two.busy_timeout(Duration::ZERO).unwrap();
        one.execute_batch("create table a (x); begin immediate").unwrap();
        let why = two.execute_batch("insert into a values (1)").map_err(shown).unwrap_err();
        std::fs::remove_file(&path).unwrap();
        assert!(is_busy(&why) && !is_conflict(&why), "{why}");
    }
}

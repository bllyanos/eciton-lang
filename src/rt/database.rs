//! Databases of SQLite. Each one has a thread of its own that does everything in it, one thing
//! after the other, so the actors that ask for something wait as for a file.

use crate::rt::actors::{self, handed_in};
use crate::rt::data::Data;
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Batch, Connection, Error, Statement, fallible_iterator::FallibleIterator};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

type Failing<T> = Result<T, String>;

/// Something to do for an actor.
type Order = (usize, Box<dyn FnOnce(&mut Open) + Send>);

struct Desk {
    orders: Sender<Order>,
    thread: JoinHandle<()>,
}

/// None is closed.
static DESKS: Mutex<Vec<Option<Desk>>> = Mutex::new(Vec::new());

struct Open {
    conn: Connection,
    /// The actor whose transaction goes on. Everybody else has to wait.
    holder: Option<usize>,
    /// How many transactions stand in each other.
    depth: usize,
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

fn shown(e: Error) -> String {
    match e {
        Error::SqliteFailure(_, Some(message)) | Error::SqlInputError { msg: message, .. } => message,
        Error::MultipleStatement => "these are several statements, and only `sqlite.run` without values takes them".into(),
        Error::Empty => "there is no statement in this text".into(),
        e => e.to_string(),
    }
}

/// Goes on until nobody can ask any more.
fn serve(mut open: Open, orders: Receiver<Order>) {
    let mut waiting: VecDeque<Order> = VecDeque::new();
    loop {
        let next = waiting.iter().position(|w| open.is_free_for(w.0)).and_then(|i| waiting.remove(i));
        let Some((who, work)) = next.or_else(|| orders.recv().ok()) else {
            // It is closed, so this transaction gets no end. The others asked before that.
            open.release();
            if waiting.is_empty() { return }
            continue;
        };
        if open.is_free_for(who) { work(&mut open) } else { waiting.push_back((who, work)) }
    }
}

/// Gives an order, if the database is still open.
fn order(at: i64, who: usize, work: impl FnOnce(Option<&mut Open>) + Send + 'static) {
    let desks = DESKS.lock().unwrap();
    match &desks[at as usize] {
        Some(desk) => desk.orders.send((who, Box::new(move |open| work(Some(open))))).expect("a database that is open has a thread"),
        None => {
            drop(desks);
            work(None)
        }
    }
}

fn ask<T: Send + 'static>(at: i64, work: impl FnOnce(&mut Open) -> Failing<T> + Send + 'static) -> Failing<T> {
    let who = actors::own_number();
    handed_in("a database", |give| order(at, who, move |open| give(match open {
        Some(open) => work(open),
        None => Err("this database is closed".into()),
    })))
}

/// Whoever gets the number has to own it.
pub fn open(path: &str) -> Failing<i64> {
    let path = path.to_string();
    let (orders, receiver) = channel();
    let mut thread = None;
    handed_in("a database", |give| thread = Some(std::thread::spawn(move || {
        let made = Connection::open(&path).and_then(|conn| {
            conn.set_prepared_statement_cache_capacity(128);
            // A file that is no database is only noticed when something is read.
            conn.query_row("pragma schema_version", [], |_| Ok(()))?;
            Ok(conn)
        });
        match made {
            Ok(conn) => {
                give(Ok(()));
                serve(Open { conn, holder: None, depth: 0 }, receiver);
            }
            Err(e) => give(Err(match shown(e) {
                e if e.contains(&path) => e,
                e => format!("{path}: {e}"),
            })),
        }
    })))?;
    let mut desks = DESKS.lock().unwrap();
    desks.push(Some(Desk { orders, thread: thread.unwrap() }));
    Ok(desks.len() as i64 - 1)
}

/// Closes it when everything that was asked for is done.
pub fn close(at: i64) {
    let Some(desk) = DESKS.lock().unwrap()[at as usize].take() else { return };
    drop(desk.orders);
    handed_in("a database", |give| {
        std::thread::spawn(move || give(desk.thread.join().is_ok()));
    });
}

/// The same for an actor that is gone, and waits for nothing.
pub fn forget(at: i64) {
    DESKS.lock().unwrap()[at as usize] = None;
}

/// Ends what an actor that is gone had begun.
pub fn abandon(at: i64, who: usize) {
    order(at, who, move |open| if let Some(open) = open && open.holder == Some(who) { open.release() });
}

pub fn run(at: i64, sql: &str, given: Given) -> Failing<i64> {
    let sql = sql.to_string();
    ask(at, move |open| open.run(&sql, given))
}

/// The rows of a query, or only the first ones.
pub fn query(at: i64, sql: &str, given: Given, limit: usize) -> Failing<Found> {
    let sql = sql.to_string();
    ask(at, move |open| open.query(&sql, given, limit))
}

pub fn begin(at: i64) -> Failing<()> {
    let who = actors::own_number();
    ask(at, move |open| open.begin(who))
}

pub fn commit(at: i64) -> Failing<()> {
    ask(at, |open| open.end(true))
}

pub fn undo(at: i64) -> Failing<()> {
    ask(at, |open| open.end(false))
}

impl Open {
    fn is_free_for(&self, who: usize) -> bool {
        self.holder.is_none_or(|h| h == who)
    }

    /// Undoes whatever has not ended.
    fn release(&mut self) {
        if !self.conn.is_autocommit() { self.conn.execute_batch("rollback").ok(); }
        (self.holder, self.depth) = (None, 0);
    }

    fn begin(&mut self, who: usize) -> Failing<()> {
        let sql = match self.depth {
            // Whoever reads first and then writes would fail if another program came between.
            0 if !self.conn.is_readonly("main").unwrap_or(false) => "begin immediate".into(),
            0 => "begin".into(),
            n => {
                self.goes_on()?;
                format!("savepoint s{n}")
            }
        };
        self.conn.execute_batch(&sql).map_err(shown)?;
        self.holder = Some(who);
        self.depth += 1;
        Ok(())
    }

    fn end(&mut self, keeps: bool) -> Failing<()> {
        if self.conn.is_autocommit() {
            self.depth = self.depth.saturating_sub(1);
            if self.depth == 0 { self.holder = None }
            return if keeps { Err(ENDED.into()) } else { Ok(()) };
        }
        if self.depth <= 1 {
            let done = if keeps { self.conn.execute_batch("commit").map_err(shown) } else { Ok(()) };
            self.release();
            return done;
        }
        self.depth -= 1;
        let n = self.depth;
        self.conn.execute_batch(&if keeps { format!("release s{n}") } else { format!("rollback to s{n}; release s{n}") }).map_err(shown)
    }

    /// Some mistakes make SQLite end a transaction, and what comes then would stand alone.
    fn goes_on(&self) -> Failing<()> {
        if self.holder.is_some() && self.conn.is_autocommit() { Err(ENDED.into()) } else { Ok(()) }
    }

    /// Nobody may leave a transaction open that nobody ends.
    fn after<T>(&mut self, done: Failing<T>) -> Failing<T> {
        if self.holder.is_none() && !self.conn.is_autocommit() {
            self.release();
            return Err("a transaction is a function here: `sqlite.transaction(db, () -> ...)`".into());
        }
        done
    }

    fn run(&mut self, sql: &str, given: Given) -> Failing<i64> {
        self.goes_on()?;
        let done = match given {
            Given::None => run_all(&self.conn, sql),
            given => self.conn.prepare_cached(sql).map_err(shown).and_then(|mut s| {
                bind(&mut s, given)?;
                step(&self.conn, &mut s).map_err(shown)
            }),
        };
        self.after(done)
    }

    fn query(&mut self, sql: &str, given: Given, limit: usize) -> Failing<Found> {
        self.goes_on()?;
        let found = self.conn.prepare_cached(sql).map_err(shown).and_then(|mut s| {
            if s.column_count() == 0 { return Err("this statement gives no rows. `sqlite.run` is for those".into()) }
            bind(&mut s, given)?;
            let rows = rows_of(&mut s, limit)?;
            // Only known for sure now: a table may have changed since this was prepared.
            Ok(Found { names: s.column_names().into_iter().map(String::from).collect(), rows })
        });
        self.after(found)
    }
}

const ENDED: &str = "this transaction has already ended";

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
            ValueRef::Text(s) => Data::Text(String::from_utf8(s.to_vec()).map_err(|_| "a text in this database is not in UTF-8. Read it as bytes with `cast(... as blob)`")?.into()),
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
        Data::Digits(s) => Value::Integer(s.parse().map_err(|_| format!("{s} does not fit in a column, which has 64 bits. Write it as a text"))?),
        Data::Text(s) => Value::Text(s.into_owned()),
        Data::Bytes(b) => Value::Blob(b),
        Data::List(_) | Data::Map(_) => return Err("a list, a map or a struct does not fit in a column. `json.write` makes a text of it".into()),
    })
}

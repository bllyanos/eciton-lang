//! Topics: values for whoever listens. Everybody who does has a row of values here, so whoever publishes waits
//! for nobody. A value is written once, as for another node, and each listener makes its own of that.
//!
//! Every node knows which topics the others listen to, and sends a value there once.
//!
//! The lock of `TOPICS` comes after that of the world, and before those of links. Whoever holds it does not ask
//! for the world.

use super::*;
use crate::rt::wire::{self, Reader};
use std::collections::HashSet;

/// So many values wait for a listener, or so many bytes. Then it loses the oldest.
const MOST: usize = 1000;
const MOST_BYTES: usize = 16 << 20;
/// How often somebody hears that a listener is too slow.
const PATIENCE: Duration = Duration::from_secs(60);

/// Whether other nodes hear it, and the name.
type Key = (bool, String);

/// What is known about the type of a topic.
pub(super) struct Form {
    form: String, // the same on another node if both can exchange its values
    pub hash: u64,
    shown: String,
}

#[derive(Default)]
struct Listener {
    waiting: VecDeque<Arc<[u8]>>,
    bytes: usize,
    is_told: bool, // it knows that there is something
    said: Option<Instant>, // when the log heard that it lost something
}

struct Topic {
    form: Arc<Form>,
    listeners: BTreeMap<usize, Listener>,
}

#[derive(Default)]
struct Topics {
    all: HashMap<Key, Topic>,
    of: HashMap<usize, Key>, // what an actor listens to
    forms: HashMap<usize, Arc<Form>>, // by type
}

static TOPICS: LazyLock<Mutex<Topics>> = LazyLock::new(Mutex::default);
static PUBLISHED: AtomicU64 = AtomicU64::new(0);
static LOST: AtomicU64 = AtomicU64::new(0);

/// How many listen, how many values somebody published, and how many got lost.
pub fn numbers() -> (usize, u64, u64) { (open(&TOPICS).of.len(), PUBLISHED.load(Ordering::Relaxed), LOST.load(Ordering::Relaxed)) }

/// Whether a value would reach anybody.
pub fn has_listeners(name: &str, is_across: bool) -> bool {
    open(&TOPICS).all.contains_key(&(is_across, name.to_string())) || is_across && far::is_wanted(name)
}

/// A new world begins.
pub fn forget() { *open(&TOPICS) = Topics::default() }

/// The number of a text, which is the same on all nodes.
fn hash(text: &str) -> u64 { text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) }

impl Topics {
    fn form(&mut self, t: usize) -> Arc<Form> {
        self.forms.entry(t).or_insert_with(|| {
            let mut form = String::new();
            // The checker has seen to it that nothing in there has to stay where it is.
            wire::describe(t, &mut vec![], &mut form);
            Arc::new(Form { hash: hash(&form), form, shown: wire::named(t) })
        }).clone()
    }
}

/// The running actor listens from now on.
pub fn listen(name: &str, is_across: bool, t: usize) -> Result<(), String> {
    let id = me().id;
    let mut topics = open(&TOPICS);
    let form = topics.form(t);
    let key = (is_across, name.to_string());
    if let Some(topic) = topics.all.get(&key) && topic.form.form != form.form {
        return Err(format!("the topic \"{name}\" has values of the type {}, and not {}", topic.form.shown, form.shown));
    }
    let is_first = !topics.all.contains_key(&key);
    topics.all.entry(key.clone()).or_insert_with(|| Topic { form: form.clone(), listeners: BTreeMap::new() }).listeners.insert(id, Listener::default());
    topics.of.insert(id, key);
    if is_first && is_across { far::tell_topic(None, name, Some(&form.form)) }
    me().listens = true;
    Ok(())
}

/// An actor that listened is gone.
pub(super) fn leave(id: usize) {
    let mut topics = open(&TOPICS);
    let Some(key) = topics.of.remove(&id) else { return };
    let Some(topic) = topics.all.get_mut(&key) else { return };
    topic.listeners.remove(&id);
    if !topic.listeners.is_empty() { return }
    topics.all.remove(&key);
    if key.0 { far::tell_topic(None, &key.1, None) }
}

/// Tells a new node what this one listens to.
pub(super) fn tell_all(link: &far::Link) {
    let topics = open(&TOPICS);
    for ((is_across, name), topic) in &topics.all { if *is_across { far::tell_topic(Some(link), name, Some(&topic.form.form)) } }
}

pub fn publish(name: &str, is_across: bool, value: i64, t: usize) {
    // Whoever pauses or crashes may not come back, so nothing is left to free by then.
    match put_out(name, is_across, value, t) {
        Ok(true) => turn(),
        Ok(false) => {}
        Err(why) => crash(why),
    }
}

/// Gives whether it is good to let others run now.
fn put_out(name: &str, is_across: bool, value: i64, t: usize) -> Result<bool, String> {
    PUBLISHED.fetch_add(1, Ordering::Relaxed);
    let key = (is_across, name.to_string());
    let mut topics = open(&TOPICS);
    let form = topics.form(t);
    let has_listeners = topics.all.contains_key(&key);
    drop(topics);
    if !has_listeners && !(is_across && far::is_wanted(name)) { return Ok(false) }
    // Addresses in it ask for the world, so nobody may hold a lock here.
    let mut data = vec![];
    wire::write(value, t, &mut data, &|w, out| far::write_address_for_all(w, !is_across, out));
    let data: Arc<[u8]> = data.into();
    let mut topics = open(&TOPICS);
    let found = topics.add(&key, &form, &data);
    // With the lock, so all of what this node says about a topic goes out in one order.
    if is_across { LOST.fetch_add(far::publish(name, &form.form, form.hash, &data), Ordering::Relaxed); }
    drop(topics);
    found.map(|news| news.tell(name)).map_err(|shown| format!("the topic \"{name}\" has values of the type {shown}, and not {}", form.shown))
}

/// A value came from another node. If the topic has another type by now, nobody here can read it.
pub(super) fn hear(name: &str, hash: u64, data: &[u8]) {
    let mut topics = open(&TOPICS);
    let key = (true, name.to_string());
    let Some(form) = topics.all.get(&key).map(|t| t.form.clone()).filter(|f| f.hash == hash) else { return };
    let found = topics.add(&key, &form, &data.into());
    drop(topics);
    if let Ok(news) = found { news.tell(name); }
}

/// What to do after the lock is gone.
#[derive(Default)]
struct News {
    told: Vec<usize>, // they wait for something
    slow: Vec<usize>, // they lost something, and somebody should know
    is_much: bool,
}

impl Topics {
    /// Puts a value into every row. The mistake is the type that the topic really has.
    fn add(&mut self, key: &Key, form: &Form, data: &Arc<[u8]>) -> Result<News, String> {
        let mut news = News::default();
        let Some(topic) = self.all.get_mut(key) else { return Ok(news) };
        if topic.form.form != form.form { return Err(topic.form.shown.clone()) }
        for (id, l) in &mut topic.listeners {
            let mut loses = false;
            while l.waiting.len() >= MOST || !l.waiting.is_empty() && l.bytes + data.len() > MOST_BYTES {
                l.bytes -= l.waiting.pop_front().unwrap().len();
                loses = true;
                LOST.fetch_add(1, Ordering::Relaxed);
            }
            if loses && l.said.is_none_or(|at| at.elapsed() > PATIENCE) {
                l.said = Some(Instant::now());
                news.slow.push(*id);
            }
            l.bytes += data.len();
            l.waiting.push_back(data.clone());
            news.is_much |= l.waiting.len() > MOST / 2;
            if !std::mem::replace(&mut l.is_told, true) { news.told.push(*id) }
        }
        Ok(news)
    }
}

impl News {
    /// Gives whether somebody has much to do, so it is good to let others run.
    fn tell(self, name: &str) -> bool {
        // Not all at once, as whoever wants to be alone with the world waits meanwhile.
        for some in self.told.chunks(256) { shared(|| some.iter().for_each(|id| put(*id, super::News::Ready))) }
        for id in self.slow {
            let whose = shared(|| shown_id(id, NO_KIND));
            let fields = vec![("topic".into(), Data::Text(name.to_string().into())), ("listener".into(), Data::Text(whose.into()))];
            log::write(log::Level::Warn, "a listener is too slow, and loses the oldest values", fields, "topics", None);
        }
        self.is_much
    }
}

/// The next value for the running actor. After None it hears when there is another one.
pub fn next(t: usize) -> Option<i64> {
    let id = me().id;
    let data = {
        let mut topics = open(&TOPICS);
        let key = topics.of.get(&id)?.clone();
        let l = topics.all.get_mut(&key)?.listeners.get_mut(&id)?;
        let Some(data) = l.waiting.pop_front() else {
            l.is_told = false;
            if l.waiting.capacity() > 64 { l.waiting = VecDeque::new() }
            return None;
        };
        l.bytes -= data.len();
        data
    };
    // Another node is not to be trusted with this, but its value never ends more than this listener.
    let found = wire::read(t, &mut Reader(&data), 0, &far::read_address_for_all);
    drop(data);
    match found {
        Ok(w) => Some(w),
        Err(wire::Bad(why)) => crash(format!("a value of a topic makes no sense: {why}")),
    }
}

/// Which topics another node listens to, and those that were complained about.
#[derive(Default)]
pub(super) struct Wanted {
    pub all: HashMap<String, String>,
    pub told: HashSet<String>,
}

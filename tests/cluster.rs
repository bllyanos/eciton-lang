//! Several nodes at once, each a process of its own, that do what a test tells them. See
//! `tests/cluster/node.etn` for what they understand. The way between two nodes can be cut.

mod collector;

use collector::Collector;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const SECRET: &str = "what only these nodes know";

struct Node {
    name: String,
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    seen: Vec<String>, // what came and nobody asked for yet
}

/// One that is below those which the system hands out to others meanwhile. From 20,000 on they are for `tests/leaks`,
/// and from 26,000 on for `tests/hostile`, which run at the same time.
fn free_port() -> u16 {
    // Whoever holds the first port of a hundred has the others too, so tests that run next to these never take them.
    static BLOCK: OnceLock<TcpListener> = OnceLock::new();
    static NEXT: AtomicU16 = AtomicU16::new(1);
    let first = BLOCK.get_or_init(|| (0..100).find_map(|i| TcpListener::bind(("127.0.0.1", 10_000 + i * 100)).ok()).expect("a hundred free ports")).local_addr().unwrap().port();
    loop {
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        assert!(next < 100, "these tests need more than a hundred ports");
        if TcpListener::bind(("127.0.0.1", first + next)).is_ok() { return first + next }
    }
}

fn program() -> String { std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cluster/node.etn")).unwrap() }

impl Node {
    fn start(name: &str, port: u16, find: &[u16]) -> Node { Node::start_with(name, port, find, &program(), &[]) }

    fn start_with(name: &str, port: u16, find: &[u16], code: &str, env: &[(&str, &str)]) -> Node {
        // Nodes know a registry by its module too, so the file has the same name everywhere.
        let folder = std::env::temp_dir().join(format!("eciton-cluster-{}-{name}-{port}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("node.etn");
        std::fs::write(&file, code).unwrap();
        let find: Vec<String> = find.iter().map(|p| format!("127.0.0.1:{p}")).collect();
        let mut child = Command::new(env!("CARGO_BIN_EXE_eciton")).args(["run", "--threads=2"]).arg(&file)
            .env("NODE", name).env("PORT", port.to_string()).env("FIND", find.join(",")).env("SECRET", SECRET).envs(env.iter().copied())
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (send, lines) = channel();
        let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        for from in [Box::new(out) as Box<dyn Read + Send>, Box::new(err)] {
            let send = send.clone();
            std::thread::spawn(move || for line in BufReader::new(from).lines().map_while(Result::ok) { let _ = send.send(line); });
        }
        drop(send);
        let mut node = Node { name: name.into(), input: child.stdin.take().unwrap(), child, lines, seen: vec![] };
        node.hears("= ready");
        std::fs::remove_dir_all(folder).unwrap();
        node
    }

    /// Waits for a line with this in it.
    fn hears(&mut self, what: &str) -> String { self.hears_within(what, 30) }

    fn hears_within(&mut self, what: &str, seconds: u64) -> String {
        let until = Instant::now() + Duration::from_secs(seconds);
        loop {
            if let Some(i) = self.seen.iter().position(|l| l.contains(what)) { return self.seen.remove(i) }
            match self.lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(line) => self.seen.push(line),
                Err(RecvTimeoutError::Disconnected) if self.seen.iter().any(|l| l.contains(what)) => {}
                Err(e) => panic!("{} never says `{what}` ({e}), but {:#?}", self.name, self.seen),
            }
        }
    }

    fn says(&mut self, what: &str) -> bool {
        self.seen.extend(self.lines.try_iter());
        self.seen.iter().any(|l| l.contains(what))
    }

    fn tell(&mut self, line: &str) { writeln!(self.input, "{line}").unwrap() }

    /// Lets it do something, and gives what came out: `= ...`, or `! ...` and why it failed.
    fn asks(&mut self, line: &str) -> String {
        self.tell(line);
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(i) = self.seen.iter().position(|l| l.starts_with("= ") || l.starts_with("! ")) { return self.seen.remove(i) }
            match self.lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(l) => self.seen.push(l),
                Err(e) => panic!("{} does not answer `{line}` ({e}), but {:#?}", self.name, self.seen),
            }
        }
    }

    /// A name is known on other nodes a moment after it was taken.
    fn waits_for(&mut self, line: &str, wanted: &str) {
        let until = Instant::now() + Duration::from_secs(10);
        while self.asks(line) != wanted {
            assert!(Instant::now() < until, "{} never says {wanted} to `{line}`", self.name);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn signal(&self, signal: &str) { assert!(Command::new("kill").args([signal, &self.child.id().to_string()]).status().unwrap().success()) }
}

impl Drop for Node {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Nodes that all know each other.
fn cluster<const N: usize>(names: [&str; N]) -> [Node; N] {
    let ports = names.map(|_| free_port());
    let mut i = 0;
    let mut all = names.map(|n| { i += 1; Node::start(n, ports[i - 1], &ports) });
    for n in &mut all { assert_eq!(n.asks(&format!("wait {N}")), "= Ok()") }
    all
}

/// The way to a node, which can be cut.
struct Way {
    port: u16,
    is_cut: Arc<AtomicBool>,
    open: Arc<Mutex<Vec<TcpStream>>>,
}

impl Way {
    fn to(target: u16) -> Way {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let way = Way { port: door.local_addr().unwrap().port(), is_cut: Arc::default(), open: Arc::default() };
        let (is_cut, open) = (way.is_cut.clone(), way.open.clone());
        std::thread::spawn(move || for from in door.incoming().map_while(Result::ok) {
            if is_cut.load(Ordering::SeqCst) { continue }
            let Ok(to) = TcpStream::connect(("127.0.0.1", target)) else { continue };
            open.lock().unwrap().extend([from.try_clone().unwrap(), to.try_clone().unwrap()]);
            for (mut a, mut b) in [(from.try_clone().unwrap(), to.try_clone().unwrap()), (to, from)] {
                std::thread::spawn(move || { let _ = std::io::copy(&mut a, &mut b); let _ = b.shutdown(Shutdown::Both); });
            }
        });
        way
    }

    fn cut(&self) {
        self.is_cut.store(true, Ordering::SeqCst);
        for s in self.open.lock().unwrap().drain(..) { let _ = s.shutdown(Shutdown::Both); }
    }

    fn mend(&self) { self.is_cut.store(false, Ordering::SeqCst) }
}

#[test]
fn share_names_and_values() {
    let [mut a, mut b, mut c] = cluster(["a", "b", "c"]);
    assert_eq!(b.asks("nodes"), "= b a c");
    assert_eq!(a.asks("open lobby"), "= a");
    assert_eq!([b.asks("open lobby"), c.asks("open lobby"), c.asks("at lobby")], ["= a"; 3]);
    assert_eq!(b.asks("start lobby"), "! a task crashed: Room is already registered as rooms(\"lobby\")");
    assert_eq!(c.asks("lines nowhere"), "! a task crashed: nobody is registered as rooms(\"nowhere\")");
    for i in 0..20 { b.asks(&format!("say lobby b{i}")); }
    let all: Vec<String> = (0..20).map(|i| format!("b{i}")).collect();
    assert_eq!(b.asks("lines lobby"), format!("= {}", all.join(" ")), "in this order");

    a.asks("echo x");
    b.waits_for("at_echo x", "= a");
    c.waits_for("at_echo x", "= a");
    assert_eq!(b.asks("give x"), "= true b true");
    assert_eq!(b.asks("later x"), "= later worked");
    assert_eq!(b.asks("asker x"), "= true");
    assert_eq!(c.asks("own x"), "= c", "a name of one node works in another as well");
    assert_eq!(b.asks("alive x"), "= true true");
    assert_eq!(b.asks("short x"), "! a task crashed: Echo@a did not answer Sleep within 50 ms");
    b.asks("after x");
    a.hears("told after");
    assert_eq!(b.asks("crash x"), "! a task crashed: Echo crashed while answering: on purpose");
    assert_eq!(b.asks("alive x"), "= false true");
    assert!(b.asks("link lobby").contains("nobody is registered"));
}

#[test]
fn only_one_gets_a_name() {
    let mut all = cluster(["a", "b", "c", "d"]);
    for (i, n) in all.iter_mut().enumerate() { n.tell(&format!("race 1000 {}", i * 250)) }
    for n in &mut all { n.hears("= raced"); }
    let found: Vec<String> = all.iter_mut().map(|n| n.asks("raced 1000")).collect();
    assert!(found.iter().all(|f| *f == found[0]), "{found:#?}");
    assert!(!found[0].contains("nowhere") && found[0].split(' ').collect::<std::collections::HashSet<_>>().len() > 2, "{}", found[0]);
    for n in &mut all { assert!(!n.says("same name"), "{:#?}", n.seen) }
}

#[test]
fn hears_when_a_node_is_gone() {
    let [mut a, mut b, mut c] = cluster(["a", "b", "c"]);
    a.asks("open lobby");
    a.asks("echo x");
    c.asks("open other");
    for (line, wanted) in [("at lobby", "= a"), ("at other", "= c"), ("at_echo x", "= a")] { b.waits_for(line, wanted) }
    b.asks("watch lobby");
    b.asks("watch other");
    b.tell("sleep x");
    std::thread::sleep(Duration::from_millis(200));
    a.signal("-KILL");
    b.hears("! a task crashed: the node a is gone");
    b.hears("gone rooms(\"lobby\") the node a is gone");
    b.hears("down a");
    assert_eq!(b.asks("at lobby"), "= nowhere");
    assert_eq!(b.asks("open lobby"), "= b");
    // Each node hears it for itself, so this one may believe for a moment that the old lobby is there.
    c.waits_for("at lobby", "= b");
    assert_eq!(c.asks("open lobby"), "= b");
    // This one says goodbye, and ends as programs do that somebody asks to.
    c.signal("-TERM");
    b.hears("gone rooms(\"other\")");
    b.hears("info  a node is gone node=c");
    assert_eq!(b.asks("nodes"), "= b");
    b.asks("watch other");
    b.hears("gone rooms(\"other\") nobody is registered as rooms(\"other\")");
}

#[test]
fn a_silent_node_is_gone() {
    let [mut a, b] = cluster(["a", "b"]);
    b.signal("-STOP");
    let since = Instant::now();
    a.hears_within("nothing came for 15 seconds", 25);
    assert!(since.elapsed() > Duration::from_secs(9), "{:?}", since.elapsed());
    a.hears("down b");
    b.signal("-CONT");
    a.hears("up b");
}

#[test]
fn comes_together_again() {
    let (pa, pb) = (free_port(), free_port());
    let (to_a, to_b) = (Way::to(pa), Way::to(pb));
    let mut a = Node::start("a", pa, &[to_b.port]);
    let mut b = Node::start("b", pb, &[to_a.port]);
    for n in [&mut a, &mut b] { assert_eq!(n.asks("wait 2"), "= Ok()") }
    // Whoever watches the nodes never saw one that is gone before they look.
    a.hears("up b");
    b.hears("up a");
    assert_eq!(a.asks("open both"), "= a");
    to_a.cut();
    to_b.cut();
    a.hears("down b");
    b.hears("down a");
    // Both go on alone, and each has a lobby now. Within one millisecond nobody would be older.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!([b.asks("open lobby"), b.asks("open both")], ["= b"; 2]);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(a.asks("open lobby"), "= a");
    a.asks("watch lobby");
    b.asks("watch both");
    a.asks("say lobby lost");
    b.asks("say lobby kept");
    to_a.mend();
    to_b.mend();
    for n in [&mut a, &mut b] { assert_eq!(n.asks("wait 2"), "= Ok()") }
    a.hears("gone rooms(\"lobby\") another node has its name for longer");
    b.hears("gone rooms(\"both\") another node has its name for longer");
    a.hears("two nodes had the same name, and the older actor keeps it");
    assert_eq!([a.asks("at lobby"), b.asks("at lobby"), a.asks("at both"), b.asks("at both")], ["= b", "= b", "= a", "= a"]);
    assert_eq!(a.asks("lines lobby"), "= kept");
}

#[test]
fn says_what_does_not_fit() {
    let (pa, pb, pc) = (free_port(), free_port(), free_port());
    let mut a = Node::start("a", pa, &[pb]);
    let other = program().replace("on Say(text: String)", "on Say(text: Int)").replace("cast Say(text)", "cast Say(strings.length(text))").replace("lists.append(lines, text)", "lists.append(lines, \"#{text}\")");
    let other = other.replace("Square(side: Decimal", "Square(side: Float").replace("Decimal(\"10.250\")", "10.25").replace("Decimal(\"0\")", "0.0");
    let mut b = Node::start_with("b", pb, &[pa], &other, &[]);
    for n in [&mut a, &mut b] { assert_eq!(n.asks("wait 2"), "= Ok()") }
    let line = a.hears("message=Room.Say");
    assert!(line.contains("a message differs between nodes") && line.contains("node=b") && line.contains("here=Say(String)") && line.contains("there=Say(Int)"), "{line}");
    a.hears("message=Echo.Give");
    assert!(!a.says("message=Room.Lines"));
    b.asks("open lobby");
    a.waits_for("at lobby", "= b");
    a.asks("say lobby hi");
    assert_eq!(a.asks("lines lobby"), "= ", "this one fits, and the other never came");
    a.hears("a message cannot go to another node message=Room.Say node=b");
    b.asks("echo x");
    a.waits_for("at_echo x", "= b");
    let why = a.asks("give x");
    assert!(why.starts_with("! a task crashed: Echo.Give cannot go to the node b: it is Give(Everything) Everything here and"), "{why}");
    assert_eq!(a.asks("later x"), "= later worked");
    // One that wants all or nothing.
    let mut c = Node::start_with("c", pc, &[pa, pb], &program(), &[("STRICT", "yes")]);
    c.hears("its messages differ, and one of the two is strict");
    a.hears("up c");
    assert_eq!(c.asks("wait 2"), "= Ok()");
    assert_eq!(c.asks("nodes"), "= c a");
}

#[test]
fn lets_nobody_in_without_the_secret() {
    let (pa, pb) = (free_port(), free_port());
    let mut a = Node::start("a", pa, &[]);
    let mut b = Node::start_with("b", pb, &[pa], &program(), &[("SECRET", "something else, and long enough")]);
    b.hears("error a node has another secret");
    assert_eq!([a.asks("nodes"), b.asks("nodes")], ["= a", "= b"]);
    assert!(a.asks("wait 1").contains("Ok"));
    // Others only make noise.
    for noise in [&b"GET / HTTP/1.1\r\n\r\n"[..], &[0x16, 3, 1, 0, 200, 1, 0, 0, 196], &[255; 5000]] {
        let mut s = TcpStream::connect(("127.0.0.1", pa)).unwrap();
        let _ = s.write_all(noise);
    }
    let mut c = Node::start("c", free_port(), &[pa]);
    assert_eq!(c.asks("wait 2"), "= Ok()");

    let file = std::env::temp_dir().join(format!("eciton-cluster-{}-short.etn", std::process::id()));
    std::fs::write(&file, "import cluster\n\nfn main(), do: cluster.join(cluster.Settings(find: cluster.fixed([]), secret: \"short\"))\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_eciton")).arg("run").arg(&file).output().unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("the secret of a cluster has at least 16 letters"), "{out:?}");
}

#[test]
fn a_slow_actor_holds_back_who_sends() {
    let [mut a, mut b] = cluster(["a", "b"]);
    a.asks("slow");
    b.waits_for("at_slow", "= a");
    let since = Instant::now();
    assert_eq!(b.asks("flood 3000"), "= flooded 3000");
    assert!(since.elapsed() > Duration::from_secs(3), "each takes a millisecond");
    // Whoever is done has at most what fits on the way.
    let since = Instant::now();
    b.asks("fast 3000");
    assert!(since.elapsed() > Duration::from_millis(2500), "{:?}", since.elapsed());
}

/// One request on two nodes is one trace, and each node says how far the others are.
#[test]
fn shows_what_happens() {
    let c = Collector::new();
    let folder = std::env::temp_dir().join(format!("eciton-cluster-{}-top", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let ports = [free_port(), free_port()];
    let env = [("OTEL_EXPORTER_OTLP_ENDPOINT", &*c.at), ("XDG_RUNTIME_DIR", folder.to_str().unwrap())];
    let [mut a, mut b] = [0, 1].map(|i| Node::start_with(["a", "b"][i], ports[i], &ports, &program(), &env));
    a.asks("wait 2");
    b.asks("echo x");
    a.waits_for("at_echo x", "= b");
    assert_eq!(a.asks("traced x"), "= b");

    let until = Instant::now() + Duration::from_secs(20);
    let spans = loop {
        let all = c.all("/v1/traces", ["resourceSpans", "scopeSpans", "spans"]);
        if ["ask there", "Echo.Name", "Echo.Tell"].iter().all(|n| all.iter().any(|s| s["name"] == *n)) { break all }
        assert!(Instant::now() < until, "{all:#?}");
        std::thread::sleep(Duration::from_millis(50));
    };
    let one = |name: &str| spans.iter().find(|s| s["name"] == name).unwrap();
    for there in ["Echo.Name", "Echo.Tell"] { assert_eq!((&one(there)["traceId"], &one(there)["parentSpanId"]), (&one("ask there")["traceId"], &one("ask there")["spanId"])) }

    let top = |more: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_eciton")).args(["top", &a.child.id().to_string(), more]).env("XDG_RUNTIME_DIR", &folder).output().unwrap();
        String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap()
    };
    let seen: serde_json::Value = serde_json::from_str(&top("--json")).unwrap();
    let there = &seen["nodes"][0];
    assert_eq!((&seen["node"], &there["name"]), (&"a".into(), &"b".into()));
    assert!((1..1_000_000_000).contains(&there["latency"].as_u64().unwrap()) && there["sent"].as_u64().unwrap() > 0, "{seen}");
    let page = top("--once");
    assert!(page.contains("NODE  (this is a)") && page.contains("\nb  ") && page.contains(" ms "), "{page}");
    std::fs::remove_dir_all(folder).unwrap();
}

/// A node once stood still when room for messages came back while others asked for it.
#[test]
fn many_send_to_many_both_ways() {
    let [mut a, mut b] = cluster(["a", "b"]);
    a.asks("counters a");
    b.asks("counters b");
    a.waits_for("at_counter b", "= b");
    b.waits_for("at_counter a", "= a");
    a.tell("storm b 1000");
    b.tell("storm a 1000");
    a.hears("= 1024000");
    b.hears("= 1024000");
}

#[test]
fn goes_on_alone() {
    let mut a = Node::start("a", free_port(), &[free_port()]);
    a.hears("warn  cannot reach a node");
    assert_eq!(a.asks("open lobby"), "= a");
    assert_eq!(a.asks("nodes"), "= a");
}

#[test]
fn publish_to_all_nodes() {
    let [mut a, mut b, mut c] = cluster(["a", "b", "c"]);
    assert_eq!([a.asks("listen"), b.asks("listen")], ["= 0 true"; 2]);
    // What another node listens to is known a moment later.
    let all_hear = |c: &mut Node, a: &mut Node, b: &mut Node, text: &str| {
        let until = Instant::now() + Duration::from_secs(10);
        while !(a.says(&format!("heard {text}")) && b.says(&format!("heard {text}"))) {
            assert!(Instant::now() < until, "{:#?} {:#?}", a.seen, b.seen);
            c.asks(&format!("publish {text}"));
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    all_hear(&mut c, &mut a, &mut b, "one");
    for n in [&mut a, &mut b] { n.hears("heard one from c true"); }
    // All of it, in this order, and those of a node that listens itself too.
    c.asks("count 0 400");
    for n in [&mut a, &mut b] { n.waits_for("heard", "= 400 true") }
    b.asks("count 400 500");
    for n in [&mut a, &mut b] { n.waits_for("heard", "= 500 true") }
    // One that hangs keeps nobody waiting.
    b.signal("-STOP");
    let since = Instant::now();
    c.asks("count 500 1000");
    a.waits_for("heard", "= 1000 true");
    assert!(since.elapsed() < Duration::from_secs(5), "{:?}", since.elapsed());
    b.signal("-CONT");
    b.waits_for("heard", "= 1000 true");
    // Whoever has gone hears nothing, and can come back.
    b.asks("deaf");
    std::thread::sleep(Duration::from_millis(200));
    a.asks("publish two");
    a.hears("heard two from a true");
    assert!(!b.says("heard two"), "{:#?}", b.seen);
    assert_eq!(b.asks("listen"), "= 0 true");
    all_hear(&mut c, &mut a, &mut b, "three");
}

/// A program of its own looks at two nodes, which do not count it.
#[test]
fn is_observed_by_another_program() {
    let ports = [free_port(), free_port()];
    let [mut a, mut b] = [0, 1].map(|i| Node::start(["a", "b"][i], ports[i], &ports));
    let code = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cluster/observer.etn")).unwrap();
    let mut eye = Node::start_with("eye", free_port(), &ports, &code, &[]);
    eye.hears("sees Ok()");
    for n in [&mut a, &mut b] { n.hears("a node observes this one node=eye"); }
    assert_eq!([a.asks("nodes"), b.asks("nodes")], ["= a b", "= b a"]);
    assert!(!a.says("up eye"), "{:#?}", a.seen);
    // Whoever looks decides about no name, whatever numbers the nodes have.
    for i in 0..40 {
        assert_eq!(a.asks(&format!("open r{i}")), "= a");
        b.waits_for(&format!("at r{i}"), "= a");
    }
    a.asks("say r1 hi");
    assert_eq!(b.asks("open own"), "= b");
    // Each way has a line, also that to the observer.
    eye.hears("report of a: 40 rooms, 1 messages, 2 ways, true");
    eye.hears("report of b: 1 rooms, 0 messages, 2 ways, true");
    a.asks("echo x");
    for _ in 0..2 {
        b.waits_for("at_echo x", "= a");
        assert!(b.asks("crash x").contains("on purpose"));
        a.waits_for("at_echo x", "= nowhere");
        a.asks("echo x");
    }
    let line = eye.hears("Echo of a crashed 2 times at ");
    assert!(line.contains("node.etn:") && line.ends_with(": on purpose"), "{line}");
    // It may come and go.
    drop(eye);
    a.hears("a node is gone node=eye");
    assert_eq!(b.asks("open last"), "= b");
    assert!(!a.says("down eye"), "{:#?}", a.seen);
}

#[test]
fn topics_come_back_with_a_connection() {
    let (pa, pb) = (free_port(), free_port());
    let way = Way::to(pa);
    let mut a = Node::start("a", pa, &[]);
    let mut b = Node::start("b", pb, &[way.port]);
    b.waits_for("nodes", "= b a");
    // Each of them learns on its own that the other is there or gone, and both have to know before it goes on.
    a.hears("up b");
    a.asks("listen");
    way.cut();
    a.hears("down b");
    b.waits_for("nodes", "= b");
    b.asks("count 0 10");
    way.mend();
    a.hears("up b");
    b.waits_for("nodes", "= b a");
    // What this node listens to came along with its names, before anybody says that it is there.
    b.asks("count 10 20");
    a.waits_for("heard", "= 10 true");
}

#[test]
fn a_topic_with_two_types_says_so() {
    let (pa, pb) = (free_port(), free_port());
    let mut a = Node::start("a", pa, &[pb]);
    let other = program().replace("struct Told do\n", "struct Told do\n  more: Int = 0\n");
    let mut b = Node::start_with("b", pb, &[pa], &other, &[]);
    b.waits_for("nodes", "= b a");
    a.asks("listen");
    std::thread::sleep(Duration::from_millis(300));
    b.asks("publish one");
    b.hears("a topic has values of another type on another node topic=told node=a");
    b.asks("publish two");
    // Others are as they were.
    b.asks("count 0 10");
    a.waits_for("heard", "= 10 true");
    assert!(!a.says("heard one") && !b.says("another type"), "{:#?} {:#?}", a.seen, b.seen);
}

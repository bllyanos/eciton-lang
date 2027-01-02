//! Runs whole programs with the finished tool. What they have to print is in
//! `tests/expected`: first the output, then what went to the error output.

mod collector;
mod tool;
use collector::{attribute, Collector};
use tool::tool;
use std::process::Command;

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn eciton(args: &[&str]) -> Ran {
    let out = Command::new(tool()).args(args).current_dir(env!("CARGO_MANIFEST_DIR")).env("SSL_CERT_FILE", "tests/tls/ca.pem").env("ECITON_VERIFY", "1").output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    Ran { code: out.status.code().expect("no crash of the tool itself"), out: text(out.stdout), err: text(out.stderr) }
}

#[test]
fn explains_itself() {
    let version = eciton(&["--version"]).out;
    for flag in ["-v", "-V", "version"] { assert_eq!(eciton(&[flag]).out, version, "{flag}") }
    let all = eciton(&["help"]);
    assert!(all.code == 0 && all.err.is_empty() && all.out.contains("\n  build    Build an executable"), "{}", all.out);
    for args in [&[][..], &["--help"], &["-h"]] { assert_eq!(eciton(args).out, all.out, "{args:?}") }
    let test = eciton(&["help", "test"]);
    assert!(test.code == 0 && test.out.contains("Usage: eciton test [options]") && test.out.contains("--only=<text>"), "{}", test.out);
    for args in [["test", "--help"], ["test", "-h"], ["--help", "test"]] { assert_eq!(eciton(&args).out, test.out, "{args:?}") }
    let wrong = eciton(&["test", "--onyl=x"]);
    assert!(wrong.code == 2 && wrong.out.is_empty() && wrong.err.contains("`eciton test` cannot be used like that") && wrong.err.contains("--only=<text>"), "{}", wrong.err);
    let unknown = eciton(&["tset"]);
    assert_eq!((unknown.code, unknown.err.as_str()), (2, "there is no command `tset`. `eciton help` lists all of them\n"));
    // What stands behind the file is for the program.
    assert!(run_code("help", "import io\nimport lists\nimport system\n\nfn main() do\n  io.print(lists.length(system.args()))\nend\n").out == "0\n");
}

#[test]
fn tells_others_as_json() {
    let root = std::env::temp_dir().join(format!("eciton-run-{}-json", std::process::id()));
    let at = root.join("shop");
    let path = at.to_str().unwrap();
    assert_eq!(eciton(&["new", path]).code, 0);
    assert!(std::fs::read_to_string(at.join("AGENTS.md")).unwrap().contains(&format!("written in Eciton {}", env!("CARGO_PKG_VERSION").rsplit_once('.').unwrap().0)));
    let json = |args: &[&str]| {
        let ran = eciton(args);
        (ran.code, serde_json::from_str::<serde_json::Value>(&ran.out).unwrap_or_else(|e| panic!("{e}: {}", ran.out)), ran.err)
    };
    assert_eq!(json(&["check", "--json", path]), (0, serde_json::json!({ "ok": true, "problems": [] }), String::new()));
    std::fs::write(at.join("tests/a_test.etn"), "import assert\nimport io\n\ntest \"a\" do\n  io.print(\"noise\")\n  assert.equal(1, 2)\nend\n").unwrap();
    let (code, told, err) = json(&["test", "--json", path]);
    assert_eq!((code, &told["ok"], &told["passed"], &told["failed"], err.as_str()), (1, &false.into(), &1.into(), &1.into(), "noise\n"), "{told}");
    assert!(told["tests"][0]["name"] == "a" && told["tests"][0]["ok"] == false && told["tests"][0]["message"].as_str().unwrap().starts_with("expected 2, got 1\nat "), "{told}");
    // Every mistake in the syntax, one for each declaration, and in all files.
    std::fs::write(at.join("src/main.etn"), "fn a() do\n  x = = 1\nend\n\nfn b() do\n  y = 2 +\nend\n\nfn main() do\nend\n").unwrap();
    std::fs::write(at.join("src/greetings.etn"), "fn g() -> Int, do: 1\n").unwrap();
    let (code, told, _) = json(&["check", "--json", path]);
    let places: Vec<String> = told["problems"].as_array().unwrap().iter().map(|p| format!("{}:{} {}", p["file"].as_str().unwrap(), p["line"], p["severity"].as_str().unwrap())).collect();
    assert_eq!((code, places), (1, ["src/main.etn:2 error", "src/main.etn:7 error", "src/greetings.etn:1 error"].map(String::from).to_vec()), "{told}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn looks_things_up() {
    let map = eciton(&["help", "lists.map"]);
    assert!(map.code == 0 && map.out.starts_with("# lists.map(") && map.out.contains("fn map["), "{}", map.out);
    assert!(eciton(&["help", "language"]).out.contains("\n## Actors\n"));
    assert!(eciton(&["help", "random", "number"]).out.contains("random."));
    let none = eciton(&["help", "nothing_like_that"]);
    assert!(none.code == 2 && none.out.is_empty() && none.err.contains("nothing here is called `nothing_like_that`"), "{}", none.err);
}

/// Runs code that has no file yet.
fn run_code(name: &str, code: &str) -> Ran {
    let file = std::env::temp_dir().join(format!("eciton-run-{}-{name}.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let ran = eciton(&["run", "--time", file.to_str().unwrap()]);
    std::fs::remove_file(file).unwrap();
    ran
}

fn prints(path: &str, code: i32) {
    let name = path.rsplit('/').next().unwrap().trim_end_matches(".etn");
    let want = std::fs::read_to_string(format!("{}/tests/expected/{name}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for threads in ["--threads=1", "--threads=4"] {
        let ran = eciton(&["run", threads, path]);
        assert_eq!(format!("{}--- errors\n{}", ran.out, ran.err), want, "{path} {threads}");
        assert_eq!(ran.code, code, "{path} {threads}");
    }
}

macro_rules! programs {
    ($($name:ident $path:literal $code:literal)*) => { $(#[test] fn $name() { prints($path, $code) })* }
}

programs! {
    values "programs/values.etn" 0
    own_timers "programs/own_timers.etn" 0
    data_types "programs/data_types.etn" 0
    tuples "programs/tuples.etn" 0
    taken_apart "programs/taken_apart.etn" 0
    many_branches "programs/many_branches.etn" 0
    crypto "programs/crypto.etn" 0
    hashes_nobody_waits_for "programs/hashes_nobody_waits_for.etn" 0
    data_bytes "programs/data_bytes.etn" 0
    asking "programs/asking.etn" 0
    clib "programs/clib.etn" 0
    packed "programs/packed.etn" 1
    kv "programs/kv.etn" 0
    watch "programs/watch.etn" 0
    jobs "programs/jobs.etn" 0
    control_flow "programs/control_flow.etn" 0
    user_service "programs/user_service.etn" 0
    crashes "programs/crashes.etn" 0
    chain "programs/chain.etn" 1
    never "programs/never.etn" 0
    project "programs/project" 0
    assets "programs/assets" 0
    shapes "programs/shapes" 0
    lists "programs/lists.etn" 0
    sorting "programs/sorting.etn" 0
    collections "programs/collections.etn" 0
    numbers "programs/numbers.etn" 0
    csv "programs/csv.etn" 0
    words "programs/words.etn" 0
    urls "programs/urls.etn" 0
    ids "programs/ids.etn" 0
    priorities "programs/priorities.etn" 0
    lists_and_sets "programs/lists_and_sets.etn" 0
    starting "programs/starting.etn" 0
    websocket_client "programs/websocket_client.etn" 0
    library "programs/library.etn" 0
    actors "programs/actors.etn" 1
    isolation "programs/isolation.etn" 0
    tail "programs/tail.etn" 0
    topics "programs/topics.etn" 0
    fib "programs/fib.etn" 0
    gather "programs/gather.etn" 0
    deep "programs/deep.etn" 0
    messages "programs/messages.etn" 0
    kinds "programs/kinds.etn" 0
    tasks "programs/tasks.etn" 0
    left_tasks "programs/left_tasks.etn" 0
    data "programs/data.etn" 1
    reading "programs/reading.etn" 0
    next_state "programs/next.etn" 0
    files "programs/files.etn" 0
    paths "programs/paths.etn" 0
    processes "programs/processes.etn" 0
    sockets "programs/sockets.etn" 0
    archives "programs/archives.etn" 0
    cron "programs/cron.etn" 0
    locales "programs/locales.etn" 0
    texts "programs/texts" 0
    protocols "programs/protocols.etn" 0
    traits "programs/traits.etn" 0
    calls "programs/calls.etn" 0
    inspect "programs/inspect.etn" 0
    bytes "programs/bytes.etn" 0
    patterns "programs/patterns.etn" 0
    or_patterns "programs/or_patterns.etn" 1
    anagram "programs/anagram.etn" 0
    accounts "programs/accounts.etn" 0
    errors "programs/errors.etn" 0
    error_kinds "programs/error_kinds.etn" 0
    json_data "programs/json_data.etn" 0
    missing_or_null "programs/missing_or_null.etn" 0
    tcp "programs/tcp.etn" 0
    pieces "programs/pieces.etn" 0
    uploads "programs/uploads.etn" 0
    regex "programs/regex.etn" 1
    zones "programs/zones.etn" 0
    dates "programs/dates.etn" 0
    xml "programs/xml.etn" 0
    toml "programs/toml.etn" 0
    tokens "programs/tokens.etn" 0
    again "programs/again.etn" 0
    watching "programs/watching.etn" 0
    http "programs/http.etn" 0
    secure "programs/secure.etn" 0
    after_stream "programs/after_stream.etn" 0
    packing "programs/packing.etn" 0
    parts "programs/parts.etn" 0
    around "programs/around.etn" 1
    pages "programs/pages.etn" 0
    mail "programs/mail.etn" 0
    openapi "programs/openapi.etn" 0
    system "programs/system.etn" 3
    sqlite "programs/sqlite.etn" 0
    tables "programs/tables.etn" 0
    validations "programs/validations.etn" 0
    own_rules "programs/own_rules.etn" 0
    forms "programs/forms.etn" 0
    reflection "programs/reflection.etn" 0
    fields "programs/fields.etn" 0
    args "programs/args.etn" 0
    open_files "programs/open_files.etn" 0
    delegate "programs/delegate.etn" 1
    replies "programs/replies.etn" 0
    caller "programs/caller.etn" 0
    crowd "programs/crowd.etn" 0
    queue "programs/queue.etn" 0
    said "programs/said.etn" 0
    limits "programs/limits.etn" 0
}

/// What it started never outlives it, however it ends but for SIGKILL.
#[test]
fn takes_other_programs_along() {
    use std::io::BufRead;
    let file = std::env::temp_dir().join(format!("eciton-children-{}.etn", std::process::id()));
    std::fs::write(&file, r#"
import io
import processes
import results
import strings
import system
import time
actor Shows do
  on Output(data: Bytes), do: io.write(strings.from_bytes(data) |> results.unwrap)
  on Errors(_: Bytes), do: None
  on Exit(_: Int), do: stop
end
fn main() do
  script = "sleep 1000 & echo $! $$; wait"
  processes.start(processes.Command(program: "sh", args: ["-c", script]), _ -> spawn Shows()) |> results.unwrap
  match system.args() do
    ["wait"] -> time.sleep(time.infinity)
    _ -> do
      io.read_line()
      system.exit(3)
    end
  end
end
"#).unwrap();
    for how in ["exit", "wait"] {
        let mut child = Command::new(tool()).arg("run").arg(&file).arg(how).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let pids: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(pids.len(), 2, "{line}");
        if how == "wait" { assert!(Command::new("kill").arg(child.id().to_string()).status().unwrap().success()) }
        drop(child.stdin.take());
        child.wait().unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        for pid in pids {
            // Whoever has it now may not ask how it ended for a while.
            while std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| !s.contains(") Z ")) {
                assert!(std::time::Instant::now() < until, "{pid} still runs after {how}");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
    std::fs::remove_file(file).unwrap();
}

/// A program that was killed leaves its socket behind, and the next one takes the place. Nothing else is replaced.
#[test]
fn listens_at_a_path() {
    use std::io::BufRead;
    let folder = std::env::temp_dir().join(format!("eciton-sockets-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("main.etn");
    std::fs::write(&file, r#"
import io
import system
import tcp
import time
actor Quiet do
  on Received(_: Bytes), do: None
end
fn main() do
  match system.args() do
    ["path", path] -> do
      listener = spawn UnixListener(path, _ -> spawn Quiet())
      io.print(call Path on listener)
      time.sleep(time.infinity)
    end
    ["address", address] -> io.print(call Port on (spawn ListenerAt(address, 0, _ -> spawn Quiet())))
    _ -> None
  end
end
"#).unwrap();
    let run = |kind: &str, at: &str| Command::new(tool()).arg("run").arg(&file).args([kind, at]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    // It either listens or ends with an error.
    let first_line = |child: &mut std::process::Child| {
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        line.trim().to_string()
    };
    let path = folder.join("socket");
    let at = path.to_str().unwrap();
    let mut killed = run("path", at);
    assert_eq!(first_line(&mut killed), at);
    let fails = |kind: &str, at: &str, why: &str| {
        let out = run(kind, at).wait_with_output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(!out.status.success() && errors.contains(why), "{at}: {errors}");
    };
    fails("path", at, "address already in use");
    killed.kill().unwrap();
    killed.wait().unwrap();
    assert!(path.exists());
    let mut next = run("path", at);
    assert_eq!(first_line(&mut next), at);
    assert!(Command::new("kill").arg(next.id().to_string()).status().unwrap().success());
    next.wait().unwrap();
    assert!(!path.exists());

    let mine = folder.join("mine");
    std::fs::write(&mine, "mine").unwrap();
    fails("path", mine.to_str().unwrap(), "address already in use");
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "mine");
    for address in ["localhost", "1.2.3", ""] { fails("address", address, "is no address") }
    std::fs::remove_dir_all(folder).unwrap();
}

/// However it ends, but for SIGKILL.
#[test]
fn takes_temporary_files_along() {
    let dir = std::env::temp_dir().join(format!("eciton-temp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("temp.etn");
    std::fs::write(&file, r#"
import files
import io
import results
import system
import time
fn main() do
  folder = files.temp_folder() |> results.unwrap
  files.write(folder + "/a", "x") |> results.unwrap
  files.temp_file() |> results.unwrap |> io.print
  match system.args() do
    ["exit"] -> system.exit(3)
    ["crash"] -> panic("now")
    ["wait"] -> time.sleep(time.infinity)
    _ -> io.print("done")
  end
end
"#).unwrap();
    for how in ["end", "exit", "crash", "wait"] {
        use std::io::BufRead;
        let temp = dir.join(how);
        std::fs::create_dir(&temp).unwrap();
        let mut child = Command::new(tool()).arg("run").arg(&file).arg(how).env("TMPDIR", &temp).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let mut line = String::new();
        let mut out = std::io::BufReader::new(child.stdout.take().unwrap());
        out.read_line(&mut line).unwrap();
        assert!(line.starts_with(temp.to_str().unwrap()), "{line}");
        if how == "wait" { assert!(Command::new("kill").arg(child.id().to_string()).status().unwrap().success()) }
        child.wait().unwrap();
        assert_eq!(std::fs::read_dir(&temp).unwrap().count(), 0, "{how}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn takes_arguments_and_input() {
    use std::io::Write;
    let code = r#"import io
import system
fn count(n: Int) Int do
  match io.read_line() do
    Some("rest") -> do
      io.inspect(io.read_all())
      n
    end
    Some(line) -> do
      io.print("[#{line}]")
      count(n + 1)
    end
    None -> n
  end
end
fn main() do
  io.print(system.args())
  io.write("name? ")
  io.print(count(0), io.read_line())
end
"#;
    let file = std::env::temp_dir().join(format!("eciton-run-{}-input.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let run = |flags: &[&str], args: &[&str], input: &str| {
        let mut child = Command::new(tool()).arg("run").args(flags).arg(&file).args(args)
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
    };
    // What follows the file is for the program, also if it looks like something for Eciton.
    assert_eq!(run(&["--threads=1"], &["add", "--time", "-x", ""], "ada\r\n\nend"), "[\"add\", \"--time\", \"-x\", \"\"]\nname? [ada]\n[]\n[end]\n3 None\n");
    assert_eq!(run(&[], &[], "a\nrest\nb\nc\n"), "[]\nname? [a]\n\"b\\nc\\n\"\n1 None\n");
    std::fs::remove_file(file).unwrap();
}

/// The lines without the time, which is at the start of each.
fn logged(settings: &[(&str, &str)]) -> String {
    let mut command = Command::new(tool());
    for name in ["LOG_LEVEL", "LOG_FORMAT", "OTEL_SERVICE_NAME", "OTEL_RESOURCE_ATTRIBUTES", "OTEL_EXPORTER_OTLP_ENDPOINT", "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "CRASHES"] { command.env_remove(name); }
    let out = command.args(["run", "programs/logs.etn"]).envs(settings.iter().copied()).output().unwrap();
    assert!(out.stdout.is_empty());
    String::from_utf8(out.stderr).unwrap().lines().map(|l| {
        let start = if l.starts_with('{') { "{\"time\":\"" } else { "" };
        format!("{}\n", if l.starts_with("{\"time") || l.starts_with("20") { &l[start.len() + 24..] } else { l })
    }).collect()
}

#[test]
fn writes_logs() {
    let usual = " info  started [logs]\n info  link added code=abc note=\"two words\" [logs]\n warn  slow code=x clicks=3 tags=[\"a\",\"b\"] [logs]\n error one\\ntwo [logs]\n info  here [logs]\n info  there [logs]\n";
    assert_eq!(logged(&[]), usual);
    assert_eq!(logged(&[("LOG_LEVEL", "debug")]), format!(" debug only with LOG_LEVEL=debug a=1 [logs]\n{usual}"));
    assert_eq!(logged(&[("LOG_LEVEL", "loud")]), format!("LOG_LEVEL is `loud`, and has to be debug, info, warn or error\n{usual}"));
    // What Eciton says about a crash is a line like the others.
    let crash = logged(&[("LOG_LEVEL", "ERROR"), ("LOG_FORMAT", "json"), ("OTEL_SERVICE_NAME", "shop"), ("CRASHES", "yes")]);
    let lines: Vec<&str> = crash.lines().collect();
    assert_eq!(lines[0], "\",\"level\":\"error\",\"severity\":17,\"message\":\"one\\ntwo\",\"service\":\"shop\",\"module\":\"logs\"}");
    assert!(lines[1].starts_with("\",\"level\":\"error\",\"severity\":17,\"message\":\"[Worker crashed in Work: no work today"), "{crash}");
    let end = "\"service\":\"shop\",\"module\":\"eciton\",\"attributes\":{\"actor\":\"Worker\",\"handler\":\"Work\",\"place\":\"logs.etn:17\",\"chain\":[\"on Work logs.etn:17\"]}}";
    assert!(lines[1].ends_with(end), "{crash}");
}

/// A collector that is busy at first gets everything a moment later, also at the end of a program.
#[test]
fn sends_logs_to_a_collector() {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}/", listener.local_addr().unwrap());
    let collector = std::thread::spawn(move || ["503 Busy", "200 OK"].map(|status| {
        let mut from = BufReader::new(listener.accept().unwrap().0);
        let (mut head, mut size) = (String::new(), 0);
        while !head.ends_with("\r\n\r\n") {
            let start = head.len();
            assert!(from.read_line(&mut head).unwrap() > 0);
            if let Some(n) = head[start..].strip_prefix("content-length: ") { size = n.trim().parse().unwrap() }
        }
        let mut body = vec![0; size];
        from.read_exact(&mut body).unwrap();
        write!(from.get_mut(), "HTTP/1.1 {status}\r\ncontent-length: 0\r\n\r\n").unwrap();
        (head, String::from_utf8(body).unwrap())
    }));
    assert_eq!(logged(&[("OTEL_EXPORTER_OTLP_ENDPOINT", &at), ("OTEL_EXPORTER_OTLP_HEADERS", "x-key=a%20b"), ("OTEL_METRICS_EXPORTER", "none")]).lines().count(), 6);
    let [first, second] = collector.join().unwrap();
    assert_eq!(first, second);
    assert!(first.0.starts_with("POST /v1/logs HTTP/1.1\r\n") && first.0.contains("\r\nx-key: a b\r\n"), "{}", first.0);
    assert!(first.1.matches("\"severityNumber\"").count() == 6 && first.1.contains("{\"key\":\"service.name\",\"value\":{\"stringValue\":\"logs\"}}"), "{}", first.1);
}

/// The values of a message are gone by the time that it goes out.
#[test]
fn logs_keep_their_values() {
    let file = std::env::temp_dir().join(format!("eciton-run-{}-values.etn", std::process::id()));
    std::fs::write(&file, "import log\n\nfn main() do\n  for i in 1..300 do\n    log.info(\"m\", {\"which one it is\": \"value #{i} and #{i * 7919}\"})\n  end\nend\n").unwrap();
    let c = Collector::new();
    c.run(file.to_str().unwrap(), &[]);
    let all = c.all("/v1/logs", ["resourceLogs", "scopeLogs", "logRecords"]);
    assert_eq!(all.iter().map(|r| attribute(r, "which one it is")).collect::<Vec<_>>(), (1..=300).map(|i| format!("value {i} and {}", i * 7919)).collect::<Vec<_>>());
    std::fs::remove_file(file).unwrap();
}

#[test]
fn follows_requests() {
    let c = Collector::new();
    let wanted = "200 3 true\n404 Not Found\n200 eciton_actor_crashes_total{actor=\"Stock\"} 1\n200 eciton_actor_messages_total{actor=\"Stock\"} 2\n200 orders_total{kind=\"new\"} 1\n";
    assert_eq!(c.run("programs/traces.etn", &[]), wanted);

    const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";
    let spans = c.all("/v1/traces", ["resourceSpans", "scopeSpans", "spans"]);
    let one = |name: &str| spans.iter().find(|s| s["name"] == name && s["traceId"] == TRACE).unwrap_or_else(|| panic!("no {name} in {spans:#?}"));
    let is_under = |child: &serde_json::Value, parent: &serde_json::Value| assert_eq!(child["parentSpanId"], parent["spanId"], "{child:#?}");
    let order = one("GET /order/:id");
    assert_eq!((order["parentSpanId"].as_str(), order["kind"].as_i64()), (Some("b7ad6b7169203331"), Some(2)));
    assert_eq!(["order", "url.path", "http.response.status_code"].map(|a| attribute(order, a)), ["7", "/order/7", "200"]);
    is_under(one("take"), order);
    is_under(one("Stock.Take"), one("take"));
    is_under(one("Stock.Forget"), order);
    is_under(one("task"), order);
    let asks = spans.iter().find(|s| s["parentSpanId"] == one("task")["spanId"]).unwrap();
    assert!(asks["kind"] == 3 && attribute(asks, "url.full").ends_with("/price"), "{asks:#?}");
    // It comes back in here, and still belongs to the same.
    assert!(spans.iter().any(|s| s["parentSpanId"] == asks["spanId"] && attribute(s, "url.path") == "/price" && s["traceId"] == TRACE));
    assert_eq!((&one("Stock.Break")["status"]["message"], one("Stock.Break")["status"]["code"].as_i64()), (&"out of order".into(), Some(2)));

    // What is in the log says where it belongs.
    let logs = c.all("/v1/logs", ["resourceLogs", "scopeLogs", "logRecords"]);
    let of = |text: &str| logs.iter().find(|l| l["body"]["stringValue"].as_str().unwrap().contains(text)).unwrap();
    for (text, span) in [("taken", "Stock.Take"), ("forgotten", "Stock.Forget"), ("out of order", "Stock.Break")] { assert_eq!((&of(text)["traceId"], &of(text)["spanId"]), (&TRACE.into(), &one(span)["spanId"])) }

    let metrics = c.all("/v1/metrics", ["resourceMetrics", "scopeMetrics", "metrics"]);
    let metric = |name: &str| metrics.iter().find(|m| m["name"] == name).unwrap_or_else(|| panic!("no {name}"));
    assert_eq!(metric("orders")["sum"]["dataPoints"][0]["asDouble"], 1.0);
    let requests = &metric("http.server.request.duration")["histogram"]["dataPoints"];
    assert_eq!(requests.as_array().unwrap().iter().map(|p| (attribute(p, "http.response.status_code"), p["count"].as_str().unwrap())).collect::<Vec<_>>(), [("200".into(), "3"), ("404".into(), "1")]);

    // Nobody has to have all of it. Requests that belong to a trace of others stay with that.
    let c = Collector::new();
    c.run("programs/traces.etn", &[("OTEL_TRACES_SAMPLER", "always_off"), ("OTEL_METRICS_EXPORTER", "none")]);
    assert!(c.came.lock().unwrap().iter().all(|r| r.0 == "/v1/logs"));
}

/// `eciton top` asks a running program, and never one that would not know what to do.
#[test]
fn looks_into_a_program() {
    let dir = std::env::temp_dir().join(format!("eciton-run-{}-top", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("many.etn");
    std::fs::write(&file, "import io\nimport time\n\nactor Idle do\n  on Get() Int, do: 1\n  on Slow(), do: time.sleep(60_000)\nend\n\nfn main() do\n  for _ in 1..20_000 do\n    some = spawn Idle()\n    _ = call Get on some\n  end\n  one = spawn Idle()\n  for _ in 1..8 do\n    cast Slow on one\n  end\n  time.sleep(50)\n  io.print(\"ready\")\n  time.sleep(time.infinity)\nend\n").unwrap();
    let mut program = Command::new(tool()).arg("run").arg(&file).env("XDG_RUNTIME_DIR", &dir).stdout(std::process::Stdio::piped()).spawn().unwrap();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(program.stdout.take().unwrap()), &mut String::new()).unwrap();
    let top = |args: &[&str]| {
        let out = Command::new(tool()).arg("top").args(args).env("XDG_RUNTIME_DIR", &dir).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
    };
    let pid = program.id().to_string();
    let ((code, out), (_, once)) = (top(&[&pid, "--json"]), top(&[&pid, "--once"]));
    // First of all, or it stays if something is wrong.
    program.kill().unwrap();
    program.wait().unwrap();
    assert_eq!(code, 0, "{out}");
    let seen: serde_json::Value = serde_json::from_str(&out).unwrap();
    let idle = seen["kinds"].as_array().unwrap().iter().find(|k| k["name"] == "Idle").unwrap();
    assert_eq!(["alive", "started", "handled", "waiting", "longest", "crashed"].map(|n| idle[n].as_u64().unwrap()), [20_001, 20_001, 20_000, 7, 7, 0]);
    assert!(once.starts_with(&format!("many  {pid}  up ")) && once.contains("\nIdle                            20001         -"), "{once}");
    assert_eq!((&seen["mailboxes"][0]["waiting"], seen["mailboxes"].as_array().unwrap().len()), (&7.into(), 1), "{out}");
    assert!(once.contains("\nLONGEST MAILBOXES") && once.contains("\nIdle#"), "{once}");

    let mut other = Command::new("sleep").arg("60").spawn().unwrap();
    let (code, out) = top(&[&other.id().to_string()]);
    assert!(code == 1 && out.contains("is no running program of Eciton"), "{out}");
    assert!(other.try_wait().unwrap().is_none(), "it ended by the signal");
    other.kill().unwrap();
    other.wait().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

/// A folder with a C library made of tests/c/pieces.c, if there is a compiler for it.
fn library_of_c(name: &str) -> Option<std::path::PathBuf> {
    let dir = std::env::temp_dir().join(format!("eciton-run-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let made = Command::new("cc").args(["-shared", "-fPIC", "-pthread", "-o"]).arg(dir.join("libecitonpieces.so")).arg("tests/c/pieces.c").current_dir(env!("CARGO_MANIFEST_DIR")).output();
    match made {
        Ok(out) => {
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            Some(dir)
        }
        Err(why) => {
            eprintln!("skipped, as there is no C compiler called cc: {why}");
            std::fs::remove_dir_all(dir).unwrap();
            None
        }
    }
}

#[test]
fn calls_c() {
    let Some(dir) = library_of_c("c") else { return };
    let want = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/expected/c.txt")).unwrap();
    let run = |args: &[&str]| Command::new(tool()).args(args).env("LD_LIBRARY_PATH", &dir).current_dir(env!("CARGO_MANIFEST_DIR")).output().unwrap();
    for threads in ["--threads=1", "--threads=4"] {
        let ran = run(&["run", threads, "programs/c.etn"]);
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        assert_eq!(format!("{}--- errors\n{}", text(&ran.stdout), text(&ran.stderr)), want, "{threads}");
        assert_eq!(ran.status.code(), Some(0));
    }
    // What goes wrong in C takes the program along.
    let file = dir.join("crash.etn");
    std::fs::write(&file, "extern \"libecitonpieces.so\" do\n  fn crash()\nend\n\nfn main(), do: crash()\n").unwrap();
    let ran = run(&["run", file.to_str().unwrap()]);
    assert_eq!(std::os::unix::process::ExitStatusExt::signal(&ran.status), Some(11), "{ran:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn packs_with_zlib() {
    let ran = run_code("zlib", r#"import bytes
import io

extern "libz.so.1" do
  fn crc32(before: U64, data: Bytes, size: U32) U64
  fn compress_bound(size: Int) Int as "compressBound"
end

extern "libz.so.1" on other threads do
  fn compress(packed: Out[Bytes], length: InOut[Int], data: Bytes, size: Int) I32
  fn uncompress(data: Out[Bytes], length: InOut[Int], packed: Bytes, size: Int) I32
end

fn main() do
  data = bytes.join([b"again and again and again", b" and again and again and again"])
  size = bytes.length(data)
  io.print(crc32(0, b"hello", 5))
  code, packed, length = compress(compress_bound(size), compress_bound(size), data, size)
  small = bytes.slice(packed, 0, length)
  io.print(code, length < size)
  io.print(uncompress(100, 100, small, length) == (0, data + bytes.slice(b"\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0", 0, 100 - size), size))
end
"#);
    if ran.err.contains("cannot load the C library `libz.so.1`") { return eprintln!("skipped, as zlib is not here") }
    assert_eq!((ran.out.as_str(), ran.code), ("907060870\n0 true\ntrue\n", 0), "{}", ran.err);
}

#[test]
fn says_what_is_missing_of_c() {
    let code = |library: &str| format!("import io\n\nextern \"{library}\" do\n  fn nope(n: I32) I32 as \"nope_of_eciton\"\nend\n\nX = io.print(\"not yet\")\n\nfn main(), do: io.print(X, nope(1))\n");
    let ran = run_code("no-library", &code("libnope_of_eciton.so.1"));
    assert!(ran.code == 1 && ran.out.is_empty() && ran.err.contains(".etn:4: cannot load the C library `libnope_of_eciton.so.1`, which `nope` is in. The system says: libnope_of_eciton.so.1: "), "{}{}", ran.out, ran.err);
    // Nothing is looked for that nobody uses.
    let ran = run_code("unused-library", &code("libnope_of_eciton.so.1").replace("io.print(X, nope(1))", "io.print(X)"));
    assert_eq!((ran.out.as_str(), ran.code), ("not yet\n()\n", 0), "{}", ran.err);
    let ran = run_code("no-function", &code("libc.so.6"));
    if ran.err.contains("cannot load") { return eprintln!("skipped, as there is no libc.so.6") }
    assert!(ran.code == 1 && ran.out.is_empty() && ran.err.contains(".etn:4: the C library `libc.so.6` has no function `nope_of_eciton`"), "{}{}", ran.out, ran.err);
}

/// Two packages with a library of the same name, and a program that takes both along.
#[test]
fn brings_a_c_library_along() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-own-c", std::process::id())) };
    for (name, n) in [("app", 1), ("other", 2)] {
        y.put(&format!("{name}/native/x.c"), &format!("int number(void) {{ return {n}; }}\n"));
    }
    let make = |name: &str| Command::new("cc").args(["-shared", "-fPIC", "-o", "native/libx.so", "native/x.c"]).current_dir(y.root.join(name)).status().is_ok_and(|s| s.success());
    let c = |runs: &str| format!("extern \"native/libx.so\"{runs} do\n  fn number() I32\nend\n\n");
    y.put("other/eciton.toml", "[package]\nname = \"other\"\nversion = \"1.0.0\"\n");
    y.put("other/src/other.etn", &(c(" on one thread") + "pub fn two() I32, do: number()\n"));
    y.put("app/eciton.toml", "[package]\nname = \"app\"\ncalls_c = [\"other\"]\n\n[dependencies]\nother = { path = \"../other\" }\n");
    y.put("app/src/main.etn", &format!("import io\nimport other\n\n{}fn main(), do: io.print(number(), other.two())\n", c("")));
    let ran = y.eciton(&["run"]);
    assert!(ran.code == 1 && ran.err.contains("cannot load the C library `native/libx.so`, which `number` is in. There is no file "), "{}", ran.err);
    let ran = y.eciton(&["build", ".", "one"]);
    assert!(ran.code == 1 && ran.err.contains("cannot take the C library `native/libx.so` along: there is no file "), "{}", ran.err);
    if !make("app") || !make("other") { return eprintln!("skipped, as there is no C compiler here") }
    let ran = y.eciton(&["run"]);
    assert_eq!((ran.out.as_str(), ran.err.as_str()), ("1 2\n", ""));
    let ran = y.eciton(&["build", ".", "one"]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    for name in ["app", "other"] { std::fs::remove_file(y.root.join(name).join("native/libx.so")).unwrap() }
    let ran = Command::new(y.root.join("app/one")).output().unwrap();
    assert_eq!((ran.stdout.as_slice(), ran.stderr.as_slice()), (&b"1 2\n"[..], &b""[..]));
    std::fs::remove_dir_all(&y.root).unwrap();
}

#[test]
fn asks_before_a_package_calls_c() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-calls-c", std::process::id())) };
    y.release("inner", "1.0.0", &[], "extern \"libnope_of_eciton.so.1\" do\n  fn nope()\nend\n\npub fn risky(), do: nope()\n\npub fn say() String, do: \"inner\"\n");
    y.release("outer", "1.0.0", &[("inner", "1.0.0")], "import inner\n\npub fn say() String, do: inner.say()\n");
    y.put("app/eciton.toml", "[package]\nname = \"app\"\n");
    y.put("app/src/main.etn", "import io\nimport outer\n\nfn main(), do: io.print(outer.say())\n");
    let ran = y.eciton(&["add", &format!("file://{}/outer", y.root.display())]);
    assert!(ran.code == 0 && ran.err.contains("  inner calls functions of C, in libnope_of_eciton.so.1. To allow it, write this under [package] in eciton.toml:\n\n  calls_c = [\"inner\"]") && !ran.err.contains("outer calls"), "{}", ran.err);
    let ran = y.eciton(&["run"]);
    assert!(ran.code == 1 && ran.err.starts_with("packages/inner/src/inner.etn:1:1: the package `inner` calls functions of C") && ran.err.contains("write `calls_c = [\"inner\"]`"), "{}", ran.err);
    let allowed = y.read("app/eciton.toml").replace("name = \"app\"\n", "name = \"app\"\ncalls_c = [\"inner\"]\n");
    y.put("app/eciton.toml", &allowed);
    let ran = y.eciton(&["run"]);
    assert_eq!((ran.out.as_str(), ran.err.as_str()), ("inner\n", ""));
    // It was allowed when it was built.
    assert_eq!(y.eciton(&["build", ".", "one"]).code, 0);
    assert_eq!(Command::new(y.root.join("app/one")).output().unwrap().stdout, b"inner\n");
    std::fs::remove_dir_all(&y.root).unwrap();
}

#[test]
fn names_of_types_stay_as_they_are() {
    // Another module with a type of the same name changes nothing: libraries make names of tables from it.
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-names", std::process::id())) };
    y.put("app/eciton.toml", "[package]\nname = \"app\"\n");
    y.put("app/src/other.etn", "pub struct Club do\n  a: Int\nend\n\npub struct Has do\n  club: Option[Club]\n  f: fn(Club) List[Club]\nend\n");
    y.put("app/src/main.etn", "import app.other\nimport io\nimport lists\nimport reflection\n\nstruct Club do\n  id: Int\nend\n\nfn main() do\n  io.print(reflection.name(Club), reflection.name(other.Club))\n  io.print(lists.map(reflection.fields(other.Has), f -> f.kind))\nend\n");
    let ran = y.eciton(&["run"]);
    assert_eq!((ran.out.as_str(), ran.err.as_str()), ("Club Club\n[\"Option[Club]\", \"fn(Club) List[Club]\"]\n", ""));
    // Messages do say which one they mean.
    y.put("app/src/main.etn", "import app.other\nimport io\n\nstruct Club do\n  id: Int\nend\n\nfn show(club: Club), do: io.print(club)\n\nfn main(), do: show(other.Club(a: 1))\n");
    let ran = y.eciton(&["run"]);
    assert!(ran.err.contains("expects main.Club, got other.Club") || ran.err.contains("expects app.Club, got other.Club"), "{}", ran.err);
    std::fs::remove_dir_all(&y.root).unwrap();
}

#[test]
fn runs_scripts() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-scripts", std::process::id())) };
    let manifest = "[package]\nname = \"app\"\n\n[dependencies]\ntools = { path = \"../tools\" }\n";
    y.put("app/eciton.toml", manifest);
    y.put("app/src/main.etn", "import io\nimport system\n\nfn main(), do: io.print(\"main\", system.args())\n");
    y.put("app/src/store.etn", "pub fn name() String, do: \"store\"\n");
    y.put("app/steps/1.sql", "one");
    y.put("app/scripts/migrate.etn", "# Applies the steps.\n\nimport app.store\nimport assets\nimport io\nimport maps\nimport system\n\nfn main(), do: io.print(store.name(), assets.folder(\"steps\") |> maps.keys, system.args())\n");
    y.put("app/scripts/seed.etn", "import files\nimport io\n\nfn main(), do: io.print(files.read(\"steps/1.sql\"))\n");
    y.put("tools/eciton.toml", "[package]\nname = \"tools\"\n");
    y.put("tools/src/tools.etn", "pub fn hi() String, do: \"hi\"\n");
    y.put("tools/scripts/hello.etn", "import io\nimport tools\n\nfn main(), do: io.print(tools.hi())\n");

    let ran = y.eciton(&["do"]);
    assert_eq!((ran.code, ran.out.as_str()), (0, "  migrate      Applies the steps.\n  seed\n  tools.hello\n"), "{}", ran.err);
    // What follows the name is for the script.
    let ran = y.eciton(&["do", "--threads=1", "migrate", "--now", "x"]);
    assert_eq!((ran.out.as_str(), ran.err.as_str()), ("store [\"1.sql\"] [\"--now\", \"x\"]\n", ""));
    assert_eq!(y.eciton(&["do", "tools.hello"]).out, "hi\n");
    // It runs in the folder of the project, wherever somebody stands.
    let out = Command::new(tool()).args(["do", "seed"]).current_dir(y.root.join("app/src")).output().unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "Ok(\"one\")\n");
    for name in ["sed", "tools.no", "../seed", "src/main"] {
        let ran = y.eciton(&["do", name]);
        assert_eq!((ran.code, ran.err), (1, format!("there is no script `{name}`. This project has migrate, seed, tools.hello\n")));
    }

    // A program only has those that it lists, and without any, `do` is a word like others.
    let built = |args: &[&str]| {
        let out = start_built(&y.root.join("program"), args, &y.root);
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    assert_eq!(y.eciton(&["build", ".", "../program"]).code, 0);
    assert_eq!(built(&["do", "migrate"]).1, "main [\"do\", \"migrate\"]\n");
    y.put("app/eciton.toml", &format!("{manifest}\n[build]\nscripts = [\"migrate\", \"tools.hello\"]\n"));
    let ran = y.eciton(&["build", ".", "../program"]);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(built(&["migrate"]).1, "main [\"migrate\"]\n");
    assert_eq!(built(&["do"]).1, "  migrate      Applies the steps.\n  tools.hello\n");
    assert_eq!(built(&["do", "migrate", "--now"]).1, "store [\"1.sql\"] [\"--now\"]\n");
    assert_eq!(built(&["do", "tools.hello"]).1, "hi\n");
    assert_eq!(built(&["do", "seed"]), (1, String::new(), "there is no script `seed`. This program has migrate, tools.hello\n".into()));

    // Mistakes show up before anybody runs it.
    y.put("app/scripts/seed.etn", "fn main(), do: nothing()\n");
    assert!(y.eciton(&["check"]).err.starts_with("scripts/seed.etn:1:16: `nothing` is not defined"));
    assert_eq!(y.eciton(&["build", ".", "../program"]).code, 0);
    y.put("app/eciton.toml", &format!("{manifest}\n[build]\nscripts = [\"seed\"]\n"));
    let ran = y.eciton(&["build", ".", "../program"]);
    assert!(ran.code == 1 && ran.err.starts_with("scripts/seed.etn:1:16: "), "{}", ran.err);
    y.put("app/scripts/seed.etn", "import io\n\nfn main(), do: io.print(1)\n");
    y.put("app/eciton.toml", &format!("{manifest}\n[build]\nscripts = [\"sed\"]\n"));
    for command in ["check", "build"] {
        let ran = y.eciton(&[command]);
        assert!(ran.code == 1 && ran.err.contains("eciton.toml, `[build]`: there is no script `sed`"), "{}", ran.err);
    }
    std::fs::remove_dir_all(&y.root).unwrap();
}

/// What a test says when it fails, and which files `eciton check` looks at.
#[test]
fn tells_about_tests_and_files() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-tests", std::process::id())) };
    std::fs::remove_dir_all(&y.root).ok();
    y.put("app/eciton.toml", "[package]\nname = \"app\"\n");
    y.put("app/src/main.etn", "import app.rooms\nimport io\n\nfn main() do\n  room = spawn Room(2)\n  io.print(call Size on room, Seat(row: 1), rooms.Seat(row: 2))\nend\n");
    let rooms = "pub struct Seat do\n  row: Int\nend\n\npub actor Room(size: Int) do\n  on Size Int, do: size\nend\n";
    y.put("app/src/rooms.etn", rooms);
    // Structs and actors of others need no module in front, as long as it is clear whose they are.
    let ran = y.eciton(&["run"]);
    assert_eq!((ran.out.as_str(), ran.err.as_str()), ("2 Seat { row: 1 } Seat { row: 2 }\n", ""));
    y.put("app/src/halls.etn", rooms);
    y.put("app/src/both.etn", "import app.halls\nimport app.rooms\n\nfn main() do\n  _ = Seat(row: 1)\n  _ = spawn Room(1)\n  _ = halls.Seat(row: 1)\n  _ = spawn rooms.Room(1)\nend\n");
    let ran = y.eciton(&["check", "src/both.etn"]);
    let found: Vec<&str> = ran.err.lines().filter(|l| l.starts_with("src/")).collect();
    assert_eq!(found, ["src/both.etn:5:7: more than one module has a `Seat`: write `halls.Seat` or `rooms.Seat`", "src/both.etn:6:13: more than one module has a `Room`: write `halls.Room` or `rooms.Room`"]);
    std::fs::remove_file(y.root.join("app/src/both.etn")).unwrap();

    // Now nobody imports the halls. What begins somewhere else is a program of its own.
    y.put("app/src/tool.etn", "fn main() do\nend\n");
    let ran = y.eciton(&["check"]);
    assert_eq!((ran.code, ran.err.lines().next()), (0, Some("src/halls.etn:1:1: warning: nobody imports this file, so it is in no program")));
    assert!(!ran.err.contains("tool.etn"), "{}", ran.err);
    y.put("app/src/halls.etn", "pub fn a() Int, do: \"\"\n");
    let ran = y.eciton(&["check"]);
    assert!(ran.code == 1 && ran.err.starts_with("src/halls.etn:1:21: `a` expects Int, got String (nobody imports this file)\n"), "{}", ran.err);
    assert_eq!(y.eciton(&["run"]).code, 0);

    y.put("app/tests/a_test.etn", r#"import assert
import files
import strings
import time

test "fine" do
  assert.equal(strings.parse_int("1")? + Ok(2)?, 3)
  files.make_folder("/tmp")?
end

test "an error" do
  _ = files.read("nowhere")?
end

test "nothing" do
  for word in ["1", "x"] do
    _ = strings.parse_int(word)?
  end
end

test "never equal" do
  time.pause()
  assert.eventually_equal(() -> [1], [2])
end

test "slow" do
  time.sleep(3_500)
end
"#);
    let ran = y.eciton(&["test"]);
    assert_eq!(ran.out, "tests/a_test.etn\n  ok      fine\n  FAILED  an error\n          this failed: there is no file nowhere\n          at tests/a_test.etn:12\n  FAILED  nothing\n          this was None\n          at nothing tests/a_test.etn:17\n  FAILED  never equal\n          expected [2], got [1]\n          at tests/a_test.etn:23\n  ok      slow\n2 passed, 3 failed\n");
    assert_eq!(ran.err, "  ...     slow (still running after 3 s)\n");
    std::fs::remove_dir_all(&y.root).unwrap();
}

/// A folder with repositories, and a project that takes packages from them.
struct Yard {
    root: std::path::PathBuf,
}

impl Yard {
    fn put(&self, file: &str, text: &str) {
        let path = self.root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git").args(["-c", "user.name=a", "-c", "user.email=a@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"]).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").current_dir(&self.root).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    /// A new version of a package, with what it needs and what it says.
    fn release(&self, name: &str, version: &str, needs: &[(&str, &str)], code: &str) {
        let needs: String = needs.iter().map(|(n, v)| self.need(n, v)).collect();
        self.put(&format!("{name}/eciton.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\n\n[dependencies]\n{needs}"));
        self.put(&format!("{name}/src/{name}.etn"), code);
        self.put(&format!("{name}/tests/{name}_test.etn"), "import assert\n\ntest \"counts\" do\n  assert.is_true(true)\nend\n");
        if !self.root.join(name).join(".git").exists() { self.git(&["init", "-q", name]) }
        self.git(&["-C", name, "add", "-A"]);
        self.git(&["-C", name, "commit", "-q", "-m", version]);
        self.git(&["-C", name, "tag", &format!("v{version}")]);
    }

    fn need(&self, name: &str, version: &str) -> String {
        format!("{name} = {{ git = \"file://{}/{name}\", version = \"{version}\" }}\n", self.root.display())
    }

    fn eciton(&self, args: &[&str]) -> Ran {
        let out = Command::new(tool()).args(args).current_dir(self.root.join("app")).env("XDG_CACHE_HOME", self.root.join("cache")).env("XDG_DATA_HOME", self.root.join("data")).output().unwrap();
        Ran { code: out.status.code().unwrap(), out: String::from_utf8(out.stdout).unwrap(), err: String::from_utf8(out.stderr).unwrap() }
    }

    fn read(&self, file: &str) -> String { std::fs::read_to_string(self.root.join(file)).unwrap() }
}

#[test]
fn takes_packages_from_git() {
    let root = std::env::temp_dir().join(format!("eciton-run-{}-packages", std::process::id()));
    let y = Yard { root };
    let says = |text: &str| format!("pub fn say() String, do: \"{text}\"\n");
    y.release("loud", "1.0.0", &[], &says("loud 1.0"));
    y.release("loud", "1.1.0", &[], &says("loud 1.1"));
    y.release("loud", "2.0.0", &[], &says("loud 2"));
    y.put("greet/src/words.etn", "import loud\n\npub fn all() String, do: \"greet with \" + loud.say()\n");
    y.release("greet", "0.3.0", &[("loud", "1.0.0")], "import greet.words\n\npub fn say() String, do: words.all()\n");
    y.put("app/eciton.toml", "[package]\nname = \"app\" # mine\n");
    y.put("app/src/main.etn", "import greet\nimport io\nimport loud\n\nfn main() do\n  io.print(greet.say(), \"and\", loud.say())\nend\n");
    let at = |name: &str| format!("file://{}/{name}", y.root.display());

    // One line of versions for everybody, or two if they do not fit together.
    let ran = y.eciton(&["add", &at("greet")]);
    assert_eq!((ran.code, ran.err.contains("+ greet 0.3.0") && ran.err.contains("+ loud 1.1.0")), (0, true), "{}", ran.err);
    assert!(y.root.join("app/packages/loud").is_dir() && !y.root.join("app/packages/greet/tests").exists());
    assert_eq!(y.eciton(&["run"]).out, "greet with loud 1.1 and loud 1.1\n");
    assert_eq!(y.eciton(&["add", &at("loud")]).code, 0);
    let ran = y.eciton(&["run"]);
    assert_eq!((ran.out.as_str(), ran.err.as_str()), ("greet with loud 1.1 and loud 2\n", ""));
    assert!(y.root.join("app/packages/greet/packages/loud").is_dir() && y.read("app/eciton.toml").starts_with("[package]\nname = \"app\" # mine\n\n[dependencies]\ngreet = "));

    // Nobody fetches a second copy of what a package needs into it.
    let ran = y.eciton(&["check", "packages/greet"]);
    assert!(ran.code == 1 && ran.err.contains("is a package of the project in") && !y.root.join("app/packages/greet/packages/greet").exists(), "{}", ran.err);

    // A new version comes only when somebody asks, and a copy of the project gets the same as here.
    y.release("loud", "2.1.0", &[], &says("loud 2.1"));
    std::fs::remove_dir_all(y.root.join("app/packages")).unwrap();
    std::fs::remove_dir_all(y.root.join("cache")).unwrap();
    let ran = y.eciton(&["run"]);
    assert_eq!((ran.out.as_str(), ran.err.contains("fetching")), ("greet with loud 1.1 and loud 2\n", true));
    let ran = y.eciton(&["update", "loud"]);
    assert!(ran.err.contains("loud 1.1.0 and 2.0.0 -> 1.1.0 and 2.1.0"), "{}", ran.err);
    assert_eq!(y.eciton(&["run"]).out, "greet with loud 1.1 and loud 2.1\n");
    // Nothing of it needs the net any more.
    std::fs::rename(y.root.join("loud"), y.root.join("away")).unwrap();
    std::fs::remove_dir_all(y.root.join("app/packages/loud")).unwrap();
    assert_eq!(y.eciton(&["run"]).out, "greet with loud 1.1 and loud 2.1\n");
    std::fs::rename(y.root.join("away"), y.root.join("loud")).unwrap();

    // Work of people does not get lost, and what was changed on the way is not taken.
    y.put("app/packages/loud/src/loud.etn", &says("mine"));
    assert!(y.eciton(&["fetch"]).err.contains("somebody changed files in packages/loud"));
    assert_eq!(y.read("app/packages/loud/src/loud.etn"), says("mine"));
    std::fs::remove_dir_all(y.root.join("app/packages/loud")).unwrap();
    assert_eq!(y.eciton(&["fetch"]).out, "3 packages are as eciton.lock says\n");
    let lock = y.read("app/eciton.lock");
    y.put("app/eciton.lock", &lock.replace("sha256:", "sha256:0"));
    assert!(y.eciton(&["run"]).err.contains("is not what eciton.lock says it is"));
    y.put("app/eciton.lock", &lock);

    // What does not work leaves everything as it was.
    let before = y.read("app/eciton.toml");
    y.release("bad", "1.0.0", &[("loud", "3.0.0")], &says("bad"));
    assert!(y.eciton(&["add", &at("bad")]).err.contains("has no version that is compatible with 3.0.0, which bad 1.0.0 needs. The newest are 2.1.0"));
    assert!(y.eciton(&["add", &at("nobody")]).err.contains("cannot fetch"));
    assert!(y.eciton(&["add", &format!("{}@4", at("loud"))]).err.contains("no version like 4.0.0"));
    y.put("app/packages/own/own.etn", &says("own"));
    y.release("own", "1.0.0", &[], &says("not own"));
    assert!(y.eciton(&["add", &at("own")]).err.contains("packages/own is there already, and not from Git"));
    assert_eq!((y.read("app/eciton.toml"), y.read("app/eciton.lock")), (before, lock));

    assert_eq!(y.eciton(&["remove", "greet"]).code, 0);
    assert!(!y.root.join("app/packages/greet").exists() && y.root.join("app/packages/own/own.etn").is_file());
    assert_eq!(y.eciton(&["remove", "loud"]).code, 0);
    assert_eq!((y.read("app/packages/own/own.etn"), y.root.join("app/packages/loud").exists()), (says("own"), false));

    // A package is a project too, without a main.
    let out = Command::new(tool()).args(["check", "greet"]).current_dir(&y.root).env("XDG_CACHE_HOME", y.root.join("cache")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    std::fs::remove_dir_all(&y.root).unwrap();
}

/// A package can be a folder that somebody works on, for everybody or only here.
#[test]
fn takes_packages_from_folders() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-folders", std::process::id())) };
    let says = |text: &str| format!("pub fn say() String, do: \"{text}\"\n");
    let package = |name: &str, needs: &str, code: &str| {
        y.put(&format!("{name}/eciton.toml"), &format!("[package]\nname = \"{name}\"\n\n[dependencies]\n{needs}"));
        y.put(&format!("{name}/src/{name}.etn"), code);
    };
    for v in ["1.0.0", "2.0.0"] { y.release("loud", v, &[], &says(&format!("loud {v}"))) }
    y.release("greet", "0.3.0", &[("loud", "1.0.0")], "import loud\n\npub fn say() String, do: \"greet with \" + loud.say()\n");
    package("app", "", "");
    y.put("app/src/main.etn", "import greet\nimport io\nimport loud\n\nfn main() do\n  io.print(greet.say(), \"and\", loud.say())\nend\n");
    let at = |name: &str| format!("file://{}/{name}", y.root.display());

    // With everything from Git, and then with one folder in place of what two of them need.
    assert_eq!(y.eciton(&["add", &at("greet")]).code, 0);
    assert_eq!(y.eciton(&["add", &at("loud")]).code, 0);
    assert_eq!(y.eciton(&["run"]).out, "greet with loud 1.0.0 and loud 2.0.0\n");
    let committed = (y.read("app/eciton.toml"), y.read("app/eciton.lock"));
    y.put("work/loud/eciton.toml", "[package]\nname = \"loud\"\n");
    y.put("work/loud/src/loud.etn", &says("my loud"));
    assert!(y.eciton(&["add", "--local", "../work"]).err.contains("../work has no eciton.toml"));
    assert!(y.eciton(&["add", "../work/loud"]).err.contains("`loud` is in eciton.toml already"));
    let ran = y.eciton(&["add", "--local", "../work/loud"]);
    assert_eq!((ran.code, ran.err.contains("write it into .gitignore")), (0, true), "{}", ran.err);
    assert_eq!(y.eciton(&["run"]).out, "greet with my loud and my loud\n");
    assert!(!y.root.join("app/packages/loud").exists() && !y.root.join("app/packages/greet/packages").exists());
    // A change there counts at once, and a mistake is shown where it is.
    y.put("work/loud/src/loud.etn", &says("louder"));
    assert_eq!(y.eciton(&["run"]).out, "greet with louder and louder\n");
    y.put("work/loud/src/loud.etn", "pub fn say() String, do: 1\n");
    let ran = y.eciton(&["run"]);
    assert!(ran.code == 1 && ran.err.contains("../work/loud/src/loud.etn:1:"), "{}", ran.err);
    y.put("work/loud/src/loud.etn", "pub fn say() String, do: panic(\"too loud\")\n");
    let ran = y.eciton(&["run"]);
    assert!(ran.err.contains("too loud") && ran.err.contains("../work/loud/src/loud.etn:1"), "{}", ran.err);

    // It can need more than the project does, also another version of what is there, and nothing of
    // that gets into what is committed.
    y.release("extra", "1.0.0", &[], &says("extra"));
    y.release("greet", "0.4.0", &[], &says("greet 0.4"));
    y.put("work/loud/eciton.toml", &format!("[package]\nname = \"loud\"\n\n[dependencies]\n{}{}", y.need("extra", "1.0.0"), y.need("greet", "0.4.0")));
    y.put("work/loud/src/loud.etn", "import extra\nimport greet\n\npub fn say() String, do: \"loud with \" + extra.say() + \", \" + greet.say()\n");
    let ran = y.eciton(&["run"]);
    assert_eq!(ran.out, "greet with loud with extra, greet 0.4 and loud with extra, greet 0.4\n", "{}", ran.err);
    assert!(y.root.join("app/packages/loud/packages/greet").is_dir());
    assert_eq!(y.eciton(&["run"]).err, "");
    let ran = y.eciton(&["fetch"]);
    assert_eq!((ran.code, ran.out.contains("loud is the folder ../work/loud")), (0, true), "{} {}", ran.out, ran.err);
    assert_eq!((y.read("app/eciton.toml"), y.read("app/eciton.lock")), committed);
    // `add` writes what others get, as if the folder was not there.
    y.release("more", "1.0.0", &[], &says("more"));
    assert_eq!(y.eciton(&["add", &at("more")]).code, 0);
    let lock = y.read("app/eciton.lock");
    assert!(lock.contains("more 1.0.0 ") && lock.contains("loud 2.0.0 ") && !lock.contains("extra") && !lock.contains("greet 0.4"), "{lock}");
    assert_eq!(y.eciton(&["remove", "more"]).code, 0);

    // A built program has it inside, and says so.
    let ran = y.eciton(&["build", ".", "../program"]);
    assert!(ran.code == 0 && ran.err.contains("`loud` in there is the folder ../work/loud"), "{}", ran.err);
    std::fs::rename(y.root.join("work"), y.root.join("away")).unwrap();
    let out = start_built(&y.root.join("program"), &[], &y.root);
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "greet with loud with extra, greet 0.4 and loud with extra, greet 0.4\n");
    let ran = y.eciton(&["run"]);
    assert!(ran.err.contains("there is no folder ../work/loud, where the package `loud` should be"), "{}", ran.err);
    assert_eq!(y.eciton(&["remove", "--local", "loud"]).code, 0);
    assert_eq!(y.eciton(&["run"]).out, "greet with loud 1.0.0 and loud 2.0.0\n");
    assert_eq!((y.read("app/eciton.toml"), y.read("app/eciton.lock")), committed);
    assert!(!y.root.join("app/eciton.local.toml").exists() && !y.root.join("app/packages/.local.lock").exists());
    std::fs::rename(y.root.join("away"), y.root.join("work")).unwrap();

    // For everybody: a folder in eciton.toml, which can need others beside it.
    package("words", "", &says("words"));
    package("pages", "words = { path = \"../words\" }\n", "import words\n\npub fn say() String, do: \"pages of \" + words.say()\n");
    package("site", "", "");
    y.put("site/src/main.etn", "import io\nimport pages\n\nfn main(), do: io.print(pages.say())\n");
    let site = |args: &[&str]| {
        let out = Command::new(tool()).args(args).current_dir(y.root.join("site/src")).env("XDG_CACHE_HOME", y.root.join("cache")).output().unwrap();
        (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    assert!(site(&["add", "../../nobody"]).1.contains("there is no folder ../../nobody"));
    assert!(site(&["add", "../../site"]).1.contains("this project is called `site` too"));
    assert!(site(&["add", "--local", "../../pages"]).1.contains("nobody here needs `pages`"));
    assert_eq!(site(&["add", "../../pages"]).1, "");
    assert!(y.read("site/eciton.toml").contains("pages = { path = \"../pages\" }"));
    assert_eq!(site(&["run", ".."]), ("pages of words\n".into(), String::new()));
    // Nothing had to be fetched, so there is nothing to keep.
    assert!(!y.root.join("site/packages").exists() && !y.root.join("site/eciton.lock").exists());
    assert_eq!(site(&["fetch"]).0, "pages is the folder ../pages\nwords is the folder ../words\n");

    // Whoever gets a package from Git does not have the folders of its author.
    for args in [&["init", "-q", "pages"][..], &["-C", "pages", "add", "-A"], &["-C", "pages", "commit", "-q", "-m", "1"], &["-C", "pages", "tag", "v1.0.0"]] { y.git(args) }
    let ran = y.eciton(&["add", &at("pages")]);
    assert!(ran.err.contains("pages 1.0.0 takes `words` from the folder ../words, which only its author has"), "{}", ran.err);
    assert_eq!((y.read("app/eciton.toml"), y.read("app/eciton.lock")), committed);
    std::fs::remove_dir_all(&y.root).unwrap();
}

#[test]
fn knows_which_eciton_a_project_needs() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-needs", std::process::id())) };
    y.put("app/src/main.etn", "import io\n\nfn main(), do: io.print(1)\n");
    let own = env!("CARGO_PKG_VERSION");
    y.put("app/eciton.toml", &format!("[package]\nname = \"app\"\neciton = \"{own}\"\n"));
    assert_eq!((y.eciton(&["run"]).out.as_str(), y.eciton(&["version"]).out.starts_with(&format!("eciton {own}"))), ("1\n", true));
    // A package that is too old, and then one that has a newer version.
    let hats = |version: &str, eciton: &str| {
        y.put("hats/eciton.toml", &format!("[package]\nname = \"hats\"\nversion = \"{version}\"\neciton = {eciton}\n"));
        y.put("hats/src/hats.etn", "pub fn all() Int, do: 1\n");
        y.git(&["init", "-q", "hats"]);
        y.git(&["-C", "hats", "add", "."]);
        y.git(&["-C", "hats", "commit", "-q", "-m", version]);
        y.git(&["-C", "hats", "tag", &format!("v{version}")]);
    };
    hats("1.0.0", "\"0.0.7\"");
    y.put("app/eciton.toml", &format!("[package]\nname = \"app\"\neciton = \"{own}\"\n\n[dependencies]\nhats = {{ git = \"file://{}/hats\", version = \"1.0.0\" }}\n", y.root.display()));
    let ran = y.eciton(&["update"]);
    assert!(ran.code == 1 && ran.err.contains(&format!("hats 1.0.0 is written for Eciton 0.0, and this is {own}. None of its versions is for this one yet")), "{}", ran.err);
    hats("2.0.0", &format!("[\"0.0.7\", \"{own}\"]"));
    let ran = y.eciton(&["update"]);
    assert!(ran.code == 1 && ran.err.contains("hats 2.0.0 is for this one: write `version = \"2.0.0\"` for it in eciton.toml"), "{}", ran.err);
    // The newest that works here, and not one for a later Eciton.
    hats("2.1.0", "[\"900.0\", \"901.0\"]");
    y.put("app/eciton.toml", &format!("[package]\nname = \"app\"\neciton = \"{own}\"\n"));
    let ran = y.eciton(&["add", &format!("file://{}/hats", y.root.display())]);
    assert!(ran.code == 0 && ran.err.contains("+ hats 2.0.0"), "{}", ran.err);
    hats("3.0.0", "[\"900.0\", \"901.0\"]");
    y.put("app/eciton.toml", &format!("[package]\nname = \"app\"\n\n[dependencies]\nhats = {{ git = \"file://{}/hats\", version = \"3.0.0\" }}\n", y.root.display()));
    let ran = y.eciton(&["update"]);
    assert!(ran.code == 1 && ran.err.contains("hats 3.0.0 is written for Eciton 900 and 901, and this is") && ran.err.contains("hats 2.0.0 is for this one"), "{}", ran.err);
    y.put("app/eciton.toml", "[package]\nname = \"app\"\neciton = \"0.0.7\"\n");
    let ran = y.eciton(&["run"]);
    assert!(ran.code == 1 && ran.err.starts_with(&format!("this is written for Eciton 0.0, and this is {own}")), "{}", ran.err);
    // If the right one is there, it takes over.
    y.put("data/eciton/0.0.9/eciton", "#!/bin/sh\necho old \"$@\"\n");
    Command::new("chmod").arg("+x").arg(y.root.join("data/eciton/0.0.9/eciton")).status().unwrap();
    let ran = y.eciton(&["run", ".", "x"]);
    assert_eq!((ran.out.as_str(), ran.err), ("old run . x\n", format!("this project uses Eciton 0.0.9, as eciton.toml says, and not {own}\n")));
    std::fs::remove_dir_all(&y.root).unwrap();
}

/// Whoever reads what a program prints can go away. The program goes on.
#[test]
fn goes_on_when_nobody_reads() {
    let mut child = Command::new(tool()).args(["run", "programs/crashes.etn"]).current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    drop((child.stdout.take(), child.stderr.take()));
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() { break Some(status) }
        if std::time::Instant::now() > until { break None }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let _ = child.kill();
    assert_eq!(status.expect("it hangs").code(), Some(0));
}

/// A built program needs neither Eciton nor its sources, and takes nothing from where it starts.
/// Runs a program that was just built. Another test that starts one at the same moment holds the new
/// file open for a while.
fn start_built(file: &std::path::Path, args: &[&str], folder: &std::path::Path) -> std::process::Output {
    loop {
        match Command::new(file).args(args).current_dir(folder).output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => std::thread::sleep(std::time::Duration::from_millis(5)),
            out => return out.unwrap(),
        }
    }
}

#[test]
fn builds_programs() {
    let eciton = || Command::new(tool());
    let folder = std::env::temp_dir().join(format!("eciton-run-{}-build", std::process::id()));
    let elsewhere = folder.join("elsewhere");
    std::fs::create_dir_all(elsewhere.join("src")).unwrap();
    let file = folder.join("project");
    let build = |from: &str| eciton().args(["build", from]).arg(&file).output().unwrap();
    let run = |args: &[&str]| start_built(&file, args, &elsewhere);
    // The second one has files that are no code, and nobody has them where it runs.
    for from in ["programs/project", "programs/assets"] {
        let out = build(from);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let wanted = eciton().args(["run", from]).output().unwrap();
        let own = run(&[]);
        assert_eq!((own.status, &own.stdout, &own.stderr), (wanted.status, &wanted.stdout, &wanted.stderr));
    }

    // The same program is the same file, whoever builds it.
    let twice = [0, 1].map(|_| {
        assert!(build("programs/own_rules.etn").status.success());
        std::fs::read(&file).unwrap()
    });
    assert!(twice[0] == twice[1]);

    // Over an older one, with words that Eciton itself would take, and a crash with its place.
    let code = "import io\nimport system\n\nfn main() do\n  io.print(system.args())\n  panic(\"no\")\nend\n";
    std::fs::write(folder.join("words.etn"), code).unwrap();
    assert!(build(folder.join("words.etn").to_str().unwrap()).status.success());
    let own = run(&["run", "--time", "x"]);
    assert_eq!(String::from_utf8_lossy(&own.stdout), "[\"run\", \"--time\", \"x\"]\n");
    assert_eq!(own.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&own.stderr).contains("words.etn:6"), "{}", String::from_utf8_lossy(&own.stderr));

    // Nobody can read the sources out of it, and it does not run without them because they are near.
    let made = std::fs::read(&file).unwrap();
    let has = |text: &str| made.windows(text.len()).any(|w| w == text.as_bytes());
    assert!(has("words.etn") && !has("io.print(system.args())") && !has("pub fn"));

    // What it did not make itself stays as it is.
    std::fs::remove_file(&file).unwrap();
    std::fs::write(&file, "mine").unwrap();
    let out = build("programs/project");
    assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("is there already"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine");
    std::fs::remove_dir_all(folder).unwrap();
}

/// With the Eciton of the other system, which only this version of it can be.
#[test]
fn builds_for_other_systems() {
    let folder = std::env::temp_dir().join(format!("eciton-run-{}-for", std::process::id()));
    let shelf = folder.join("eciton").join(env!("CARGO_PKG_VERSION"));
    std::fs::create_dir_all(&shelf).unwrap();
    let build = |args: &[&str]| {
        let out = Command::new(tool()).arg("build").args(args).arg("programs/fib.etn").arg(folder.join("fib")).current_dir(env!("CARGO_MANIFEST_DIR")).env("XDG_DATA_HOME", &folder).output().unwrap();
        (out.status.success(), String::from_utf8(out.stderr).unwrap())
    };
    let own = std::env::consts::ARCH;
    let other = if own == "x86_64" { "aarch64-linux" } else { "x86_64-linux" };
    let refuses = |args: &[&str], why: &str| {
        let (is_right, said) = build(args);
        assert!(!is_right && said.contains(why), "{args:?}: {said}");
    };
    refuses(&["--for", "windows"], "Eciton cannot build for `windows`, only for x86_64-linux and aarch64-linux");
    refuses(&["--for", other], &format!("ci/dist.py --install {other}` makes it"));
    // Its own system needs nothing else.
    assert!(build(&[&format!("--for={own}-linux")]).0);
    assert!(start_built(&folder.join("fib"), &[], &folder).status.success());

    let there = shelf.join(format!("eciton-{other}"));
    std::fs::write(&there, "no runtime").unwrap();
    refuses(&["--for", other], "has no runtime for programs in it");
    // An Eciton as `ci/dist.py` makes it, with these two runtimes.
    let puts = |whole: &[u8], small: &[u8]| {
        let packed = [whole, small].map(|data| {
            std::fs::write(folder.join("plain"), data).unwrap();
            Command::new("gzip").arg("-1c").arg(folder.join("plain")).output().unwrap().stdout
        });
        let lengths = [0, 1].map(|i| (packed[i].len() as u64).to_le_bytes());
        std::fs::write(&there, [b"eciton", &packed[0][..], &packed[1], &lengths[0], &lengths[1], b"eciton runtime 1"].concat()).unwrap();
    };
    let runtime = std::fs::read(env!("CARGO_BIN_EXE_eciton-rt")).unwrap();
    puts(&runtime, &runtime);
    refuses(&["--for", other], &format!("is no program for {other}"));
    // The number of the other processor stands here. Nobody can run this, but it is put together.
    let mut foreign = runtime;
    foreign[18] = if own == "x86_64" { 183 } else { 62 };
    puts(&foreign[..100_000], &foreign);
    refuses(&["--for", other], "is not of Eciton");
    puts(&foreign, &[&foreign[..], b"small"].concat());
    assert_eq!(build(&["--for", other]), (true, String::new()));
    let made = std::fs::read(folder.join("fib")).unwrap();
    assert!(made[18] == foreign[18] && made.ends_with(b"eciton bundle 4\n"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// A job in which the program ended is done by the next one, and one that crashes is tried again.
#[test]
fn keeps_jobs() {
    let code = r#"
import io
import jobs
import kv
import options
import sqlite
import system
import time

supervisor App(work: Work) do
  restart one
  child jobs.Worker(work, 1)
end

fn main() do
  io.print(start())
end

fn start() Result[Void, String] do
  is_first = system.args()[1] == "first"
  db = sqlite.open(system.args()[0])?
  queue: Queue[String] = jobs.queue(db, "q")?
  counts: Store[String, Int] = kv.store(db, "counts")?
  if is_first do
    jobs.add(queue, "a")?
  else
    # As if half a minute had gone by.
    call Run("update _jobs set starts = 0") on db?
  end
  spawn App(jobs.work(queue, job -> do
    io.print("begin", job)
    if is_first do time.sleep(time.infinity) end
    if kv.update(counts, job, n -> options.unwrap_or(n, 0) + 1)? < 2 do panic("not yet") end
    Ok()
  end))
  wait(queue)
end

fn wait(queue: Queue[String]) Result[Void, String] do
  if jobs.length(queue)? == 0 do return Ok() end
  time.sleep(20)
  wait(queue)
end
"#;
    use std::io::{BufRead, BufReader};
    let folder = std::env::temp_dir().join(format!("eciton-run-{}-jobs", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (file, db) = (folder.join("jobs.etn"), folder.join("jobs.db"));
    std::fs::write(&file, code).unwrap();
    let start = |mode: &str| { let mut c = Command::new(tool()); c.arg("run").args([&file, &db]).arg(mode).env_remove("LOG_FORMAT").env_remove("LOG_LEVEL"); c };
    let mut child = start("first").stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(line, "begin a\n");
    let out = start("again").output().unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "begin a\nbegin a\nOk()\n", "{err}");
    assert!(err.contains("warn  job has to be tried again queue=q job=1 reason=\"a task crashed: not yet"), "{err}");
}

#[test]
fn runs_the_tests_of_a_project() {
    for path in ["programs/project", "programs/shapes"] {
        let ran = eciton(&["test", path]);
        assert!(ran.code == 0 && ran.out.ends_with("1 passed, 0 failed\n"), "{}{}", ran.out, ran.err);
    }
}

/// In a test the clock can jump, however many threads there are, and elsewhere it cannot.
#[test]
fn pauses_the_clock() {
    for threads in ["1", "2", "8"] {
        for _ in 0..5 {
            let ran = eciton(&["test", "programs/clock", &format!("--threads={threads}")]);
            assert!(ran.code == 0 && ran.out.ends_with(" passed, 0 failed\n"), "{threads}: {}{}", ran.out, ran.err);
        }
    }
    let ran = eciton(&["run", "programs/clock"]);
    assert!(ran.code == 1 && ran.err.contains("`time.pause` only works in tests\n  at src/main.etn:"), "{}{}", ran.out, ran.err);
}

/// All of them, so a new one cannot be forgotten.
#[test]
fn runs_the_tests_of_the_examples() {
    let mut seen = 0;
    for folder in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/examples")).unwrap() {
        let path = format!("examples/{}", folder.unwrap().file_name().into_string().unwrap());
        let ran = eciton(&["test", &path]);
        assert!(ran.code == 0 && ran.out.ends_with(" passed, 0 failed\n") && !ran.out.ends_with("\n0 passed, 0 failed\n"), "{path}: {}{}", ran.out, ran.err);
        let ran = eciton(&["check", &path]);
        assert!(ran.code == 0 && ran.out.is_empty() && ran.err.is_empty(), "{path}: {}{}", ran.out, ran.err);
        seen += 1;
    }
    assert!(seen >= 5);
    let ran = eciton(&["run", "examples/log_report", "examples/log_report/samples/a.log", "examples/log_report/samples/b.log"]);
    assert!(ran.code == 0 && ran.out.starts_with("100 requests, "), "{}{}", ran.out, ran.err);
}

#[test]
fn gives_memory_back() {
    let ran = eciton(&["run", "--time", "programs/memory.etn"]);
    let used: usize = ran.err.trim_end().trim_end_matches(" MB").rsplit(' ').next().unwrap().parse().unwrap();
    assert!(ran.code == 0 && used < 80, "{}", ran.err);
}

/// Three wait for each other, and run out of patience almost at once. With several
/// threads, any of them can be the first to say so.
#[test]
fn deadlock() {
    let want = std::fs::read_to_string(format!("{}/tests/expected/deadlock.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let alone = eciton(&["run", "--threads=1", "programs/deadlock.etn"]);
    assert_eq!((alone.code, format!("{}--- errors\n{}", alone.out, alone.err)), (1, want));
    let ran = eciton(&["run", "--threads=4", "programs/deadlock.etn"]);
    assert!(ran.code == 1 && ran.err.contains("Pair did not answer"), "{}", ran.err);
}

/// Actors that crash, end and take each other along, while others send to them.
#[test]
fn survives_chaos() {
    for threads in 1..=8 {
        let ran = eciton(&["run", &format!("--threads={threads}"), "programs/chaos.etn"]);
        assert_eq!((ran.code, ran.out.as_str()), (0, "all 260 are done\n"), "{threads} threads: {}", ran.err);
    }
}

#[test]
fn shares_work_between_threads() {
    let ran = eciton(&["run", "--threads=4", "programs/parallel.etn"]);
    assert_eq!((ran.code, ran.out.as_str()), (0, "230209 primes\n"), "{}", ran.err);
}

/// Programs with very many actors are normal, so an idle one has to be small.
#[test]
fn keeps_idle_servers_small() {
    let used = |count: usize| {
        let code = format!("
import time

actor Idle(n: Int) do
  state count: Int = n

  on Get() Int, do: count
end

fn main() do
  for i in 1..{count} do
    spawn Idle(i)
  end
  time.sleep(1)
end
");
        let ran = run_code(&format!("idle{count}"), &code);
        assert_eq!(ran.code, 0, "{}", ran.err);
        ran.err.trim_end().trim_end_matches(" MB").rsplit(' ').next().unwrap().parse::<usize>().unwrap()
    };
    let bytes = (used(100_000) - used(1)) * 1024 * 1024 / 100_000;
    assert!(bytes < 1000, "{bytes} bytes for each");
}

/// A web server has an actor for every request, so nothing may stay of those that are gone.
#[test]
fn keeps_nothing_of_actors_that_are_gone() {
    let used = |count: usize| {
        let code = format!("
actor Once(n: Int) do
  on Take(text: String) do
    stop
  end
end

fn main() do
  for i in 1..{count} do
    one = spawn Once(i)
    monitor one
    cast Take(\"something\") on one
    # Without this, main can be far ahead of them on a busy computer.
    receive do
      Down(_, _) -> None
    end
  end
end
");
        let ran = run_code(&format!("gone{count}"), &code);
        assert_eq!(ran.code, 0, "{}", ran.err);
        ran.err.trim_end().trim_end_matches(" MB").rsplit(' ').next().unwrap().parse::<usize>().unwrap()
    };
    let (few, many) = (used(200_000), used(800_000)); // it would be 25 MB more
    assert!(many <= few + 3, "{few} MB for few, and {many} MB for many");
}

/// An endless loop in one actor leaves time for the others.
#[test]
fn interrupts_whoever_is_busy() {
    let ran = run_code("busy", "
import io
import time

fn spin(n: Int) do
  spin(n + 1)
end

fn loops() do
  while true do
    _ = 1
  end
end

fn main() do
  for _ in 1..50 do
    spawn spin(0)
    spawn loops()
  end
  time.sleep(20)
  io.print(\"still here\")
end
");
    assert_eq!((ran.code, ran.out.as_str()), (0, "still here\n"), "{}", ran.err);
}

#[test]
fn says_that_a_port_is_taken() {
    let ran = run_code("port", "
import http

fn route(_: Request) Response, do: http.status(404)

fn main() do
  taken = spawn HttpServer(0, route)
  http.serve(call Port on taken, route)
end
");
    assert!(ran.code == 1 && ran.err.contains("address already in use"), "{}", ran.err);
}

/// Whoever waited for room in its own mailbox would never make any.
#[test]
fn sends_itself_more_than_fits() {
    let ran = run_code("steps", r#"
import io
import time

actor Steps do
  state sum: Int = 0

  on Go(count: Int) do
    for n in 1..count do
      cast Add(n) on self
    end
  end

  on Add(n: Int), do: next with (sum: sum + n)
  on Sum Int, do: sum
end

fn main() do
  steps = spawn Steps()
  cast Go(100) on steps
  time.sleep(200)
  io.print(call Sum on steps)
end
"#);
    assert_eq!((ran.code, ran.out.as_str()), (0, "5050\n"), "{}", ran.err);
}

#[test]
fn survives_large_programs() {
    let sum = vec!["x"; 20_000].join(" + ");
    let ran = run_code("sum", &format!("import io\nfn main() do\n  x = 1\n  io.print({sum})\nend\n"));
    assert_eq!((ran.code, ran.out.as_str()), (0, "20000\n"), "{}", ran.err);
}

#[test]
fn sees_that_types_never_end() {
    let grow = |arg: &str| format!("fn grow[A](x: A, n: Int) do\n  if n > 0 do\n    grow({arg}, n - 1)\n  end\nend\nfn main() do\n  grow(1, 3)\nend\n");
    let nest = "import io\nstruct Nest[A] do\n  value: A\n  later: Option[Nest[List[A]]]\nend\nfn main() do\n  io.print(Nest(value: 1, later: None).value)\nend\n";
    for (name, code) in [("list", grow("[x]")), ("pair", grow("(x, x)")), ("nest", nest.into())] {
        let ran = run_code(name, &code);
        assert!(ran.code == 1 && ran.err.contains("needs itself with ever new types"), "{name}: {}", ran.err);
    }
}

/// Files are only written if they change, and those with a mistake never.
#[test]
fn formats_files() {
    let dir = std::env::temp_dir().join(format!("eciton-format-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("packages")).unwrap();
    for (name, code) in [("a.etn", "x=1"), ("b.etn", "x = 1\n"), ("c.etn", "x = = 1"), ("packages/d.etn", "x=1"), ("e.txt", "x=1")] { std::fs::write(dir.join(name), code).unwrap() }
    let run = |args: &[&str]| {
        let out = std::process::Command::new(tool()).arg("format").args(args).current_dir(&dir).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
    };
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    assert_eq!(run(&["--check"]), (1, "a.etn\n1 of 3 files need formatting\n".into()));
    assert_eq!(read("a.etn"), "x=1");
    assert_eq!(run(&[]), (1, "a.etn\n1 of 3 files changed\n".into()));
    assert_eq!((read("a.etn"), read("c.etn"), read("packages/d.etn")), ("x = 1\n".into(), "x = = 1".into(), "x=1".into()));
    assert_eq!(run(&["--check", "a.etn", "b.etn"]), (0, "0 of 2 files need formatting\n".into()));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The client is written here, as a program cannot send bytes that are no text.
#[test]
fn websocket() {
    use std::io::{BufRead, BufReader, Read, Write};
    let mut child = std::process::Command::new(tool()).args(["run", "programs/websocket.etn"])
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let mut port = String::new();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    out.read_line(&mut port).unwrap();
    let frame = |first: u8, data: &[u8]| {
        let mut all = vec![first, 0x80 | data.len() as u8, 9, 8, 7, 6];
        all.extend(data.iter().enumerate().map(|(i, b)| b ^ [9, 8, 7, 6][i % 4]));
        all
    };
    let hello = |path: &str| format!("GET {path} HTTP/1.1\r\nhost: h\r\nconnection: keep-alive, Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n");
    // Sends all of it at once, and reads until the other side is done.
    let ask = |path: &str, all: &[Vec<u8>]| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port.trim().parse::<u16>().unwrap())).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
        s.write_all(&[hello(path).into_bytes(), all.concat()].concat()).unwrap();
        let mut got = vec![];
        s.read_to_end(&mut got).unwrap();
        let end = got.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        (String::from_utf8(got[..end].to_vec()).unwrap(), got[end..].to_vec())
    };
    let bye = || frame(0x88, b"\x03\xe8");
    let (head, got) = ask("/echo", &[frame(0x81, b"hi"), frame(0x89, b"?"), frame(0x01, b"a"), frame(0x80, b"b"), bye()]);
    assert_eq!(head, "HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n");
    // The pong can overtake an answer, as another actor thinks about that.
    let has = |what: &[u8]| got.windows(what.len()).any(|w| w == what);
    assert!(has(b"\x8a\x01?") && got.ends_with(b"\x88\x02\x03\xe8"), "{got:?}");
    let (head, got) = ask("/quiet", &[frame(0x81, b"a"), frame(0x82, b"a")]);
    assert!(head.contains("\r\nsec-websocket-protocol: calm\r\n"));
    assert!(got.windows(4).any(|w| w == b"\x03\xebon"), "only strings: {got:?}");
    // The program closes, stops and crashes.
    assert_eq!(ask("/echo", &[frame(0x81, b"close")]).1, b"\x81\x03bye\x88\x02\x03\xe8");
    assert_eq!(ask("/echo", &[frame(0x81, b"bytes"), frame(0x81, b"leave")]).1, b"\x82\x03\x00\xff!\x88\x02\x03\xe8");
    assert_eq!(ask("/echo", &[frame(0x81, b"leave")]).1, b"\x88\x02\x03\xe8");
    assert_eq!(ask("/echo", &[frame(0x81, b"crash")]).1, b"\x88\x02\x03\xf3");
    assert_eq!(ask("/never", &[]).1, b"");
    // Those who hear about the end can still be about to say so.
    let (tell, told) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || out.lines().for_each(|l| tell.send(l.unwrap()).unwrap()));
    for _ in 0..2 { assert_eq!(told.recv_timeout(std::time::Duration::from_secs(10)).as_deref(), Ok("the socket is gone: normal")) }
    child.kill().unwrap();
    child.wait().unwrap();
    reader.join().unwrap();
    assert_eq!(told.try_iter().next(), None);
}

/// A connection that starts in the open, and goes on with TLS.
#[test]
fn goes_on_in_secret() {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
    use std::io::{Read, Write};
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tls");
    #[allow(deprecated)]
    let config = std::sync::Arc::new(rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from_pem_file(format!("{folder}/server.pem")).unwrap()], PrivateKeyDer::from_pem_file(format!("{folder}/server.key")).unwrap()).unwrap());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || for stream in listener.incoming() { let config = config.clone(); std::thread::spawn(move || {
        let mut stream = stream.unwrap();
        let mut asked = [0; 4];
        stream.read_exact(&mut asked).unwrap();
        // "open" says more than it should before the secret part begins.
        stream.write_all(if &asked == b"open" { b"S and more" } else { b"S" }).unwrap();
        let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(config).unwrap(), stream);
        let mut piece = vec![0; 200_000];
        if tls.write_all(b"hello").is_err() { return }
        while let Ok(n @ 1..) = tls.read(&mut piece) { tls.write_all(&piece[..n]).unwrap() }
    }); });
    let code = r#"
import bytes
import io
import strings
import tcp
import time

fn begin(how: Bytes, host: String, file: String) Result[Address[OpenConnection], String] do
  c = tcp.open("localhost", PORT)?
  call Write(how) on c?
  if how == b"good" do
    _ = call Read on c?
  end
  if how == b"open" do
    time.sleep(100)
  end
  call Secure(host, file) on c within 15_000?
  Ok(c)
end

fn long(text: String, times: Int) String
fn long(text, 0), do: text
fn long(text, times), do: long(text + text, times - 1)

fn count(c: Address[OpenConnection], n: Int) Result[Int, String] do
  match call Read(300) on c do
    Ok(Some(data)) -> count(c, n + bytes.length(data))
    _ -> Ok(n)
  end
end

fn talk() Result[Void, String] do
  c = begin(b"good", "localhost", "FOLDER/ca.pem")?
  io.inspect(call Read on c)
  call Write(b"secret") on c?
  io.inspect((call Read on c?, call IsQuiet on c))
  call Write(strings.bytes(long("0123456789", 14))) on c?
  io.print(count(c, 0)?)
  io.print(call Secure("localhost") on c)
  Ok()
end

fn main() do
  io.print(talk())
  for (how, host, file) in [(b"good", "example.com", "ca"), (b"good", "localhost", "other"), (b"good", "localhost", "none"), (b"open", "localhost", "ca")] do
    match begin(how, host, "FOLDER/#{file}.pem") do
      Ok(_) -> io.print("it trusts anybody")
      Err(why) -> io.print(strings.replace(why, "FOLDER/", ""))
    end
  end
end
"#;
    let ran = run_code("secret", &code.replace("PORT", &port.to_string()).replace("FOLDER", folder));
    let wanted = r#"Ok(Some(b"hello"))
(Some(b"secret"), true)
163840
Err("no secure connection to localhost: it is one already")
Ok()
no secure connection to example.com: invalid peer certificate: certificate not valid for name "example.com"; certificate is only valid for dnsname("localhost")
no secure connection to localhost: invalid peer certificate: unknownissuer
no secure connection to localhost: cannot read the certificates in none.pem: I/O error: No such file or directory (os error 2)
no secure connection to localhost: the other side did not wait for it, or is gone
"#;
    assert_eq!(ran.out, wanted, "{}", ran.err);
}

/// Mails over TLS, which a server has from the start or goes on with.
#[test]
fn sends_mail_over_tls() {
    use std::io::{Read, Write};
    use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
    fn talk(stream: &mut dyn ReadWrite, offers: &str) -> Vec<String> {
        let mut heard = vec![];
        let (mut line, mut byte, mut is_mail) = (vec![], [0], false);
        while let Ok(1) = stream.read(&mut byte) {
            line.push(byte[0]);
            if !line.ends_with(b"\r\n") { continue }
            let text = String::from_utf8(std::mem::take(&mut line)).unwrap().trim().to_string();
            let answer = match text.split(' ').next().unwrap() {
                "." => { is_mail = false; "250 kept" }
                _ if is_mail => continue,
                "EHLO" => offers,
                "AUTH" => "235 welcome",
                "DATA" => { is_mail = true; "354 go on" }
                "STARTTLS" => "220 go on",
                _ => "250 fine",
            };
            heard.push(text.clone());
            if stream.write_all(format!("{answer}\r\n").as_bytes()).is_err() || text == "STARTTLS" || text == "QUIT" { break }
        }
        heard
    }
    trait ReadWrite: Read + Write {}
    impl<T: Read + Write> ReadWrite for T {}
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tls");
    #[allow(deprecated)]
    let config = std::sync::Arc::new(rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from_pem_file(format!("{folder}/server.pem")).unwrap()], PrivateKeyDer::from_pem_file(format!("{folder}/server.key")).unwrap()).unwrap());
    let (tell, hear) = std::sync::mpsc::channel();
    let ports = [false, true].map(|is_tls| {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (config, tell) = (config.clone(), tell.clone());
        std::thread::spawn(move || for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut heard = vec![];
            if !is_tls {
                stream.write_all(b"220 hello\r\n").unwrap();
                heard = talk(&mut stream, "250-me\r\n250 STARTTLS");
            }
            let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(config.clone()).unwrap(), stream);
            if is_tls && tls.write_all(b"220 hello\r\n").is_err() { heard.push("no TLS".into()) }
            heard.push("--".into());
            heard.extend(talk(&mut tls, "250-me\r\n250 AUTH PLAIN"));
            tell.send(heard).unwrap();
        });
        port
    });
    let code = r#"
import io
import mail
import results

fn main() do
  letter = mail.Mail(from: "a@example.com", to: ["b@example.com"], subject: "Tea")
  for (url, file) in [("smtp://a:b@localhost:FIRST", "ca"), ("smtps://a:b@localhost:SECOND", "ca"), ("smtp://a:b@localhost:FIRST", "other"), ("smtps://a:b@localhost:SECOND", "other")] do
    place = results.unwrap(mail.from_url(url))
    # At home it would go without.
    security = if place.security == mail.Tls do mail.Tls else mail.StartTls end
    io.print(mail.send(letter, place with (security:, certificates: Some("FOLDER/#{file}.pem"))))
  end
end
"#;
    let ran = run_code("mail_tls", &code.replace("FIRST", &ports[0].to_string()).replace("SECOND", &ports[1].to_string()).replace("FOLDER", folder));
    let no = "Err(NotNow(\"no secure connection to localhost: invalid peer certificate: unknownissuer\"))";
    assert_eq!(ran.out, format!("Ok()\nOk()\n{no}\n{no}\n"), "{}", ran.err);
    let inside = ["--", "EHLO localhost", "AUTH PLAIN AGEAYg==", "MAIL FROM:<a@example.com>", "RCPT TO:<b@example.com>", "DATA", ".", "QUIT"];
    let next = || hear.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
    assert_eq!(next(), [&["EHLO localhost", "STARTTLS"][..], &inside].concat());
    assert_eq!(next(), inside);
    // Nothing is said to somebody who is not the one.
    assert_eq!(next(), ["EHLO localhost", "STARTTLS", "--"]);
    assert_eq!(next().last().unwrap(), "--");
}

/// A server with TLS in front of the one in `programs/websocket.etn`.
#[test]
fn websocket_over_tls() {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
    use std::io::{BufRead, BufReader, Read, Write};
    let mut child = std::process::Command::new(tool()).args(["run", "programs/websocket.etn"])
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let mut port = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let behind = format!("127.0.0.1:{}", port.trim());
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tls");
    #[allow(deprecated)]
    let config = rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from_pem_file(format!("{folder}/server.pem")).unwrap()], PrivateKeyDer::from_pem_file(format!("{folder}/server.key")).unwrap()).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let front = listener.local_addr().unwrap().port();
    let proxy = std::thread::spawn(move || {
        let (mut outside, mut inside) = (listener.accept().unwrap().0, std::net::TcpStream::connect(behind).unwrap());
        let mut tls = rustls::ServerConnection::new(config.into()).unwrap();
        while tls.is_handshaking() { tls.complete_io(&mut outside).unwrap(); }
        outside.set_nonblocking(true).unwrap();
        inside.set_nonblocking(true).unwrap();
        let mut piece = vec![0; 100_000];
        let mut out: Vec<u8> = vec![]; // for the inside
        loop {
            let mut is_idle = true;
            if tls.read_tls(&mut outside).is_ok_and(|n| n > 0) {
                is_idle = false;
                tls.process_new_packets().unwrap();
            }
            while let Ok(n @ 1..) = tls.reader().read(&mut piece) { out.extend(&piece[..n]) }
            if !out.is_empty() && let Ok(n) = inside.write(&out) { out.drain(..n); }
            if !tls.wants_write() {
                match inside.read(&mut piece[..10_000]) {
                    Ok(0) => break,
                    Ok(n) => { is_idle = false; tls.writer().write_all(&piece[..n]).unwrap() }
                    Err(_) => {}
                }
            }
            while tls.wants_write() && tls.write_tls(&mut outside).is_ok() { is_idle = false }
            if is_idle { std::thread::sleep(std::time::Duration::from_millis(1)) }
        }
        tls.send_close_notify();
        outside.set_nonblocking(false).unwrap();
        while tls.wants_write() { tls.write_tls(&mut outside).unwrap(); }
    });
    let code = r#"
import actors
import http
import io
import strings
import time

registry clients: Client

actor Client(socket: Address[WebSocket]) do
  on Received(text: String) do
    io.print(strings.length(text))
    if text == "a" do
      cast Send(long("0123456789", 16)) on socket
    elsif text != "bye" do
      cast Send("close") on socket
    end
  end

  on Down(_, reason) do
    io.print(reason)
    stop
  end
end

fn long(text: String, times: Int) String
fn long(text, 0), do: text
fn long(text, times), do: long(text + text, times - 1)

fn main() do
  match http.connect("wss://localhost:PORT/echo", socket -> spawn Client(socket) as clients("one")) do
    Ok(socket) -> do
      cast Send("a") on socket
      # It ends after it said how its socket went.
      wait()
    end
    Err(why) -> io.print(why)
  end
end

fn wait() do
  if actors.alive(clients("one")) do
    time.sleep(5)
    wait()
  end
end
"#.replace("PORT", &front.to_string());
    let file = std::env::temp_dir().join(format!("eciton-run-{}-wss.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let ran = |trusted: &str| {
        let out = Command::new(tool()).args(["run", file.to_str().unwrap()]).env("SSL_CERT_FILE", format!("{folder}/{trusted}.pem")).output().unwrap();
        String::from_utf8([out.stdout, out.stderr].concat()).unwrap()
    };
    // After the long text comes its echo, then `close` is answered with `bye`.
    assert_eq!(ran("ca"), "1\n655360\n3\nnormal\n");
    proxy.join().unwrap();
    std::fs::remove_file(file).unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
}

/// The system only tells what changes about a connection, so whatever is missed never
/// comes again. These are the cases where that could happen.
#[test]
fn misses_nothing_about_connections() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::time::Duration;
    let code = r##"
import http
import io
import results
import strings
import time

fn route(request: Request) Response
fn route(Request(path: ["big"], ..)), do: http.text(double("0123456789", 19))
fn route(Request(path: ["size"], ..) as request) do
  text = http.body_text(request) |> results.unwrap()
  http.text("#{strings.length(text)}")
end

fn route(_), do: http.text("hello")

fn double(text: String, times: Int) String
fn double(text, 0), do: text
fn double(text, times), do: double(text + text, times - 1)

fn burn(n: Int) Int
fn burn(0), do: 0
fn burn(n), do: burn(n - 1)

actor Busy() do
  on Go() do
    _ = burn(1_000_000_000_000)
  end
end

fn main() do
  running = spawn http.HttpServer(0, route)
  busy = spawn Busy()
  cast Go on busy
  io.print("#{call Port on running}")
  time.sleep(time.infinity)
end
"##;
    let file = std::env::temp_dir().join(format!("eciton-run-{}-news.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    for threads in ["--threads=1", "--threads=3"] {
        let mut child = Command::new(tool()).args(["run", threads, file.to_str().unwrap()]).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut port = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut port).unwrap();
        let open = || {
            let s = std::net::TcpStream::connect(("127.0.0.1", port.trim().parse::<u16>().unwrap())).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            s
        };
        let rest = |mut s: std::net::TcpStream| {
            let mut all = vec![];
            s.read_to_end(&mut all).unwrap();
            String::from_utf8(all).unwrap()
        };
        let get = |path: &str, more: &str| format!("GET {path} HTTP/1.1\r\nhost: h\r\n{more}\r\n");
        let last = "connection: close\r\n";
        // The end comes along with the request.
        for _ in 0..50 {
            let mut s = open();
            s.write_all(get("/", "").as_bytes()).unwrap();
            s.shutdown(std::net::Shutdown::Write).unwrap();
            assert!(rest(s).ends_with("hello"));
        }
        // Many requests at once, and one in two pieces after a while.
        let mut s = open();
        s.write_all(get("/", "").repeat(200).as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let one = get("/", last);
        s.write_all(&one.as_bytes()[..20]).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        s.write_all(&one.as_bytes()[20..]).unwrap();
        assert_eq!(rest(s).matches("hello").count(), 201);
        // Bodies around the size of what is read at once.
        for size in [65_400, 65_535, 65_536, 65_537, 131_072, 3_000_000] {
            let mut s = open();
            s.write_all(format!("POST /size HTTP/1.1\r\nhost: h\r\ncontent-length: {size}\r\n{last}\r\n{}", "a".repeat(size)).as_bytes()).unwrap();
            assert!(rest(s).ends_with(&format!("\r\n{size}")));
        }
        // Whoever reads late still gets everything.
        let mut s = open();
        s.write_all(get("/big", last).as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(rest(s).split("\r\n\r\n").nth(1).unwrap().len(), 10 << 19);
        child.kill().unwrap();
        child.wait().unwrap();
    }
    std::fs::remove_file(file).unwrap();
}

/// New certificates count without a restart, wrong ones do not, and nobody can keep a connection
/// that never gets secure.
#[test]
fn renews_certificates() {
    use rustls::pki_types::{CertificateDer, pem::PemObject};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::time::{Duration, Instant};
    let from = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tls");
    let dir = std::env::temp_dir().join(format!("eciton-run-{}-papers", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let put = |name: &str| for kind in ["pem", "key"] { std::fs::copy(format!("{from}/{name}.{kind}"), dir.join(format!("at.{kind}"))).unwrap(); };
    put("server");
    let file = dir.join("papers.etn");
    let code = "import http\nimport io\nimport time\n\nfn route(_: Request) Response do\n  time.sleep(300)\n  http.text(\"hello\")\nend\n\nfn main() do\n  web = spawn HttpsServer(0, route, http.Certificate(chain: \"DIR/at.pem\", key: \"DIR/at.key\"))\n  io.print(call Port on web)\n  time.sleep(time.infinity)\nend\n";
    std::fs::write(&file, code.replace("DIR", dir.to_str().unwrap())).unwrap();
    let mut child = Command::new(tool()).arg("run").arg(&file).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    let mut log = BufReader::new(child.stderr.take().unwrap());
    let mut port = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let port: u16 = port.trim().parse().unwrap();

    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from_pem_file(format!("{from}/ca.pem")).unwrap()).unwrap();
    #[allow(deprecated)]
    let config = std::sync::Arc::new(rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap()
        .with_root_certificates(roots).with_no_client_auth());
    let open = || {
        let tcp = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        rustls::StreamOwned::new(rustls::ClientConnection::new(config.clone(), "localhost".try_into().unwrap()).unwrap(), tcp)
    };
    type Line = rustls::StreamOwned<rustls::ClientConnection, std::net::TcpStream>;
    let ask = |s: &mut Line| {
        s.write_all(b"GET / HTTP/1.1\r\nhost: h\r\n\r\n").unwrap();
        let (mut got, mut some) = (vec![], [0; 1000]);
        while !got.ends_with(b"hello") {
            let n = s.read(&mut some).unwrap();
            assert!(n > 0, "{}", got.escape_ascii());
            got.extend(&some[..n]);
        }
        String::from_utf8(got).unwrap()
    };
    let is_from = |name: &str| {
        let mut s = open();
        ask(&mut s);
        s.conn.peer_certificates().unwrap()[0] == CertificateDer::from_pem_file(format!("{from}/{name}.pem")).unwrap()
    };
    let quiet = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut half = quiet.try_clone().unwrap();
    half.write_all(&[0x16, 3, 1, 2, 0]).unwrap(); // the beginning of a greeting
    let start = Instant::now();
    let mut old = open();
    ask(&mut old);
    assert!(is_from("server"));

    std::fs::write(dir.join("at.pem"), "nothing").unwrap();
    let mut said = String::new();
    while said.is_empty() {
        assert!(is_from("server"));
        // It looks once a second, and says so in time for the next request.
        std::thread::sleep(Duration::from_millis(1100));
        assert!(is_from("server"));
        log.read_line(&mut said).unwrap();
    }
    assert!(said.contains(" warn  the new certificate cannot be used, and the old one stays reason=\"cannot use the certificate in ") && said.contains("there is none"), "{said}");
    put("next");
    while !is_from("next") { assert!(start.elapsed() < Duration::from_secs(120)) }
    // Who was there before goes on.
    assert!(ask(&mut old).contains("keep-alive"));

    quiet.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    assert_eq!((&quiet).read(&mut [0; 9]).unwrap_or(0), 0);
    assert!(start.elapsed() > Duration::from_secs(9));

    // What is on its way at the end is answered, also if it is not secure yet.
    let mut last = open();
    std::thread::scope(|s| {
        let asked = s.spawn(|| ask(&mut old));
        while last.conn.is_handshaking() { last.conn.complete_io(&mut last.sock).unwrap(); }
        std::thread::sleep(Duration::from_millis(100));
        assert!(Command::new("kill").arg(child.id().to_string()).status().unwrap().success());
        assert!(asked.join().unwrap().contains("connection: close"));
    });
    // The end is said, and does not only happen.
    assert_eq!(old.read(&mut [0; 9]).unwrap(), 0);
    assert_eq!(child.wait().unwrap().code(), Some(0));
    std::fs::remove_dir_all(dir).unwrap();
}

/// One side of HTTP/2, only as much as the tests need. Headers go out as they are, without a table.
struct Http2 {
    line: Box<dyn ReadWrite>,
    came: Vec<u8>,
    room: usize, // so much data can be sent, by the window of the connection
    accepts: &'static str, // the header `accept-encoding`
}

trait ReadWrite: std::io::Read + std::io::Write {}
impl<T: std::io::Read + std::io::Write> ReadWrite for T {}

impl Http2 {
    fn new(mut line: Box<dyn ReadWrite>) -> Http2 {
        line.write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n").unwrap();
        let mut s = Http2 { line, came: vec![], room: 65_535, accepts: "" };
        s.send(4, 0, 0, &[]);
        s
    }

    fn send(&mut self, kind: u8, flags: u8, stream: u32, data: &[u8]) {
        let head = [&(data.len() as u32).to_be_bytes()[1..], &[kind, flags], &stream.to_be_bytes()].concat();
        self.line.write_all(&[&head, data].concat()).unwrap();
    }

    fn ask(&mut self, stream: u32, method: &str, path: &str, ends: bool) {
        let mut block = vec![];
        for (name, value) in [(":method", method), (":scheme", "http"), (":path", path), (":authority", "h"), ("accept-encoding", self.accepts)] {
            block.extend([&[0, name.len() as u8], name.as_bytes(), &[value.len() as u8], value.as_bytes()].concat());
        }
        self.send(1, 4 | ends as u8, stream, &block);
    }

    /// The next frame: its kind, its flags, its stream and what is in it. None at the end.
    fn next(&mut self) -> Option<(u8, u8, u32, Vec<u8>)> {
        let mut some = vec![0; 100_000];
        loop {
            if let Some((head, rest)) = self.came.split_at_checked(9) {
                let size = u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize;
                if rest.len() >= size {
                    let frame = (head[3], head[4], u32::from_be_bytes(head[5..].try_into().unwrap()), rest[..size].to_vec());
                    self.came.drain(..9 + size);
                    if frame.0 == 8 && frame.2 == 0 { self.room += u32::from_be_bytes(frame.3[..].try_into().unwrap()) as usize }
                    return Some(frame);
                }
            }
            match self.line.read(&mut some).unwrap() {
                0 => return None,
                n => self.came.extend(&some[..n]),
            }
        }
    }

    /// The headers and the body of an answer, and whether it came to its end. What else comes meanwhile is lost.
    fn answer(&mut self, stream: u32) -> (String, Vec<u8>, bool) {
        let (mut head, mut body) = (String::new(), vec![]);
        loop {
            let (kind, flags, of, data) = self.next().unwrap();
            if of != stream { continue }
            match kind {
                0 => body.extend(&data),
                1 => head = data.escape_ascii().to_string(),
                3 => return (head, body, false),
                _ => continue,
            }
            if flags & 1 != 0 { return (head, body, true) }
        }
    }
}

/// Clients that ask for the hash of a password and go away do not hold up whoever comes after them.
#[test]
fn computes_no_hashes_for_clients_that_left() {
    use std::io::{BufRead, BufReader, Read, Write};
    let code = r##"
import bytes
import crypto
import http
import io
import time

registry count: Count

actor Count() do
  state n: Int = 0
  on Add(), do: next with (n: n + 1)
  on Get() Int, do: n
end

fn route(request: Request) Response
fn route(Request(path: ["hash"], ..)) do
  key = crypto.derive_key("secret", b"salt", 600_000)
  cast Add on count("main")
  http.text("#{bytes.length(key)}")
end
fn route(_), do: http.text("#{call Get on count("main")}")

fn main() do
  spawn Count() as count("main")
  server = spawn HttpServer(0, route)
  io.print("#{call Port on server}")
  time.sleep(time.infinity)
end
"##;
    let file = std::env::temp_dir().join(format!("eciton-run-{}-left.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let mut child = Command::new(tool()).args(["run", file.to_str().unwrap()]).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut port = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let port = port.trim().parse::<u16>().unwrap();
    let begin = |data: &[u8]| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(50))).unwrap();
        s.write_all(data).unwrap();
        s
    };
    let ask = |path: &str| {
        let mut got = String::new();
        begin(format!("GET /{path} HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n").as_bytes()).read_to_string(&mut got).unwrap();
        assert!(got.starts_with("HTTP/1.1 200"), "{got}");
        got.rsplit("\r\n").next().unwrap().to_string()
    };
    // HTTP/2 without TLS: the preface, no settings, and `GET http /hash` as stream 1.
    let mut many = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n\0\0\0\x04\0\0\0\0\0\0\0\x0e\x01\x05\0\0\0\x01\x82\x86".to_vec();
    many.extend(b"\0\x05:path\x05/hash\0\x0a:authority\x01a");
    let len = many.len() - (24 + 9 + 9);
    many[24 + 9 + 2] = len as u8;
    // So many that all cores have work for far more than a second.
    let each = 40 * std::thread::available_parallelism().unwrap().get();
    let clients: Vec<_> = (0..each).flat_map(|i| {
        // Linux lets those wait for a second or three who come while too many others do, and then the first are still here.
        if i % 32 == 31 { std::thread::sleep(std::time::Duration::from_millis(10)) }
        [begin(b"GET /hash HTTP/1.1\r\nhost: a\r\n\r\n"), begin(&many)]
    }).collect();
    std::thread::sleep(std::time::Duration::from_millis(300));
    drop(clients);
    let length = ask("hash");
    let made: usize = ask("").parse().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(length, "32");
    assert!(made > 1 && made < each, "{made} hashes for {each} clients of each kind");
}

/// Everything a route can do, with HTTP/2: over TLS, where both sides agree on it, and without.
#[test]
fn speaks_http2() {
    use rustls::pki_types::{CertificateDer, pem::PemObject};
    use std::io::{BufRead, BufReader, Read, Write};
    let code = r##"
import actors
import bytes
import http
import io
import time

registry door: Door

# Whoever knocks waits until somebody opens.
actor Door() do
  state who: List[Caller[String]] = []
  state made: Int = 0

  on Knock() String from caller, do: next with (who: [caller | who])
  on Open(word: String) do
    for w in who do
      actors.reply(w, word)
    end
    next with (who: [])
  end
  on Tick(), do: next with (made: made + 1)
  on Made() Int, do: made
end

fn double(data: Bytes, times: Int) Bytes
fn double(data, 0), do: data
fn double(data, times), do: double(data + data, times - 1)

fn for_ever(out: Address[Stream]) Void do
  cast Send(double(b"x", 13)) on out
  cast Tick on door("main")
  for_ever(out)
end

fn route(request: Request) Response
fn route(Request(path: ["knock"], ..)), do: http.text(call Knock on door("main") within time.infinity)
fn route(Request(path: ["open"], ..)) do
  cast Open("come in") on door("main")
  http.status(204)
end
fn route(Request(path: ["made"], ..)), do: http.status(204) with (headers: [("x-made", "<#{call Made on door("main")}>")])
fn route(Request(path: ["crash"], ..)), do: panic("asked to")
fn route(Request(path: ["half"], ..)), do: http.stream("text/plain", out -> do
  cast Send(b"half") on out
  panic("in the middle")
end)
fn route(Request(path: ["news"], ..)), do: http.events(out -> do
  cast Send(http.event("fresh")) on out
  call Knock on door("main") within time.infinity
end)
fn route(Request(path: ["for_ever"], ..)), do: http.stream("text/plain", for_ever)
fn route(Request(path: ["long"], ..)), do: http.bytes(double(b"x", 13), "text/plain")
fn route(Request(path: ["pieces"], ..)), do: http.stream("text/plain", out -> do
  cast Send(double(b"x", 13)) on out
end)
fn route(Request(path: ["socket"], ..)), do: http.websocket(_ -> panic("nobody comes"))
fn route(Request(path: ["size"], ..) as request) do
  size = http.fold_body(request, 0, (size, piece) -> Ok(size + bytes.length(piece)))
  http.text("#{size}")
end
fn route(Request(method:, target:, ..)), do: http.text("#{method} #{target}")

fn main() do
  spawn Door() as door("main")
  papers = http.Certificate(chain: "tests/tls/server.pem", key: "tests/tls/server.key")
  plain = spawn HttpServer(0, route)
  secret = spawn HttpsServer(0, route, papers)
  io.print(call Port on plain)
  io.print(call Port on secret)
  time.sleep(time.infinity)
end
"##;
    let file = std::env::temp_dir().join(format!("eciton-run-{}-http2.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let mut child = Command::new(tool()).arg("run").arg(&file).current_dir(env!("CARGO_MANIFEST_DIR")).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap()).lines().map(|l| l.unwrap().parse::<u16>());
    let (plain, secret) = (out.next().unwrap().unwrap(), out.next().unwrap().unwrap());
    let open = |port: u16| {
        let tcp = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        tcp.set_read_timeout(Some(std::time::Duration::from_secs(60))).unwrap();
        tcp
    };
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from_pem_file(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tls/ca.pem")).unwrap()).unwrap();
    #[allow(deprecated)]
    let mut config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap()
        .with_root_certificates(roots).with_no_client_auth();
    let mut secure = |protocols: &[&[u8]]| {
        config.alpn_protocols = protocols.iter().map(|p| p.to_vec()).collect();
        let mut tls = rustls::StreamOwned::new(rustls::ClientConnection::new(config.clone().into(), "localhost".try_into().unwrap()).unwrap(), open(secret));
        while tls.conn.is_handshaking() { tls.conn.complete_io(&mut tls.sock).unwrap(); }
        tls
    };
    let both = secure(&[b"h2", b"http/1.1"]);
    assert_eq!(both.conn.alpn_protocol(), Some(&b"h2"[..]));
    let mut old = secure(&[b"http/1.1"]);
    old.write_all(b"GET /old HTTP/1.1\r\nhost: h\r\nconnection: close\r\n\r\n").unwrap();
    let mut got = String::new();
    old.read_to_string(&mut got).unwrap();
    assert!(got.starts_with("HTTP/1.1 200") && got.ends_with("GET /old"), "{got}");

    for line in [Box::new(open(plain)) as Box<dyn ReadWrite>, Box::new(both)] {
        let mut s = Http2::new(line);
        // The later one is answered first, and lets the other one go on.
        s.ask(1, "GET", "/knock", true);
        s.ask(3, "GET", "/a?b", true);
        let (head, body, _) = s.answer(3);
        assert!(head.starts_with("\\x88") && body == b"GET /a?b", "{head}");
        s.ask(5, "GET", "/open", true);
        // It may have been faster than the first one.
        let mut stream = 5;
        let first = loop {
            let (kind, flags, of, data) = s.next().unwrap();
            if of == 1 && kind == 0 && flags & 1 != 0 { break data }
            if of == stream && kind == 1 {
                stream += 2;
                s.ask(stream, "GET", "/open", true);
            }
        };
        assert_eq!(first, b"come in");

        s.ask(100_001, "GET", "/crash", true);
        assert_eq!(s.answer(100_001).1, b"Internal Server Error");
        s.ask(100_003, "GET", "/half", true);
        let (_, body, is_whole) = s.answer(100_003);
        assert!(b"half".starts_with(&body) && !is_whole);
        s.ask(100_005, "GET", "/socket", true);
        let (head, body, _) = s.answer(100_005);
        assert!(head.contains("426") && body == b"a WebSocket needs HTTP/1.1", "{head}");
        s.ask(100_007, "HEAD", "/a", true);
        let (head, body, _) = s.answer(100_007);
        assert!(head.starts_with("\\x88") && body.is_empty());

        // Both kinds of answers can be packed.
        s.accepts = "gzip";
        for (stream, path) in [(100_009, "/long"), (100_011, "/pieces")] {
            s.ask(stream, "GET", path, true);
            let (_, body, is_whole) = s.answer(stream);
            assert!(is_whole && body.starts_with(&[0x1f, 0x8b, 8]) && body.len() < 200, "{}", body.escape_ascii());
        }
        s.accepts = "";

        // A large body in as many pieces as there is room for.
        s.ask(100_013, "POST", "/size", false);
        let (mut room, mut left) = (1 << 20, 5_000_000);
        while left > 0 {
            let n = left.min(16_000);
            if room.min(s.room) >= n {
                (room, left, s.room) = (room - n, left - n, s.room - n);
                s.send(0, (left == 0) as u8, 100_013, &vec![1; n]);
                continue;
            }
            let (kind, _, of, data) = s.next().unwrap();
            if kind == 8 && of > 0 { room += u32::from_be_bytes(data.try_into().unwrap()) as usize }
        }
        assert_eq!(s.answer(100_013).1, b"Ok(5000000)");

        // Nobody makes more of a body than somebody reads.
        s.ask(100_015, "GET", "/for_ever", true);
        let mut got = 0;
        while got < 60_000 {
            let (kind, _, of, data) = s.next().unwrap();
            if kind == 0 && of == 100_015 { got += data.len() }
        }
        for i in 0..20 {
            s.ask(100_017 + i * 2, "GET", "/made", true);
            let head = s.answer(100_017 + i * 2).0;
            // Both connections count. A number that was there already is not spelled out again.
            let made = head.split(['<', '>']).nth(1).map(|n| n.parse::<usize>().unwrap());
            assert!(made.map_or(i > 0, |n| n < 100), "{head}");
        }
        s.send(3, 0, 100_015, &[0, 0, 0, 8]);
    }

    // At the end what has begun is answered, and events end so that a browser comes back.
    let mut s = Http2::new(Box::new(open(plain)));
    s.ask(1, "GET", "/news", true);
    s.ask(3, "POST", "/size", false);
    while !matches!(s.next().unwrap(), (0, _, 1, data) if data == b"data: fresh\n\n") {}
    let mut other = Http2::new(Box::new(open(plain)));
    assert!(Command::new("kill").arg(child.id().to_string()).status().unwrap().success());
    let (mut news_end, mut goodbyes) = (false, 0);
    while !news_end || goodbyes < 2 {
        let (kind, flags, of, _) = s.next().unwrap();
        news_end |= kind == 0 && of == 1 && flags & 1 != 0;
        goodbyes += (kind == 7) as u32;
    }
    // This one had nothing to wait for.
    while other.next().is_some() {}
    s.send(0, 1, 3, b"last");
    assert_eq!(s.answer(3).1, b"Ok(4)");
    while s.next().is_some() {}
    assert_eq!(child.wait().unwrap().code(), Some(0));
    std::fs::remove_file(file).unwrap();
}

/// Whoever gets an answer in time does not need the limit any more, and most are gone long before it.
#[test]
fn forgets_limits_that_nobody_needs() {
    let code = r##"
import files
import io
import options
import results
import strings

actor Echo do
  on Say(n: Int) Int, do: n
end

actor Asker(echo: Address[Echo]) do
  on Ask(n: Int) Int do
    cast Leave on self
    call Say(n) on echo within 600_000
  end

  on Leave, do: stop
end

fn held() Int do
  words = files.read("/proc/self/statm") |> results.unwrap |> strings.split(" ")
  results.unwrap(options.ok_or(strings.parse_int(words[1]), "a number")) * 4
end

fn rush(echo: Address[Echo], times: Int) do
  for n in 1..times do
    asker = spawn Asker(echo)
    _ = call Ask(n) on asker
  end
end

fn main() do
  echo = spawn Echo()
  rush(echo, 20_000)
  before = held()
  rush(echo, 200_000)
  more = held() - before
  io.print(if more < 8_000 do "fine" else "#{more} kB more" end)
end
"##;
    let file = std::env::temp_dir().join(format!("eciton-run-{}-limits.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let out = Command::new(tool()).args(["run", "--threads=2", file.to_str().unwrap()]).output().unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "fine\n", "{}", String::from_utf8_lossy(&out.stderr));
}

/// The allocator would keep what a rush needed for as long as the program runs.
#[test]
fn gives_memory_back_when_it_is_quiet() {
    let code = r##"
import io
import lists
import time

actor Holder(size: Int) do
  state items: List[Int] = lists.map(0..size, n -> n)

  on Count() Int, do: lists.length(items)

  on Leave() do
    stop
  end
end

fn main() do
  holders = lists.map(0..5_000, _ -> spawn Holder(500))
  total = holders |> lists.map(h -> call Count on h) |> lists.sum()
  io.print("#{total}")
  time.sleep(300)
  for h in holders do
    cast Leave on h
  end
  time.sleep(time.infinity)
end
"##;
    use std::io::{BufRead, BufReader};
    let file = std::env::temp_dir().join(format!("eciton-run-{}-quiet.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let mut child = Command::new(tool()).args(["run", file.to_str().unwrap()]).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
    // Without the file of Eciton itself, which the system can drop whenever it likes.
    let held = || {
        let all = std::fs::read_to_string(format!("/proc/{}/status", child.id())).unwrap();
        let kb = all.lines().find_map(|l| l.strip_prefix("RssAnon:")).unwrap();
        kb.trim().trim_end_matches(" kB").parse::<usize>().unwrap() / 1024
    };
    let most = held();
    std::thread::sleep(std::time::Duration::from_millis(3500));
    let left = held();
    child.kill().unwrap();
    child.wait().unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(!line.is_empty() && most > 40 && left < 20, "{line} {most} MB, and then {left} MB");
}

/// Whoever waits in the middle of a function for long keeps little, and goes on where it was.
#[test]
fn sleeps_with_little() {
    use std::io::{BufRead, BufReader};
    let code = r##"
import io
import lists
import strings
import tasks
import time

fn wait(n: Int) Int do
  name = "actor #{n}"
  parts = [n, n + 1, n + 2]
  time.sleep(12_000)
  lists.sum(parts) + strings.length(name)
end

fn main() do
  all = lists.map(1..20_000, n -> tasks.async(() -> wait(n)))
  time.sleep(100)
  io.print("they sleep")
  io.print(all |> lists.map(t -> results.unwrap(tasks.await(t, 60_000))) |> lists.sum())
end
"##.replace("import strings\n", "import results\nimport strings\n");
    let file = std::env::temp_dir().join(format!("eciton-run-{}-sleep.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let mut child = Command::new(tool()).args(["run", file.to_str().unwrap()]).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines().map(Result::unwrap);
    assert_eq!(lines.next().unwrap(), "they sleep");
    let held = || std::fs::read_to_string(format!("/proc/{}/status", child.id())).unwrap().lines().find_map(|l| l.strip_prefix("RssAnon:")?.trim().trim_end_matches(" kB").parse::<usize>().ok()).unwrap() / 1024;
    let (most, start) = (held(), std::time::Instant::now());
    let mut left = most;
    while left * 3 > most * 2 && start.elapsed().as_secs() < 10 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        left = held();
    }
    let sum = lines.next();
    child.wait().unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(most > 80 && left * 3 <= most * 2, "{most} MB, and then {left} MB");
    assert_eq!(sum.unwrap(), "600298894");
}

/// Asked to end, a program answers what it has begun, finishes the job it is at, and says goodbye.
#[test]
fn ends_well() {
    use std::io::{BufRead, BufReader, Read, Write};
    let start = |args: &[&str], patience: &str| {
        let mut child = Command::new(tool()).args(["run", "programs/ending.etn"]).args(args).env("ECITON_SHUTDOWN_TIMEOUT", patience)
            .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut port = String::new();
        out.read_line(&mut port).unwrap();
        (child, out, port.trim().parse::<u16>().unwrap())
    };
    let ask = |port: u16, more: &str| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        write!(s, "GET /{more}\r\n\r\n").unwrap();
        s
    };
    let end = |child: &std::process::Child| assert!(Command::new("kill").arg(child.id().to_string()).status().unwrap().success());

    let (mut child, mut out, port) = start(&[], "5000");
    let mut socket = ask(port, "socket HTTP/1.1\r\nhost: a\r\nupgrade: websocket\r\nconnection: upgrade\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==");
    let mut hello = [0; 512];
    let n = socket.read(&mut hello).unwrap();
    assert!(hello[..n].starts_with(b"HTTP/1.1 101"));
    let mut idle = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut page = ask(port, " HTTP/1.1\r\nhost: a");
    std::thread::sleep(std::time::Duration::from_millis(100));
    end(&child);
    let mut got = String::new();
    page.read_to_string(&mut got).unwrap();
    assert!(got.starts_with("HTTP/1.1 200") && got.contains("connection: close") && got.ends_with("written"), "{got}");
    assert_eq!(idle.read(&mut [0; 9]).unwrap_or(0), 0);
    let mut goodbye = [0; 4];
    socket.read_exact(&mut goodbye).unwrap();
    assert_eq!(goodbye, [0x88, 2, 3, 0xe9]); // 1001: it goes away
    socket.write_all(&[0x88, 0x82, 0, 0, 0, 0, 3, 0xe9]).unwrap();
    let mut said = String::new();
    out.read_to_string(&mut said).unwrap();
    // The letter that it was at got sent, and the many others stay for the next time.
    let sent = said.lines().filter(|l| l.starts_with("sent: ")).count();
    assert!((1..50).contains(&sent) && said.ends_with(&format!("diary: {} pages\n", sent + 1)), "{said}");
    assert_eq!(child.wait().unwrap().code(), Some(0));

    // One takes too long, and somebody has no patience.
    let (mut child, ..) = start(&["slow"], "200");
    end(&child);
    let mut said = String::new();
    child.stderr.take().unwrap().read_to_string(&mut said).unwrap();
    assert_eq!((said.as_str(), child.wait().unwrap().code()), ("[Slow was not done 200 ms after the program was asked to end. Stopped]\n", Some(1)));
    let (mut child, ..) = start(&["slow"], "60000");
    end(&child);
    std::thread::sleep(std::time::Duration::from_millis(100));
    end(&child);
    assert_eq!(child.wait().unwrap().code(), None);
}

/// What a program that goes on writes, line by line.
struct Lines(std::sync::mpsc::Receiver<String>);

impl Lines {
    fn of(from: impl std::io::Read + Send + 'static) -> Lines {
        let (to, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || std::io::BufRead::lines(std::io::BufReader::new(from)).map_while(Result::ok).all(|l| to.send(l).is_ok()));
        Lines(lines)
    }

    /// The lines up to this one.
    fn until(&self, end: &str) -> Vec<String> {
        let mut all = vec![];
        while all.last().is_none_or(|l| l != end) {
            all.push(self.0.recv_timeout(std::time::Duration::from_secs(120)).unwrap_or_else(|_| panic!("no `{end}` after {all:#?}")));
        }
        all
    }
}

#[test]
fn makes_projects() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-new", std::process::id())) };
    y.put("app/there/own.txt", "mine");
    for (flags, name, tests) in [(&[][..], "hello", 1), (&["--web"], "deep/shop", 2)] {
        let made = y.eciton(&[&["new"], flags, &[name]].concat());
        assert!(made.code == 0 && made.err.is_empty() && made.out.contains(&format!("  cd {name}\n")), "{}{}", made.out, made.err);
        let ran = y.eciton(&["test", name]);
        assert!(ran.code == 0 && ran.out.ends_with(&format!("{tests} passed, 0 failed\n")), "{}{}", ran.out, ran.err);
        assert_eq!(y.eciton(&["check", name]).err, "");
        assert_eq!(y.eciton(&["format", "--check", name]).code, 0);
        for file in ["Dockerfile", ".dockerignore", ".gitignore", "eciton.toml"] {
            let text = y.read(&format!("app/{name}/{file}"));
            assert!(!text.contains("app_name") && !text.contains("0.0"), "{text}");
        }
    }
    assert_eq!(y.eciton(&["run", "hello"]).out, "Hello, world!\n");
    assert_eq!(y.eciton(&["run", "hello", "Ada"]).out, "Hello, Ada!\n");
    // Nothing gets written over, and an import has to be able to say the name.
    for (name, why) in [
        ("there", "there is there already, and Eciton writes over nothing. Give another name\n"),
        ("My-Shop", "a project cannot be called `My-Shop`, as imports start with its name: it has small letters, digits and _, and starts with a letter. `my_shop` would do\n"),
        ("http", "`http` is a module of Eciton itself, so a project needs another name\n"),
    ] {
        let ran = y.eciton(&["new", name]);
        assert_eq!((ran.code, ran.err.as_str()), (1, why));
    }
    assert_eq!(std::fs::read_dir(y.root.join("app/there")).unwrap().count(), 1);
    std::fs::remove_dir_all(&y.root).unwrap();
}

/// What it answers and says on the way, in one piece.
fn typed(text: &str, args: &[&str]) -> (i32, String) {
    use std::io::{Read, Write};
    let (mut from, to) = std::io::pipe().unwrap();
    let mut child = Command::new(tool()).arg("repl").args(args).current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(std::process::Stdio::piped()).stdout(to.try_clone().unwrap()).stderr(to).spawn().unwrap();
    child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    let mut out = String::new();
    from.read_to_string(&mut out).unwrap();
    (child.wait().unwrap().code().unwrap(), out)
}

#[test]
fn answers_line_by_line() {
    let read = |file: &str| std::fs::read_to_string(format!("{}/tests/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for threads in ["--threads=1", "--threads=4"] {
        assert_eq!(typed(&read("repl.txt"), &[threads, "programs/project"]), (0, read("expected/repl.txt")), "{threads}");
    }
    assert_eq!(typed("system.exit(3)\n1\n", &[]), (3, String::new()));
}

#[test]
fn edits_lines_in_a_terminal() {
    use std::io::{Read, Write};
    use std::os::fd::{FromRawFd, OwnedFd};
    let (mut ours, mut theirs) = (0, 0);
    assert_eq!(unsafe { libc::openpty(&mut ours, &mut theirs, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0);
    let (mut ours, theirs) = unsafe { (std::fs::File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs)) };
    let mut child = Command::new(tool()).arg("repl").stdin(theirs.try_clone().unwrap()).stdout(theirs.try_clone().unwrap()).stderr(theirs).spawn().unwrap();
    let (mut seen, mut is_asked) = (String::new(), false);
    let mut some = [0; 1000];
    // Reading fails when nobody has the other side any more.
    while let Ok(n @ 1..) = ours.read(&mut some) {
        seen += &String::from_utf8_lossy(&some[..n]);
        if !is_asked && seen.contains("1> ") {
            is_asked = true;
            // Three times something else than what was typed at first: an older line that is changed, one
            // that is taken back, and one with letters taken out.
            ours.write_all(b"40 + 1\r\x1b[A\x7f2\rfn f(\x03\"\xc3\xa9xy\x7f\x1b[D\x7f\x05\"\r\x04").unwrap();
        }
    }
    let shown: Vec<_> = seen.lines().filter(|l| l.contains(" : ")).collect();
    assert_eq!((child.wait().unwrap().code(), shown), (Some(0), vec!["41 : Int", "42 : Int", "\"x\" : String"]), "{seen}");
}

#[test]
fn says_what_the_tests_came_to() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-coverage", std::process::id())) };
    y.put("app/eciton.toml", "[package]\nname = \"app\"\n\n[dependencies]\ngreet = { path = \"../greet\" }\n");
    y.put("greet/eciton.toml", "[package]\nname = \"greet\"\n");
    y.put("greet/src/greet.etn", "pub fn name() String, do: \"dear\"\n\npub fn other() Int, do: 1\n");
    y.put("app/src/main.etn", "import app.sizes\nimport io\n\nfn main() do\n  io.print(sizes.of(3))\nend\n");
    y.put("app/src/sizes.etn", r#"import greet
import lists

LIMIT = lists.length([1, 2])

pub fn of(n: Int) String
pub fn of(0), do: "nothing"
pub fn of(n) when n > LIMIT do
  early = if n > 100 do "huge" else "large" end
  early
end
pub fn of(_), do: greet.name()

# With several types it is still one function.
pub fn first[A](list: List[A]) Option[A] do
  match list do
    [one | _] -> Some(one)
    [] -> None
  end
end

pub fn all_of(list: List[Int]) List[Int], do: lists.map(list, n -> n / 0)

fn nobody() Int do

  1
end

pub fn sums(pairs: List[(Int, Int)]) List[Int], do: pairs |> lists.map((a, b) ->
  a + b)

pub actor Counter do
  state count: Int = 0
  on Start, do: next with (count: 1)
  on Add(n: Int) Int do
    if n < 0 do
      panic("é #{nobody()}")
    end
    reply count + n with (count: count + n)
  end
end
"#);
    y.put("app/tests/sizes_test.etn", r#"import app.sizes
import assert

test "sizes" do
  assert.equal(sizes.of(0), "nothing")
  assert.equal(sizes.of(5), "large")
  assert.equal(sizes.first([1]), Some(1))
  assert.equal(sizes.first(["a"]), Some("a"))
  assert.equal(sizes.sums([]), [])
end

test "ends early" do
  assert.equal(call Add(2) on (spawn sizes.Counter()), 3)
  sizes.all_of([1])
end
"#);
    let ran = y.eciton(&["test", "--coverage=src/sizes.etn", "--coverage=lcov.info"]);
    let shown = ran.out.split_once("1 failed\n").unwrap_or_else(|| panic!("{}{}", ran.out, ran.err)).1;
    assert_eq!((ran.code, shown), (1, r#"
src/sizes.etn: no test came to
   9 |   early = if n > 100 do "huge" else "large" end
     |                         ^
     |
  12 | pub fn of(_), do: greet.name()
     |
  18 |     [] -> None
     |
  26 |   1
     |
  30 |   a + b)
     |
  37 |       panic("é #{nobody()}")

what the tests came to
  src/main.etn     0 %  0 of 1 lines, and no test imports it
  src/sizes.etn   60 %  9 of 15 lines, 4 of 8 branches
  together        56 %  9 of 16 lines, 4 of 8 branches
"#), "{}", ran.err);
    let lcov = std::fs::read_to_string(y.root.join("app/lcov.info")).unwrap();
    assert!(lcov.contains("app/src/sizes.etn\nDA:7,1\nDA:9,0\nDA:10,1\n") && lcov.ends_with("BRF:8\nBRH:4\nLF:15\nLH:9\nend_of_record\n"), "{lcov}");
    let ran = y.eciton(&["test", "--coverage=src/size.etn"]);
    assert_eq!((ran.code, ran.out, ran.err), (1, String::new(), "there is no src/size.etn in this project. `--coverage=src` shows the lines of all files\n".into()));
}

#[test]
fn runs_some_of_the_tests() {
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-some-tests", std::process::id())) };
    for app in ["app", "other"] { y.put(&format!("{app}/eciton.toml"), &format!("[package]\nname = \"{app}\"\nversion = \"0.1.0\"\n")) }
    y.put("app/src/sizes.etn", "pub fn two() Int, do: 2\n");
    y.put("app/tests/a_test.etn", "import app.sizes\nimport assert\n\ntest \"a guest comes\" do\n  assert.equal(sizes.two(), 2)\nend\n\ntest \"a guest (or two) goes\" do\nend\n");
    y.put("app/tests/deep/b_test.etn", "test \"a cook comes\" do\nend\n");
    y.put("app/tests/broken_test.etn", "test \"never\" do\n  missing()\nend\n");
    y.put("other/tests/c_test.etn", "test \"elsewhere\" do\nend\n");
    y.put("loose/tests/d_test.etn", "test \"without a toml\" do\nend\n");
    let (a, b) = ("tests/a_test.etn\n", "tests/deep/b_test.etn\n");
    let (comes, goes, cook) = ("  ok      a guest comes\n", "  ok      a guest (or two) goes\n", "  ok      a cook comes\n");
    let good = |args: &[&str], want: String| {
        let ran = y.eciton(&[&["test"], args].concat());
        assert_eq!((ran.code, ran.out, ran.err), (0, want, String::new()), "{args:?}");
    };
    // Mistakes in other files do not matter.
    good(&["tests/a_test.etn"], format!("{a}{comes}{goes}2 passed, 0 failed\n"));
    good(&["./tests/deep/../deep/b_test.etn", "tests/a_test.etn", "tests/a_test.etn"], format!("{b}{cook}{a}{comes}{goes}3 passed, 0 failed\n"));
    good(&["tests/a_test.etn", "tests/deep/b_test.etn", "--only=comes"], format!("{a}{comes}{b}{cook}2 passed, 0 failed\n"));
    good(&["--only=(or two)", "tests/a_test.etn"], format!("{a}{goes}1 passed, 0 failed\n"));
    good(&["--only=cook", "--only=goes", "tests/a_test.etn", "tests/deep/b_test.etn"], format!("{a}{goes}{b}{cook}2 passed, 0 failed\n"));
    good(&["../other/tests/c_test.etn"], "tests/c_test.etn\n  ok      elsewhere\n1 passed, 0 failed\n".into());
    good(&["../loose/tests/d_test.etn"], "tests/d_test.etn\n  ok      without a toml\n1 passed, 0 failed\n".into());
    let bad = |args: &[&str], why: &str| {
        let ran = y.eciton(&[&["test"], args].concat());
        assert_eq!((ran.code, ran.out, ran.err), (1, String::new(), format!("{why}\n")), "{args:?}");
    };
    bad(&["tests/a_test.etn", "--only=nobody"], "no test has \"nobody\" in its name");
    bad(&["tests/a_test.etn", "--only=x", "--only=A guest", "--coverage"], "no test has \"x\" or \"A guest\" in its name");
    bad(&["tests/z_test.etn"], "there is no tests/z_test.etn");
    bad(&["src/sizes.etn"], "src/sizes.etn is no file with tests: their names end in _test.etn");
    bad(&["tests/a_test.etn", "."], ". is a folder, and `eciton test` takes one folder or several files");
    bad(&["tests/a_test.etn", "../other/tests/c_test.etn"], "../other/tests/c_test.etn belongs to another project than tests/a_test.etn");
    assert_eq!(y.eciton(&["test", "--only="]).code, 2);
    let ran = y.eciton(&["test", "tests/a_test.etn", "--only=comes", "--coverage"]);
    assert!(ran.code == 0 && ran.out.starts_with(&format!("{a}{comes}1 passed, 0 failed\n")) && ran.out.contains("src/sizes.etn  100 %"), "{}{}", ran.out, ran.err);
}

#[test]
fn says_where_the_time_goes() {
    use std::io::Read;
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-profile", std::process::id())) };
    y.put("busy.etn", r#"import io
import lists
import time

fn fib(n: Int) Int
fn fib(n) when n < 2, do: n
fn fib(n), do: fib(n - 1) + fib(n - 2)

fn below(n: Int) Int do
  found = lists.map([n], one -> 1 + fib(one))
  lists.length(found)
end

actor Worker do
  on Work(n: Int) Int, do: 1 + below(n)
end

fn main() do
  io.print(call Work(36) on (spawn Worker()) within 100000)
  time.sleep(time.infinity)
end
"#);
    let mut child = Command::new(tool()).args(["run", "--profile=busy.folded", "busy.etn"]).current_dir(&y.root)
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    Lines::of(child.stdout.take().unwrap()).until("2");
    assert!(Command::new("kill").args(["-INT", &child.id().to_string()]).status().unwrap().success());
    let mut err = String::new();
    child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
    child.wait().unwrap();
    // What it says about shares is only sure where nearly everything is.
    let row = |name: &str| {
        let line = err.lines().find(|l| l.ends_with(name)).unwrap_or_else(|| panic!("no {name} in {err}"));
        let shares: Vec<f64> = line.split_whitespace().collect::<Vec<_>>().windows(2).filter(|w| w[1] == "%").map(|w| w[0].parse().unwrap()).collect();
        (shares[0], shares[1])
    };
    let (fib, below, handler) = (row("  fib  busy.etn:5"), row("  below  busy.etn:9"), row("  Worker.Work  busy.etn:15"));
    assert!(fib.0 > 50.0 && fib.1 >= fib.0 && below.0 < 10.0 && below.1 > 50.0 && handler.0 < 10.0 && handler.1 >= below.1, "{err}");
    let stacks = std::fs::read_to_string(y.root.join("busy.folded")).unwrap();
    // Through the library, and a function value that is called from there.
    assert!(stacks.lines().any(|l| l.starts_with("Worker;Worker.Work busy.etn:15;below busy.etn:9;lists.map") && l.contains(";below -> busy.etn:10;fib busy.etn:5;fib busy.etn:5")), "{stacks}");
}

#[test]
fn starts_again_when_a_file_changes() {
    use std::process::{Child, Stdio};
    /// It would go on for ever after a mistake in here.
    struct Watching(Child);
    impl Drop for Watching {
        fn drop(&mut self) { let _ = Command::new("kill").arg(self.0.id().to_string()).stderr(Stdio::null()).status(); }
    }
    let y = Yard { root: std::env::temp_dir().join(format!("eciton-run-{}-watch", std::process::id())) };
    let start = |command: &str| -> (Watching, Lines, Lines) {
        let mut child = Command::new(tool()).args([command, "--watch", "app"]).current_dir(&y.root).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (out, err) = (Lines::of(child.stdout.take().unwrap()), Lines::of(child.stderr.take().unwrap()));
        (Watching(child), out, err)
    };
    let end = |mut child: Watching| {
        assert!(Command::new("kill").arg(child.0.id().to_string()).status().unwrap().success());
        assert_eq!(child.0.wait().unwrap().code(), Some(0));
    };
    // The port shows that the one before is gone. It takes its time.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    y.put("app/eciton.toml", "[package]\nname = \"app\"\n\n[dependencies]\ngreet = { path = \"../greet\" }\n");
    y.put("app/src/main.etn", &format!(r#"import app.words
import assets
import files
import greet
import http
import io
import time

fn route(_: Request) Response, do: http.status(204)

actor Last do
  on Shutdown() do
    time.sleep(200)
    io.print("bye")
  end
end

fn main() do
  spawn Last()
  spawn HttpServer({port}, route)
  io.print(words.hello(), greet.name(), assets.text("name.txt"), maps.keys(assets.folder("pages")))
  results.unwrap(files.write("app/own.txt", "a file of its own does not count"))
  time.sleep(time.infinity)
end
"#).replace("import time\n", "import maps\nimport results\nimport time\n"));
    y.put("app/src/words.etn", "pub fn hello() String, do: \"hello\"\n");
    y.put("app/src/nobody.etn", "");
    y.put("app/name.txt", "you");
    y.put("app/pages/a.html", "");
    y.put("greet/eciton.toml", "[package]\nname = \"greet\"\n");
    y.put("greet/src/greet.etn", "pub fn name() String, do: \"dear\"\n");
    let (child, out, err) = start("run");
    out.until("hello dear you [\"a.html\"]");
    y.put("app/src/nobody.etn", "no");
    // Many editors write another file and give it the name.
    y.put("app/src/.words.new", "pub fn hello() String, do: \"hi\"\n");
    std::fs::rename(y.root.join("app/src/.words.new"), y.root.join("app/src/words.etn")).unwrap();
    assert_eq!(out.until("hi dear you [\"a.html\"]").len(), 2);
    assert_eq!(err.until("watch: src/words.etn has changed, so the program starts again").len(), 1);
    // With mistakes the old one goes on, whether they are in a file or because it is gone.
    y.put("app/src/words.etn", "pub fn hello() String, do: 1\n");
    err.until("watch: src/words.etn has changed, but there are mistakes. The program from before goes on");
    std::fs::remove_file(y.root.join("app/src/words.etn")).unwrap();
    err.until("watch: src/words.etn has changed, but there are mistakes. The program from before goes on");
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
    y.put("app/src/words.etn", "pub fn hello() String, do: \"hey\"\n");
    assert_eq!(out.until("hey dear you [\"a.html\"]"), ["bye", "hey dear you [\"a.html\"]"]);
    // Packages in folders, and files that are a part of the program.
    y.put("greet/src/greet.etn", "pub fn name() String, do: \"old\"\n");
    out.until("hey old you [\"a.html\"]");
    y.put("app/name.txt", "friend");
    out.until("hey old friend [\"a.html\"]");
    y.put("app/pages/deep/b.html", "");
    out.until("hey old friend [\"a.html\", \"deep/b.html\"]");
    err.0.try_iter().for_each(drop);
    end(child);
    out.until("bye");

    // Tests run again, also for a new one. A program can end, and one can begin with mistakes.
    y.put("app/tests/words_test.etn", "import app.words\nimport assert\n\ntest \"greets\" do\n  assert.is_true(words.hello() == \"hey\")\nend\n");
    let (child, out, err) = start("test");
    out.until("1 passed, 0 failed");
    err.until("watch: the tests run again when a file changes");
    y.put("app/tests/more/new_test.etn", "test \"nothing\" do\nend\n");
    out.until("2 passed, 0 failed");
    end(child);
    // Only one file, which starts again when what it imports changes.
    let mut one = Watching(Command::new(tool()).args(["test", "--watch", "--only=greets", "app/tests/words_test.etn"]).current_dir(&y.root).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap());
    let out = Lines::of(one.0.stdout.take().unwrap());
    out.until("1 passed, 0 failed");
    y.put("app/tests/words_test.etn", "import app.words\nimport assert\n\ntest \"greets\" do\n  assert.is_true(words.hello() == \"hey\")\nend\n\ntest \"greets twice\" do\nend\n");
    out.until("2 passed, 0 failed");
    end(one);
    y.put("app/src/main.etn", "fn main(), do: missing()\n");
    let (child, out, err) = start("run");
    err.until("watch: this has mistakes, and starts when a file changes");
    y.put("app/src/main.etn", "import io\n\nfn main(), do: io.print(1)\n");
    out.until("1");
    err.until("watch: the program ended with 0, and starts again when a file changes");
    // Texts, and a language that is new.
    y.put("app/locales/id.yaml", "hello: Halo\n");
    y.put("app/src/main.etn", "import io\nimport lists\nimport texts\n\nfn main(), do: io.print(lists.map(texts.offered(), texts.hello))\n");
    out.until("[\"Halo\"]");
    y.put("app/locales/id.yaml", "hello: Hai\n");
    out.until("[\"Hai\"]");
    y.put("app/locales/en.yaml", "hello: Hi\n");
    out.until("[\"Hi\", \"Hai\"]");
    end(child);
    std::fs::remove_dir_all(&y.root).unwrap();
}

/// Every piece of code in docs/ and in the comments of the library is right, and no link is dead.
#[test]
fn docs_are_right() {
    let ran = eciton(&["docs", "--check", "."]);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
}

#[test]
fn docs_find_mistakes() {
    let root = std::env::temp_dir().join(format!("eciton-docs-test-{}", std::process::id()));
    let put = |file: &str, text: &str| {
        std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        std::fs::write(root.join(file), text).unwrap();
    };
    put("eciton.toml", "[package]\nname = \"shop\"\n");
    put("src/main.etn", "import shop.prices\nimport io\nfn main() do\n  io.print(prices.total(1, 2))\nend\n");
    put("src/prices.etn", "# What things cost.\n\n## All of it.\n##\n## ```eciton\n## #| import shop.prices\n## prices.total(2, 3)  # => 6\n## prices.total(2, 3)  # => 7\n## ```\npub fn total(price: Int, count: Int) Int, do: price * count\n\nfn hidden() Int, do: 1 # --ignore\n");
    put("README.md", "# Shop\n\n```eciton shop.etn \"One line\"\nio.print(\"b\")      # => b\n```\n\n[there](nowhere.md) and [here](#shop), `lists.map`, `prices`\n\n```eciton\nx = 1 + \"a\"\n```\n\n```eciton\nio.print(1 + y)  # error: `y` is not defined\n```\n\n```eciton\nio.print(\"a\")\n```\n\n```output\na\n```\n\n```\nnot looked at\n```\n");
    let to = root.join("site");
    let ran = eciton(&["docs", root.to_str().unwrap(), to.to_str().unwrap()]);
    let read = |file: &str| std::fs::read_to_string(to.join(file)).unwrap();
    let (index, module, code) = (read("index.html"), read("modules/prices.html"), read("source/modules/prices.html"));
    // It can be written again, but not over something else.
    let again = eciton(&["docs", root.to_str().unwrap(), to.to_str().unwrap()]);
    let other = eciton(&["docs", root.to_str().unwrap(), root.join("src").to_str().unwrap()]);
    std::fs::remove_dir_all(&root).unwrap();
    let lines: Vec<&str> = ran.err.lines().filter(|l| l.contains(": ")).collect();
    assert_eq!(ran.code, 1);
    assert_eq!(lines.len(), 3, "{}", ran.err);
    assert!(lines[0].starts_with("README.md:10: "), "{}", ran.err);
    assert!(ran.err.contains("### total(price, count) {#total} on the page modules/prices: this prints\n6\n6\nand not\n6\n7"), "{}", ran.err);
    assert!(ran.err.contains("README.md:7: nothing is at nowhere"), "{}", ran.err);
    assert!(index.contains("<a href=\"library/lists.html#map\"><code>lists.map</code></a>"), "{index}");
    assert!(module.contains("href=\"../library/builtins.html#Int\"") && module.contains("href=\"#total\"") && !module.contains("fn hidden") && !module.contains("#| "), "{module}");
    assert!(index.contains("<div class=\"file\">shop.etn</div>") && index.contains("<figcaption>Listing 1: One line</figcaption>"), "{index}");
    assert!(module.contains("href=\"../source/modules/prices.html#L10\"") && code.contains("id=\"L10\""), "{module}");
    assert_eq!(again.err, ran.err);
    assert!(other.err.contains("something else is in there"), "{}", other.err);
}

/// Half of those who wait give up while the reply is on its way. None may get lost, or be there twice.
#[test]
fn replies_only_to_those_who_still_wait() {
    let code = r#"import actors
import io
import lists
import random
import tasks
import time

actor Pool(n: Int) do
  state free: Int = n
  state waiting: List[Caller[Int]] = []

  on Take Int from caller do
    if free == 0 do
      next with (waiting: waiting + [caller])
    elsif actors.reply(caller, free) do
      next with (free: free - 1)
    else
      next  # whoever has given up already takes nothing
    end
  end

  on Give do
    match hand_over(waiting) do
      Some(rest) -> next with (waiting: rest)
      None -> next with (waiting: [], free: free + 1)
    end
  end

  on Free Int, do: free
end

fn hand_over(waiting: List[Caller[Int]]) Option[List[Caller[Int]]]
fn hand_over([]), do: None
fn hand_over([first | rest]), do: if actors.reply(first, 1) do Some(rest) else hand_over(rest) end

fn work(pool: Address[Pool]) Int do
  for i in 1..1000 do
    call Take on pool within time.infinity
    if i % 50 == 0 do
      time.sleep(1)
    end
    cast Give on pool
  end
  1000
end

fn hurry(pool: Address[Pool]) Int do
  time.sleep(random.int(0, 100))
  n = call Take on pool within random.int(1, 3)
  cast Give on pool
  n
end

fn main() do
  pool = spawn Pool(3)
  patient = lists.map(1..20, _ -> tasks.async(() -> work(pool)))
  hasty = lists.map(1..1000, _ -> tasks.async(() -> hurry(pool)))
  io.print(patient |> lists.map(t -> tasks.await(t, time.infinity)) |> lists.all(r -> r == Ok(1000)))
  for t in hasty do
    _ = tasks.await(t, time.infinity)
  end
  io.print(call Free on pool)
end
"#;
    let ran = run_code("race", code);
    assert_eq!((ran.out.as_str(), ran.code), ("true\n3\n", 0), "{}", ran.err);
}

#[test]
fn a_slow_listener_holds_back_nobody() {
    let ran = run_code("slow-listener", r#"
import io
import tables
import time
import topics

NUMBERS: Topic[Int] = topics.topic("numbers")

fn until(is_so: fn() Bool) do
  if not is_so() do
    time.sleep(5)
    until(is_so)
  end
end

fn main() do
  heard: Table[Int, Bool] = tables.new()
  others: Table[Int, Bool] = tables.new()
  gate: Table[String, Bool] = tables.new()
  topics.watch(NUMBERS, n -> do
    until(() -> tables.has_key(gate, "open"))
    tables.put(heard, n, true)
  end)
  topics.watch(NUMBERS, n -> tables.put(others, n, true))
  topics.publish(NUMBERS, 0)
  time.sleep(20)
  for n in 1..3000 do
    topics.publish(NUMBERS, n)
    if n % 500 == 0 do
      until(() -> tables.has_key(others, n))
    end
  end
  io.print(tables.length(others), tables.length(heard))
  tables.put(gate, "open", true)
  until(() -> tables.has_key(heard, 3000))
  # The one that it was busy with, and the newest.
  io.print(tables.length(heard), tables.has_key(heard, 0), tables.has_key(heard, 2000), tables.has_key(heard, 2001))
end
"#);
    assert_eq!(ran.out, "3001 0\n1001 true false true\n", "{}", ran.err);
    assert_eq!(ran.err.matches("a listener is too slow, and loses the oldest values topic=numbers").count(), 1, "{}", ran.err);
}

/// Nobody can know that it does not end just before.
#[test]
fn whoever_monitors_too_late_hears_it_too() {
    let ran = run_code("too-late", r#"
import io
import time

actor Room do
  on Get Int, do: 1
end

registry rooms: Room

fn work() do
end

fn main() do
  worker = spawn work()
  time.sleep(20)
  monitor worker
  receive do
    Down(who, reason) -> io.print(who == worker, reason)
  end
  monitor rooms("none")
  receive do
    Down(who, reason) -> io.print(who == rooms("none"), reason)
  end
end
"#);
    assert_eq!((ran.out.as_str(), ran.code), ("true it has ended already\ntrue nobody is registered as rooms(\"none\")\n", 0), "{}", ran.err);
}

/// Runs `code` in a terminal of its own, waits for each text, and then types what stands beside it. Gives everything that
/// it wrote, and whether the terminal is as it was before.
fn in_a_terminal(name: &str, code: &str, steps: &[(&str, &[u8])], ends: Option<i32>) -> (String, bool) {
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::process::CommandExt;
    let (mut ours, mut theirs) = (0, 0);
    let size = libc::winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 };
    assert_eq!(unsafe { libc::openpty(&mut ours, &mut theirs, std::ptr::null_mut(), std::ptr::null(), &size) }, 0);
    let (mut ours, theirs) = unsafe { (std::fs::File::from_raw_fd(ours), std::fs::File::from_raw_fd(theirs)) };
    let settings = || unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        libc::tcgetattr(theirs.as_raw_fd(), &mut t);
        (t.c_iflag, t.c_oflag, t.c_lflag, t.c_cc)
    };
    let before = settings();
    let file = std::env::temp_dir().join(format!("eciton-terminal-{}-{name}.etn", std::process::id()));
    std::fs::write(&file, code).unwrap();
    let mut command = Command::new(tool());
    command.arg("run").arg(&file).stdin(theirs.try_clone().unwrap()).stdout(theirs.try_clone().unwrap()).stderr(theirs.try_clone().unwrap());
    unsafe { command.pre_exec(|| { libc::setsid(); libc::ioctl(0, libc::TIOCSCTTY as _, 0); Ok(()) }) };
    let mut child = command.spawn().unwrap();
    drop(command);
    let (send, came) = std::sync::mpsc::channel();
    let mut from = ours.try_clone().unwrap();
    std::thread::spawn(move || {
        let mut part = [0; 4096];
        while let Ok(n @ 1..) = from.read(&mut part) { if send.send(part[..n].to_vec()).is_err() { return } }
    });
    let mut all = vec![];
    let mut at = 0;
    for (wanted, typed) in steps {
        loop {
            let text = String::from_utf8_lossy(&all[at..]).into_owned();
            if text.contains(wanted) { break }
            all.extend(came.recv_timeout(std::time::Duration::from_secs(30)).unwrap_or_else(|_| panic!("{name}: no {wanted:?} in {text:?}")));
        }
        at = all.len();
        if typed.is_empty() {
            let size = libc::winsize { ws_row: 30, ws_col: 100, ws_xpixel: 0, ws_ypixel: 0 };
            unsafe { libc::ioctl(ours.as_raw_fd(), libc::TIOCSWINSZ, &size) };
        }
        ours.write_all(typed).unwrap();
    }
    if let Some(signal) = ends { unsafe { libc::kill(child.id() as i32, signal) }; }
    child.wait().unwrap();
    let is_as_before = settings() == before;
    // Nobody has the other side any more, so this ends after the last text.
    drop(theirs);
    while let Ok(part) = came.recv_timeout(std::time::Duration::from_secs(30)) { all.extend(part) }
    std::fs::remove_file(file).unwrap();
    (String::from_utf8_lossy(&all).replace("\r\n", "\n"), is_as_before)
}

const KEYS: &str = r##"
import io
import terminal
import time

actor App(terminal: Address[Terminal]) do
  on Key(key: Key) do
    io.write("#{key};\n")
    match key do
      Ctrl("c") -> cast Close on terminal
      Char("!") -> panic("no luck")
      _ -> None
    end
  end
  on Pasted(text: String), do: io.write("pasted #{text};\n")
  on Mouse(mouse: Mouse), do: io.write("#{mouse};\n")
  on Resized(size: Size), do: io.write("#{size};\n")
end

fn main() do
  io.print("hidden", terminal.read_secret("Password: "), terminal.is_terminal(), terminal.size())
  io.print(terminal.run(terminal.Settings(full_screen: true, mouse: true), t -> do
    # Nobody else can have it now.
    _ = tasks.async(() -> io.write("#{terminal.open(t -> spawn App(t))}\n"))
    spawn App(t)
  end))
end
"##;

#[test]
fn gives_every_key_to_an_app() {
    let code = &KEYS.replace("import time\n", "import tasks\n");
    let start: [(&str, &[u8]); 2] = [("Password: ", b"tea 1\r"), ("another actor", b"a\xc3\xa9 \r\x7f\t\x1b[Z\x1b[A\x1bOB\x1b[1;5C\x1b[5~\x1b[3~\x1bOP\x1b[24~\x1bx\x14\x1b[<0;3;2M\x1b[<65;1;1M")];
    let more: [(&str, &[u8]); 6] = [
        ("ScrollDown", b"\x1b[200~two\rlines\x03\x1b[201~"), ("pasted two", b"\x1b"), ("Escape", b"\xe8\x8c"), ("", b"\xb6"), ("茶", b""), ("Size { rows: 30, columns: 100 }", b"\x03"),
    ];
    let (out, is_as_before) = in_a_terminal("keys", code, &[&start[..], &more].concat(), None);
    assert!(is_as_before, "{out}");
    assert!(!out.contains("tea 1\n\"") && out.contains("hidden Ok(\"tea 1\") true Some(Size { rows: 24, columns: 80 })"), "{out}");
    let keys: Vec<&str> = out.split(";\n").map(|k| k.rsplit('\n').next().unwrap()).collect();
    let want = [
        "Char(\"a\")", "Char(\"é\")", "Char(\" \")", "Enter", "Backspace", "Tab", "BackTab", "ArrowUp", "ArrowDown", "ArrowRight", "PageUp", "Delete", "Function(1)", "Function(12)", "Alt(\"x\")", "Ctrl(\"t\")",
        "Mouse { kind: Press, row: 1, column: 2, button: LeftButton }", "Mouse { kind: ScrollDown, row: 0, column: 0, button: NoButton }", "lines\u{3}", "Escape", "Char(\"茶\")", "Size { rows: 30, columns: 100 }", "Ctrl(\"c\")",
    ];
    assert_eq!(keys[..want.len()], want, "{out}");
    let (_, after) = out.split_once("\x1b[?1049l").expect("the usual screen again");
    assert_eq!(after, "Ok()\n");

    // Whatever happens, the terminal is as before.
    let (out, is_as_before) = in_a_terminal("crash", code, &[start[0], ("another actor", b"!")], None);
    assert!(is_as_before && out.ends_with("\x1b[?1049lErr(\"the app crashed: no luck\")\n"), "{out}");
    let (out, is_as_before) = in_a_terminal("signal", code, &[start[0], ("another actor", b"a"), ("Char", b"b")], Some(libc::SIGTERM));
    assert!(is_as_before && out.contains("\x1b[?1049l"), "{out}");
    let (out, is_as_before) = in_a_terminal("asking", code, &[("Password: ", b"x")], Some(libc::SIGINT));
    assert!(is_as_before, "{out}");
}

/// What a terminal with the keyboard protocol of kitty sends.
#[test]
fn says_when_a_key_goes_up() {
    let code = &KEYS.replace("io.print(\"hidden\", terminal.read_secret(\"Password: \"), terminal.is_terminal(), terminal.size())", "")
        .replace("mouse: true", "mouse_moves: true, releases: true").replace("import time\n", "import tasks\n");
    let typed = b"\x1b[119;;119u\x1b[119;1:2;119u\x1b[119;1:3u\x1b[97;2;65u\x1b[97;2:3u\x1b[1;1:1A\x1b[1;1:3A\x1b[5;1:3~\x1b[13u\x1b[13;1:3u\x1b[9;2u\x1b[97;3u\
        \x1b[57441;2u\x1b[57441;1:3u\x1b[<35;3;2M\x1b[<32;3;2M\x1b[<2;1;1M\x1b[<2;1;1m\x1b[99;5u";
    let (out, is_as_before) = in_a_terminal("releases", code, &[("another actor", typed)], None);
    assert!(is_as_before && out.contains("\x1b[>27u") && out.contains("\x1b[<u"), "{out}");
    let keys: Vec<&str> = out.split(";\n").map(|k| k.rsplit('\n').next().unwrap()).collect();
    let want = [
        "Char(\"w\")", "Char(\"w\")", "Released(Char(\"w\"))", "Char(\"A\")", "Released(Char(\"a\"))", "ArrowUp", "Released(ArrowUp)", "Released(PageUp)", "Enter", "Released(Enter)", "BackTab", "Alt(\"a\")",
        "Mouse { kind: Move, row: 1, column: 2, button: NoButton }", "Mouse { kind: Move, row: 1, column: 2, button: LeftButton }",
        "Mouse { kind: Press, row: 0, column: 0, button: RightButton }", "Mouse { kind: Release, row: 0, column: 0, button: RightButton }", "Ctrl(\"c\")",
    ];
    assert_eq!(keys[..want.len()], want, "{out}");
}

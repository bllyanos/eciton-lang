//! Takes what a program sends to a collector of OpenTelemetry.
#![allow(dead_code)]

use std::process::Command;

/// Takes everything that programs send to a collector.
pub struct Collector {
    pub at: String,
    pub came: std::sync::Arc<std::sync::Mutex<Vec<(String, serde_json::Value)>>>,
}

impl Collector {
    pub fn new() -> Collector {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        let came: std::sync::Arc<std::sync::Mutex<Vec<_>>> = Default::default();
        let all = came.clone();
        std::thread::spawn(move || for stream in listener.incoming() {
            let all = all.clone();
            std::thread::spawn(move || {
                let mut from = BufReader::new(stream.unwrap());
                loop {
                    let mut head = String::new();
                    while !head.ends_with("\r\n\r\n") { if from.read_line(&mut head).unwrap_or(0) == 0 { return } }
                    let size = head.lines().find_map(|l| l.strip_prefix("content-length: ")).unwrap().parse().unwrap();
                    let mut body = vec![0; size];
                    from.read_exact(&mut body).unwrap();
                    all.lock().unwrap().push((head.split(' ').nth(1).unwrap().into(), serde_json::from_slice(&body).unwrap()));
                    write!(from.get_mut(), "HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n").unwrap();
                }
            });
        });
        Collector { at, came }
    }

    pub fn run(&self, file: &str, env: &[(&str, &str)]) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_amerta")).args(["run", file]).env("OTEL_EXPORTER_OTLP_ENDPOINT", &self.at).envs(env.iter().copied()).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    }

    /// Everything of one kind: `/v1/traces`, then the names of the three levels.
    pub fn all(&self, path: &str, [a, b, c]: [&str; 3]) -> Vec<serde_json::Value> {
        let list = |v: &serde_json::Value, name: &str| v[name].as_array().cloned().unwrap_or_default();
        let came = self.came.lock().unwrap();
        came.iter().filter(|r| r.0 == path).flat_map(|r| list(&r.1, a)).flat_map(|r| list(&r, b)).flat_map(|r| list(&r, c)).collect()
    }
}

pub fn attribute(of: &serde_json::Value, name: &str) -> String {
    of["attributes"].as_array().unwrap().iter().find(|a| a["key"] == name).map_or(String::new(), |a| a["value"].as_object().unwrap().values().next().unwrap().to_string().trim_matches('"').into())
}

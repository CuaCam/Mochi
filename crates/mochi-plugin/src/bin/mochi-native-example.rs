//! Reference native plugin and test fixture. It implements the JSON-lines protocol
//! documented in docs/PLUGIN_DEVELOPMENT.md. Behaviour can be altered through a
//! `mode.txt` file next to the executable (used by the integration tests).

use std::io::{BufRead, Write};

fn main() {
    let mode = std::fs::read_to_string("mode.txt").unwrap_or_default();
    let mode = mode.trim();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    let mut say = |text: &str| {
        let _ = writeln!(out, "{}", serde_json::json!({"type": "request", "cmd": "say", "text": text}));
        let _ = out.flush();
    };
    for line in stdin.lock().lines().map_while(Result::ok) {
        let v: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        match v.get("type").and_then(|t| t.as_str()) {
            Some("hello") => {
                if mode == "silent" {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                }
                let api = if mode == "bad_api" { "9.0" } else { "1.0" };
                let id = if mode == "bad_id" { "someone.else" } else { "native.example" };
                println!("{}", serde_json::json!({"type": "hello", "api": api, "id": id}));
                let _ = std::io::stdout().flush();
            }
            Some("event") => match v.get("name").and_then(|n| n.as_str()) {
                Some("ping") => say("pong"),
                Some("forbidden") => {
                    println!("{}", serde_json::json!({"type": "request", "cmd": "action", "name": "run"}));
                    let _ = std::io::stdout().flush();
                }
                Some("flood") => (0..500).for_each(|_| say("spam")),
                Some("garbage") => {
                    println!("this is not json");
                    let _ = std::io::stdout().flush();
                }
                Some("huge") => {
                    println!("{}", "x".repeat(200_000));
                    let _ = std::io::stdout().flush();
                }
                Some("crash") => std::process::exit(3),
                _ => {}
            },
            Some("shutdown") => return,
            _ => {}
        }
    }
}

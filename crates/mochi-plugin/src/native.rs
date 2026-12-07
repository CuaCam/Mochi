//! Native plugins as separate processes speaking JSON lines over stdio.
//!
//! What this does and does not protect (also in docs/PLUGIN_DEVELOPMENT.md):
//! * the plugin has no access to the host's memory or objects; it can only send
//!   requests, each checked against the user's grants;
//! * a crash, hang or garbage output affects only that process, which the host kills;
//! * it does NOT sandbox the plugin from the operating system: the process runs
//!   with the user's own OS privileges. That is why native plugins need an
//!   explicit, separate user authorisation.

use crate::manifest::{Manifest, Permission};
use crate::{Command, HOST_API, MAX_COMMANDS_PER_CALL};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command as Proc, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(2);
pub const MAX_LINE: usize = 64 * 1024;
/// A plugin that breaks the rules this many times is killed.
pub const MAX_VIOLATIONS: u32 = 5;

#[derive(Debug, thiserror::Error)]
pub enum NativeError {
    #[error("plugin executable {0} is missing or outside the plugin folder")]
    BadEntry(PathBuf),
    #[error("failed to start plugin: {0}")]
    Spawn(std::io::Error),
    #[error("plugin did not complete the handshake: {0}")]
    Handshake(String),
    #[error("plugin API {0} is not compatible with the host")]
    Incompatible(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeState {
    Running,
    /// The process exited or closed its pipe on its own.
    Crashed,
    /// The host stopped it for misbehaving.
    Killed,
}

enum Incoming {
    Line(String),
    TooLong,
    Closed,
}

pub struct NativePlugin {
    pub id: String,
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Incoming>,
    granted: BTreeSet<Permission>,
    state: NativeState,
    violations: u32,
}

#[derive(Deserialize)]
struct Hello {
    #[serde(rename = "type")]
    ty: String,
    api: String,
    id: String,
}

fn reader_thread(stdout: impl Read + Send + 'static, tx: mpsc::Sender<Incoming>) {
    std::thread::spawn(move || {
        let mut r = BufReader::new(stdout);
        loop {
            let mut buf = Vec::new();
            // Read at most MAX_LINE+1 bytes per line so a plugin cannot exhaust memory.
            let n = (&mut r).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut buf);
            match n {
                Ok(0) | Err(_) => {
                    let _ = tx.send(Incoming::Closed);
                    return;
                }
                Ok(_) => {
                    if buf.len() > MAX_LINE {
                        let _ = tx.send(Incoming::TooLong);
                        return;
                    }
                    let line = String::from_utf8_lossy(&buf).trim().to_string();
                    if !line.is_empty() && tx.send(Incoming::Line(line)).is_err() {
                        return;
                    }
                }
            }
        }
    });
}

/// Resolve the entry inside the plugin folder, refusing symlink escapes.
fn resolve_entry(dir: &Path, entry: &str) -> Result<PathBuf, NativeError> {
    let full = dir.join(entry);
    let bad = || NativeError::BadEntry(full.clone());
    let canon = full.canonicalize().map_err(|_| bad())?;
    let root = dir.canonicalize().map_err(|_| bad())?;
    if !canon.starts_with(&root) || !canon.is_file() {
        return Err(bad());
    }
    Ok(canon)
}

impl NativePlugin {
    /// Start the plugin and complete the handshake. `granted` must come from the grant store.
    pub fn spawn(dir: &Path, manifest: &Manifest, granted: BTreeSet<Permission>) -> Result<NativePlugin, NativeError> {
        let exe = resolve_entry(dir, &manifest.entry)?;
        // Linux reports ETXTBSY ("text file busy") if another thread of this process still has the
        // freshly written executable open for writing (e.g. an installer copying a plugin); that is
        // transient, so retry briefly instead of failing the plugin.
        let mut attempt = 0;
        let mut child = loop {
            let r = Proc::new(&exe)
                .current_dir(dir)
                .env_clear()
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn();
            match r {
                Err(e) if e.raw_os_error() == Some(26) && attempt < 10 => {
                    attempt += 1;
                    std::thread::sleep(Duration::from_millis(30));
                }
                other => break other.map_err(NativeError::Spawn)?,
            }
        };
        let stdout = child.stdout.take().expect("piped");
        let stdin = child.stdin.take().expect("piped");
        let (tx, rx) = mpsc::channel();
        reader_thread(stdout, tx);
        let mut p = NativePlugin { id: manifest.id.clone(), child, stdin, rx, granted, state: NativeState::Running, violations: 0 };

        let hello = serde_json::json!({"type": "hello", "host_api": format!("{}.{}", HOST_API.0, HOST_API.1), "granted": p.granted});
        if let Err(e) = p.write_json(&hello) {
            p.kill();
            return Err(NativeError::Handshake(e.to_string()));
        }
        let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
        let reply = {
            let left = deadline.saturating_duration_since(Instant::now());
            match p.rx.recv_timeout(left) {
                Ok(Incoming::Line(l)) => l,
                Ok(_) | Err(RecvTimeoutError::Disconnected) => {
                    p.kill();
                    return Err(NativeError::Handshake("plugin closed its output".into()));
                }
                Err(RecvTimeoutError::Timeout) => {
                    p.kill();
                    return Err(NativeError::Handshake("timed out".into()));
                }
            }
        };
        let ok = serde_json::from_str::<Hello>(&reply).ok().filter(|h| h.ty == "hello" && h.id == manifest.id);
        let Some(h) = ok else {
            p.kill();
            return Err(NativeError::Handshake("invalid hello".into()));
        };
        let compatible = h.api.split_once('.').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))).map(|(maj, min)| maj == HOST_API.0 && min <= HOST_API.1).unwrap_or(false);
        if !compatible {
            p.kill();
            return Err(NativeError::Incompatible(h.api));
        }
        Ok(p)
    }

    pub fn state(&self) -> NativeState {
        self.state
    }

    fn write_json(&mut self, v: &serde_json::Value) -> std::io::Result<()> {
        let mut line = v.to_string();
        line.push('\n');
        self.stdin.write_all(line.as_bytes())?;
        self.stdin.flush()
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if self.state == NativeState::Running {
            self.state = NativeState::Killed;
        }
    }

    fn violation(&mut self, why: &str) {
        self.violations += 1;
        log::warn!("plugin {}: {why} ({}/{MAX_VIOLATIONS})", self.id, self.violations);
        if self.violations >= MAX_VIOLATIONS {
            self.kill();
        }
    }

    /// Deliver a named event (e.g. `"click"`). Returns false if the plugin is gone.
    pub fn send_event(&mut self, name: &str) -> bool {
        if self.state != NativeState::Running {
            return false;
        }
        let ev = serde_json::json!({"type": "event", "name": name});
        if self.write_json(&ev).is_err() {
            self.state = NativeState::Crashed;
            return false;
        }
        true
    }

    /// Collect validated commands the plugin has sent since the last poll. Never blocks.
    pub fn poll(&mut self) -> Vec<Command> {
        let mut out = Vec::new();
        if self.state != NativeState::Running {
            return out;
        }
        let mut seen = 0usize;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Incoming::Closed => {
                    self.state = NativeState::Crashed;
                    let _ = self.child.wait();
                    break;
                }
                Incoming::TooLong => {
                    self.violation("line too long");
                    self.kill();
                    break;
                }
                Incoming::Line(l) => {
                    seen += 1;
                    if seen > MAX_COMMANDS_PER_CALL {
                        self.violation("flooding the host");
                        continue; // drop the rest of this batch
                    }
                    self.handle_line(&l, &mut out);
                    if self.state != NativeState::Running {
                        break;
                    }
                }
            }
        }
        if self.state == NativeState::Running {
            if let Ok(Some(_)) = self.child.try_wait() {
                self.state = NativeState::Crashed;
            }
        }
        out
    }

    fn handle_line(&mut self, line: &str, out: &mut Vec<Command>) {
        let v: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => return self.violation("invalid JSON"),
        };
        if v.get("type").and_then(|t| t.as_str()) != Some("request") {
            return self.violation("unexpected message type");
        }
        let cmd: Command = match serde_json::from_value(v) {
            Ok(c) => c,
            Err(_) => return self.violation("unknown request"),
        };
        let cmd = cmd.sanitized();
        if let Some(p) = cmd.required_permission() {
            if !self.granted.contains(&p) {
                let _ = self.write_json(&serde_json::json!({"type": "error", "reason": "permission_denied", "permission": p}));
                return self.violation("permission denied");
            }
        }
        out.push(cmd);
    }

    pub fn shutdown(&mut self) {
        if self.state == NativeState::Running {
            let _ = self.write_json(&serde_json::json!({"type": "shutdown"}));
            let deadline = Instant::now() + Duration::from_millis(500);
            while Instant::now() < deadline {
                if let Ok(Some(_)) = self.child.try_wait() {
                    self.state = NativeState::Crashed;
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        self.kill();
    }
}

impl Drop for NativePlugin {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

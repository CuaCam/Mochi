use mochi_plugin::manifest::{Manifest, Permission};
use mochi_plugin::native::*;
use mochi_plugin::Command;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const MANIFEST: &str = "id = \"native.example\"\nname = \"Example\"\nversion = \"0.1.0\"\napi_version = \"1.0\"\nkind = \"native\"\nentry = \"plugin-bin\"\npermissions = [\"interaction\"]\n";

fn setup(mode: &str) -> (tempfile::TempDir, PathBuf, Manifest) {
    let dir = tempfile::tempdir().unwrap();
    let plugin = dir.path().join("plugin");
    std::fs::create_dir(&plugin).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_mochi-native-example"), plugin.join("plugin-bin")).unwrap();
    std::fs::write(plugin.join("mode.txt"), mode).unwrap();
    let m = Manifest::parse(MANIFEST).unwrap();
    (dir, plugin, m)
}

fn grants(p: &[Permission]) -> BTreeSet<Permission> {
    p.iter().copied().collect()
}

fn poll_until(p: &mut NativePlugin, want: usize) -> Vec<Command> {
    let mut all = Vec::new();
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end && all.len() < want && p.state() == NativeState::Running {
        all.extend(p.poll());
        std::thread::sleep(Duration::from_millis(10));
    }
    all
}

#[test]
fn handshake_event_roundtrip_and_shutdown() {
    let (_d, dir, m) = setup("");
    let mut p = NativePlugin::spawn(&dir, &m, grants(&[Permission::Interaction])).unwrap();
    assert!(p.send_event("ping"));
    assert_eq!(poll_until(&mut p, 1), vec![Command::Say { text: "pong".into() }]);
    p.shutdown();
    assert_ne!(p.state(), NativeState::Running);
}

#[test]
fn ungranted_requests_are_denied_and_repeat_offenders_killed() {
    let (_d, dir, m) = setup("");
    let mut p = NativePlugin::spawn(&dir, &m, grants(&[Permission::Interaction])).unwrap();
    for _ in 0..MAX_VIOLATIONS {
        p.send_event("forbidden");
    }
    let end = Instant::now() + Duration::from_secs(3);
    let mut leaked = Vec::new();
    while Instant::now() < end && p.state() == NativeState::Running {
        leaked.extend(p.poll());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(leaked.is_empty(), "denied command leaked: {leaked:?}");
    assert_eq!(p.state(), NativeState::Killed);
}

#[test]
fn crash_is_isolated_and_detected() {
    let (_d, dir, m) = setup("");
    let mut p = NativePlugin::spawn(&dir, &m, grants(&[Permission::Interaction])).unwrap();
    p.send_event("crash");
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end && p.state() == NativeState::Running {
        p.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(p.state(), NativeState::Crashed);
    assert!(!p.send_event("ping"));
}

#[test]
fn flooding_and_garbage_are_contained() {
    let (_d, dir, m) = setup("");
    let mut p = NativePlugin::spawn(&dir, &m, grants(&[Permission::Interaction])).unwrap();
    p.send_event("flood");
    let cmds = poll_until(&mut p, 1);
    assert!(cmds.len() <= mochi_plugin::MAX_COMMANDS_PER_CALL * 20, "{}", cmds.len());

    let (_d2, dir2, m2) = setup("");
    let mut q = NativePlugin::spawn(&dir2, &m2, grants(&[])).unwrap();
    for _ in 0..MAX_VIOLATIONS {
        q.send_event("garbage");
    }
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end && q.state() == NativeState::Running {
        q.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(q.state(), NativeState::Killed);
}

#[test]
fn oversized_line_kills_plugin() {
    let (_d, dir, m) = setup("");
    let mut p = NativePlugin::spawn(&dir, &m, grants(&[])).unwrap();
    p.send_event("huge");
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end && p.state() == NativeState::Running {
        p.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_ne!(p.state(), NativeState::Running);
}

#[test]
fn handshake_failures_are_reported() {
    for mode in ["bad_api", "bad_id"] {
        let (_d, dir, m) = setup(mode);
        assert!(NativePlugin::spawn(&dir, &m, grants(&[])).is_err(), "{mode}");
    }
    let (_d, dir, m) = setup("silent");
    let t = Instant::now();
    let err = NativePlugin::spawn(&dir, &m, grants(&[])).err().expect("must time out");
    assert!(matches!(err, NativeError::Handshake(_)));
    assert!(t.elapsed() < Duration::from_secs(5));
}

#[test]
fn entry_must_stay_inside_plugin_folder() {
    let (d, dir, mut m) = setup("");
    std::fs::copy(env!("CARGO_BIN_EXE_mochi-native-example"), d.path().join("outside-bin")).unwrap();
    m.entry = "../outside-bin".into();
    assert!(matches!(NativePlugin::spawn(&dir, &m, grants(&[])), Err(NativeError::BadEntry(_))));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(d.path().join("outside-bin"), dir.join("link-bin")).unwrap();
        m.entry = "link-bin".into();
        assert!(matches!(NativePlugin::spawn(&dir, &m, grants(&[])), Err(NativeError::BadEntry(_))));
    }
    m.entry = "missing".into();
    assert!(NativePlugin::spawn(&dir, &m, grants(&[])).is_err());
}

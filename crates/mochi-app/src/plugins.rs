//! Plugin discovery, consent CLI and runtime dispatch. Nothing is loaded unless
//! plugins are enabled in settings *and* the user granted this exact manifest.

use mochi_anim::{Expression, Gesture};
use mochi_core::paths::AppPaths;
use mochi_plugin::grants::GrantStore;
use mochi_plugin::manifest::{manifest_hash, Kind, Manifest, Permission};
use mochi_plugin::native::NativePlugin;
use mochi_plugin::script::ScriptPlugin;
use mochi_plugin::Command;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub struct Discovered {
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub hash: String,
}

pub fn discover(paths: &AppPaths) -> (Vec<Discovered>, Vec<String>) {
    let (mut found, mut errors) = (Vec::new(), Vec::new());
    let Ok(rd) = std::fs::read_dir(paths.plugins_dir()) else { return (found, errors) };
    for e in rd.flatten() {
        let dir = e.path();
        let mf = dir.join("manifest.toml");
        let Ok(text) = std::fs::read_to_string(&mf) else { continue };
        match Manifest::parse(&text) {
            Ok(manifest) => found.push(Discovered { dir, hash: manifest_hash(&text), manifest }),
            Err(err) => errors.push(format!("{}: {err}", mf.display())),
        }
    }
    found.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    (found, errors)
}

/// `mochi plugin list | allow <id> --yes | revoke <id>`
pub fn cli(paths: &AppPaths, args: &[String]) {
    let (found, errors) = discover(paths);
    let mut grants = GrantStore::load(&paths.plugin_grants_file());
    for e in errors {
        eprintln!("invalid plugin: {e}");
    }
    match args.first().map(String::as_str) {
        Some("allow") => {
            let Some(p) = args.get(1).and_then(|id| found.iter().find(|d| &d.manifest.id == id)) else {
                return eprintln!("unknown plugin; see `mochi plugin list`");
            };
            println!("{} {} wants to:", p.manifest.name, p.manifest.version);
            for perm in &p.manifest.permissions {
                println!("  - {}", perm.describe());
            }
            if args.iter().any(|a| a == "--yes") {
                grants.authorize(&p.manifest.id, &p.hash, p.manifest.permissions.clone());
                match grants.save(&paths.plugin_grants_file()) {
                    Ok(()) => println!("granted. Plugins must also be enabled in settings (privacy.plugins_enabled = true)."),
                    Err(e) => eprintln!("cannot save grant: {e}"),
                }
            } else {
                println!("Re-run with --yes to grant these permissions.");
            }
        }
        Some("revoke") => {
            let ok = args.get(1).map(|id| grants.revoke(id)).unwrap_or(false);
            if ok {
                let _ = grants.save(&paths.plugin_grants_file());
            }
            println!("{}", if ok { "revoked" } else { "no such grant" });
        }
        _ => {
            if found.is_empty() {
                println!("no plugins in {}", paths.plugins_dir().display());
            }
            for d in &found {
                let state = if grants.effective(&d.manifest.id, &d.hash).is_some() { "authorized" } else { "not authorized" };
                println!("{} {} ({:?}, {state})", d.manifest.id, d.manifest.version, d.manifest.kind);
            }
        }
    }
}

enum Runtime {
    Script(Box<ScriptPlugin>),
    Native(Box<NativePlugin>),
}

struct Loaded {
    id: String,
    perms: BTreeSet<Permission>,
    rt: Runtime,
}

#[derive(Default)]
pub struct PluginHost {
    loaded: Vec<Loaded>,
}

/// What the app should do on behalf of plugins.
pub enum Effect {
    Say(String),
    Gesture(Gesture),
    Expression(Expression),
}

impl PluginHost {
    pub fn load(paths: &AppPaths) -> PluginHost {
        let mut host = PluginHost::default();
        let grants = GrantStore::load(&paths.plugin_grants_file());
        for d in discover(paths).0 {
            let Some(perms) = grants.effective(&d.manifest.id, &d.hash).cloned() else {
                log::info!("plugin {} is not authorized; skipped", d.manifest.id);
                continue;
            };
            let entry = d.dir.join(&d.manifest.entry);
            let rt = match d.manifest.kind {
                Kind::Script => std::fs::read_to_string(&entry).map_err(|e| e.to_string()).and_then(|src| ScriptPlugin::load(&src, &perms).map_err(|e| e.to_string())).map(|s| Runtime::Script(Box::new(s))),
                Kind::Native => NativePlugin::spawn(&d.dir, &d.manifest, perms.clone()).map(|p| Runtime::Native(Box::new(p))).map_err(|e| e.to_string()),
            };
            match rt {
                Ok(rt) => host.loaded.push(Loaded { id: d.manifest.id.clone(), perms, rt }),
                Err(e) => log::warn!("plugin {} failed to load: {e}", d.manifest.id),
            }
        }
        host
    }

    pub fn len(&self) -> usize {
        self.loaded.len()
    }

    /// Deliver an event to every plugin and collect validated effects.
    pub fn event(&mut self, name: &str) -> Vec<Effect> {
        let mut out = Vec::new();
        for p in &mut self.loaded {
            let cmds = match &mut p.rt {
                Runtime::Script(s) => s.call("on_event", (name.to_string(),)).unwrap_or_else(|e| {
                    log::warn!("plugin {}: {e}", p.id);
                    Vec::new()
                }),
                Runtime::Native(n) => {
                    n.send_event(name);
                    n.poll()
                }
            };
            for c in cmds {
                let c = c.sanitized();
                // Defence in depth: the runtimes already enforce this.
                if let Some(need) = c.required_permission() {
                    if !p.perms.contains(&need) {
                        continue;
                    }
                }
                match c {
                    Command::Say { text } => out.push(Effect::Say(text)),
                    Command::Gesture { name } => out.extend(gesture(&name).map(Effect::Gesture)),
                    Command::Expression { name } => out.extend(expression(&name).map(Effect::Expression)),
                    Command::Log { text } => log::info!("plugin {}: {text}", p.id),
                    Command::Action { .. } | Command::RegisterAction { .. } => {}
                }
            }
        }
        out
    }
}

fn gesture(n: &str) -> Option<Gesture> {
    Some(match n {
        "wave" => Gesture::Wave,
        "stretch" => Gesture::Stretch,
        "yawn" => Gesture::Yawn,
        "look_around" => Gesture::LookAround,
        "surprise" => Gesture::Surprise,
        "happy" => Gesture::Happy,
        "shy" => Gesture::Shy,
        "notify" => Gesture::Notify,
        "celebrate" => Gesture::Celebrate,
        _ => return None,
    })
}

fn expression(n: &str) -> Option<Expression> {
    Some(match n {
        "neutral" => Expression::Neutral,
        "happy" => Expression::Happy,
        "excited" => Expression::Excited,
        "sad" => Expression::Sad,
        "surprised" => Expression::Surprised,
        "sleepy" => Expression::Sleepy,
        "shy" => Expression::Shy,
        "annoyed" => Expression::Annoyed,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_mappings() {
        assert_eq!(gesture("wave"), Some(Gesture::Wave));
        assert!(gesture("fly").is_none());
        assert_eq!(expression("shy"), Some(Expression::Shy));
    }

    #[test]
    fn unauthorized_plugin_is_never_loaded_and_authorized_script_runs() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths { config_dir: dir.path().join("c"), data_dir: dir.path().join("d") };
        let pdir = paths.plugins_dir().join("hello");
        std::fs::create_dir_all(&pdir).unwrap();
        let manifest = "id = \"test.hello\"\nname = \"Hello\"\nversion = \"1.0.0\"\napi_version = \"1.0\"\nkind = \"script\"\nentry = \"main.rhai\"\npermissions = [\"interaction\", \"animation\"]\n";
        std::fs::write(pdir.join("manifest.toml"), manifest).unwrap();
        std::fs::write(pdir.join("main.rhai"), "fn on_event(name) { say(\"hi \" + name); gesture(\"wave\"); }").unwrap();
        assert_eq!(PluginHost::load(&paths).len(), 0, "no grant, no execution");

        let mut g = GrantStore::default();
        g.authorize("test.hello", &manifest_hash(manifest), Manifest::parse(manifest).unwrap().permissions);
        g.save(&paths.plugin_grants_file()).unwrap();
        let mut host = PluginHost::load(&paths);
        assert_eq!(host.len(), 1);
        let fx = host.event("click");
        assert!(matches!(&fx[0], Effect::Say(t) if t == "hi click"));
        assert!(matches!(fx[1], Effect::Gesture(Gesture::Wave)));

        std::fs::write(pdir.join("manifest.toml"), format!("{manifest}# changed\n")).unwrap();
        assert_eq!(PluginHost::load(&paths).len(), 0, "edited manifest needs fresh consent");
    }
}

//! Sandboxed script plugins (rhai).
//!
//! Sandbox properties, each covered by a test:
//! * no modules/imports (`no_module` feature) and no clock (`no_time`);
//! * `eval` disabled;
//! * operation, call-depth, string/array/map size and wall-clock limits;
//! * host functions exist only if the matching permission was granted;
//! * scripts can only *queue* [`Command`]s; the host validates and applies them.

use crate::manifest::Permission;
use crate::{Command, MAX_COMMANDS_PER_CALL};
use rhai::{Dynamic, Engine, Scope, AST};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const MAX_OPERATIONS: u64 = 200_000;
pub const CALL_TIME_LIMIT: Duration = Duration::from_millis(50);
pub const MAX_SOURCE_BYTES: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ScriptError {
    #[error("script too large ({0} bytes, max {MAX_SOURCE_BYTES})")]
    TooLarge(usize),
    #[error("script does not compile: {0}")]
    Compile(String),
    #[error("script error in {hook}: {message}")]
    Runtime { hook: String, message: String },
}

pub struct ScriptPlugin {
    engine: Engine,
    ast: AST,
    scope: Scope<'static>,
    queue: Rc<RefCell<Vec<Command>>>,
    deadline: Rc<Cell<Option<Instant>>>,
}

fn build_engine(perms: &BTreeSet<Permission>, queue: &Rc<RefCell<Vec<Command>>>, deadline: &Rc<Cell<Option<Instant>>>) -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(MAX_OPERATIONS);
    e.set_max_call_levels(16);
    e.set_max_expr_depths(64, 32);
    e.set_max_string_size(4096);
    e.set_max_array_size(256);
    e.set_max_map_size(64);
    e.disable_symbol("eval");
    let dl = deadline.clone();
    e.on_progress(move |_| match dl.get() {
        Some(t) if Instant::now() > t => Some(Dynamic::UNIT),
        _ => None,
    });
    // Script `print`/`debug` must not reach the host's stdout.
    e.on_print(|_| {});
    e.on_debug(|_, _, _| {});

    let push = |q: &Rc<RefCell<Vec<Command>>>, c: Command| {
        let mut q = q.borrow_mut();
        if q.len() < MAX_COMMANDS_PER_CALL {
            q.push(c.sanitized());
        }
    };
    let q = queue.clone();
    e.register_fn("log", move |text: &str| push(&q, Command::Log { text: text.to_string() }));
    if perms.contains(&Permission::Interaction) {
        let q = queue.clone();
        e.register_fn("say", move |text: &str| push(&q, Command::Say { text: text.to_string() }));
    }
    if perms.contains(&Permission::CharacterAction) {
        let q = queue.clone();
        e.register_fn("request_action", move |name: &str| push(&q, Command::Action { name: name.to_string() }));
    }
    if perms.contains(&Permission::Animation) {
        let q = queue.clone();
        e.register_fn("gesture", move |name: &str| push(&q, Command::Gesture { name: name.to_string() }));
        let q = queue.clone();
        e.register_fn("expression", move |name: &str| push(&q, Command::Expression { name: name.to_string() }));
    }
    if perms.contains(&Permission::Behavior) {
        let q = queue.clone();
        e.register_fn("register_action", move |name: &str, weight: f64| push(&q, Command::RegisterAction { name: name.to_string(), weight: weight as f32 }));
    }
    e
}

impl ScriptPlugin {
    pub fn load(source: &str, perms: &BTreeSet<Permission>) -> Result<ScriptPlugin, ScriptError> {
        if source.len() > MAX_SOURCE_BYTES {
            return Err(ScriptError::TooLarge(source.len()));
        }
        let queue = Rc::new(RefCell::new(Vec::new()));
        let deadline = Rc::new(Cell::new(None));
        let engine = build_engine(perms, &queue, &deadline);
        let ast = engine.compile(source).map_err(|e| ScriptError::Compile(e.to_string()))?;
        let mut p = ScriptPlugin { engine, ast, scope: Scope::new(), queue, deadline };
        // Top-level statements (state initialisation) run under the same limits.
        p.deadline.set(Some(Instant::now() + CALL_TIME_LIMIT));
        let r = p.engine.run_ast_with_scope(&mut p.scope, &p.ast);
        p.deadline.set(None);
        r.map_err(|e| ScriptError::Runtime { hook: "<top level>".into(), message: e.to_string() })?;
        p.queue.borrow_mut().clear();
        Ok(p)
    }

    pub fn has_hook(&self, name: &str) -> bool {
        self.ast.iter_functions().any(|f| f.name == name)
    }

    /// Invoke an optional hook (`on_load`, `on_tick(dt)`, `on_event(name)` ...) and return the queued commands.
    /// A missing hook is not an error.
    pub fn call(&mut self, hook: &str, args: impl rhai::FuncArgs) -> Result<Vec<Command>, ScriptError> {
        if !self.has_hook(hook) {
            return Ok(Vec::new());
        }
        self.queue.borrow_mut().clear();
        self.deadline.set(Some(Instant::now() + CALL_TIME_LIMIT));
        let r = self.engine.call_fn::<Dynamic>(&mut self.scope, &self.ast, hook, args);
        self.deadline.set(None);
        match r {
            Ok(_) => Ok(std::mem::take(&mut *self.queue.borrow_mut())),
            Err(e) => {
                self.queue.borrow_mut().clear();
                Err(ScriptError::Runtime { hook: hook.to_string(), message: e.to_string() })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perms(p: &[Permission]) -> BTreeSet<Permission> {
        p.iter().copied().collect()
    }

    #[test]
    fn granted_functions_work_and_state_persists() {
        let src = r#"
            let count = 0;
            fn on_event(name) { count += 1; say("hello " + name); gesture("wave"); }
            fn on_tick(dt) { log("tick"); }
        "#;
        let mut p = ScriptPlugin::load(src, &perms(&[Permission::Interaction, Permission::Animation])).unwrap();
        let cmds = p.call("on_event", ("click",)).unwrap();
        assert_eq!(cmds, vec![Command::Say { text: "hello click".into() }, Command::Gesture { name: "wave".into() }]);
        assert_eq!(p.call("on_tick", (0.016f64,)).unwrap(), vec![Command::Log { text: "tick".into() }]);
        assert!(p.call("on_missing", ()).unwrap().is_empty());
    }

    #[test]
    fn ungranted_functions_do_not_exist() {
        let mut p = ScriptPlugin::load(r#"fn on_load() { request_action("run"); }"#, &perms(&[])).unwrap();
        let err = p.call("on_load", ()).unwrap_err().to_string();
        assert!(err.contains("request_action"), "{err}");
    }

    #[test]
    fn infinite_loops_are_stopped() {
        let mut p = ScriptPlugin::load("fn on_load() { loop { } }", &perms(&[])).unwrap();
        let start = Instant::now();
        assert!(p.call("on_load", ()).is_err());
        assert!(start.elapsed() < Duration::from_secs(2), "took {:?}", start.elapsed());
        // The plugin object stays usable afterwards.
        assert!(p.call("on_other", ()).is_ok());
    }

    #[test]
    fn infinite_loop_at_top_level_fails_to_load() {
        assert!(matches!(ScriptPlugin::load("loop { }", &perms(&[])), Err(ScriptError::Runtime { .. })));
    }

    #[test]
    fn memory_bombs_and_deep_recursion_are_rejected() {
        let mut p = ScriptPlugin::load(
            r#"
            fn big() { let s = "x"; for i in 0..40 { s += s; } s }
            fn arr() { let a = []; for i in 0..100000 { a.push(i); } a }
            fn rec(n) { rec(n + 1) }
            fn on_a() { big(); } fn on_b() { arr(); } fn on_c() { rec(0); }
        "#,
            &perms(&[]),
        )
        .unwrap();
        for h in ["on_a", "on_b", "on_c"] {
            assert!(p.call(h, ()).is_err(), "{h} should fail");
        }
    }

    #[test]
    fn no_imports_no_eval_no_clock() {
        for src in [r#"import "x" as m; fn on_load() {}"#, r#"fn on_load() { eval("1+1"); }"#, "fn on_load() { timestamp(); }"] {
            let loaded = ScriptPlugin::load(src, &perms(&[]));
            match loaded {
                Err(_) => {}
                Ok(mut p) => assert!(p.call("on_load", ()).is_err(), "{src}"),
            }
        }
    }

    #[test]
    fn command_flood_is_capped_and_text_sanitized() {
        let mut p = ScriptPlugin::load(
            r#"fn on_load() { for i in 0..1000 { say("a\u0007" + "b".repeat(1000)); } }"#,
            &perms(&[Permission::Interaction]),
        );
        // `repeat` is not a string method in rhai; fall back to a loop-built string if compile/run fails.
        if p.as_mut().map(|p| p.call("on_load", ()).is_err()).unwrap_or(true) {
            p = ScriptPlugin::load(
                r#"fn on_load() { let t = "a\u0007"; for i in 0..300 { t += "b"; } for i in 0..1000 { say(t); } }"#,
                &perms(&[Permission::Interaction]),
            );
        }
        let cmds = p.unwrap().call("on_load", ()).unwrap();
        assert_eq!(cmds.len(), MAX_COMMANDS_PER_CALL);
        match &cmds[0] {
            Command::Say { text } => {
                assert!(text.chars().count() <= crate::MAX_TEXT_LEN);
                assert!(!text.contains('\u{7}'));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn oversized_and_broken_sources_are_rejected() {
        assert!(matches!(ScriptPlugin::load(&"a".repeat(MAX_SOURCE_BYTES + 1), &perms(&[])), Err(ScriptError::TooLarge(_))));
        assert!(matches!(ScriptPlugin::load("fn (", &perms(&[])), Err(ScriptError::Compile(_))));
    }
}

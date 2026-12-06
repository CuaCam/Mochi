//! Extension point for alternative decision makers (e.g. a future local AI model,
//! or a plugin). The app talks to this trait; the weighted engine is the default.

use crate::{Action, BehaviorEngine, Context};

pub trait BehaviorProvider {
    fn name(&self) -> &str;
    fn decide(&mut self, ctx: &Context) -> Option<Action>;
}

impl BehaviorProvider for BehaviorEngine {
    fn name(&self) -> &str {
        "weighted"
    }
    fn decide(&mut self, ctx: &Context) -> Option<Action> {
        self.choose(ctx)
    }
}

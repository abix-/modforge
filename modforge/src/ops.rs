//! Generic op registry re-exported from `pane-ops`.

pub use pane_ops::{OP_REGISTRY, OpDef, OpHandler, OpRegistry, metrics_json};

#[cfg(test)]
mod tests {
    use super::{OpDef, OpRegistry};
    use serde_json::json;

    #[test]
    fn list_ops_says_which_ops_are_for_the_hud() {
        let r = OpRegistry::new();
        r.register(OpDef::new("walk_class", "debug", "{class: str}", |_| {
            Ok(json!(null))
        }));
        r.register(OpDef::new("settings", "the mod's settings", "{}", |_| Ok(json!(null))).hud());
        let ops = r.list_json()["ops"].clone();
        assert_eq!(ops[0]["hud"], json!(false));
        assert_eq!(ops[1]["hud"], json!(true));
    }
}

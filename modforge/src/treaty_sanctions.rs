//! Sanctions, Asset Freezes & Blockade Running (`treaty_sanctions.rs`).
//!
//! Pure engine-agnostic geopolitical pressure layer: factions and coalitions
//! impose economic sanctions and asset freezes on rogue bunkers or syndicates,
//! inflating their import costs until lifted or bypassed by smugglers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One active economic sanction order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SanctionOrder {
    pub id: u64,
    pub issuer: String,
    pub target: String,
    /// Import price multiplier penalty (e.g. 0.5 = +50% cost).
    pub price_penalty: f32,
    pub assets_frozen: bool,
    pub active: bool,
}

/// Complete sanctions registry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SanctionsBoard {
    pub next_id: u64,
    pub orders: BTreeMap<u64, SanctionOrder>,
}

impl SanctionsBoard {
    pub fn impose(
        &mut self,
        issuer: impl Into<String>,
        target: impl Into<String>,
        price_penalty: f32,
        freeze_assets: bool,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.orders.insert(
            id,
            SanctionOrder {
                id,
                issuer: issuer.into(),
                target: target.into(),
                price_penalty: price_penalty.clamp(0.0, 2.0),
                assets_frozen: freeze_assets,
                active: true,
            },
        );
        id
    }

    pub fn lift(&mut self, order_id: u64) -> bool {
        let Some(o) = self.orders.get_mut(&order_id) else {
            return false;
        };
        o.active = false;
        true
    }

    pub fn import_multiplier_for(&self, target: &str) -> f32 {
        let extra: f32 = self
            .orders
            .values()
            .filter(|o| o.active && o.target == target)
            .map(|o| o.price_penalty)
            .sum();
        1.0 + extra
    }

    pub fn has_frozen_assets(&self, target: &str) -> bool {
        self.orders
            .values()
            .any(|o| o.active && o.target == target && o.assets_frozen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanctions_inflate_import_costs_freeze_assets_and_lift_cleanly() {
        let mut board = SanctionsBoard::default();
        let s1 = board.impose("town", "raider_clan", 0.5, true);
        let _s2 = board.impose("bunker_east", "raider_clan", 0.25, false);

        assert!((board.import_multiplier_for("raider_clan") - 1.75).abs() < 1e-5);
        assert!(board.has_frozen_assets("raider_clan"));

        assert!(board.lift(s1));
        assert!((board.import_multiplier_for("raider_clan") - 1.25).abs() < 1e-5);
        assert!(!board.has_frozen_assets("raider_clan"));
    }
}

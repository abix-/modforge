//! Grudges, Life Debts, Favors & Vendettas (`npc_memory_drama.rs`).
//!
//! Pure engine-agnostic personal-drama layer: saving an NPC creates a Life Debt
//! (they shelter you from police, gift supplies, or testify in your favor);
//! wronging or murdering their kin creates a Vendetta (they tip off law, hire
//! bounty hunters, or ambush you episodes later).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Type of deep personal bond or grudge between two living actors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BondKind {
    LifeDebt,
    OwedFavor,
    Grudge,
    BloodVendetta,
}

/// One personal memory bond from `holder` toward `target`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersonalBond {
    pub holder: String,
    pub target: String,
    pub kind: BondKind,
    pub reason: String,
    pub intensity: f32,
}

/// Complete personal drama ledger across all living actors.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DramaLedger {
    /// `(holder, target) -> PersonalBond`.
    pub bonds: BTreeMap<(String, String), PersonalBond>,
}

impl DramaLedger {
    pub fn record_bond(
        &mut self,
        holder: impl Into<String>,
        target: impl Into<String>,
        kind: BondKind,
        reason: impl Into<String>,
        intensity: f32,
    ) {
        let h = holder.into();
        let t = target.into();
        self.bonds.insert(
            (h.clone(), t.clone()),
            PersonalBond {
                holder: h,
                target: t,
                kind,
                reason: reason.into(),
                intensity: intensity.clamp(0.1, 1.0),
            },
        );
    }

    pub fn will_shelter_from_law(&self, holder: &str, suspect: &str) -> bool {
        self.bonds
            .get(&(holder.to_string(), suspect.to_string()))
            .is_some_and(|b| matches!(b.kind, BondKind::LifeDebt | BondKind::OwedFavor) && b.intensity >= 0.5)
    }

    pub fn vendettas_against(&self, target: &str) -> Vec<&PersonalBond> {
        self.bonds
            .values()
            .filter(|b| b.target == target && b.kind == BondKind::BloodVendetta)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn life_debts_shelter_suspects_and_vendettas_track_enemies() {
        let mut drama = DramaLedger::default();
        drama.record_bond("neighbor", "player", BondKind::LifeDebt, "pulled from storm", 0.9);
        drama.record_bond("brother_npc", "player", BondKind::BloodVendetta, "killed kin", 1.0);

        assert!(drama.will_shelter_from_law("neighbor", "player"));
        assert!(!drama.will_shelter_from_law("brother_npc", "player"));
        assert_eq!(drama.vendettas_against("player").len(), 1);
    }
}

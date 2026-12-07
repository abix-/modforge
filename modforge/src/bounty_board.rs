//! Living Bounty Hunters, Legal Defense Lawyers & Bail Bonds
//! (Mega-Batch #5, Guild 2 + GTA depth).
//!
//! Connects `Government`, `TrialVerdict`, `DiplomacyBoard`, and `EconomyWorld`:
//! - Hire a defense lawyer (`legal_defense_bonus`) to swing public trials.
//! - Post bail to free a jailed actor before their trial date.
//! - Autonomous bounty hunter squads track wanted offenders across societies.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::faction::{FactionWorld, TrialVerdict};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BountyHunterSquad {
    pub id: u64,
    pub name: String,
    pub skill: f32,
    pub hunting_offender: Option<String>,
    pub earned_credits: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LegalAndBountyBoard {
    pub hunters: Vec<BountyHunterSquad>,
    pub bail_bonds: BTreeMap<String, u32>,
}

impl LegalAndBountyBoard {
    /// Post bail for `actor` from `payer_faction`'s credits.
    pub fn post_bail(&mut self, actor: &str, payer: &str, amount: u32, credits: &mut BTreeMap<String, u32>) -> bool {
        let bal = credits.entry(payer.to_string()).or_default();
        if *bal < amount {
            return false;
        }
        *bal -= amount;
        *self.bail_bonds.entry(actor.to_string()).or_default() += amount;
        true
    }

    /// Run a trial with a hired defense lawyer (reduces effective case score!).
    pub fn defend_in_trial(factions: &mut FactionWorld, society: &str, accused: &str, lawyer_fee: u32) -> Option<TrialVerdict> {
        let gov = factions.governments.get_mut(society)?;
        Some(gov.run_trial(accused, lawyer_fee))
    }

    /// Assign idle bounty hunters to the highest-bounty offender in `factions`.
    pub fn dispatch_hunters(&mut self, factions: &FactionWorld) -> usize {
        let top = factions
            .crimes
            .iter()
            .max_by_key(|c| c.bounty_credits)
            .map(|c| c.offender.clone());
        let Some(target) = top else {
            return 0;
        };
        let mut assigned = 0;
        for h in &mut self.hunters {
            if h.hunting_offender.is_none() {
                h.hunting_offender = Some(target.clone());
                assigned += 1;
            }
        }
        assigned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::faction::{Government, LawKind};

    #[test]
    fn bail_bonds_defense_lawyers_and_bounty_hunters_work_dry() {
        let mut board = LegalAndBountyBoard::default();
        board.hunters.push(BountyHunterSquad { id: 1, name: "Pale Riders".into(), skill: 0.8, hunting_offender: None, earned_credits: 0 });

        let mut credits = BTreeMap::new();
        credits.insert("player".into(), 1000);
        assert!(board.post_bail("Roxanne", "player", 250, &mut credits));
        assert_eq!(credits["player"], 750);

        let mut fw = FactionWorld::default();
        let mut gov = Government::town_default("town", "settlers");
        gov.file_evidence("town", "player", LawKind::NoTheft, 1.2, false);
        fw.governments.insert("town".into(), gov);
        fw.report_crime("town", "raiders", LawKind::LifeSacred);

        assert_eq!(board.dispatch_hunters(&fw), 1);
        assert_eq!(board.hunters[0].hunting_offender.as_deref(), Some("raiders"));
        let verdict = LegalAndBountyBoard::defend_in_trial(&mut fw, "town", "player", 600).unwrap();
        assert_eq!(verdict, TrialVerdict::Acquitted, "top defense lawyer wins acquittal");
    }
}

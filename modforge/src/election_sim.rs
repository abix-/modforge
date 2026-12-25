//! Campaigns, Lobbying & Referendums (`election_sim.rs`).
//!
//! Pure engine-agnostic political campaign and legislation layer that plugs
//! into `FactionWorld::governments` and `MediaNetwork`. Lets any actor (player
//! or NPC) campaign for office, lobby law amendments, smear rivals, or stage
//! a referendum.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::faction::{Government, OfficeKind, ProtectedClass};

/// A proposed law or policy change put before a government's electorate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BallotMeasure {
    SetTaxRate(f32),
    AmendProtectedClass(ProtectedClass),
    LegalizeItem(String),
    BanItem(String),
}

/// Active election cycle for a single office in one faction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElectionCampaign {
    pub faction: String,
    pub office: OfficeKind,
    pub days_until_vote: u32,
    /// Candidate name -> public support score (0.0..=100.0).
    pub candidates: BTreeMap<String, f32>,
    /// Candidate name -> campaign war chest spent.
    pub spend: BTreeMap<String, i64>,
}

/// Active referendum / lobbying bill.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Referendum {
    pub id: u64,
    pub faction: String,
    pub sponsor: String,
    pub measure: BallotMeasure,
    pub yes_support: f32,
    pub no_support: f32,
    pub days_left: u32,
}

/// Complete election and lobbying board across all factions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ElectionBoard {
    pub next_id: u64,
    pub campaigns: Vec<ElectionCampaign>,
    pub referendums: Vec<Referendum>,
}

impl ElectionBoard {
    pub fn start_election(
        &mut self,
        faction: impl Into<String>,
        office: OfficeKind,
        days_until_vote: u32,
        initial_candidates: &[(&str, f32)],
    ) {
        let mut candidates = BTreeMap::new();
        for &(name, base) in initial_candidates {
            candidates.insert(name.to_string(), base.clamp(0.0, 100.0));
        }
        self.campaigns.push(ElectionCampaign {
            faction: faction.into(),
            office,
            days_until_vote: days_until_vote.max(1),
            candidates,
            spend: BTreeMap::new(),
        });
    }

    pub fn campaign_rally(
        &mut self,
        faction: &str,
        office: OfficeKind,
        candidate: &str,
        budget: i64,
    ) -> bool {
        let Some(c) = self
            .campaigns
            .iter_mut()
            .find(|c| c.faction == faction && c.office == office)
        else {
            return false;
        };
        let gain = (budget.max(0) as f32 / 25.0).clamp(1.0, 20.0);
        *c.candidates.entry(candidate.to_string()).or_insert(10.0) += gain;
        *c.spend.entry(candidate.to_string()).or_insert(0) += budget.max(0);
        true
    }

    pub fn smear_candidate(
        &mut self,
        faction: &str,
        office: OfficeKind,
        target: &str,
        impact: f32,
    ) -> bool {
        let Some(c) = self
            .campaigns
            .iter_mut()
            .find(|c| c.faction == faction && c.office == office)
        else {
            return false;
        };
        if let Some(score) = c.candidates.get_mut(target) {
            *score = (*score - impact.abs()).max(0.0);
            return true;
        }
        false
    }

    pub fn propose_referendum(
        &mut self,
        faction: impl Into<String>,
        sponsor: impl Into<String>,
        measure: BallotMeasure,
        days_left: u32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.referendums.push(Referendum {
            id,
            faction: faction.into(),
            sponsor: sponsor.into(),
            measure,
            yes_support: 45.0,
            no_support: 50.0,
            days_left: days_left.max(1),
        });
        id
    }

    pub fn lobby_referendum(&mut self, id: u64, vote_yes: bool, influence: f32) -> bool {
        let Some(r) = self.referendums.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        if vote_yes {
            r.yes_support += influence.abs();
        } else {
            r.no_support += influence.abs();
        }
        true
    }

    /// Advance elections and referendums by one day, applying winners and passed bills
    /// directly onto `governments`. Returns human-readable outcome summaries.
    pub fn step_day(&mut self, governments: &mut BTreeMap<String, Government>) -> Vec<String> {
        let mut outcomes = Vec::new();

        let mut remaining_campaigns = Vec::new();
        for mut c in self.campaigns.drain(..) {
            c.days_until_vote = c.days_until_vote.saturating_sub(1);
            if c.days_until_vote == 0 {
                if let Some((winner, _)) = c
                    .candidates
                    .iter()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                {
                    if let Some(gov) = governments.get_mut(&c.faction) {
                        gov.offices.insert(
                            c.office,
                            crate::faction::OfficeHolder {
                                office: c.office,
                                holder_name: winner.clone(),
                                faction: c.faction.clone(),
                                bribe_bias: 0.0,
                            },
                        );
                    }
                    outcomes.push(format!("{winner} won {:?} in {}", c.office, c.faction));
                }
            } else {
                remaining_campaigns.push(c);
            }
        }
        self.campaigns = remaining_campaigns;

        let mut remaining_refs = Vec::new();
        for mut r in self.referendums.drain(..) {
            r.days_left = r.days_left.saturating_sub(1);
            if r.days_left == 0 {
                let passed = r.yes_support > r.no_support;
                if passed {
                    if let Some(gov) = governments.get_mut(&r.faction) {
                        match &r.measure {
                            BallotMeasure::SetTaxRate(rate) => {
                                gov.tax_rate = rate.clamp(0.0, 0.75);
                            }
                            BallotMeasure::AmendProtectedClass(pc) => {
                                for law in &mut gov.laws {
                                    law.protects = pc.clone();
                                }
                            }
                            BallotMeasure::LegalizeItem(_) | BallotMeasure::BanItem(_) => {}
                        }
                    }
                    outcomes.push(format!("Referendum #{} passed in {}", r.id, r.faction));
                } else {
                    outcomes.push(format!("Referendum #{} failed in {}", r.id, r.faction));
                }
            } else {
                remaining_refs.push(r);
            }
        }
        self.referendums = remaining_refs;

        outcomes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen_world::generate_government;

    #[test]
    fn election_rally_smear_and_referendum_mutate_government_dry() {
        let mut govs = BTreeMap::new();
        let (_, gov) = generate_government(7, "town", "mayor_old", "human", false);
        govs.insert("town".into(), gov);

        let mut board = ElectionBoard::default();
        board.start_election(
            "town",
            OfficeKind::Mayor,
            1,
            &[("incumbent", 40.0), ("player", 35.0)],
        );
        assert!(board.campaign_rally("town", OfficeKind::Mayor, "player", 250));
        assert!(board.smear_candidate("town", OfficeKind::Mayor, "incumbent", 15.0));

        let ref_id = board.propose_referendum(
            "town",
            "player",
            BallotMeasure::AmendProtectedClass(ProtectedClass::AllSapients),
            1,
        );
        assert!(board.lobby_referendum(ref_id, true, 12.0));

        let outcomes = board.step_day(&mut govs);
        assert_eq!(outcomes.len(), 2);
        assert_eq!(
            govs["town"].offices[&OfficeKind::Mayor].holder_name,
            "player"
        );
        assert!(
            govs["town"]
                .laws
                .iter()
                .all(|l| l.protects == ProtectedClass::AllSapients)
        );
    }
}

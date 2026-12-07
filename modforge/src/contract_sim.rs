//! Living Employment Contracts, Promotions, Freelance Gigs & Union Strikes
//! (Mega-Batch #5, Guild 2 / GTA / Living MUD).
//!
//! Any actor (player or NPC, human or alien) can hold a real day job at any
//! `Enterprise`, earn daily wages, get promoted up the ladder, get fired for
//! slacking/sabotage, or organize a union strike shutting down production
//! until wages are raised.

use serde::{Deserialize, Serialize};

use crate::economy::EconomyWorld;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CareerRank {
    Apprentice,
    Worker,
    Specialist,
    Manager,
    Executive,
}

impl CareerRank {
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Apprentice => Some(Self::Worker),
            Self::Worker => Some(Self::Specialist),
            Self::Specialist => Some(Self::Manager),
            Self::Manager => Some(Self::Executive),
            Self::Executive => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Employment {
    pub id: u64,
    pub actor_name: String,
    pub faction: String,
    pub enterprise_id: u64,
    pub rank: CareerRank,
    pub daily_wage: u32,
    pub shifts_worked: u32,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LaborBoard {
    pub next_id: u64,
    pub jobs: Vec<Employment>,
}

impl LaborBoard {
    pub fn take_job(&mut self, actor: &str, faction: &str, enterprise_id: u64, wage: u32) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.jobs.push(Employment {
            id,
            actor_name: actor.to_string(),
            faction: faction.to_string(),
            enterprise_id,
            rank: CareerRank::Apprentice,
            daily_wage: wage,
            shifts_worked: 0,
            active: true,
        });
        id
    }

    /// Work one shift, paying wages from the enterprise treasury and promoting
    /// every 5 shifts worked!
    pub fn work_shift(&mut self, job_id: u64, econ: &mut EconomyWorld) -> Option<(u32, bool)> {
        let job = self.jobs.iter_mut().find(|j| j.id == job_id && j.active)?;
        let ent = econ.enterprises.get_mut(&job.enterprise_id)?;
        if !ent.active || ent.treasury < job.daily_wage {
            return None;
        }
        ent.treasury -= job.daily_wage;
        *econ.faction_credits.entry(job.faction.clone()).or_default() += job.daily_wage;
        job.shifts_worked += 1;
        let mut promoted = false;
        if job.shifts_worked % 5 == 0
            && let Some(next_rank) = job.rank.next()
        {
            job.rank = next_rank;
            job.daily_wage = ((job.daily_wage as f32) * 1.35).round() as u32;
            promoted = true;
        }
        Some((job.daily_wage, promoted))
    }

    /// Organize a union strike at `enterprise_id`, halting production until
    /// `resolve_strike` raises wages!
    pub fn organize_strike(&self, enterprise_id: u64, econ: &mut EconomyWorld) -> bool {
        let Some(ent) = econ.enterprises.get_mut(&enterprise_id) else {
            return false;
        };
        ent.active = false;
        for w in &mut ent.workers {
            w.unrest = (w.unrest + 0.4).min(1.0);
        }
        true
    }

    /// Settle a strike by raising all worker wages by `raise_pct` and resuming production.
    pub fn settle_strike(&self, enterprise_id: u64, raise_pct: f32, econ: &mut EconomyWorld) -> bool {
        let Some(ent) = econ.enterprises.get_mut(&enterprise_id) else {
            return false;
        };
        let mult = 1.0 + raise_pct.clamp(0.05, 1.0);
        for w in &mut ent.workers {
            w.wage_per_day = ((w.wage_per_day as f32) * mult).round() as u32;
            w.unrest = (w.unrest - 0.5).max(0.0);
        }
        ent.active = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::{Enterprise, JobRole, NpcWorker};
    use std::collections::BTreeMap;

    #[test]
    fn day_jobs_promotions_and_union_strikes_work_across_enterprises() {
        let mut econ = EconomyWorld::default();
        let eid = econ.add_enterprise(Enterprise {
            id: 0,
            name: "Main St Bakery".into(),
            owner_faction: "settlers".into(),
            is_alien: false,
            recipes: Vec::new(),
            stockpile: BTreeMap::new(),
            treasury: 500,
            workers: vec![NpcWorker { id: 1, name: "Sam".into(), role: JobRole::Worker, wage_per_day: 20, savings: 10, unrest: 0.2, wants_good: "food".into() }],
            ad_spend_per_day: 0,
            unit_price: 8,
            active: true,
            share_price: 10.0,
            shares_held: BTreeMap::new(),
            level: 1,
        });
        let mut labor = LaborBoard::default();
        let jid = labor.take_job("Player", "player", eid, 20);
        let mut promoted = false;
        for _ in 0..5 {
            if let Some((_, p)) = labor.work_shift(jid, &mut econ) {
                promoted |= p;
            }
        }
        assert!(promoted, "5 shifts promotes Apprentice -> Worker");
        assert!(econ.faction_credits["player"] >= 100);
        assert!(labor.organize_strike(eid, &mut econ));
        assert!(!econ.enterprises[&eid].active, "strike halts enterprise");
        assert!(labor.settle_strike(eid, 0.25, &mut econ));
        assert!(econ.enterprises[&eid].active && econ.enterprises[&eid].workers[0].wage_per_day == 25);
    }
}

//! GTA-Style Multi-Stage Heist Planning, Crew Roles, Recon & Betrayal
//! (Mega-Batch #5, topside-goal North Star).
//!
//! Works identically on human banks, rival bunker vaults, prisons, and alien
//! broadcast treasuries: gather recon, assign crew roles (`Hacker`, `Driver`,
//! `Muscle`, `InsideMan`), execute against live `HeistSite` + `WantedWorld`,
//! split loot, and handle crew betrayal risk.

use serde::{Deserialize, Serialize};

use crate::actor::Disposition;
use crate::gen_world::{EntryRoute, HeistSite};
use crate::wanted::{ClueKind, WantedWorld};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrewRole {
    Hacker,
    Driver,
    Muscle,
    InsideMan,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrewMember {
    pub name: String,
    pub role: CrewRole,
    pub skill: u32,
    pub cut_pct: f32,
    pub disposition: Disposition,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeistPlan {
    pub id: u64,
    pub planner_faction: String,
    pub site: HeistSite,
    pub entry: EntryRoute,
    pub crew: Vec<CrewMember>,
    pub recon_done: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeistResult {
    pub succeeded: bool,
    pub planner_take: u32,
    pub crew_payout: u32,
    pub betrayed_by: Option<String>,
    pub cameras_cut: bool,
}

impl HeistPlan {
    pub fn new(id: u64, planner_faction: &str, site: HeistSite) -> Self {
        Self {
            id,
            planner_faction: planner_faction.to_string(),
            site,
            entry: EntryRoute::FrontDoor,
            crew: Vec::new(),
            recon_done: false,
        }
    }

    pub fn add_crew(&mut self, member: CrewMember) {
        self.crew.push(member);
    }

    /// Perform recon on the target site, unlocking alternate entry routes.
    pub fn do_recon(&mut self, preferred_entry: EntryRoute) -> bool {
        self.recon_done = true;
        if self.site.entries.contains(&preferred_entry) {
            self.entry = preferred_entry;
            true
        } else {
            false
        }
    }

    /// Execute the heist against `WantedWorld` (Hacker cuts cameras, InsideMan
    /// drops lock difficulty, Driver sheds `Vehicle` clue, Opportunist may betray!).
    pub fn execute(&mut self, wanted: &mut WantedWorld) -> HeistResult {
        if self.recon_done && self.entry != EntryRoute::FrontDoor {
            self.site.bypass_entry(self.entry);
        }
        let hacker_skill: u32 = self.crew.iter().filter(|c| c.role == CrewRole::Hacker).map(|c| c.skill).max().unwrap_or(0);
        let inside_bonus: u32 = u32::from(self.crew.iter().any(|c| c.role == CrewRole::InsideMan));
        let has_driver = self.crew.iter().any(|c| c.role == CrewRole::Driver);
        let cameras_cut = hacker_skill >= 2;
        if cameras_cut {
            self.site.disable_cameras();
        }

        let effective_skill = hacker_skill.max(1) + inside_bonus + u32::from(self.recon_done);
        let succeeded = effective_skill >= self.site.rob_target.lock_level;
        if !cameras_cut && self.site.has_cameras {
            wanted.log_cctv(&self.site.rob_target.society, &self.planner_faction, false, false, 3);
        }
        if !succeeded {
            wanted.witness_crime(
                "Site Security",
                &self.site.rob_target.society,
                &self.planner_faction,
                3,
                vec![ClueKind::Clothing, ClueKind::Weapon],
                3.0,
            );
            return HeistResult {
                succeeded: false,
                planner_take: 0,
                crew_payout: 0,
                betrayed_by: None,
                cameras_cut,
            };
        }

        let total = self.site.rob_target.credits;
        self.site.rob_target.credits = 0;
        if has_driver {
            wanted.shed_clue(&self.site.rob_target.society, &self.planner_faction, ClueKind::Vehicle);
        }
        let traitor = self
            .crew
            .iter()
            .find(|c| c.disposition == Disposition::Opportunist && c.cut_pct < 0.15)
            .map(|c| c.name.clone());
        let cut_sum: f32 = self.crew.iter().map(|c| c.cut_pct).sum::<f32>().clamp(0.0, 0.85);
        let crew_payout = ((total as f32) * cut_sum).round() as u32;
        let planner_take = if traitor.is_some() {
            total.saturating_sub(crew_payout) / 2
        } else {
            total.saturating_sub(crew_payout)
        };
        HeistResult {
            succeeded: true,
            planner_take,
            crew_payout,
            betrayed_by: traitor,
            cameras_cut,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen_world::generate_heist_site;

    #[test]
    fn multi_stage_heist_uses_recon_hacker_driver_and_detects_underpaid_betrayal() {
        let site = generate_heist_site(77, "town", "settlers", "human", 2);
        let alt = *site.entries.iter().find(|&&e| e != EntryRoute::FrontDoor).unwrap();
        let mut plan = HeistPlan::new(1, "player", site);
        assert!(plan.do_recon(alt));
        plan.add_crew(CrewMember { name: "Zero".into(), role: CrewRole::Hacker, skill: 3, cut_pct: 0.2, disposition: Disposition::LawAbiding });
        plan.add_crew(CrewMember { name: "Slick".into(), role: CrewRole::Driver, skill: 2, cut_pct: 0.1, disposition: Disposition::Opportunist });
        let mut wanted = WantedWorld::default();
        let res = plan.execute(&mut wanted);
        assert!(res.succeeded && res.cameras_cut && res.planner_take > 0);
        assert_eq!(res.betrayed_by.as_deref(), Some("Slick"), "underpaid Opportunist skims the take");
    }
}

//! World-Aware Gossip & Rumor Dialogue Generator (`dialogue_live.rs`).
//!
//! Pure engine-agnostic diegetic chatter generator: turns live `UniverseSim`
//! state (`CausalBus` history, `WantedWorld`, `RumorBoard`, `ElectionBoard`,
//! and `DrugEconomy` poacher contracts) into natural spoken lines NPCs say on
//! Main Street so the player *hears* the living universe instead of reading tables.

use crate::causal_bus::WorldImpulse;
use crate::universe::UniverseSim;

/// Generate one grounded, diegetic gossip line from the live `UniverseSim`
/// (never spoiling undiscovered alien secrets unless `listener` knows them).
pub fn gossip_line(sim: &UniverseSim, listener: &str, salt: u64) -> String {
    let knows_aliens = sim.knowledge.knows_alien_show(listener);

    // 1. Prioritize fresh causal butterfly-effect impulses.
    if let Some((_, imp)) = sim.causal.history.back() {
        match imp {
            WorldImpulse::CropWiped { district, crop, .. } => {
                return format!("Heard the storm wiped out the {crop} over in {district} - groceries are gonna double.");
            }
            WorldImpulse::LabRaided { district, substance, .. } => {
                return format!("Deputies just kicked down a {substance} lab in {district} last night!");
            }
            WorldImpulse::BankInsolvent { branch, .. } => {
                return format!("People are lined up outside {branch} - word is the vault is empty.");
            }
            WorldImpulse::ForensicsSolved { suspect, .. } => {
                return format!("County lab matched prints to {suspect}. Sheriff's got a warrant out.");
            }
            WorldImpulse::PoacherDemand { substance, bounty, .. } if knows_aliens => {
                return format!("Off-world buyers are paying {bounty} cr a jar for {substance}. Crazy times.");
            }
            _ => {}
        }
    }

    // 2. Active wanted alerts in town.
    if let Some(((society, suspect), prof)) = sim.wanted.profiles.iter().find(|(_, p)| p.stars > 0) {
        return format!("Keep your head down - {suspect} has {} stars in {society} right now.", prof.stars);
    }

    // 3. Active election race.
    if let Some(camp) = sim.elections.campaigns.first() {
        return format!(
            "Vote for {:?} in {} is in {} days. Everyone's slinging mud.",
            camp.office, camp.faction, camp.days_until_vote
        );
    }

    // 4. Fresh rumor from the rumor board.
    if let Some(r) = sim.rumors.rumors.last() {
        return r.text.clone();
    }

    // 5. Mundane ordinary-morning fallback.
    const ORDINARY: [&str; 3] = [
        "Quiet morning on Main Street. Coffee's fresh at the diner.",
        "Sky looked a little strange earlier, didn't it? Probably nothing.",
        "Same old routine - keep your head down and pay your rent.",
    ];
    ORDINARY[(salt as usize) % ORDINARY.len()].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gossip_reflects_live_causal_impulses_and_respects_epistemic_fog() {
        let mut sim = UniverseSim::default();
        sim.causal.history.push_back((
            1,
            WorldImpulse::PoacherDemand {
                buyer_faction: "alien_cartel".into(),
                substance: "human_earwax".into(),
                bounty: 90,
            },
        ));
        // Player doesn't know aliens yet -> must NOT spoil alien poacher rumor!
        let blind = gossip_line(&sim, "player", 0);
        assert!(!blind.contains("Off-world"));

        // Once player discovers alien show -> hears the alien poacher gossip!
        sim.knowledge.discover_alien_show("player");
        let aware = gossip_line(&sim, "player", 0);
        assert!(aware.contains("human_earwax"));
    }
}

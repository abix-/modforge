//! Unified Living-NPC Pulse (`npc_life.rs`).
//!
//! Single DRY entrypoint combining `npc_schedule`, `dialogue_live`, and
//! `power_politics` so any 3D host (Bevy, UE5, Unity) makes ONE call per NPC
//! to resolve their current hourly routine, curfew compliance, and grounded
//! world-aware gossip line.

use serde::{Deserialize, Serialize};

use crate::npc_schedule::{RoutineActivity, ScheduleRole, resolve_activity};
use crate::universe::UniverseSim;

/// Resolved living-world state for one NPC at the current game hour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcLifePulse {
    pub activity: RoutineActivity,
    pub curfew_active: bool,
    pub gossip: String,
}

/// Resolve an NPC's routine, curfew state, and diegetic gossip line in ONE DRY call.
pub fn pulse(
    role: ScheduleRole,
    district: &str,
    hour: u8,
    storm_warning: bool,
    on_strike: bool,
    listener: &str,
    salt: u64,
    sim: &UniverseSim,
) -> NpcLifePulse {
    let curfew_active = sim.stability.is_curfew_active(district);
    let activity = resolve_activity(role, hour, storm_warning, curfew_active, on_strike);
    let gossip = crate::dialogue_live::gossip_line(sim, listener, salt);
    NpcLifePulse {
        activity,
        curfew_active,
        gossip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_life_pulse_combines_schedule_curfew_and_live_gossip() {
        let mut sim = UniverseSim::default();
        sim.stability.add_unrest("town", 0.75);
        let p = pulse(ScheduleRole::Townsfolk, "town", 22, false, false, "player", 1, &sim);
        assert!(p.curfew_active);
        assert_eq!(p.activity, RoutineActivity::SleepHome);
        assert!(!p.gossip.is_empty());
    }
}

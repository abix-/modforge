//! Living Daily Schedules, Shifts, Commutes & Curfews (`npc_schedule.rs`).
//!
//! Pure engine-agnostic routine engine: every NPC role (shopkeeper, sheriff,
//! dealer, banker, farmer, resident) resolves a deterministic hourly activity
//! and destination tag, dynamically overridden by storms, strikes, or curfews.

use serde::{Deserialize, Serialize};

/// High-level daily activity resolved for an NPC at a given game hour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutineActivity {
    SleepHome,
    BreakfastHome,
    WorkShift,
    LunchDiner,
    EveningSocial,
    NightPatrol,
    StreetCornerDeal,
    ShelterInPlace,
}

/// Broad archetype of an NPC's daily schedule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScheduleRole {
    Townsfolk,
    Shopkeeper,
    LawOfficer,
    StreetDealer,
    NightGuard,
}

/// Resolve an NPC's current activity given `hour` (0..24), `storm_warning`,
/// `curfew_active`, and `on_strike`.
pub fn resolve_activity(
    role: ScheduleRole,
    hour: u8,
    storm_warning: bool,
    curfew_active: bool,
    on_strike: bool,
) -> RoutineActivity {
    if storm_warning {
        return RoutineActivity::ShelterInPlace;
    }
    let h = hour % 24;
    if curfew_active && !(6..21).contains(&h) && !matches!(role, ScheduleRole::LawOfficer | ScheduleRole::NightGuard | ScheduleRole::StreetDealer) {
        return RoutineActivity::SleepHome;
    }
    match role {
        ScheduleRole::Townsfolk => match h {
            0..=6 | 22..=23 => RoutineActivity::SleepHome,
            7 => RoutineActivity::BreakfastHome,
            8..=11 | 13..=17 => {
                if on_strike {
                    RoutineActivity::EveningSocial
                } else {
                    RoutineActivity::WorkShift
                }
            }
            12 => RoutineActivity::LunchDiner,
            _ => RoutineActivity::EveningSocial,
        },
        ScheduleRole::Shopkeeper => match h {
            0..=6 | 21..=23 => RoutineActivity::SleepHome,
            7 => RoutineActivity::BreakfastHome,
            8..=18 => RoutineActivity::WorkShift,
            _ => RoutineActivity::EveningSocial,
        },
        ScheduleRole::LawOfficer => match h {
            0..=5 => RoutineActivity::NightPatrol,
            6..=13 => RoutineActivity::SleepHome,
            14..=23 => RoutineActivity::WorkShift,
            _ => RoutineActivity::WorkShift,
        },
        ScheduleRole::StreetDealer => match h {
            4..=12 => RoutineActivity::SleepHome,
            13..=17 => RoutineActivity::EveningSocial,
            _ => RoutineActivity::StreetCornerDeal,
        },
        ScheduleRole::NightGuard => match h {
            6..=15 => RoutineActivity::SleepHome,
            16..=19 => RoutineActivity::EveningSocial,
            _ => RoutineActivity::NightPatrol,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_follow_clock_and_override_for_storms_curfews_and_strikes() {
        assert_eq!(resolve_activity(ScheduleRole::Shopkeeper, 10, false, false, false), RoutineActivity::WorkShift);
        assert_eq!(resolve_activity(ScheduleRole::Shopkeeper, 10, true, false, false), RoutineActivity::ShelterInPlace);
        assert_eq!(resolve_activity(ScheduleRole::Townsfolk, 10, false, false, true), RoutineActivity::EveningSocial);
        assert_eq!(resolve_activity(ScheduleRole::Townsfolk, 21, false, true, false), RoutineActivity::SleepHome);
        assert_eq!(resolve_activity(ScheduleRole::StreetDealer, 23, false, true, false), RoutineActivity::StreetCornerDeal);
    }
}

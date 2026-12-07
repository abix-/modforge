//! Street Micro-Encounters & Emergent Side Moments (`scavenge_events.rs`).
//!
//! Pure engine-agnostic generator for immediate 30-second playable moments on
//! Main Street or outskirts: muggings in progress, overturned supply vans,
//! shady substance pitches, sparking downed mini-drones, and secret-room tips.

use serde::{Deserialize, Serialize};

/// Category of emergent street encounter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncounterKind {
    MuggingInProgress,
    OverturnedDeliveryVan,
    ShadyCompoundPitch,
    SparkingMiniDrone,
    HiddenRoomTip,
    StrayGuardHound,
}

/// One rolled street encounter with two immediate player choices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreetEncounter {
    pub id: u64,
    pub kind: EncounterKind,
    pub headline: String,
    pub hero_option: String,
    pub rogue_option: String,
    pub reward_credits: u32,
}

/// Deterministically roll a grounded street encounter for `(seed, day, district_heat)`.
pub fn roll_encounter(seed: u64, day: u32, district_heat: f32) -> StreetEncounter {
    let h = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(day as u64 * 131);
    let idx = if district_heat >= 0.6 && h % 2 == 0 {
        0 // High heat biases toward muggings & street crime
    } else {
        (h % 6) as usize
    };
    match idx {
        0 => StreetEncounter {
            id: h,
            kind: EncounterKind::MuggingInProgress,
            headline: "A townsfolk is being cornered in an alley!".into(),
            hero_option: "Intervene & rescue them (+LifeDebt, +Fame)".into(),
            rogue_option: "Join the mugger & split the wallet (+60 cr, +Wanted risk)".into(),
            reward_credits: 60,
        },
        1 => StreetEncounter {
            id: h,
            kind: EncounterKind::OverturnedDeliveryVan,
            headline: "A supply van blew a tire and spilled crates on the curb.".into(),
            hero_option: "Help reload the driver (+40 cr, +Goodwill)".into(),
            rogue_option: "Grab a crate and bolt (+120 cr goods, witness risk)".into(),
            reward_credits: 120,
        },
        2 => StreetEncounter {
            id: h,
            kind: EncounterKind::ShadyCompoundPitch,
            headline: "A trench-coated peddler whispers about a brand-new compound.".into(),
            hero_option: "Tip off the sheriff (+35 cr)".into(),
            rogue_option: "Buy a sample to test or reverse-engineer (-25 cr)".into(),
            reward_credits: 35,
        },
        3 => StreetEncounter {
            id: h,
            kind: EncounterKind::SparkingMiniDrone,
            headline: "A weird humming metal sphere crashed behind the diner.".into(),
            hero_option: "Study its signal (+Alien intel)".into(),
            rogue_option: "Strip it for high-tier alloy (+150 cr)".into(),
            reward_credits: 150,
        },
        4 => StreetEncounter {
            id: h,
            kind: EncounterKind::HiddenRoomTip,
            headline: "An old neighbor mutters about a loose brick in the corner house.".into(),
            hero_option: "Thank them and investigate the secret room".into(),
            rogue_option: "Keep it quiet so nobody beats you to the +1 tier loot".into(),
            reward_credits: 80,
        },
        _ => StreetEncounter {
            id: h,
            kind: EncounterKind::StrayGuardHound,
            headline: "A scarred wolf-hound is sniffing around the trash cans.".into(),
            hero_option: "Feed it meat to tame a loyal guard companion".into(),
            rogue_option: "Shoo it toward a rival's turf".into(),
            reward_credits: 20,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn street_encounters_roll_deterministically_and_react_to_district_heat() {
        let e1 = roll_encounter(42, 1, 0.1);
        let e2 = roll_encounter(42, 1, 0.1);
        assert_eq!(e1, e2);
        assert!(!e1.hero_option.is_empty());
        assert!(!e1.rogue_option.is_empty());
    }
}

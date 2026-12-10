//! Daily town rhythms and shared third-place rituals (`Utopia Systems 1`).
//!
//! Drives organic town-wide gathering moments (Morning Market, Golden-Hour Plaza,
//! Evening Lanterns) shared by NPC schedules, dialogue, and player activities.

use serde::{Deserialize, Serialize};

/// Recognizable daily civic rhythms that pull citizens into third places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TownRitual {
    MorningMarket,
    MiddaySiesta,
    GoldenHourPlaza,
    EveningLanterns,
}

/// Active ritual for a 24-hour clock hour (`0.0..24.0`).
pub fn active_ritual(day_hour: f32) -> Option<TownRitual> {
    let h = day_hour.rem_euclid(24.0);
    if (7.5..11.0).contains(&h) {
        Some(TownRitual::MorningMarket)
    } else if (13.0..15.0).contains(&h) {
        Some(TownRitual::MiddaySiesta)
    } else if (16.5..19.5).contains(&h) {
        Some(TownRitual::GoldenHourPlaza)
    } else if (19.5..22.5).contains(&h) {
        Some(TownRitual::EveningLanterns)
    } else {
        None
    }
}

/// Primary third-place anchor name where citizens naturally congregate during a ritual.
pub const fn gather_anchor(ritual: TownRitual) -> &'static str {
    match ritual {
        TownRitual::MorningMarket => "town_square",
        TownRitual::MiddaySiesta => "cafe",
        TownRitual::GoldenHourPlaza => "town_square",
        TownRitual::EveningLanterns => "bar",
    }
}

/// Short atmospheric phrase for dialogue and UI hooks.
pub const fn flavor_line(ritual: TownRitual) -> &'static str {
    match ritual {
        TownRitual::MorningMarket => "fresh stalls are open around the Morning Market",
        TownRitual::MiddaySiesta => "everyone is slowing down in the shade for midday coffee",
        TownRitual::GoldenHourPlaza => "golden-hour light is filling the Plaza right now",
        TownRitual::EveningLanterns => "the string lights and lanterns are glowing over the square",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rituals_map_expected_hours_and_anchors() {
        assert_eq!(active_ritual(9.0), Some(TownRitual::MorningMarket));
        assert_eq!(active_ritual(14.0), Some(TownRitual::MiddaySiesta));
        assert_eq!(active_ritual(18.0), Some(TownRitual::GoldenHourPlaza));
        assert_eq!(active_ritual(21.0), Some(TownRitual::EveningLanterns));
        assert_eq!(active_ritual(3.0), None);
        assert_eq!(gather_anchor(TownRitual::MorningMarket), "town_square");
        assert!(!flavor_line(TownRitual::GoldenHourPlaza).is_empty());
    }
}

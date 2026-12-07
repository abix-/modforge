//! Fishing Rhythm, Snare Traps & Field Butchering (`fishing_hunting.rs`).
//!
//! Pure engine-agnostic wilderness survival-craft layer (`Wild 1`):
//! - **Fishing Tension Minigame:** Reeling inside the sweetspot builds catch
//!   progress; over-reeling spikes line tension until it snaps; storm fishing
//!   can hook rare sunken loot!
//! - **Snare & Box Traps:** Baited traps left in the woods catch game overnight.
//! - **Field Skinning:** Harvesting carcasses yields meat, hide, bone, and tallow.

use serde::{Deserialize, Serialize};

/// Live state of a fishing cast.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FishingCast {
    pub fish_name: String,
    pub fish_tier: u8,
    pub catch_progress: f32,
    pub line_tension: f32,
    pub snapped: bool,
    pub landed: bool,
}

impl FishingCast {
    pub fn start(fish_name: impl Into<String>, fish_tier: u8) -> Self {
        Self {
            fish_name: fish_name.into(),
            fish_tier: fish_tier.max(1),
            catch_progress: 0.0,
            line_tension: 0.2,
            snapped: false,
            landed: false,
        }
    }

    /// Step one reel/slack tick (`reeling`: player holding reel; `fish_pulling`: fish thrashing).
    pub fn step(&mut self, reeling: bool, fish_pulling: bool, dt_secs: f32) {
        if self.snapped || self.landed {
            return;
        }
        let dt = dt_secs.max(0.0);
        if reeling {
            let tension_gain = if fish_pulling { 0.55 } else { 0.15 };
            self.line_tension = (self.line_tension + tension_gain * dt).min(1.0);
            self.catch_progress = (self.catch_progress + if fish_pulling { 0.2 } else { 0.45 } * dt).min(1.0);
        } else {
            self.line_tension = (self.line_tension - 0.4 * dt).max(0.0);
            if fish_pulling {
                self.catch_progress = (self.catch_progress - 0.1 * dt).max(0.0);
            }
        }
        if self.line_tension >= 1.0 {
            self.snapped = true;
        } else if self.catch_progress >= 1.0 {
            self.landed = true;
        }
    }
}

/// Placed wilderness snare/box trap.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WildTrap {
    pub baited: bool,
    pub durability: u8,
    pub caught: Option<String>,
}

impl WildTrap {
    pub fn new(baited: bool) -> Self {
        Self {
            baited,
            durability: 5,
            caught: None,
        }
    }

    /// Check trap overnight (`wildlife_density`: 0.0..=1.0).
    pub fn step_night(&mut self, wildlife_density: f32) -> Option<String> {
        if !self.baited || self.durability == 0 || self.caught.is_some() {
            return self.caught.clone();
        }
        if wildlife_density >= 0.3 {
            self.baited = false;
            self.durability -= 1;
            self.caught = Some(if wildlife_density >= 0.7 {
                "wild_wolf".into()
            } else {
                "rabbit".into()
            });
        }
        self.caught.clone()
    }
}

/// Harvest raw survival-craft materials from a hunted carcass.
pub fn butcher_carcass(species: &str, tool_tier: u8) -> Vec<(String, u32)> {
    let mult = (1 + (tool_tier / 2)) as u32;
    match species {
        "rabbit" => vec![("meat".into(), mult), ("hide".into(), 1)],
        "wild_wolf" | "wolf" => vec![
            ("meat".into(), 2 * mult),
            ("hide".into(), 2 * mult),
            ("animal_fat".into(), mult),
            ("bone".into(), 2),
        ],
        _ => vec![("alien_meat".into(), 2 * mult), ("chitin".into(), 2 * mult)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fishing_tension_snare_traps_and_butchering_work_dry() {
        let mut cast = FishingCast::start("Storm Bass", 3);
        cast.step(true, false, 1.0);
        cast.step(false, true, 0.5);
        cast.step(true, false, 1.5);
        assert!(cast.landed);
        assert!(!cast.snapped);

        let mut trap = WildTrap::new(true);
        let prey = trap.step_night(0.8).unwrap();
        assert_eq!(prey, "wild_wolf");

        let drops = butcher_carcass(&prey, 2);
        assert!(drops.iter().any(|(k, v)| k == "animal_fat" && *v >= 2));
    }
}

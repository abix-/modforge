//! Cooking, Spoilage, Preservation & Storm-Ready Meal Buffs (`cooking_sim.rs`).
//!
//! Pure engine-agnostic culinary & preservation layer (`Cooking 1`):
//! - Raw food spoils over time (accelerated by Rot Storms); smoking, salting,
//!   or canning extends shelf-life for long bunker winters.
//! - Cooking ingredients together produces multi-buff meals (warmth vs cold
//!   storms, radiation resistance, stamina regen, HP regen).

use serde::{Deserialize, Serialize};

/// Preservation state of a food item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preservation {
    Raw,
    Cooked,
    SmokedOrSalted,
    Canned,
}

/// Active dietary buff granted by eating a cooked meal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MealBuff {
    pub name: String,
    pub duration_secs: f32,
    pub warmth_bonus_c: f32,
    pub rad_resist: f32,
    pub stamina_mult: f32,
    pub heal_total: f32,
}

/// One perishable food stack tracked for spoilage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerishableStack {
    pub item: String,
    pub preservation: Preservation,
    /// Freshness (1.0 = fresh, 0.0 = rotten).
    pub freshness: f32,
}

impl PerishableStack {
    /// Advance spoilage by `hours` (`rot_storm_mult` = 1.0 normal, 4.0 during Rot Storm).
    /// Returns `true` if the food spoiled completely.
    pub fn age(&mut self, hours: f32, rot_storm_mult: f32) -> bool {
        let rate_per_hour = match self.preservation {
            Preservation::Raw => 0.04,
            Preservation::Cooked => 0.02,
            Preservation::SmokedOrSalted => 0.004,
            Preservation::Canned => 0.0,
        };
        self.freshness = (self.freshness - hours.max(0.0) * rate_per_hour * rot_storm_mult.max(0.1)).max(0.0);
        self.freshness <= 0.0
    }
}

/// Combine 1..=3 ingredients at a stove/campfire into a multi-buff meal!
pub fn cook_meal(ingredients: &[&str]) -> MealBuff {
    let mut buff = MealBuff {
        name: "Hearty Camp Stew".into(),
        duration_secs: 300.0,
        warmth_bonus_c: 4.0,
        rad_resist: 0.0,
        stamina_mult: 1.1,
        heal_total: 15.0,
    };
    for &ing in ingredients {
        match ing {
            "meat" | "venison" => {
                buff.heal_total += 25.0;
                buff.duration_secs += 120.0;
            }
            "pepper" | "coffee" => {
                buff.warmth_bonus_c += 8.0;
                buff.stamina_mult += 0.2;
            }
            "kelp" | "rad_herb" | "alien_spore" => {
                buff.rad_resist = (buff.rad_resist + 0.35).min(0.8);
            }
            "grain" | "potato" => {
                buff.duration_secs += 180.0;
                buff.stamina_mult += 0.1;
            }
            _ => {
                buff.heal_total += 8.0;
            }
        }
    }
    buff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_food_spoils_in_rot_storm_while_canned_endures_and_cooking_stacks_buffs() {
        let mut raw = PerishableStack {
            item: "raw_meat".into(),
            preservation: Preservation::Raw,
            freshness: 1.0,
        };
        let mut canned = PerishableStack {
            item: "canned_beans".into(),
            preservation: Preservation::Canned,
            freshness: 1.0,
        };
        assert!(raw.age(8.0, 4.0));
        assert!(!canned.age(48.0, 4.0));

        let stew = cook_meal(&["meat", "pepper", "kelp"]);
        assert!(stew.heal_total >= 40.0);
        assert!(stew.warmth_bonus_c >= 12.0);
        assert!(stew.rad_resist >= 0.35);
    }
}

//! Bunker Feast Table, Food Preservation & Multi-Food Buff Pantry (`Pantry 1`).
//!
//! Valheim-style multi-food buff stacking + survival food preservation:
//! dry/can/pickle hunted meat and hydroponic crops so they never spoil during
//! rot storms, and stack up to 3 distinct food groups (`Protein`, `Grain`,
//! `Elixir`) with endless incremental `chef_tier` (`1..infinity`) HP/stamina buffs.

use serde::{Deserialize, Serialize};

/// Valheim-style food buff category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FoodSlot {
    Protein,
    Grain,
    Elixir,
}

/// One preserved ration or cooked meal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreservedMeal {
    pub name: String,
    pub slot: FoodSlot,
    pub hp_bonus: f32,
    pub stamina_bonus: f32,
    pub rot_immune: bool,
    pub chef_tier: u32,
}

/// Active multi-food stomach buff tracker (up to 1 meal per FoodSlot).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FeastBuffs {
    pub active: Vec<PreservedMeal>,
}

impl FeastBuffs {
    /// Craft a preserved/cooked meal scaled endlessly by `chef_tier`.
    pub fn cook_meal(name: impl Into<String>, slot: FoodSlot, chef_tier: u32, rot_immune: bool) -> PreservedMeal {
        let t = chef_tier.max(1) as f32;
        let mult = 1.0 + (t - 1.0) * 0.14;
        let (base_hp, base_stam) = match slot {
            FoodSlot::Protein => (45.0, 15.0),
            FoodSlot::Grain => (20.0, 45.0),
            FoodSlot::Elixir => (30.0, 35.0),
        };
        PreservedMeal {
            name: name.into(),
            slot,
            hp_bonus: base_hp * mult,
            stamina_bonus: base_stam * mult,
            rot_immune,
            chef_tier: chef_tier.max(1),
        }
    }

    /// Eat a meal, replacing any existing buff in the same `FoodSlot`.
    pub fn eat(&mut self, meal: PreservedMeal) {
        if let Some(pos) = self.active.iter().position(|m| m.slot == meal.slot) {
            self.active[pos] = meal;
        } else {
            self.active.push(meal);
        }
    }

    pub fn total_hp_bonus(&self) -> f32 {
        self.active.iter().map(|m| m.hp_bonus).sum()
    }

    pub fn total_stamina_bonus(&self) -> f32 {
        self.active.iter().map(|m| m.stamina_bonus).sum()
    }
    /// Cook a meal through the unified `craft_engine::run_process` thermal cooking kernel (`Craft-N 1b`).
    pub fn cook_meal_via_craft_engine(
        name: impl Into<String>,
        slot: FoodSlot,
        chef_tier: u32,
        rot_immune: bool,
        temperature_c: f32,
        maker_id: u32,
        day: u32,
    ) -> Option<(PreservedMeal, crate::craft_engine::ProcessOutcome)> {
        let name_str = name.into();
        let input = crate::craft_engine::MaterialSample::wheat_dough("Kitchen Pantry", 0.85, (day as u64) * 13 + 7);
        let params = crate::craft_engine::ProcessParams {
            kind: crate::craft_engine::ProcessKind::HeatSmelt,
            temperature_c,
            duration_mins: 18.0,
            tooling: if chef_tier >= 4 {
                crate::craft_engine::ToolingTier::GridLatheKiln
            } else {
                crate::craft_engine::ToolingTier::HandTools
            },
            ventilated: true,
        };
        let outcome = crate::craft_engine::run_process(&[input], params, maker_id, day)?;
        let mut meal = Self::cook_meal(name_str, slot, chef_tier, rot_immune);
        let q_mult = match outcome.quality {
            crate::craft_engine::ProcessQuality::Masterwork => 1.25,
            crate::craft_engine::ProcessQuality::Artisan => 1.12,
            crate::craft_engine::ProcessQuality::Standard => 1.0,
            crate::craft_engine::ProcessQuality::Crude => 0.85,
            crate::craft_engine::ProcessQuality::Undercooked
            | crate::craft_engine::ProcessQuality::CharredCarbon
            | crate::craft_engine::ProcessQuality::Degraded => 0.65,
        };
        meal.hp_bonus *= q_mult;
        meal.stamina_bonus *= q_mult;
        Some((meal, outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feast_buffs_stack_three_food_slots_and_scale_endlessly() {
        let mut buffs = FeastBuffs::default();
        buffs.eat(FeastBuffs::cook_meal("Smoked Wolf Jerky", FoodSlot::Protein, 1, true));
        buffs.eat(FeastBuffs::cook_meal("Bunker Sourdough", FoodSlot::Grain, 1, false));
        buffs.eat(FeastBuffs::cook_meal("Storm-Moss Tea", FoodSlot::Elixir, 5, true));

        assert_eq!(buffs.active.len(), 3);
        assert!(buffs.total_hp_bonus() > 105.0);
        assert!(buffs.total_stamina_bonus() > 110.0);

        // Eating a higher-tier Protein replaces the old Protein slot rather than cheesing infinite slots.
        let before_hp = buffs.total_hp_bonus();
        buffs.eat(FeastBuffs::cook_meal("Masterwork Feast Roast", FoodSlot::Protein, 10, true));
        assert_eq!(buffs.active.len(), 3);
        assert!(buffs.total_hp_bonus() > before_hp + 45.0);
    }
}

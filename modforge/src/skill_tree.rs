//! Endless Incremental Survivor Mastery & Skill Perks (`Perks 1`).
//!
//! Easy-to-play, hard-to-master RPG progression across 6 disciplines
//! (`Combat`, `Stealth`, `Crafting`, `Foraging`, `Engineering`, `Diplomacy`)
//! with uncapped levels (`1..infinity`) that naturally grow through play and
//! directly enhance parry timing, grapple cooldown, weakspot yield, and crafting.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Core survivor mastery discipline (LOTJ Depth 6 multi-domain learn-by-doing).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Discipline {
    Combat,
    Stealth,
    Crafting,
    Foraging,
    Engineering,
    Diplomacy,
    Slicing,
    Smuggling,
    Leadership,
    Medicine,
}

/// Real mechanical abilities unlocked through learn-by-doing skill mastery.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnlockedAbility {
    WipeForensicLogs,
    InterceptEncryptedComlink,
    ForgeCargoManifest,
    AssemblePrototype,
    NegotiateTradePact,
    FieldSurgery,
    CommandSquad,
}

/// Progress in one discipline.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DisciplineProgress {
    pub level: u32,
    pub xp: f32,
}

impl DisciplineProgress {
    pub fn xp_for_next(&self) -> f32 {
        100.0 * 1.15_f32.powi(self.level as i32)
    }

    pub fn add_xp(&mut self, amount: f32) -> u32 {
        self.xp += amount.max(0.0);
        let mut gained = 0;
        while self.xp >= self.xp_for_next() {
            self.xp -= self.xp_for_next();
            self.level = self.level.saturating_add(1);
            gained += 1;
        }
        gained
    }
}

/// Complete survivor mastery sheet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SurvivorPerks {
    pub disciplines: BTreeMap<Discipline, DisciplineProgress>,
}

impl SurvivorPerks {
    pub fn gain_xp(&mut self, d: Discipline, xp: f32) -> u32 {
        self.disciplines.entry(d).or_default().add_xp(xp)
    }

    pub fn level(&self, d: Discipline) -> u32 {
        self.disciplines.get(&d).map_or(0, |p| p.level)
    }

    /// Endless multiplier for `d` (+3% per level, uncapped).
    pub fn bonus_mult(&self, d: Discipline) -> f32 {
        1.0 + (self.level(d) as f32) * 0.03
    }

    /// Extra Sekiro/Smash perfect-parry ticks unlocked by Combat mastery (+1 tick every 5 levels, capped at +6).
    pub fn extra_parry_ticks(&self) -> u32 {
        (self.level(Discipline::Combat) / 5).min(6)
    }

    /// LOTJ Depth 6: Check whether this actor has unlocked a real mechanical ability
    /// through learn-by-doing mastery (symmetrical for player and NPCs alike).
    pub fn has_ability(&self, ability: UnlockedAbility) -> bool {
        match ability {
            UnlockedAbility::WipeForensicLogs => self.level(Discipline::Slicing) >= 3,
            UnlockedAbility::InterceptEncryptedComlink => self.level(Discipline::Slicing) >= 5,
            UnlockedAbility::ForgeCargoManifest => self.level(Discipline::Smuggling) >= 3,
            UnlockedAbility::AssemblePrototype => self.level(Discipline::Engineering) >= 4,
            UnlockedAbility::NegotiateTradePact => self.level(Discipline::Diplomacy) >= 3,
            UnlockedAbility::FieldSurgery => self.level(Discipline::Medicine) >= 3,
            UnlockedAbility::CommandSquad => self.level(Discipline::Leadership) >= 4,
        }
    }

    /// Endgame LOTJ 6: Universal combat damage multiplier for both players and NPCs.
    pub fn combat_damage_mult(&self) -> f32 {
        self.bonus_mult(Discipline::Combat).min(2.25)
    }

    /// Endgame LOTJ 6: Universal engineering craft quality bonus (0.0..=60.0).
    pub fn craft_quality_bonus(&self) -> f32 {
        (self.level(Discipline::Engineering) as f32 * 5.0).min(60.0)
    }

    /// Endgame LOTJ 6: Universal slicing intrusion skill bonus (0.0..=0.65).
    pub fn slice_bonus(&self) -> f32 {
        (self.level(Discipline::Slicing) as f32 * 0.08).min(0.65)
    }

    /// Endgame LOTJ 6: Universal smuggling concealment bonus (0.0..=0.50).
    pub fn smuggle_bonus(&self) -> f32 {
        (self.level(Discipline::Smuggling) as f32 * 0.06).min(0.50)
    }

    /// Endgame LOTJ 6: Universal diplomacy price discount multiplier (0.70..=1.0).
    pub fn diplomacy_discount(&self) -> f32 {
        (1.0 - self.level(Discipline::Diplomacy) as f32 * 0.025).max(0.70)
    }

    /// Rev 7: Sum of all 10 discipline levels.
    pub fn total_level(&self) -> u32 {
        self.disciplines.values().map(|p| p.level).sum()
    }

    /// Rev 7: Highest-leveled discipline for emergent character identity.
    pub fn highest_discipline(&self) -> Option<(Discipline, u32)> {
        self.disciplines
            .iter()
            .max_by_key(|(_, p)| p.level)
            .map(|(&d, p)| (d, p.level))
    }

    /// Rev 7: Emergent dynamic character title derived purely from learned skills.
    pub fn title(&self) -> &'static str {
        let Some((disc, lvl)) = self.highest_discipline() else {
            return "Newcomer";
        };
        if lvl < 2 {
            return "Town Resident";
        }
        match disc {
            Discipline::Combat => {
                if lvl >= 6 {
                    "Warlord"
                } else {
                    "Enforcer"
                }
            }
            Discipline::Foraging => {
                if lvl >= 6 {
                    "Master Harvester"
                } else {
                    "Prospector"
                }
            }
            Discipline::Crafting => {
                if lvl >= 6 {
                    "Master Artisan"
                } else {
                    "Fabricator"
                }
            }
            Discipline::Stealth => {
                if lvl >= 6 {
                    "Shadow Ghost"
                } else {
                    "Infiltrator"
                }
            }
            Discipline::Engineering => {
                if lvl >= 6 {
                    "Chief Architect"
                } else {
                    "Systems Engineer"
                }
            }
            Discipline::Slicing => {
                if lvl >= 6 {
                    "Cyber Phantom"
                } else {
                    "Net Slicer"
                }
            }
            Discipline::Diplomacy => {
                if lvl >= 6 {
                    "Grand Statesman"
                } else {
                    "Envoy"
                }
            }
            Discipline::Smuggling => {
                if lvl >= 6 {
                    "Void Runner"
                } else {
                    "Smuggler"
                }
            }
            Discipline::Medicine => {
                if lvl >= 6 {
                    "Bio-Alchemist"
                } else {
                    "Field Medic"
                }
            }
            Discipline::Leadership => {
                if lvl >= 6 {
                    "Industrial Tycoon"
                } else {
                    "Org Director"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survivor_perks_level_endlessly_and_unlock_feel_bonuses() {
        let mut perks = SurvivorPerks::default();
        let gained = perks.gain_xp(Discipline::Combat, 5000.0);
        assert!(gained >= 10);
        assert!(perks.bonus_mult(Discipline::Combat) > 1.30);
        assert!(perks.extra_parry_ticks() >= 2);
    }
}

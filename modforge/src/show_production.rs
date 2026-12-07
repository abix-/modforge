//! Alien TV live production, edited recaps, sponsors & pay-per-view (`show_production.rs`).
//!
//! Covers `Show 2, 4, 5, 6, 7, 8` in one DRY engine: live camera framing,
//! sensationalized recaps, sponsor product drops, ratings-driven director
//! trouble, per-person popularity favor/torment, and pay-per-view spy channels.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One alien sponsor commercial whose product actually spawns in surface loot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SponsorSpot {
    pub brand: String,
    pub item: String,
    pub drop_count: u32,
}

/// Complete TV broadcast production state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShowProduction {
    pub live_target_actor: u64,
    pub ratings: f32,
    pub dull_ticks: u32,
    pub popularity: BTreeMap<u64, f32>,
    pub active_sponsors: Vec<SponsorSpot>,
    pub ppv_unlocked_bunkers: Vec<String>,
    pub edited_recaps: Vec<String>,
}

impl ShowProduction {
    /// Dramatically edit a raw deed into a sensationalized "LAST TIME ON TOPSIDE" recap.
    pub fn edit_recap(&mut self, actor: &str, raw_deed: &str) -> String {
        let line = format!("EXCLUSIVE DRAMA: {actor} shocked the galaxy — \"{raw_deed}\"!");
        self.edited_recaps.push(line.clone());
        if self.edited_recaps.len() > 16 {
            self.edited_recaps.remove(0);
        }
        line
    }

    /// Record a sponsor commercial that seeds real items into surface loot tables.
    pub fn air_sponsor(&mut self, brand: impl Into<String>, item: impl Into<String>, drop_count: u32) {
        self.active_sponsors.push(SponsorSpot {
            brand: brand.into(),
            item: item.into(),
            drop_count: drop_count.max(1),
        });
    }

    /// Step viewer ratings: dull stretches drop ratings and return `true` when
    /// the Alien Director should send trouble (`Show 6`).
    pub fn tick_ratings(&mut self, exciting_deed: bool) -> bool {
        if exciting_deed {
            self.dull_ticks = 0;
            self.ratings = (self.ratings + 0.15).clamp(0.1, 5.0);
            false
        } else {
            self.dull_ticks = self.dull_ticks.saturating_add(1);
            self.ratings = (self.ratings - 0.02).max(0.1);
            if self.dull_ticks >= 12 {
                self.dull_ticks = 0;
                true
            } else {
                false
            }
        }
    }

    /// Shift a contestant's popularity (`Show 7`: favorites get gifts, hated get hard storms).
    pub fn shift_popularity(&mut self, actor_id: u64, delta: f32) -> f32 {
        let p = self.popularity.entry(actor_id).or_insert(0.0);
        *p = (*p + delta).clamp(-10.0, 10.0);
        *p
    }

    /// Unlock a rival bunker's live pay-per-view spy channel (`Show 8`).
    pub fn unlock_ppv(&mut self, bunker_id: impl Into<String>) -> bool {
        let id = bunker_id.into();
        if self.ppv_unlocked_bunkers.contains(&id) {
            return false;
        }
        self.ppv_unlocked_bunkers.push(id);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_production_edits_recaps_tracks_dull_trouble_and_ppv() {
        let mut prod = ShowProduction { ratings: 1.0, ..Default::default() };
        assert!(prod.edit_recap("Player", "raided the clinic").contains("EXCLUSIVE DRAMA"));
        prod.air_sponsor("Zorg Cola", "soda", 4);
        assert_eq!(prod.active_sponsors.len(), 1);
        let mut trouble = false;
        for _ in 0..12 {
            if prod.tick_ratings(false) {
                trouble = true;
            }
        }
        assert!(trouble);
        assert!(prod.shift_popularity(1, 3.5) > 3.0);
        assert!(prod.unlock_ppv("bunker_east"));
    }
}

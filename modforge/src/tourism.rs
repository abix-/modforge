//! Hospitality, Inns, Alien Safari & Storm Tourism (`tourism.rs`).
//!
//! Pure engine-agnostic hospitality layer: districts and player-owned venues
//! host visitors (merchants, pilgrims, or alien safari tourists after wall
//! contact), earning daily lodging revenue that collapses during high crime
//! or active Chaos incursions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One hospitality venue (inn, tavern, bunker hostel, alien safari lodge).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Venue {
    pub id: u64,
    pub name: String,
    pub owner: String,
    pub district: String,
    pub capacity: u32,
    pub nightly_rate: u32,
    pub appeal: f32,
    pub current_guests: u32,
}

/// Complete tourism & hospitality board.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TourismBoard {
    pub next_id: u64,
    pub venues: BTreeMap<u64, Venue>,
}

impl TourismBoard {
    pub fn open_venue(
        &mut self,
        name: impl Into<String>,
        owner: impl Into<String>,
        district: impl Into<String>,
        capacity: u32,
        nightly_rate: u32,
        appeal: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.venues.insert(
            id,
            Venue {
                id,
                name: name.into(),
                owner: owner.into(),
                district: district.into(),
                capacity: capacity.max(1),
                nightly_rate: nightly_rate.max(5),
                appeal: appeal.clamp(0.1, 1.0),
                current_guests: 0,
            },
        );
        id
    }

    /// Simulate one day of bookings given regional `safety` (0.0..=1.0).
    /// Pays revenue into `credits` and returns total revenue earned.
    pub fn step_day(&mut self, safety: f32, credits: &mut BTreeMap<String, u32>) -> u32 {
        let mut total = 0u32;
        let s = safety.clamp(0.0, 1.0);
        for v in self.venues.values_mut() {
            let fill = (v.appeal * s).clamp(0.0, 1.0);
            let guests = (v.capacity as f32 * fill).round() as u32;
            v.current_guests = guests;
            let rev = guests.saturating_mul(v.nightly_rate);
            if rev > 0 {
                *credits.entry(v.owner.clone()).or_default() =
                    credits.entry(v.owner.clone()).or_default().saturating_add(rev);
                total = total.saturating_add(rev);
            }
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hospitality_venues_earn_when_safe_and_empty_during_chaos() {
        let mut board = TourismBoard::default();
        let inn = board.open_venue("Main St Inn", "player", "town", 10, 25, 0.8);
        let mut credits = BTreeMap::new();

        let rev_safe = board.step_day(1.0, &mut credits);
        assert_eq!(rev_safe, 200);
        assert_eq!(board.venues[&inn].current_guests, 8);

        let rev_chaos = board.step_day(0.0, &mut credits);
        assert_eq!(rev_chaos, 0);
        assert_eq!(board.venues[&inn].current_guests, 0);
    }
}

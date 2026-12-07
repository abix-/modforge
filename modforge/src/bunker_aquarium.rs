//! Bunker Fish Hatchery & Underground Aquaculture (`FishFarm 1`).
//!
//! Powered underground aquaculture tanks safe from killing/wiping storms:
//! stock caught fish, feed and breed endless `Gen N` storm-adapted aquatic
//! protein & lipid oils feeding `Pantry 1` and `Brew 1`.

use serde::{Deserialize, Serialize};

/// One powered bunker aquaculture tank.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FishTank {
    pub id: String,
    pub species: String,
    pub generation: u32,
    pub fish_count: u32,
    pub capacity: u32,
    pub breed_progress: f32,
    pub tank_tier: u32,
}

impl FishTank {
    pub fn stock(id: impl Into<String>, species: impl Into<String>, initial_fish: u32) -> Self {
        Self {
            id: id.into(),
            species: species.into(),
            generation: 1,
            fish_count: initial_fish.max(2),
            capacity: 20,
            breed_progress: 0.0,
            tank_tier: 1,
        }
    }

    /// Endless incremental tank upgrade (+10 capacity & +20% breeding speed per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.tank_tier = self.tank_tier.saturating_add(tiers);
        self.capacity = self.capacity.saturating_add(tiers * 10);
    }

    /// Advance breeding when aerator is powered and at least 2 fish remain.
    pub fn tick(&mut self, dt_secs: f32, grid_powered: bool) -> u32 {
        if !grid_powered || self.fish_count < 2 || self.fish_count >= self.capacity {
            return 0;
        }
        let speed = 1.0 + (self.tank_tier.saturating_sub(1) as f32) * 0.20;
        self.breed_progress += (dt_secs / 90.0) * speed;
        let mut hatched = 0;
        while self.breed_progress >= 1.0 && self.fish_count < self.capacity {
            self.breed_progress -= 1.0;
            let born = 2.min(self.capacity - self.fish_count);
            self.fish_count += born;
            hatched += born;
        }
        hatched
    }

    /// Harvest half the surplus fish and selectively advance `generation + 1`.
    /// Returns `(fillets, lipid_oil_units)`.
    pub fn harvest(&mut self) -> (u32, u32) {
        if self.fish_count <= 2 {
            return (0, 0);
        }
        let take = (self.fish_count - 2) / 2;
        if take == 0 {
            return (0, 0);
        }
        self.fish_count -= take;
        self.generation = self.generation.saturating_add(1);
        let fillets = take * (1 + self.generation / 3);
        let oils = take * (1 + self.tank_tier / 2);
        (fillets, oils)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fish_tank_breeds_when_powered_and_scales_endlessly() {
        let mut tank = FishTank::stock("tank-1", "Cave Catfish", 4);
        assert_eq!(tank.tick(180.0, false), 0);

        let born = tank.tick(180.0, true);
        assert_eq!(born, 4);
        assert_eq!(tank.fish_count, 8);

        let (fillets, oils) = tank.harvest();
        assert!(fillets >= 3);
        assert!(oils >= 3);
        assert_eq!(tank.generation, 2);

        tank.upgrade_incremental(5);
        assert_eq!(tank.capacity, 70);
    }
}

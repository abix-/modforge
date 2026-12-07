//! Alien-Show Sponsor Airdrop Bidding & Supply Crate Drops (`Drop 1`).
//!
//! Between storms, alien sponsors and rival bunkers bid credits/popularity on
//! high-tier supply crates (`Medical`, `Weapons`, `Blueprints`, `StormCores`,
//! `ExoticChem`). Crate tier scales endlessly with `episode` and winning bid.

use serde::{Deserialize, Serialize};

/// Crate payload archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DropCategory {
    Medical,
    Weapons,
    Blueprints,
    StormCores,
    ExoticChem,
}

/// Active or resolved supply drop auction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AirdropAuction {
    pub episode: u32,
    pub category: DropCategory,
    pub highest_bidder: String,
    pub highest_bid: u32,
    pub drop_at: [f32; 2],
    pub claimed: bool,
}

impl AirdropAuction {
    pub fn open(episode: u32, category: DropCategory, drop_at: [f32; 2]) -> Self {
        Self {
            episode: episode.max(1),
            category,
            highest_bidder: "alien_sponsor".into(),
            highest_bid: 50 * episode.max(1),
            drop_at,
            claimed: false,
        }
    }

    /// Place a higher bid from any faction or the player.
    pub fn place_bid(&mut self, bidder: impl Into<String>, amount: u32) -> bool {
        if self.claimed || amount <= self.highest_bid {
            return false;
        }
        self.highest_bidder = bidder.into();
        self.highest_bid = amount;
        true
    }

    /// Endless loot tier inside the crate scaling by episode and total bid pool.
    pub fn crate_loot_tier(&self) -> u32 {
        self.episode + (self.highest_bid / 150)
    }

    /// Claim the physical crate on the surface.
    pub fn claim(&mut self) -> Option<u32> {
        if self.claimed {
            return None;
        }
        self.claimed = true;
        Some(self.crate_loot_tier())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn airdrop_auction_accepts_higher_bids_and_scales_loot_tier_endlessly() {
        let mut auc = AirdropAuction::open(3, DropCategory::StormCores, [120.0, -80.0]);
        assert!(!auc.place_bid("player", 100));
        assert!(auc.place_bid("player", 600));
        assert_eq!(auc.highest_bidder, "player");
        let tier = auc.claim().unwrap();
        assert!(tier >= 7);
        assert!(auc.claim().is_none());
    }
}

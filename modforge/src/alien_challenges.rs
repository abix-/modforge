//! Alien game-show challenges & 24-hour rule twists (`alien_challenges.rs`).
//!
//! Covers `Events 6`: daily challenges with endless-scaling rewards (`1..infinity`),
//! temporary world-rule twists (double loot, low gravity, no trading, open bounties),
//! and special alien broadcasts.

use serde::{Deserialize, Serialize};

/// Temporary 24-hour rule twist imposed by the alien showrunners.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleTwist {
    DoubleLoot,
    LowGravity,
    BountyFrenzy,
    BlackoutNight,
    ScarcityTax,
}

/// Active alien challenge with tiered reward scaling (`1..infinity`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlienChallenge {
    pub title: String,
    pub tier: u32,
    pub twist: RuleTwist,
    pub progress: u32,
    pub goal: u32,
    pub reward_credits: u32,
    pub completed: bool,
}

impl AlienChallenge {
    /// Roll a deterministic challenge for `(seed, episode, tier)`.
    pub fn roll(seed: u64, episode: u32, tier: u32) -> Self {
        let t = tier.max(1);
        let h = crate::ground::tile_hash(seed ^ 0xA11E_C4A1, (episode as i32, t as i32), 0xC4A1);
        let twists = [
            RuleTwist::DoubleLoot,
            RuleTwist::LowGravity,
            RuleTwist::BountyFrenzy,
            RuleTwist::BlackoutNight,
            RuleTwist::ScarcityTax,
        ];
        let twist = twists[(h as usize) % twists.len()];
        Self {
            title: format!("Episode {episode} Trial T{t} ({twist:?})"),
            tier: t,
            twist,
            progress: 0,
            goal: 2 + t * 2,
            reward_credits: 150 * t * t,
            completed: false,
        }
    }

    /// Advance challenge progress; returns reward credits once completed.
    pub fn advance(&mut self, amount: u32) -> u32 {
        if self.completed {
            return 0;
        }
        self.progress = self.progress.saturating_add(amount);
        if self.progress >= self.goal {
            self.completed = true;
            self.reward_credits
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alien_challenge_scales_rewards_endlessly_and_pays_on_completion() {
        let mut ch = AlienChallenge::roll(99, 3, 5);
        assert_eq!(ch.advance(1), 0);
        let payout = ch.advance(ch.goal);
        assert_eq!(payout, 150 * 25);
        assert!(ch.completed);
    }
}

//! Underground Casinos, Blood-Sport Arenas & Alien Betting Exchange (`gambling.rs`).
//!
//! Pure engine-agnostic wagering layer: dynamic parimutuel pools for arena
//! fights, survival-storm odds, rigged matches (with scandal detection), and
//! unpaid bookie debts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Status of a wagering event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarketStatus {
    Open,
    Settled { winner: String },
    VoidedScandal,
}

/// One placed wager on an outcome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wager {
    pub bettor: String,
    pub pick: String,
    pub stake: i64,
}

/// A live betting market (arena duel, storm survival, election, heist).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BettingMarket {
    pub id: u64,
    pub title: String,
    pub host_faction: String,
    pub house_rake: f32,
    pub wagers: Vec<Wager>,
    pub rigged_for: Option<String>,
    pub status: MarketStatus,
}

/// Complete betting exchange across human underground pits and alien viewer pools.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BettingExchange {
    pub next_id: u64,
    pub markets: BTreeMap<u64, BettingMarket>,
}

impl BettingExchange {
    pub fn open_market(
        &mut self,
        title: impl Into<String>,
        host_faction: impl Into<String>,
        house_rake: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.markets.insert(
            id,
            BettingMarket {
                id,
                title: title.into(),
                host_faction: host_faction.into(),
                house_rake: house_rake.clamp(0.0, 0.25),
                wagers: Vec::new(),
                rigged_for: None,
                status: MarketStatus::Open,
            },
        );
        id
    }

    pub fn place_wager(
        &mut self,
        market_id: u64,
        bettor: impl Into<String>,
        pick: impl Into<String>,
        stake: i64,
    ) -> bool {
        let Some(m) = self.markets.get_mut(&market_id) else {
            return false;
        };
        if m.status != MarketStatus::Open || stake <= 0 {
            return false;
        }
        m.wagers.push(Wager {
            bettor: bettor.into(),
            pick: pick.into(),
            stake,
        });
        true
    }

    pub fn rig_match(&mut self, market_id: u64, favored: impl Into<String>) -> bool {
        let Some(m) = self.markets.get_mut(&market_id) else {
            return false;
        };
        if m.status != MarketStatus::Open {
            return false;
        }
        m.rigged_for = Some(favored.into());
        true
    }

    /// Settle a market and return payouts (`actor -> credits_won`).
    /// If `scandal_exposed` is true on a rigged match, the market voids and refunds stakes.
    pub fn settle(
        &mut self,
        market_id: u64,
        winner: &str,
        scandal_exposed: bool,
    ) -> BTreeMap<String, i64> {
        let mut payouts = BTreeMap::new();
        let Some(m) = self.markets.get_mut(&market_id) else {
            return payouts;
        };
        if m.status != MarketStatus::Open {
            return payouts;
        }
        if scandal_exposed && m.rigged_for.is_some() {
            m.status = MarketStatus::VoidedScandal;
            for w in &m.wagers {
                *payouts.entry(w.bettor.clone()).or_default() += w.stake;
            }
            return payouts;
        }

        let total_pool: i64 = m.wagers.iter().map(|w| w.stake).sum();
        let house_cut = (total_pool as f32 * m.house_rake).round() as i64;
        let distributable = (total_pool - house_cut).max(0);
        let winning_stakes: i64 = m
            .wagers
            .iter()
            .filter(|w| w.pick == winner)
            .map(|w| w.stake)
            .sum();

        if house_cut > 0 {
            *payouts.entry(m.host_faction.clone()).or_default() += house_cut;
        }
        if winning_stakes > 0 {
            for w in m.wagers.iter().filter(|w| w.pick == winner) {
                let share =
                    (distributable as i128 * w.stake as i128 / winning_stakes as i128) as i64;
                *payouts.entry(w.bettor.clone()).or_default() += share;
            }
        }
        m.status = MarketStatus::Settled {
            winner: winner.to_string(),
        };
        payouts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parimutuel_betting_payouts_and_rigged_scandal_void_work_dry() {
        let mut ex = BettingExchange::default();
        let m1 = ex.open_market("Pit Duel #1", "syndicate", 0.10);
        assert!(ex.place_wager(m1, "player", "gladiator_a", 100));
        assert!(ex.place_wager(m1, "alien_whale", "gladiator_b", 300));

        let pay = ex.settle(m1, "gladiator_a", false);
        assert_eq!(pay["syndicate"], 40);
        assert_eq!(pay["player"], 360);

        let m2 = ex.open_market("Rigged Storm Pool", "syndicate", 0.05);
        assert!(ex.place_wager(m2, "player", "survive", 200));
        assert!(ex.rig_match(m2, "die"));
        let refund = ex.settle(m2, "die", true);
        assert_eq!(refund["player"], 200);
        assert_eq!(ex.markets[&m2].status, MarketStatus::VoidedScandal);
    }
}

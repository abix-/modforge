//! Dynamic Black Market, Secret Auctions & Laundering (`black_market.rs`).
//!
//! Pure engine-agnostic illicit economy layer: rotating secret auctions for
//! contraband, alien relics, and forged IDs; dirty-credit laundering with
//! heat-sensitive broker fees.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One item up for secret auction on the black market.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlackMarketLot {
    pub id: u64,
    pub item: String,
    pub seller: String,
    pub highest_bid: i64,
    pub highest_bidder: Option<String>,
    pub days_left: u32,
    pub heat: f32,
}

/// Complete black-market exchange and laundering network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlackMarketExchange {
    pub next_id: u64,
    pub lots: BTreeMap<u64, BlackMarketLot>,
    /// Dirty credits waiting to be washed per actor.
    pub dirty_credits: BTreeMap<String, i64>,
}

impl BlackMarketExchange {
    pub fn post_lot(
        &mut self,
        item: impl Into<String>,
        seller: impl Into<String>,
        reserve_price: i64,
        days_left: u32,
        heat: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.lots.insert(
            id,
            BlackMarketLot {
                id,
                item: item.into(),
                seller: seller.into(),
                highest_bid: reserve_price.max(10),
                highest_bidder: None,
                days_left: days_left.max(1),
                heat: heat.clamp(0.0, 1.0),
            },
        );
        id
    }

    pub fn place_bid(&mut self, lot_id: u64, bidder: impl Into<String>, amount: i64) -> bool {
        let Some(lot) = self.lots.get_mut(&lot_id) else {
            return false;
        };
        if amount <= lot.highest_bid {
            return false;
        }
        lot.highest_bid = amount;
        lot.highest_bidder = Some(bidder.into());
        true
    }

    /// Wash dirty credits through a shell business; higher `wanted_heat` increases the broker cut.
    pub fn launder(&mut self, actor: &str, amount: i64, wanted_heat: f32) -> i64 {
        let dirty = self.dirty_credits.entry(actor.to_string()).or_default();
        let to_wash = amount.max(0).min(*dirty);
        if to_wash == 0 {
            return 0;
        }
        *dirty -= to_wash;
        let fee_rate = (0.12 + wanted_heat.clamp(0.0, 1.0) * 0.28).min(0.45);
        ((to_wash as f32) * (1.0 - fee_rate)).round() as i64
    }

    /// Advance auction timers and return settled lots `(item, seller, winner, price)`.
    pub fn step_day(&mut self) -> Vec<(String, String, String, i64)> {
        let mut settled = Vec::new();
        let mut expired = Vec::new();
        for (&id, lot) in &mut self.lots {
            lot.days_left = lot.days_left.saturating_sub(1);
            if lot.days_left == 0 {
                expired.push(id);
                if let Some(winner) = lot.highest_bidder.clone() {
                    settled.push((lot.item.clone(), lot.seller.clone(), winner, lot.highest_bid));
                }
            }
        }
        for id in expired {
            self.lots.remove(&id);
        }
        settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_market_auctions_and_heat_sensitive_laundering_work_dry() {
        let mut bm = BlackMarketExchange::default();
        let lot = bm.post_lot("alien_transponder", "fence_k", 300, 1, 0.8);
        assert!(bm.place_bid(lot, "player", 450));
        let settled = bm.step_day();
        assert_eq!(
            settled,
            vec![("alien_transponder".into(), "fence_k".into(), "player".into(), 450)]
        );

        *bm.dirty_credits.entry("player".into()).or_default() = 1000;
        let clean_low = bm.launder("player", 500, 0.0);
        let clean_high = bm.launder("player", 500, 1.0);
        assert!(clean_low > clean_high);
        assert_eq!(bm.dirty_credits["player"], 0);
    }
}

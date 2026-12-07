//! Automated Bunker Vending Machine & Player Trade Kiosk (`Vending 1`).
//!
//! Rust/Atlas player-run automated shop: stock crafted heirlooms, Gen-N crops,
//! or cross-species alchemy balms into a bunker kiosk so autonomous NPCs and
//! rival traders buy while you are out scavenging, scaling shop reputation and
//! price premiums endlessly via `shop_tier` (`1..infinity`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One stocked listing inside a bunker vending kiosk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VendingListing {
    pub item: String,
    pub qty: u32,
    pub unit_price: u32,
}

/// Automated player or faction trade kiosk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VendingKiosk {
    pub id: String,
    pub shop_tier: u32,
    pub credits_till: u32,
    pub total_sales: u64,
    pub listings: BTreeMap<String, VendingListing>,
}

impl VendingKiosk {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            shop_tier: 1,
            credits_till: 0,
            total_sales: 0,
            listings: BTreeMap::new(),
        }
    }

    /// Endless incremental shop prestige upgrade (+8% NPC willingness-to-pay per tier).
    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.shop_tier = self.shop_tier.saturating_add(tiers);
    }

    pub fn price_premium_mult(&self) -> f32 {
        1.0 + (self.shop_tier.saturating_sub(1) as f32) * 0.08
    }

    /// Stock `qty` units of `item` at `unit_price`.
    pub fn stock(&mut self, item: &str, qty: u32, unit_price: u32) {
        let entry = self
            .listings
            .entry(item.to_string())
            .or_insert_with(|| VendingListing {
                item: item.to_string(),
                qty: 0,
                unit_price,
            });
        entry.qty = entry.qty.saturating_add(qty);
        entry.unit_price = unit_price;
    }

    /// Process a purchase from an autonomous NPC or trader with `buyer_budget` credits.
    /// Returns `(units_sold, credits_earned)`.
    pub fn sell_to_npc(&mut self, item: &str, wanted_qty: u32, buyer_budget: u32) -> (u32, u32) {
        let premium = self.price_premium_mult();
        let Some(listing) = self.listings.get_mut(item) else {
            return (0, 0);
        };
        if listing.qty == 0 || wanted_qty == 0 {
            return (0, 0);
        }
        let eff_price = ((listing.unit_price as f32) * premium).round().max(1.0) as u32;
        let affordable = buyer_budget / eff_price;
        let sold = wanted_qty.min(listing.qty).min(affordable);
        if sold == 0 {
            return (0, 0);
        }
        let earned = sold.saturating_mul(eff_price);
        listing.qty -= sold;
        self.credits_till = self.credits_till.saturating_add(earned);
        self.total_sales = self.total_sales.saturating_add(u64::from(sold));
        (sold, earned)
    }

    /// Collect all accumulated credits from the kiosk till.
    pub fn collect_credits(&mut self) -> u32 {
        let amt = self.credits_till;
        self.credits_till = 0;
        amt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vending_kiosk_sells_to_npcs_and_scales_margins_endlessly() {
        let mut kiosk = VendingKiosk::new("kiosk-1");
        kiosk.stock("Storm-Moss Balm", 10, 50);

        let (sold1, earn1) = kiosk.sell_to_npc("Storm-Moss Balm", 2, 500);
        assert_eq!(sold1, 2);
        assert_eq!(earn1, 100);

        kiosk.upgrade_incremental(10);
        let (sold2, earn2) = kiosk.sell_to_npc("Storm-Moss Balm", 2, 500);
        assert_eq!(sold2, 2);
        assert!(earn2 > earn1);
        assert_eq!(kiosk.collect_credits(), earn1 + earn2);
    }
}

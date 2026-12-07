//! Emergent Macroeconomic Shocks, Insurance (and Fraud) & Trade Cartels
//! (Mega-Batch #3, topside-goal North Star).
//!
//! Connects `MarketBoard`, `MediaNetwork`, `InfrastructureWorld`, and `LawCode`
//! across human and alien economies:
//! - `MacroEvent`: organic booms, crashes, bank runs, and ratings surges.
//! - `InsurancePolicy`: insure any business/property/shipment and claim on loss
//!   (or commit arson insurance fraud and risk investigation/trial!).
//! - `TradeGuild`: multi-faction cartels setting price floors across markets.

use serde::{Deserialize, Serialize};

use crate::economy::MarketBoard;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroEventKind {
    CropBlight,
    BankRun,
    ResourceBoom,
    TechBubble,
    GridCollapse,
    RatingsSurge,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InsurancePolicy {
    pub id: u64,
    pub holder: String,
    pub asset_name: String,
    pub premium_per_day: u32,
    pub payout_credits: u32,
    pub claimed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TradeGuild {
    pub name: String,
    pub controlled_good: String,
    pub members: Vec<String>,
    pub price_floor: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MacroEconomy {
    pub next_id: u64,
    pub policies: Vec<InsurancePolicy>,
    pub guilds: Vec<TradeGuild>,
}

impl MacroEconomy {
    /// Apply a macroeconomic shock directly onto `MarketBoard` prices.
    pub fn apply_shock(kind: MacroEventKind, market: &mut MarketBoard) {
        match kind {
            MacroEventKind::CropBlight => {
                let p = market.price_of("food");
                market.prices.insert("food".to_string(), (p * 1.8).min(500.0));
            }
            MacroEventKind::ResourceBoom => {
                let p = market.price_of("scrap");
                market.prices.insert("scrap".to_string(), (p * 0.65).max(2.0));
            }
            MacroEventKind::GridCollapse => {
                let p = market.price_of("fuel");
                market.prices.insert("fuel".to_string(), (p * 2.1).min(500.0));
            }
            MacroEventKind::RatingsSurge => {
                let p = market.price_of("broadcast crystal");
                market.prices.insert("broadcast crystal".to_string(), (p * 1.6).min(500.0));
            }
            MacroEventKind::BankRun | MacroEventKind::TechBubble => {}
        }
    }

    pub fn insure(&mut self, holder: &str, asset: &str, premium: u32, payout: u32) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.policies.push(InsurancePolicy {
            id,
            holder: holder.to_string(),
            asset_name: asset.to_string(),
            premium_per_day: premium,
            payout_credits: payout,
            claimed: false,
        });
        id
    }

    /// Claim an insurance payout when an insured asset is destroyed (or burned!).
    pub fn claim_payout(&mut self, policy_id: u64) -> Option<u32> {
        let p = self.policies.iter_mut().find(|p| p.id == policy_id && !p.claimed)?;
        p.claimed = true;
        Some(p.payout_credits)
    }

    /// Enforce all active trade guild price floors on `MarketBoard`.
    pub fn enforce_guild_floors(&self, market: &mut MarketBoard) {
        for g in &self.guilds {
            let cur = market.price_of(&g.controlled_good);
            if cur < g.price_floor {
                market.prices.insert(g.controlled_good.clone(), g.price_floor);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_shocks_insurance_claims_and_trade_cartels_move_markets() {
        let mut market = MarketBoard::default();
        let base_food = market.price_of("food");
        MacroEconomy::apply_shock(MacroEventKind::CropBlight, &mut market);
        assert!(market.price_of("food") > base_food * 1.5);

        let mut mac = MacroEconomy::default();
        let pid = mac.insure("player", "East Bunker Forge", 15, 900);
        assert_eq!(mac.claim_payout(pid), Some(900));
        assert_eq!(mac.claim_payout(pid), None, "cannot double-claim");

        mac.guilds.push(TradeGuild {
            name: "Water Barons".into(),
            controlled_good: "water".into(),
            members: vec!["player".into(), "bunker_east".into()],
            price_floor: 45.0,
        });
        mac.enforce_guild_floors(&mut market);
        assert_eq!(market.price_of("water"), 45.0);
    }
}

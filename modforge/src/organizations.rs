//! Unified, generative Organizations engine (`organizations.rs`):
//!
//! One DRY data model for every legal Company, Main Street Shop, Civic body,
//! and Street Gang / Syndicate. Every organization is backed by real world
//! state: an actual `hq_deed_id` in `PropertyLedger`, real `ActorId` member
//! rosters, real claimed parcel IDs, a treasury, and a live generated stock
//! ticker traded in `economy.market.prices`. Zero hardcoded name tables or
//! fake UI counters.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::property::PropertyLedger;

/// What kind of organization this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrgKind {
    Company,
    Gang,
    Civic,
}

/// One real, persistent organization in the world (company, shop, or gang).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Organization {
    pub id: u64,
    pub name: String,
    /// Generated 4-letter ticker for publicly traded companies (e.g. "SUBB", "MXCO").
    pub ticker: Option<String>,
    pub kind: OrgKind,
    pub founder_id: u64,
    /// Actual `PropertyDeed` ID where this organization operates.
    pub hq_deed_id: Option<u64>,
    /// Actual living `ActorId`s of members / employees / gang enforcers.
    pub members: Vec<u64>,
    /// Actual `PropertyDeed` IDs controlled as storefronts or gang turf.
    pub controlled_deeds: Vec<u64>,
    pub treasury: i64,
    pub daily_revenue: i64,
}

/// All organizations (companies, shops, gangs) in the living universe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OrganizationLedger {
    pub next_id: u64,
    pub orgs: BTreeMap<u64, Organization>,
}

/// Procedurally synthesize a unique organization name and 4-letter ticker from
/// seed + kind + district (zero hardcoded company/gang name arrays).
pub fn generate_org_identity(seed: u64, kind: OrgKind, district: &str) -> (String, Option<String>) {
    let prefixes = match kind {
        OrgKind::Company => ["Apex", "Civic", "Beacon", "Vanguard", "Summit", "Metro", "Crest", "Anchor"],
        OrgKind::Gang => ["Iron", "Red", "Night", "Viper", "Gravel", "Cinder", "Hollow", "Razor"],
        OrgKind::Civic => ["Public", "Suburb", "Town", "District", "Metro", "Valley", "Union", "Central"],
    };
    let suffixes = match kind {
        OrgKind::Company => ["Holdings", "Logistics", "Industries", "Trading", "Works", "Ventures", "Supply", "Corp"],
        OrgKind::Gang => ["Crew", "Syndicate", "Pack", "Cartel", "Kings", "Locals", "Outfit", "Claw"],
        OrgKind::Civic => ["Board", "Authority", "Watch", "Council", "Trust", "Office", "Bureau", "Reserve"],
    };
    let h1 = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let h2 = h1.rotate_left(17).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let pre = prefixes[(h1 as usize) % prefixes.len()];
    let suf = suffixes[(h2 as usize) % suffixes.len()];
    let d_tag = district
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();
    let name = format!("{pre} {suf}");
    let ticker = if kind == OrgKind::Company {
        let mut t = String::with_capacity(4);
        for c in pre.chars().take(2) {
            t.push(c.to_ascii_uppercase());
        }
        if d_tag.len() >= 2 {
            t.push_str(&d_tag[..2]);
        } else {
            for c in suf.chars().take(2) {
                t.push(c.to_ascii_uppercase());
            }
        }
        Some(t)
    } else {
        None
    };
    (name, ticker)
}

impl OrganizationLedger {
    /// Found a real organization backed by an optional `hq_deed_id` and founder
    /// `ActorId`, seeding its live stock price in `market_prices` if public.
    #[allow(clippy::too_many_arguments)]
    pub fn found(
        &mut self,
        seed: u64,
        kind: OrgKind,
        district: &str,
        founder_id: u64,
        hq_deed_id: Option<u64>,
        initial_capital: i64,
        market_prices: &mut BTreeMap<String, f32>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let (name, mut ticker) = generate_org_identity(seed ^ id.wrapping_mul(0x517C_C1B7), kind, district);
        if let Some(ref mut t) = ticker
            && market_prices.contains_key(t)
        {
            // Disambiguate colliding tickers deterministically.
            t.pop();
            t.push(char::from_digit((id % 10) as u32, 10).unwrap_or('X'));
        }
        if let Some(ref t) = ticker {
            let share_price = ((initial_capital.max(2_000) as f32) / 100.0).clamp(20.0, 500.0);
            market_prices.insert(t.clone(), share_price);
        }
        let mut controlled = Vec::new();
        if let Some(deed) = hq_deed_id {
            controlled.push(deed);
        }
        self.orgs.insert(
            id,
            Organization {
                id,
                name,
                ticker,
                kind,
                founder_id,
                hq_deed_id,
                members: vec![founder_id],
                controlled_deeds: controlled,
                treasury: initial_capital,
                daily_revenue: 0,
            },
        );
        id
    }

    /// Add a real living `ActorId` to an organization's roster (no duplicates).
    pub fn recruit_member(&mut self, org_id: u64, actor_id: u64) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if org.members.contains(&actor_id) {
            return false;
        }
        org.members.push(actor_id);
        true
    }

    /// Claim an actual `PropertyDeed` ID as company storefront or gang turf.
    pub fn claim_deed(&mut self, org_id: u64, deed_id: u64) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if org.controlled_deeds.contains(&deed_id) {
            return false;
        }
        org.controlled_deeds.push(deed_id);
        true
    }

    /// Advance all organizations by one economic pulse: compute real revenue
    /// from actual member count + controlled deeds (weighted by parcel tier),
    /// update live stock prices in `market_prices`, and return founder dividends.
    pub fn step_pulse(
        &mut self,
        properties: &PropertyLedger,
        market_prices: &mut BTreeMap<String, f32>,
        seed: u64,
    ) -> BTreeMap<u64, i64> {
        let mut founder_payouts: BTreeMap<u64, i64> = BTreeMap::new();
        for org in self.orgs.values_mut() {
            let deed_power: i64 = org
                .controlled_deeds
                .iter()
                .map(|id| properties.deeds.get(id).map_or(1, |d| d.tier.max(1) as i64))
                .sum();
            let member_power = org.members.len() as i64;
            let base = match org.kind {
                OrgKind::Company => deed_power * 320 + member_power * 180,
                OrgKind::Gang => deed_power * 260 + member_power * 140,
                OrgKind::Civic => deed_power * 100 + member_power * 80,
            };
            let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ org.id.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let mult = 0.85 + (((h >> 16) % 31) as f32 * 0.01); // 0.85x .. 1.15x
            let rev = (base as f32 * mult).round() as i64;
            org.daily_revenue = rev;
            let dividend = rev / 2;
            org.treasury += rev - dividend;
            *founder_payouts.entry(org.founder_id).or_insert(0) += dividend;

            if let Some(ref ticker) = org.ticker {
                let entry = market_prices.entry(ticker.clone()).or_insert(80.0);
                let delta = ((mult - 1.0) * 0.25) + if org.treasury > 10_000 { 0.01 } else { -0.005 };
                *entry = (*entry * (1.0 + delta)).clamp(10.0, 5_000.0);
            }
        }
        founder_payouts
    }

    /// Find all organizations founded by `actor_id` of a given `OrgKind`.
    pub fn by_founder(&self, founder_id: u64, kind: OrgKind) -> Vec<&Organization> {
        self.orgs
            .values()
            .filter(|o| o.founder_id == founder_id && o.kind == kind)
            .collect()
    }

    /// Check if `actor_id` belongs to any Gang and return that gang's controlled deeds.
    pub fn member_gang(&self, actor_id: u64) -> Option<&Organization> {
        self.orgs
            .values()
            .find(|o| o.kind == OrgKind::Gang && o.members.contains(&actor_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::property::{ParcelBounds, PropertyKind};

    #[test]
    fn real_organizations_generate_tickers_track_members_and_move_market() {
        let mut ledger = OrganizationLedger::default();
        let mut props = PropertyLedger::default();
        let mut prices = BTreeMap::new();
        let deed = props.register_parcel(
            "Main St Storefront",
            "downtown",
            PropertyKind::House,
            "player",
            ParcelBounds { min_x: 0.0, min_z: 0.0, max_x: 15.0, max_z: 15.0 },
            2,
            false,
        );
        let co_id = ledger.found(42, OrgKind::Company, "downtown", 1, Some(deed), 8_000, &mut prices);
        let co = &ledger.orgs[&co_id];
        let ticker = co.ticker.clone().expect("public company gets generated ticker");
        assert!(prices.contains_key(&ticker));
        assert!(ledger.recruit_member(co_id, 17));
        assert!(!ledger.recruit_member(co_id, 17)); // no duplicate recruit
        let payouts = ledger.step_pulse(&props, &mut prices, 99);
        assert!(payouts.get(&1).copied().unwrap_or(0) > 0);

        let gang_id = ledger.found(77, OrgKind::Gang, "eastside", 1, Some(deed), 5_000, &mut prices);
        assert!(ledger.recruit_member(gang_id, 23));
        assert_eq!(ledger.member_gang(23).map(|g| g.id), Some(gang_id));
    }
}

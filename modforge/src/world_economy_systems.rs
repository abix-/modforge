//! Consolidated domain cluster `world_economy_systems` (`Cohesion-4`).
//! Preserves identical public module paths via `pub use` in `lib.rs`.

/// Pack Wagons, Monument Haul Runs & Traveling Tinkerers (`caravan_trade.rs`).
///
/// Pure engine-agnostic hauling & logistics layer (`Caravan 1`): craftable
/// pack carts and upgraded haul rigs that move bulk monument loot back to
/// bunkers, scaling cargo capacity incrementally with chassis tier.
pub mod caravan_trade {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One player or faction haul rig (handcart -> pack wagon -> armored rig).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct HaulRig {
        pub id: u64,
        pub name: String,
        pub owner: String,
        pub chassis_tier: u32,
        pub cargo: BTreeMap<String, u32>,
    }

    impl HaulRig {
        pub fn capacity(&self) -> u32 {
            30u32.saturating_mul(self.chassis_tier.max(1))
        }

        pub fn used(&self) -> u32 {
            self.cargo.values().copied().sum()
        }

        /// Load up to remaining capacity; returns units actually loaded.
        pub fn load(&mut self, item: impl Into<String>, qty: u32) -> u32 {
            let free = self.capacity().saturating_sub(self.used());
            let take = qty.min(free);
            if take > 0 {
                *self.cargo.entry(item.into()).or_default() += take;
            }
            take
        }

        /// Incrementally upgrade chassis tier endlessly (+30 cargo per tier!).
        pub fn upgrade_chassis(&mut self) -> u32 {
            self.chassis_tier = self.chassis_tier.saturating_add(1);
            self.capacity()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn haul_rig_enforces_capacity_and_upgrades_incrementally() {
            let mut rig = HaulRig {
                id: 1,
                name: "Scrap Handcart".into(),
                owner: "player".into(),
                chassis_tier: 1,
                cargo: BTreeMap::new(),
            };
            assert_eq!(rig.load("sulfur_ore", 50), 30);
            assert_eq!(rig.used(), 30);

            let new_cap = rig.upgrade_chassis();
            assert_eq!(new_cap, 60);
            assert_eq!(rig.load("sulfur_ore", 50), 30);
            assert_eq!(rig.used(), 60);
        }
    }
}

/// Alien-Show Sponsor Airdrop Bidding & Supply Crate Drops (`Drop 1`).
///
/// Between storms, alien sponsors and rival bunkers bid credits/popularity on
/// high-tier supply crates (`Medical`, `Weapons`, `Blueprints`, `StormCores`,
/// `ExoticChem`). Crate tier scales endlessly with `episode` and winning bid.
pub mod airdrop_auction {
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
}

/// Generative socio-economic neighborhood engine (`neighborhood_econ.rs`).
///
/// Pure engine-agnostic simulation of town districts across endless income
/// tiers (`1..infinity`): property values, storm damage vs gentrification,
/// local taxes, policing coverage, and organic lot tier evolution.
pub mod neighborhood_econ {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Socio-economic district profile generated for a town neighborhood.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Neighborhood {
        pub id: String,
        pub wealth_tier: u32,
        pub property_value: f32,
        pub upkeep_health: f32,
        pub tax_rate: f32,
        pub police_coverage: f32,
        pub lot_count: u32,
    }

    /// Complete town neighborhood economy ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct NeighborhoodEconomy {
        pub districts: BTreeMap<String, Neighborhood>,
        pub total_tax_collected: f64,
    }

    impl NeighborhoodEconomy {
        /// Register or seed a neighborhood at any income tier (`1..infinity`).
        pub fn seed_district(&mut self, id: impl Into<String>, wealth_tier: u32, lot_count: u32) {
            let key = id.into();
            let t = wealth_tier.max(1);
            self.districts.insert(
                key.clone(),
                Neighborhood {
                    id: key,
                    wealth_tier: t,
                    property_value: 25_000.0 * (1.65f32).powi((t - 1) as i32),
                    upkeep_health: 1.0,
                    tax_rate: (0.04 + 0.015 * (t as f32)).min(0.35),
                    police_coverage: (0.25 + 0.14 * (t as f32)).min(1.0),
                    lot_count: lot_count.max(1),
                },
            );
        }

        /// Advance one sim day: collect property taxes, gently gentrify thriving
        /// districts, or decay neglected ones.
        pub fn step_day(&mut self, storm_damage: f32) -> f64 {
            let mut collected = 0.0;
            for d in self.districts.values_mut() {
                d.upkeep_health = (d.upkeep_health - storm_damage * 0.25
                    + 0.04 * d.police_coverage)
                    .clamp(0.1, 1.0);
                let growth = if d.upkeep_health > 0.85 {
                    1.012
                } else if d.upkeep_health < 0.45 {
                    0.985
                } else {
                    1.0
                };
                d.property_value = (d.property_value * growth).max(5_000.0);
                let next_threshold = 25_000.0 * (1.65f32).powi(d.wealth_tier as i32);
                if d.property_value >= next_threshold {
                    d.wealth_tier = d.wealth_tier.saturating_add(1);
                }
                let day_tax = (d.property_value * d.tax_rate * d.lot_count as f32 / 30.0) as f64;
                collected += day_tax;
            }
            self.total_tax_collected += collected;
            collected
        }

        /// Invest capital into a district to upgrade its wealth tier endlessly.
        pub fn invest(&mut self, id: &str, credits: f32) -> Option<u32> {
            let d = self.districts.get_mut(id)?;
            d.property_value += credits.max(0.0);
            d.upkeep_health = (d.upkeep_health + 0.15).min(1.0);
            while d.property_value >= 25_000.0 * (1.65f32).powi(d.wealth_tier as i32) {
                d.wealth_tier = d.wealth_tier.saturating_add(1);
            }
            Some(d.wealth_tier)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn neighborhoods_collect_taxes_and_scale_tiers_endlessly() {
            let mut econ = NeighborhoodEconomy::default();
            econ.seed_district("west_cottages", 1, 12);
            econ.seed_district("east_estates", 5, 6);
            let tax = econ.step_day(0.0);
            assert!(tax > 0.0);
            let upgraded = econ.invest("west_cottages", 250_000.0).unwrap();
            assert!(upgraded >= 4);
        }
    }
}

/// Merchant Guilds, Trade Charters, Tariffs & Monopolies (`trade_guild.rs`).
///
/// Pure engine-agnostic Guild-2 commercial politics layer: merchant guilds
/// grant exclusive regional charters, levy tariffs on non-members, collect
/// guild dues, and can be challenged by rival cartels.
pub mod trade_guild {
    use std::collections::{BTreeMap, BTreeSet};

    use serde::{Deserialize, Serialize};

    /// One active merchant guild holding a regional charter.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct MerchantGuild {
        pub name: String,
        pub district: String,
        pub commodity: String,
        pub master: String,
        pub members: BTreeSet<String>,
        /// Tariff rate (0.0..=0.5) charged to non-member traders.
        pub non_member_tariff: f32,
        pub treasury: u32,
    }

    /// Complete guild charter board.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct GuildCharterBoard {
        pub guilds: BTreeMap<String, MerchantGuild>,
    }

    impl GuildCharterBoard {
        pub fn charter_guild(
            &mut self,
            name: impl Into<String>,
            district: impl Into<String>,
            commodity: impl Into<String>,
            master: impl Into<String>,
            non_member_tariff: f32,
        ) -> bool {
            let name_s = name.into();
            if self.guilds.contains_key(&name_s) {
                return false;
            }
            let master_s = master.into();
            let mut members = BTreeSet::new();
            members.insert(master_s.clone());
            self.guilds.insert(
                name_s.clone(),
                MerchantGuild {
                    name: name_s,
                    district: district.into(),
                    commodity: commodity.into(),
                    master: master_s,
                    members,
                    non_member_tariff: non_member_tariff.clamp(0.0, 0.5),
                    treasury: 0,
                },
            );
            true
        }

        pub fn admit_member(&mut self, guild_name: &str, actor: impl Into<String>) -> bool {
            let Some(g) = self.guilds.get_mut(guild_name) else {
                return false;
            };
            g.members.insert(actor.into())
        }

        /// Compute and collect tariff on a trade of `commodity` in `district`.
        /// Guild members pay 0 tariff; non-members pay `non_member_tariff`.
        pub fn assess_tariff(
            &mut self,
            district: &str,
            commodity: &str,
            trader: &str,
            trade_value: u32,
        ) -> u32 {
            let Some(g) = self
                .guilds
                .values_mut()
                .find(|g| g.district == district && g.commodity == commodity)
            else {
                return 0;
            };
            if g.members.contains(trader) {
                return 0;
            }
            let fee = (trade_value as f32 * g.non_member_tariff).round() as u32;
            g.treasury = g.treasury.saturating_add(fee);
            fee
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn merchant_guild_charters_exempt_members_and_tax_outsiders() {
            let mut board = GuildCharterBoard::default();
            assert!(board.charter_guild("Ironmongers", "town", "scrap", "smith_boss", 0.25));
            assert!(board.admit_member("Ironmongers", "player"));

            assert_eq!(board.assess_tariff("town", "scrap", "player", 400), 0);
            assert_eq!(board.assess_tariff("town", "scrap", "outsider", 400), 100);
            assert_eq!(board.guilds["Ironmongers"].treasury, 100);
        }
    }
}

/// Banks, Vault Reserves, Interest, Bank Runs & Vault Heists (`banking.rs`).
///
/// Pure engine-agnostic banking layer: town and alien banks hold actor
/// deposits, earn interest, maintain physical vault cash (stealable by
/// `HeistPlan`), and can suffer insolvency during a panic bank run.
pub mod banking {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One regional bank branch.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct BankBranch {
        pub name: String,
        pub faction: String,
        pub vault_cash: u32,
        pub daily_interest_rate: f32,
        pub deposits: BTreeMap<String, u32>,
        pub insolvent: bool,
    }

    /// Complete banking network.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct BankingSystem {
        pub branches: BTreeMap<String, BankBranch>,
    }

    impl BankingSystem {
        pub fn open_branch(
            &mut self,
            name: impl Into<String>,
            faction: impl Into<String>,
            initial_reserve: u32,
            daily_interest_rate: f32,
        ) {
            let n = name.into();
            self.branches.insert(
                n.clone(),
                BankBranch {
                    name: n,
                    faction: faction.into(),
                    vault_cash: initial_reserve,
                    daily_interest_rate: daily_interest_rate.clamp(0.0, 0.05),
                    deposits: BTreeMap::new(),
                    insolvent: false,
                },
            );
        }

        pub fn deposit(&mut self, branch: &str, actor: &str, amount: u32) -> bool {
            let Some(b) = self.branches.get_mut(branch) else {
                return false;
            };
            if b.insolvent || amount == 0 {
                return false;
            }
            *b.deposits.entry(actor.to_string()).or_default() += amount;
            b.vault_cash = b.vault_cash.saturating_add(amount);
            true
        }

        pub fn withdraw(&mut self, branch: &str, actor: &str, amount: u32) -> u32 {
            let Some(b) = self.branches.get_mut(branch) else {
                return 0;
            };
            let bal = b.deposits.entry(actor.to_string()).or_default();
            let wanted = amount.min(*bal);
            let paid = wanted.min(b.vault_cash);
            *bal -= paid;
            b.vault_cash -= paid;
            if paid < wanted {
                b.insolvent = true;
            }
            paid
        }

        /// Rob physical cash directly from the bank vault (e.g., after a `HeistPlan`).
        pub fn rob_vault(&mut self, branch: &str, max_take: u32) -> u32 {
            let Some(b) = self.branches.get_mut(branch) else {
                return 0;
            };
            let stolen = max_take.min(b.vault_cash);
            b.vault_cash -= stolen;
            stolen
        }

        /// Accrue daily deposit interest across solvent branches.
        pub fn step_day(&mut self) {
            for b in self.branches.values_mut() {
                if b.insolvent {
                    continue;
                }
                for bal in b.deposits.values_mut() {
                    let interest = (*bal as f32 * b.daily_interest_rate).floor() as u32;
                    *bal = bal.saturating_add(interest);
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn bank_deposits_interest_vault_heist_and_bank_run_insolvency_work() {
            let mut banks = BankingSystem::default();
            banks.open_branch("First Valley Bank", "town", 200, 0.02);
            assert!(banks.deposit("First Valley Bank", "player", 500));
            banks.step_day();
            assert_eq!(banks.branches["First Valley Bank"].deposits["player"], 510);

            let stolen = banks.rob_vault("First Valley Bank", 600);
            assert_eq!(stolen, 600);
            // Only 100 cash remains in vault, so withdrawing 510 causes a bank run insolvency.
            let got = banks.withdraw("First Valley Bank", "player", 510);
            assert_eq!(got, 100);
            assert!(banks.branches["First Valley Bank"].insolvent);
        }
    }
}

/// Insurance Policies, Claims & Arson Fraud Detection (`insurance.rs`).
///
/// Pure engine-agnostic risk & fraud layer: insure buildings, enterprises, or
/// vehicles against storms, raids, and fire; file claims; fraud investigators
/// catch inside-job arson/scuttling and deny payouts + flag criminal fraud.
pub mod insurance {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Type of insured asset.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum InsuredAsset {
        Property(u64),
        Enterprise(u64),
        Vehicle(String),
    }

    /// Active insurance policy.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct InsurancePolicy {
        pub id: u64,
        pub holder: String,
        pub insurer: String,
        pub asset: InsuredAsset,
        pub coverage_amount: i64,
        pub daily_premium: i64,
        pub active: bool,
    }

    /// Outcome of submitting a damage/loss claim.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ClaimOutcome {
        Paid(i64),
        DeniedFraud { suspect: String },
        PolicyInactive,
    }

    /// Complete insurance bureau across all factions.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct InsuranceBureau {
        pub next_id: u64,
        pub policies: BTreeMap<u64, InsurancePolicy>,
    }

    impl InsuranceBureau {
        pub fn underwrite(
            &mut self,
            holder: impl Into<String>,
            insurer: impl Into<String>,
            asset: InsuredAsset,
            coverage_amount: i64,
            risk_rate: f32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            let premium =
                ((coverage_amount.max(50) as f32) * risk_rate.clamp(0.01, 0.25)).round() as i64;
            self.policies.insert(
                id,
                InsurancePolicy {
                    id,
                    holder: holder.into(),
                    insurer: insurer.into(),
                    asset,
                    coverage_amount: coverage_amount.max(50),
                    daily_premium: premium.max(1),
                    active: true,
                },
            );
            id
        }

        /// File a loss claim. `inside_job_evidence` (0.0..=1.0) above 0.5 triggers fraud denial.
        pub fn file_claim(&mut self, policy_id: u64, inside_job_evidence: f32) -> ClaimOutcome {
            let Some(p) = self.policies.get_mut(&policy_id) else {
                return ClaimOutcome::PolicyInactive;
            };
            if !p.active {
                return ClaimOutcome::PolicyInactive;
            }
            p.active = false;
            if inside_job_evidence >= 0.5 {
                return ClaimOutcome::DeniedFraud {
                    suspect: p.holder.clone(),
                };
            }
            ClaimOutcome::Paid(p.coverage_amount)
        }

        /// Collect daily premiums; policies with unpaid premiums lapse.
        pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> Vec<u64> {
            let mut lapsed = Vec::new();
            for p in self.policies.values_mut() {
                if !p.active {
                    continue;
                }
                if p.daily_premium > 0
                    && !u32::try_from(p.daily_premium).is_ok_and(|prem| {
                        crate::economy::transfer(credits, &p.holder, &p.insurer, prem)
                    })
                {
                    p.active = false;
                    lapsed.push(p.id);
                }
            }
            lapsed
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn insurance_claims_pay_legitimate_loss_and_catch_arson_fraud() {
            let mut bureau = InsuranceBureau::default();
            let legit = bureau.underwrite(
                "player",
                "valley_ins",
                InsuredAsset::Property(1),
                1000,
                0.05,
            );
            let scam = bureau.underwrite(
                "shady_boss",
                "valley_ins",
                InsuredAsset::Enterprise(2),
                2000,
                0.05,
            );

            assert_eq!(bureau.file_claim(legit, 0.1), ClaimOutcome::Paid(1000));
            assert_eq!(
                bureau.file_claim(scam, 0.75),
                ClaimOutcome::DeniedFraud {
                    suspect: "shady_boss".to_string()
                }
            );
        }
    }
}

/// Bulk Freight, Rail/Airship Shipments & Hijacking (`shipping.rs`).
///
/// Pure engine-agnostic bulk freight layer: dispatch multi-day cargo shipments
/// across districts or bunkers with escort strength, pirate/raider hijacking
/// checks, and physical arrival accounting.
pub mod shipping {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Status of a freight shipment.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ShipmentStatus {
        InTransit,
        Arrived,
        Hijacked { by: String },
    }

    /// One bulk freight shipment.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct FreightShipment {
        pub id: u64,
        pub sender: String,
        pub receiver: String,
        pub commodity: String,
        pub qty: u32,
        pub escort_strength: f32,
        pub days_remaining: u32,
        pub status: ShipmentStatus,
    }

    /// Complete bulk freight network.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct FreightNetwork {
        pub next_id: u64,
        pub shipments: BTreeMap<u64, FreightShipment>,
    }

    impl FreightNetwork {
        pub fn dispatch(
            &mut self,
            sender: impl Into<String>,
            receiver: impl Into<String>,
            commodity: impl Into<String>,
            qty: u32,
            escort_strength: f32,
            transit_days: u32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.shipments.insert(
                id,
                FreightShipment {
                    id,
                    sender: sender.into(),
                    receiver: receiver.into(),
                    commodity: commodity.into(),
                    qty: qty.max(1),
                    escort_strength: escort_strength.max(0.0),
                    days_remaining: transit_days.max(1),
                    status: ShipmentStatus::InTransit,
                },
            );
            id
        }

        pub fn attempt_hijack(
            &mut self,
            shipment_id: u64,
            attacker: impl Into<String>,
            attack_power: f32,
        ) -> bool {
            let Some(s) = self.shipments.get_mut(&shipment_id) else {
                return false;
            };
            if s.status != ShipmentStatus::InTransit {
                return false;
            }
            if attack_power > s.escort_strength {
                s.status = ShipmentStatus::Hijacked {
                    by: attacker.into(),
                };
                true
            } else {
                false
            }
        }

        /// Advance all active shipments by one day; returns arrived `(receiver, commodity, qty)`.
        pub fn step_day(&mut self) -> Vec<(String, String, u32)> {
            let mut arrived = Vec::new();
            for s in self.shipments.values_mut() {
                if s.status != ShipmentStatus::InTransit {
                    continue;
                }
                s.days_remaining = s.days_remaining.saturating_sub(1);
                if s.days_remaining == 0 {
                    s.status = ShipmentStatus::Arrived;
                    arrived.push((s.receiver.clone(), s.commodity.clone(), s.qty));
                }
            }
            arrived
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn bulk_freight_delivers_escorted_cargo_and_allows_hijacking_weak_convoys() {
            let mut net = FreightNetwork::default();
            let safe = net.dispatch("bunker_east", "town", "metal", 50, 80.0, 1);
            let weak = net.dispatch("town", "bunker_north", "fuel", 30, 15.0, 2);

            assert!(!net.attempt_hijack(safe, "raiders", 50.0));
            assert!(net.attempt_hijack(weak, "raiders", 40.0));
            assert_eq!(
                net.shipments[&weak].status,
                ShipmentStatus::Hijacked {
                    by: "raiders".into()
                }
            );

            let delivered = net.step_day();
            assert_eq!(delivered, vec![("town".into(), "metal".into(), 50)]);
        }
    }
}

/// Dynamic Black Market, Secret Auctions & Laundering (`black_market.rs`).
///
/// Pure engine-agnostic illicit economy layer: rotating secret auctions for
/// contraband, alien relics, and forged IDs; dirty-credit laundering with
/// heat-sensitive broker fees.
pub mod black_market {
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
            let bidder = bidder.into();
            if lot.days_left == 0
                || bidder.is_empty()
                || bidder == lot.seller
                || amount <= lot.highest_bid
                || lot.highest_bidder.as_ref() == Some(&bidder)
            {
                return false;
            }
            lot.highest_bid = amount;
            lot.highest_bidder = Some(bidder);
            true
        }

        /// Wash dirty credits through a shell business; higher `wanted_heat` increases the broker cut.
        pub fn launder(&mut self, actor: &str, amount: i64, wanted_heat: f32) -> i64 {
            let available = self.dirty_credits.get(actor).copied().unwrap_or(0);
            self.convert_cash(actor, amount.min(available), Some(wanted_heat), |_| true)
                .unwrap_or(0)
        }

        pub(crate) fn credit(&mut self, receipts: &[(&str, i64)]) -> bool {
            let mut staged = BTreeMap::new();
            for &(owner, amount) in receipts {
                if amount == 0 {
                    continue;
                }
                if amount < 0 || owner.is_empty() {
                    return false;
                }
                let balance = staged
                    .entry(owner.to_owned())
                    .or_insert_with(|| self.dirty_credits.get(owner).copied().unwrap_or(0));
                if *balance < 0 {
                    return false;
                }
                let Some(total) = balance.checked_add(amount) else {
                    return false;
                };
                *balance = total;
            }
            self.dirty_credits.extend(staged);
            true
        }

        /// A counter takes a flat cut. A broker uses current heat.
        /// Both settle the exact displayed amount or retain the original balance.
        pub(crate) fn convert_cash(
            &mut self,
            actor: &str,
            amount: i64,
            heat: Option<f32>,
            accept: impl FnOnce(i64) -> bool,
        ) -> Option<i64> {
            let dirty = self.dirty_credits.get_mut(actor)?;
            if amount <= 0 || *dirty < amount {
                return None;
            }
            let clean = match heat {
                Some(level) => {
                    let fee = (0.12 + level.clamp(0.0, 1.0) * 0.28).min(0.45);
                    ((amount as f32) * (1.0 - fee)).round() as i64
                }
                None => ((amount as f64) * 0.85).round() as i64,
            };
            if clean <= 0 || clean > amount || !accept(clean) {
                return None;
            }
            *dirty -= amount;
            Some(clean)
        }

        /// Only the world clock expires offers. Keep winning claims until delivery.
        pub(crate) fn advance(&mut self) -> Vec<u64> {
            let mut due = Vec::new();
            self.lots.retain(|&id, lot| {
                lot.days_left = lot.days_left.saturating_sub(1);
                if lot.days_left > 0 {
                    return true;
                }
                if lot.highest_bidder.is_none() {
                    return false;
                }
                due.push(id);
                true
            });
            due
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
            assert_eq!(bm.advance(), vec![lot]);
            assert_eq!(bm.lots[&lot].highest_bidder.as_deref(), Some("player"));
            assert!(!bm.place_bid(lot, "late", 500));

            *bm.dirty_credits.entry("player".into()).or_default() = 1000;
            let clean_low = bm.launder("player", 500, 0.0);
            let clean_high = bm.launder("player", 500, 1.0);
            assert!(clean_low > clean_high);
            assert_eq!(bm.dirty_credits["player"], 0);
        }
    }
}

/// Counterfeit Currency, Forged IDs & Bluff Badges (`counterfeit.rs`).
///
/// Pure engine-agnostic forgery & counterfeiting layer: mint fake regional
/// scrip (spiking local inflation when exposed), forge checkpoint badges or
/// alien security credentials, and test inspections against badge quality.
pub mod counterfeit {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Type of forged credential.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum CredentialKind {
        TownBadge,
        AlienSecurityPass,
        TradePermit,
        BankBearerNote,
    }

    /// One forged document held by an actor.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct ForgedCredential {
        pub id: u64,
        pub holder: String,
        pub issuer_spoofed: String,
        pub kind: CredentialKind,
        pub quality: f32,
        pub burned: bool,
    }

    /// Complete forgery & counterfeiting ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct ForgeryRing {
        pub next_id: u64,
        pub credentials: BTreeMap<u64, ForgedCredential>,
        /// District -> counterfeit currency circulating.
        pub counterfeit_supply: BTreeMap<String, u32>,
    }

    impl ForgeryRing {
        pub fn forge_credential(
            &mut self,
            holder: impl Into<String>,
            issuer_spoofed: impl Into<String>,
            kind: CredentialKind,
            quality: f32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.credentials.insert(
                id,
                ForgedCredential {
                    id,
                    holder: holder.into(),
                    issuer_spoofed: issuer_spoofed.into(),
                    kind,
                    quality: quality.clamp(0.1, 1.0),
                    burned: false,
                },
            );
            id
        }

        /// Present a forged credential to a checkpoint inspector of `scrutiny` (0.0..=1.0).
        /// Returns `true` if the bluff succeeds; burns the credential if caught.
        pub fn present_credential(&mut self, cred_id: u64, scrutiny: f32) -> bool {
            let Some(c) = self.credentials.get_mut(&cred_id) else {
                return false;
            };
            if c.burned {
                return false;
            }
            if c.quality >= scrutiny.clamp(0.0, 1.0) {
                true
            } else {
                c.burned = true;
                false
            }
        }

        /// Inject counterfeit scrip into a district, returning the district's new inflation factor.
        pub fn print_counterfeit(&mut self, district: &str, amount: u32) -> f32 {
            let sup = self
                .counterfeit_supply
                .entry(district.to_string())
                .or_default();
            *sup = sup.saturating_add(amount);
            1.0 + (*sup as f32 / 2000.0).min(1.5)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn forged_badges_bluff_low_scrutiny_and_burn_on_high_scrutiny() {
            let mut ring = ForgeryRing::default();
            let pass = ring.forge_credential(
                "player",
                "alien_network",
                CredentialKind::AlienSecurityPass,
                0.75,
            );
            assert!(ring.present_credential(pass, 0.6));
            assert!(!ring.present_credential(pass, 0.9));
            assert!(ring.credentials[&pass].burned);

            let inf = ring.print_counterfeit("town", 1000);
            assert!((inf - 1.5).abs() < 1e-5);
        }
    }
}

/// Emergent Macroeconomic Shocks, Insurance (and Fraud) & Trade Cartels
/// (Mega-Batch #3, topside-goal North Star).
///
/// Connects `MarketBoard`, `MediaNetwork`, `InfrastructureWorld`, and `LawCode`
/// across human and alien economies:
/// - `MacroEvent`: organic booms, crashes, bank runs, and ratings surges.
/// - `InsurancePolicy`: insure any business/property/shipment and claim on loss
///   (or commit arson insurance fraud and risk investigation/trial!).
/// - `TradeGuild`: multi-faction cartels setting price floors across markets.
pub mod market_events {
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
                    market
                        .prices
                        .insert("food".to_string(), (p * 1.8).min(500.0));
                }
                MacroEventKind::ResourceBoom => {
                    let p = market.price_of("scrap");
                    market
                        .prices
                        .insert("scrap".to_string(), (p * 0.65).max(2.0));
                }
                MacroEventKind::GridCollapse => {
                    let p = market.price_of("fuel");
                    market
                        .prices
                        .insert("fuel".to_string(), (p * 2.1).min(500.0));
                }
                MacroEventKind::RatingsSurge => {
                    let p = market.price_of("broadcast crystal");
                    market
                        .prices
                        .insert("broadcast crystal".to_string(), (p * 1.6).min(500.0));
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
            let p = self
                .policies
                .iter_mut()
                .find(|p| p.id == policy_id && !p.claimed)?;
            p.claimed = true;
            Some(p.payout_credits)
        }

        /// Enforce all active trade guild price floors on `MarketBoard`.
        pub fn enforce_guild_floors(&self, market: &mut MarketBoard) {
            for g in &self.guilds {
                let cur = market.price_of(&g.controlled_good);
                if cur < g.price_floor {
                    market
                        .prices
                        .insert(g.controlled_good.clone(), g.price_floor);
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
}

/// Procedural Loom, Tanner & Modular Backpack / Tactical Rig Crafting (`Tailor 1`).
///
/// Craft and endlessly upgrade modular carry rigs (`Backpack`, `TacticalVest`,
/// `StealthCloak`, `AmmoBandolier`) scaling carry capacity, extra slots, and
/// stealth footstep noise reduction endlessly via `pattern_tier` (`1..infinity`).
pub mod leather_tailor {
    use serde::{Deserialize, Serialize};

    /// Archetype of a tailored carry/stealth garment.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum RigKind {
        Backpack,
        TacticalVest,
        StealthCloak,
        AmmoBandolier,
    }

    /// One crafted modular carry rig.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct TailoredRig {
        pub label: String,
        pub kind: RigKind,
        pub pattern_tier: u32,
    }

    impl TailoredRig {
        pub fn craft(label: impl Into<String>, kind: RigKind, pattern_tier: u32) -> Self {
            Self {
                label: label.into(),
                kind,
                pattern_tier: pattern_tier.max(1),
            }
        }

        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.pattern_tier = self.pattern_tier.saturating_add(tiers);
        }

        /// Extra carry capacity in kg (scales endlessly with `pattern_tier`).
        pub fn carry_bonus_kg(&self) -> f32 {
            let base = match self.kind {
                RigKind::Backpack => 30.0,
                RigKind::TacticalVest => 16.0,
                RigKind::AmmoBandolier => 12.0,
                RigKind::StealthCloak => 6.0,
            };
            base * (1.0 + (self.pattern_tier.saturating_sub(1) as f32) * 0.18)
        }

        /// Extra inventory slots unlocked.
        pub fn bonus_slots(&self) -> usize {
            let base = match self.kind {
                RigKind::Backpack => 8,
                RigKind::TacticalVest => 6,
                RigKind::AmmoBandolier => 4,
                RigKind::StealthCloak => 2,
            };
            base + (self.pattern_tier.saturating_sub(1) as usize) * 2
        }

        /// Footstep noise multiplier (StealthCloak quiets steps asymptotically down to 0.25x).
        pub fn noise_mult(&self) -> f32 {
            match self.kind {
                RigKind::StealthCloak => {
                    (1.0 - 0.75 * (1.0 - 1.0 / (1.0 + (self.pattern_tier as f32) * 0.25))).max(0.25)
                }
                _ => 1.0,
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn tailored_rigs_expand_carry_slots_and_stealth_endlessly() {
            let mut pack = TailoredRig::craft("Expedition Pack", RigKind::Backpack, 1);
            let base_kg = pack.carry_bonus_kg();
            pack.upgrade_incremental(5);
            assert!(pack.carry_bonus_kg() > base_kg * 1.8);
            assert_eq!(pack.bonus_slots(), 18);

            let cloak = TailoredRig::craft("Nightweave Cloak", RigKind::StealthCloak, 8);
            assert!(cloak.noise_mult() < 0.55);
        }
    }
}

/// Underwater Diving Gear, Sea-Lab Salvage & Endless Depth Pressure Rigs (`Dive 1`).
///
/// Powers Rust Underwater Labs / Subnautica diving & swim-secret exploration:
/// craftable oxygen tanks, rebreathers, flippers, and pressure hulls that
/// scale safe dive depth (`max_depth_m`) and oxygen capacity endlessly via
/// `rig_tier` (`1..infinity`).
pub mod salvage_scuba {
    use serde::{Deserialize, Serialize};

    /// Craftable diving & pressure rig.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DiveRig {
        pub rig_tier: u32,
        pub oxygen_secs: f32,
        pub max_oxygen_secs: f32,
        pub max_safe_depth_m: f32,
        pub swim_speed_mult: f32,
    }

    impl Default for DiveRig {
        fn default() -> Self {
            Self {
                rig_tier: 1,
                oxygen_secs: 90.0,
                max_oxygen_secs: 90.0,
                max_safe_depth_m: 35.0,
                swim_speed_mult: 1.25,
            }
        }
    }

    impl DiveRig {
        /// Endless incremental dive rig upgrade (+25% O2, +20m safe depth, +6% swim speed per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            for _ in 0..tiers {
                self.rig_tier = self.rig_tier.saturating_add(1);
                self.max_oxygen_secs = (self.max_oxygen_secs * 1.25).round();
                self.max_safe_depth_m += 20.0;
                self.swim_speed_mult += 0.06;
            }
            self.oxygen_secs = self.max_oxygen_secs;
        }

        /// Tick submerged state at `depth_m`. Returns pressure/suffocation HP damage taken this step.
        pub fn tick_submerged(&mut self, dt_secs: f32, depth_m: f32) -> f32 {
            if depth_m <= 0.1 {
                self.oxygen_secs = (self.oxygen_secs + dt_secs * 12.0).min(self.max_oxygen_secs);
                return 0.0;
            }
            let pressure_burn = if depth_m > self.max_safe_depth_m {
                1.0 + ((depth_m - self.max_safe_depth_m) / 15.0)
            } else {
                1.0
            };
            self.oxygen_secs = (self.oxygen_secs - dt_secs * pressure_burn).max(0.0);
            let mut dmg = 0.0;
            if depth_m > self.max_safe_depth_m {
                dmg += (depth_m - self.max_safe_depth_m) * 0.25 * dt_secs;
            }
            if self.oxygen_secs <= 0.0 {
                dmg += 8.0 * dt_secs;
            }
            dmg
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn dive_rig_handles_depth_pressure_and_scales_endlessly() {
            let mut rig = DiveRig::default();
            assert_eq!(rig.tick_submerged(10.0, 20.0), 0.0);
            assert!(rig.oxygen_secs < rig.max_oxygen_secs);

            // Exceeding safe depth deals crush pressure damage.
            assert!(rig.tick_submerged(2.0, 80.0) > 0.0);

            // Endless rig upgrade makes 80m completely safe!
            rig.upgrade_incremental(4);
            assert!(rig.max_safe_depth_m >= 115.0);
            assert_eq!(rig.tick_submerged(10.0, 80.0), 0.0);
        }
    }
}

/// Rust-Style Monument & Bunker Recycler with Endless Yield Efficiency (`Recycle 1`).
///
/// Feeds any scavenged junk, broken gear, or alien salvage into a powered
/// recycler to recover scrap, metal fragments, HQM, cloth, and tech components,
/// scaling recovery efficiency endlessly via `recycler_tier` (`1..infinity`).
pub mod salvage_recycler {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One recyclable item's base yield breakdown.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SalvageYield {
        pub scrap: u32,
        pub metal_frags: u32,
        pub hqm: u32,
        pub tech_trash: u32,
    }

    /// Powered bunker or monument recycler.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct RecyclerUnit {
        pub id: String,
        pub recycler_tier: u32,
        pub total_items_recycled: u64,
        pub output_tray: BTreeMap<String, u32>,
    }

    impl RecyclerUnit {
        pub fn new(id: impl Into<String>) -> Self {
            Self {
                id: id.into(),
                recycler_tier: 1,
                total_items_recycled: 0,
                output_tray: BTreeMap::new(),
            }
        }

        /// Endless incremental efficiency upgrade (+12% material recovery per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.recycler_tier = self.recycler_tier.saturating_add(tiers);
        }

        pub fn efficiency_mult(&self) -> f32 {
            1.0 + (self.recycler_tier.saturating_sub(1) as f32) * 0.12
        }

        /// Recycle `qty` units of an item with `base` yield when grid-powered.
        pub fn recycle(
            &mut self,
            grid_powered: bool,
            qty: u32,
            base: &SalvageYield,
        ) -> Option<SalvageYield> {
            if !grid_powered || qty == 0 {
                return None;
            }
            let mult = self.efficiency_mult() * (qty as f32);
            let out = SalvageYield {
                scrap: (base.scrap as f32 * mult).round() as u32,
                metal_frags: (base.metal_frags as f32 * mult).round() as u32,
                hqm: (base.hqm as f32 * mult).round() as u32,
                tech_trash: (base.tech_trash as f32 * mult).round() as u32,
            };
            if out.scrap > 0 {
                *self.output_tray.entry("scrap".into()).or_insert(0) += out.scrap;
            }
            if out.metal_frags > 0 {
                *self.output_tray.entry("metal_frags".into()).or_insert(0) += out.metal_frags;
            }
            if out.hqm > 0 {
                *self.output_tray.entry("hqm".into()).or_insert(0) += out.hqm;
            }
            if out.tech_trash > 0 {
                *self.output_tray.entry("tech_trash".into()).or_insert(0) += out.tech_trash;
            }
            self.total_items_recycled = self.total_items_recycled.saturating_add(u64::from(qty));
            Some(out)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn recycler_requires_power_and_scales_material_recovery_endlessly() {
            let mut rec = RecyclerUnit::new("rec-1");
            let base = SalvageYield {
                scrap: 10,
                metal_frags: 25,
                hqm: 2,
                tech_trash: 1,
            };
            assert!(rec.recycle(false, 1, &base).is_none());

            let r1 = rec.recycle(true, 2, &base).unwrap();
            assert_eq!(r1.scrap, 20);
            assert_eq!(r1.hqm, 4);

            rec.upgrade_incremental(10);
            let r2 = rec.recycle(true, 2, &base).unwrap();
            assert!(r2.scrap > r1.scrap * 2);
            assert!(rec.output_tray["scrap"] >= r1.scrap + r2.scrap);
        }
    }
}

/// Reverse-Engineering & Endless Blueprint Quality Table (`SalvageBP 1`).
///
/// Rust Research Table meets endless incremental progression: dismantle ANY
/// looted item (from scrap tools to Tier-5000 alien artifacts) to gain
/// research familiarity toward unlocking its craftable blueprint, and feed
/// duplicate items endlessly to raise that blueprint's mastery quality
/// (`+2.5%` stat/efficiency scaling per duplicate, uncapped).
pub mod salvage_blueprint {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Research progress and endless quality level for one item blueprint.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct BlueprintProgress {
        pub item_id: String,
        pub familiarity: f32,
        pub unlocked: bool,
        pub quality_level: u32,
        pub dismantled_count: u64,
    }

    /// Outcome of dismantling one item on the Reverse-Engineering Table.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DismantleResult {
        pub item_id: String,
        pub scrap_yielded: u32,
        pub newly_unlocked: bool,
        pub quality_level: u32,
        pub stat_mult: f32,
    }

    /// Per-bunker or per-player blueprint knowledge table.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct BlueprintTable {
        pub entries: BTreeMap<String, BlueprintProgress>,
    }

    impl BlueprintTable {
        /// Stat multiplier for crafting `item_id` (1.0 until unlocked, then +2.5% per quality level).
        pub fn stat_mult(&self, item_id: &str) -> f32 {
            match self.entries.get(item_id) {
                Some(e) if e.unlocked => 1.0 + (e.quality_level as f32) * 0.025,
                _ => 1.0,
            }
        }

        /// Dismantle an item of `item_tier` (1..infinity) with optional `scrap_cost_boost`.
        /// First copies build familiarity to 1.0 (unlocking the blueprint); every copy after
        /// raises `quality_level` endlessly!
        pub fn dismantle(
            &mut self,
            item_id: &str,
            item_tier: u32,
            table_tier: u32,
        ) -> DismantleResult {
            let entry =
                self.entries
                    .entry(item_id.to_string())
                    .or_insert_with(|| BlueprintProgress {
                        item_id: item_id.to_string(),
                        ..Default::default()
                    });
            entry.dismantled_count = entry.dismantled_count.saturating_add(1);

            // Higher table tier learns faster against high-tier items.
            let tier_ratio = (table_tier.max(1) as f32 / item_tier.max(1) as f32).clamp(0.25, 2.0);
            let gain = 0.50 * tier_ratio;
            let was_unlocked = entry.unlocked;

            if !entry.unlocked {
                entry.familiarity = (entry.familiarity + gain).min(1.0);
                if entry.familiarity >= 1.0 {
                    entry.unlocked = true;
                }
            } else {
                entry.quality_level = entry.quality_level.saturating_add(1);
            }

            let scrap_yielded = (4 * item_tier.max(1)).saturating_add(table_tier.min(item_tier));
            let newly_unlocked = !was_unlocked && entry.unlocked;
            let quality_level = entry.quality_level;
            let stat_mult = 1.0 + (quality_level as f32) * 0.025;

            DismantleResult {
                item_id: item_id.to_string(),
                scrap_yielded,
                newly_unlocked,
                quality_level,
                stat_mult,
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn reverse_engineer_unlocks_then_scales_quality_endlessly() {
            let mut table = BlueprintTable::default();
            let r1 = table.dismantle("alien_pulse_carbine", 10, 5);
            assert!(!r1.newly_unlocked);
            assert!(r1.scrap_yielded >= 40);

            // Continue dismantling until unlocked.
            let mut unlocked = false;
            for _ in 0..5 {
                let r = table.dismantle("alien_pulse_carbine", 10, 5);
                if r.newly_unlocked {
                    unlocked = true;
                    break;
                }
            }
            assert!(unlocked);

            // Subsequent dismantles raise quality_level endlessly.
            let mut last = table.dismantle("alien_pulse_carbine", 10, 5);
            for _ in 0..19 {
                last = table.dismantle("alien_pulse_carbine", 10, 5);
            }
            assert_eq!(last.quality_level, 20);
            assert!((last.stat_mult - 1.50).abs() < 0.01);
        }
    }
}

/// Derelict Wrecks, Storm Ruins & Blueprint Reverse-Engineering (`salvage_sim.rs`).
///
/// Pure engine-agnostic salvage layer: downed alien drones, crashed cargo
/// hulks, and sealed pre-storm bunkers can be stripped for raw alloy/scrap or
/// carefully reverse-engineered to unlock blueprints for that faction.
pub mod salvage_sim {
    use std::collections::{BTreeMap, BTreeSet};

    use serde::{Deserialize, Serialize};

    /// One discoverable salvage site.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SalvageSite {
        pub id: u64,
        pub name: String,
        pub scrap_yield: u32,
        pub blueprint_tech: Option<String>,
        pub complexity: f32,
        pub stripped: bool,
    }

    /// Outcome of reverse-engineering a salvage site.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ReverseEngineerOutcome {
        UnlockedBlueprint(String),
        FailedDestructive { salvaged_scrap: u32 },
        NothingToLearn,
    }

    /// Complete salvage & reverse-engineering ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct SalvageBoard {
        pub next_id: u64,
        pub sites: BTreeMap<u64, SalvageSite>,
        /// Faction -> unlocked blueprint names.
        pub unlocked_blueprints: BTreeMap<String, BTreeSet<String>>,
    }

    impl SalvageBoard {
        pub fn spawn_wreck(
            &mut self,
            name: impl Into<String>,
            scrap_yield: u32,
            blueprint_tech: Option<String>,
            complexity: f32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.sites.insert(
                id,
                SalvageSite {
                    id,
                    name: name.into(),
                    scrap_yield,
                    blueprint_tech,
                    complexity: complexity.clamp(0.1, 1.0),
                    stripped: false,
                },
            );
            id
        }

        pub fn strip_for_parts(&mut self, site_id: u64) -> u32 {
            let Some(s) = self.sites.get_mut(&site_id) else {
                return 0;
            };
            if s.stripped {
                return 0;
            }
            s.stripped = true;
            s.scrap_yield
        }

        pub fn reverse_engineer(
            &mut self,
            site_id: u64,
            faction: &str,
            engineering_skill: f32,
        ) -> ReverseEngineerOutcome {
            let Some(s) = self.sites.get_mut(&site_id) else {
                return ReverseEngineerOutcome::NothingToLearn;
            };
            if s.stripped {
                return ReverseEngineerOutcome::NothingToLearn;
            }
            let Some(tech) = s.blueprint_tech.clone() else {
                return ReverseEngineerOutcome::NothingToLearn;
            };
            s.stripped = true;
            if engineering_skill.clamp(0.0, 1.0) >= s.complexity {
                self.unlocked_blueprints
                    .entry(faction.to_string())
                    .or_default()
                    .insert(tech.clone());
                ReverseEngineerOutcome::UnlockedBlueprint(tech)
            } else {
                ReverseEngineerOutcome::FailedDestructive {
                    salvaged_scrap: s.scrap_yield / 2,
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn salvage_reverse_engineers_blueprints_or_falls_back_to_scrap() {
            let mut board = SalvageBoard::default();
            let drone =
                board.spawn_wreck("Downed Scout Drone", 40, Some("alien_cloak".into()), 0.7);
            let hulk =
                board.spawn_wreck("Crashed Cargo Truck", 60, Some("turbo_engine".into()), 0.8);

            assert_eq!(
                board.reverse_engineer(drone, "player", 0.85),
                ReverseEngineerOutcome::UnlockedBlueprint("alien_cloak".into())
            );
            assert!(board.unlocked_blueprints["player"].contains("alien_cloak"));

            assert_eq!(
                board.reverse_engineer(hulk, "raider", 0.3),
                ReverseEngineerOutcome::FailedDestructive { salvaged_scrap: 30 }
            );
        }
    }
}

/// Craftable Metal Detector, Buried Stash Pinpointer & Relic Scanner (`Detector 1`).
///
/// Sweeps surface soil and ruins for buried pre-storm caches, hidden switches
/// (`Secrets 1`), and rare storm relics, emitting proximity ping frequency
/// (`ping_hz`) and scaling detection depth & radius endlessly via `coil_tier`.
pub mod scavenge_detector {
    use serde::{Deserialize, Serialize};

    /// Craftable handheld metal/relic detector.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct MetalDetector {
        pub coil_tier: u32,
        pub caches_unearthed: u64,
    }

    impl Default for MetalDetector {
        fn default() -> Self {
            Self {
                coil_tier: 1,
                caches_unearthed: 0,
            }
        }
    }

    /// Ping output for audio/HUD feedback (`ping_hz` rises as you get closer!).
    #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DetectorPing {
        pub strength: f32,
        pub ping_hz: f32,
        pub diggable_now: bool,
    }

    impl MetalDetector {
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.coil_tier = self.coil_tier.saturating_add(tiers);
        }

        pub fn scan_radius_m(&self) -> f32 {
            14.0 * (1.0 + (self.coil_tier.saturating_sub(1) as f32) * 0.22)
        }

        /// Sweep against a buried cache `distance_m` away.
        pub fn sweep(&self, distance_m: f32) -> Option<DetectorPing> {
            let max_r = self.scan_radius_m();
            if distance_m > max_r {
                return None;
            }
            let strength = (1.0 - (distance_m / max_r)).clamp(0.05, 1.0);
            let ping_hz = 380.0 + strength * 760.0;
            Some(DetectorPing {
                strength,
                ping_hz,
                diggable_now: distance_m <= 1.8,
            })
        }

        pub fn record_dig(&mut self) {
            self.caches_unearthed = self.caches_unearthed.saturating_add(1);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn metal_detector_raises_pitch_near_caches_and_scales_radius_endlessly() {
            let mut det = MetalDetector::default();
            assert!(det.sweep(22.0).is_none());

            let far = det.sweep(10.0).unwrap();
            let near = det.sweep(1.2).unwrap();
            assert!(near.ping_hz > far.ping_hz + 300.0);
            assert!(near.diggable_now);
            assert!(!far.diggable_now);

            det.upgrade_incremental(5);
            assert!(det.sweep(22.0).is_some());
        }
    }
}

/// Street Micro-Encounters & Emergent Side Moments (`scavenge_events.rs`).
///
/// Pure engine-agnostic generator for immediate 30-second playable moments on
/// Main Street or outskirts: muggings in progress, overturned supply vans,
/// shady substance pitches, sparking downed mini-drones, and secret-room tips.
pub mod scavenge_events {
    use serde::{Deserialize, Serialize};

    /// Category of emergent street encounter.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum EncounterKind {
        MuggingInProgress,
        OverturnedDeliveryVan,
        ShadyCompoundPitch,
        SparkingMiniDrone,
        HiddenRoomTip,
        StrayGuardHound,
    }

    /// One rolled street encounter with two immediate player choices.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct StreetEncounter {
        pub id: u64,
        pub kind: EncounterKind,
        pub headline: String,
        pub hero_option: String,
        pub rogue_option: String,
        pub reward_credits: u32,
    }

    /// Deterministically roll a grounded street encounter for `(seed, day, district_heat)`.
    pub fn roll_encounter(seed: u64, day: u32, district_heat: f32) -> StreetEncounter {
        let h = seed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(day as u64 * 131);
        let idx = if district_heat >= 0.6 && h.is_multiple_of(2) {
            0 // High heat biases toward muggings & street crime
        } else {
            (h % 6) as usize
        };
        match idx {
            0 => StreetEncounter {
                id: h,
                kind: EncounterKind::MuggingInProgress,
                headline: "A townsfolk is being cornered in an alley!".into(),
                hero_option: "Intervene & rescue them (+LifeDebt, +Fame)".into(),
                rogue_option: "Join the mugger & split the wallet (+60 cr, +Wanted risk)".into(),
                reward_credits: 60,
            },
            1 => StreetEncounter {
                id: h,
                kind: EncounterKind::OverturnedDeliveryVan,
                headline: "A supply van blew a tire and spilled crates on the curb.".into(),
                hero_option: "Help reload the driver (+40 cr, +Goodwill)".into(),
                rogue_option: "Grab a crate and bolt (+120 cr goods, witness risk)".into(),
                reward_credits: 120,
            },
            2 => StreetEncounter {
                id: h,
                kind: EncounterKind::ShadyCompoundPitch,
                headline: "A trench-coated peddler whispers about a brand-new compound.".into(),
                hero_option: "Tip off the sheriff (+35 cr)".into(),
                rogue_option: "Buy a sample to test or reverse-engineer (-25 cr)".into(),
                reward_credits: 35,
            },
            3 => StreetEncounter {
                id: h,
                kind: EncounterKind::SparkingMiniDrone,
                headline: "A weird humming metal sphere crashed behind the diner.".into(),
                hero_option: "Study its signal (+Alien intel)".into(),
                rogue_option: "Strip it for high-tier alloy (+150 cr)".into(),
                reward_credits: 150,
            },
            4 => StreetEncounter {
                id: h,
                kind: EncounterKind::HiddenRoomTip,
                headline: "An old neighbor mutters about a loose brick in the corner house.".into(),
                hero_option: "Thank them and investigate the secret room".into(),
                rogue_option: "Keep it quiet so nobody beats you to the +1 tier loot".into(),
                reward_credits: 80,
            },
            _ => StreetEncounter {
                id: h,
                kind: EncounterKind::StrayGuardHound,
                headline: "A scarred wolf-hound is sniffing around the trash cans.".into(),
                hero_option: "Feed it meat to tame a loyal guard companion".into(),
                rogue_option: "Shoo it toward a rival's turf".into(),
                reward_credits: 20,
            },
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn street_encounters_roll_deterministically_and_react_to_district_heat() {
            let e1 = roll_encounter(42, 1, 0.1);
            let e2 = roll_encounter(42, 1, 0.1);
            assert_eq!(e1, e2);
            assert!(!e1.hero_option.is_empty());
            assert!(!e1.rogue_option.is_empty());
        }
    }
}

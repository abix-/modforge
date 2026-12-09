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

/// LOTJ-style functional rank inside an organization.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrgRank {
    Founder,
    Officer,
    Engineer,
    Enforcer,
    Diplomat,
    Smuggler,
    #[default]
    Member,
}

/// LOTJ Real 1: Explicit capability permissions per rank inside an Organization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankPermissions {
    pub can_hire: bool,
    pub can_spend_treasury: bool,
    pub can_set_tax: bool,
    pub can_diplomacy: bool,
    pub can_broadcast_media: bool,
    pub can_queue_production: bool,
}

impl OrgRank {
    pub fn permissions(self) -> RankPermissions {
        match self {
            Self::Founder => RankPermissions {
                can_hire: true,
                can_spend_treasury: true,
                can_set_tax: true,
                can_diplomacy: true,
                can_broadcast_media: true,
                can_queue_production: true,
            },
            Self::Officer => RankPermissions {
                can_hire: true,
                can_spend_treasury: true,
                can_set_tax: false,
                can_diplomacy: true,
                can_broadcast_media: true,
                can_queue_production: true,
            },
            Self::Engineer => RankPermissions {
                can_hire: false,
                can_spend_treasury: false,
                can_set_tax: false,
                can_diplomacy: false,
                can_broadcast_media: false,
                can_queue_production: true,
            },
            Self::Diplomat => RankPermissions {
                can_hire: false,
                can_spend_treasury: false,
                can_set_tax: false,
                can_diplomacy: true,
                can_broadcast_media: true,
                can_queue_production: false,
            },
            Self::Enforcer | Self::Smuggler | Self::Member => RankPermissions {
                can_hire: false,
                can_spend_treasury: false,
                can_set_tax: false,
                can_diplomacy: false,
                can_broadcast_media: false,
                can_queue_production: false,
            },
        }
    }
}

/// Member assignment and daily payroll rate inside an organization.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberRole {
    pub rank: OrgRank,
    pub daily_salary: i64,
}

/// Inter-organization diplomatic stance (LOTJ clan/corp diplomacy).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiplomaticStance {
    Alliance,
    TradePact,
    #[default]
    Neutral,
    Embargo,
    War,
}

/// Mass-production manufacturing order queued at an org's HQ/workshop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionOrder {
    pub item_id: String,
    pub qty: u32,
    pub unit_cost: i64,
    pub progress_days: u32,
    pub total_days: u32,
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
    /// LOTJ-style rank & daily payroll per member `ActorId`.
    #[serde(default)]
    pub roster: BTreeMap<u64, MemberRole>,
    /// Actual `PropertyDeed` IDs controlled as storefronts or gang turf.
    pub controlled_deeds: Vec<u64>,
    /// Local district tax rate levied on controlled deeds (`0.0..=0.25`).
    #[serde(default)]
    pub tax_rate: f32,
    pub treasury: i64,
    pub daily_revenue: i64,
    /// Active blueprint mass-production orders run by org Engineers.
    #[serde(default)]
    pub production: Vec<ProductionOrder>,
    /// Finished goods held in the org's warehouse ready for retail/supply.
    #[serde(default)]
    pub warehouse: BTreeMap<String, u32>,
    /// Emergent Org 1: Public perception / media legitimacy (`-1.0` notorious syndicate .. `+1.0` respected institution).
    #[serde(default = "default_legitimacy")]
    pub public_legitimacy: f32,
    /// Broadcast / media reach (`0.0..=1.0`): orgs with media reach can publish news spin moving any org's legitimacy!
    #[serde(default)]
    pub media_reach: f32,
    /// Publicly observed crimes attributed to this org (lowers legitimacy when witnessed or exposed by media).
    #[serde(default)]
    pub observed_crimes: u32,
    /// Completed legal contracts / civic works (raises legitimacy).
    #[serde(default)]
    pub contracts_completed: u32,
}

fn default_legitimacy() -> f32 {
    0.25
}

impl Organization {
    /// Emergent Org 1: What the town & media call this organization. Derived
    /// purely from what it actually DOES and how it is perceived, NEVER a
    /// hardcoded Company-vs-Gang wall!
    pub fn perceived_label(&self) -> &'static str {
        if self.public_legitimacy <= -0.45 {
            if self.controlled_deeds.len() >= 2 {
                "Criminal Cartel"
            } else {
                "Notorious Syndicate"
            }
        } else if self.public_legitimacy < 0.0 {
            "Underground Outfit"
        } else if self.media_reach >= 0.40 {
            "Media Network"
        } else if !self.production.is_empty() || !self.warehouse.is_empty() {
            "Industrial Corp"
        } else if self.ticker.is_some() && self.public_legitimacy >= 0.50 {
            "Public Conglomerate"
        } else if self.ticker.is_some() {
            "Public Enterprise"
        } else {
            "Local Organization"
        }
    }
}

/// All organizations (companies, shops, gangs) in the living universe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OrganizationLedger {
    pub next_id: u64,
    pub orgs: BTreeMap<u64, Organization>,
    /// Symmetric diplomatic relations between org pairs `(min_id, max_id)`.
    #[serde(default)]
    pub relations: BTreeMap<(u64, u64), DiplomaticStance>,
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
        let mut roster = BTreeMap::new();
        roster.insert(founder_id, MemberRole { rank: OrgRank::Founder, daily_salary: 0 });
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
                roster,
                controlled_deeds: controlled,
                tax_rate: if kind == OrgKind::Civic { 0.08 } else { 0.05 },
                treasury: initial_capital,
                daily_revenue: 0,
                production: Vec::new(),
                warehouse: BTreeMap::new(),
                public_legitimacy: if kind == OrgKind::Gang { -0.25 } else { 0.35 },
                media_reach: if kind == OrgKind::Civic { 0.35 } else { 0.10 },
                observed_crimes: 0,
                contracts_completed: 0,
            },
        );
        id
    }

    /// Add a real living `ActorId` to an organization's roster (no duplicates).
    pub fn recruit_member(&mut self, org_id: u64, actor_id: u64) -> bool {
        let Some(org) = self.orgs.get(&org_id) else {
            return false;
        };
        if org.members.contains(&actor_id) {
            return false;
        }
        self.recruit_with_role(org_id, actor_id, OrgRank::Member, 120)
    }

    /// Recruit or promote a real living `ActorId` with a specific LOTJ rank & daily salary.
    pub fn recruit_with_role(&mut self, org_id: u64, actor_id: u64, rank: OrgRank, daily_salary: i64) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if !org.members.contains(&actor_id) {
            org.members.push(actor_id);
        }
        org.roster.insert(actor_id, MemberRole { rank, daily_salary: daily_salary.max(0) });
        true
    }

    /// Set the diplomatic stance between two organizations (symmetric).
    pub fn set_relation(&mut self, org_a: u64, org_b: u64, stance: DiplomaticStance) {
        if org_a == org_b {
            return;
        }
        let key = (org_a.min(org_b), org_a.max(org_b));
        self.relations.insert(key, stance);
    }

    /// Read the diplomatic stance between two organizations.
    pub fn relation(&self, org_a: u64, org_b: u64) -> DiplomaticStance {
        if org_a == org_b {
            return DiplomaticStance::Alliance;
        }
        let key = (org_a.min(org_b), org_a.max(org_b));
        self.relations.get(&key).copied().unwrap_or(DiplomaticStance::Neutral)
    }

    /// Queue a blueprint mass-production order at an org's HQ, deducting raw
    /// material cost from `org.treasury`.
    pub fn queue_production(&mut self, org_id: u64, item_id: &str, qty: u32, unit_cost: i64, days: u32) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        let total_cost = unit_cost.max(1) * qty.max(1) as i64;
        if org.treasury < total_cost {
            return false;
        }
        org.treasury -= total_cost;
        org.production.push(ProductionOrder {
            item_id: item_id.to_string(),
            qty: qty.max(1),
            unit_cost: unit_cost.max(1),
            progress_days: 0,
            total_days: days.max(1),
        });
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
        let relations_snapshot = self.relations.clone();
        let mut payouts: BTreeMap<u64, i64> = BTreeMap::new();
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
            // District tax collection on controlled parcels.
            let tax_income = ((deed_power as f32) * 400.0 * org.tax_rate.clamp(0.0, 0.25)).round() as i64;
            // Diplomatic modifiers: TradePacts boost commerce, Wars drain operating margins.
            let mut diplo_mult = 1.0_f32;
            for (&(a, b), &stance) in &relations_snapshot {
                if a == org.id || b == org.id {
                    match stance {
                        DiplomaticStance::TradePact | DiplomaticStance::Alliance => diplo_mult += 0.08,
                        DiplomaticStance::Embargo => diplo_mult -= 0.08,
                        DiplomaticStance::War => diplo_mult -= 0.18,
                        DiplomaticStance::Neutral => {}
                    }
                }
            }
            let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ org.id.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let mult = (0.85 + (((h >> 16) % 31) as f32 * 0.01)) * diplo_mult.clamp(0.5, 1.5);
            let rev = ((base as f32 * mult).round() as i64) + tax_income;
            org.daily_revenue = rev;
            org.treasury += rev;

            // Pay real LOTJ member salaries out of `org.treasury`.
            for (&mid, role) in &org.roster {
                if role.daily_salary > 0 && org.treasury >= role.daily_salary {
                    org.treasury -= role.daily_salary;
                    *payouts.entry(mid).or_insert(0) += role.daily_salary;
                }
            }

            // Advance Engineer mass-production orders into `org.warehouse`.
            let engineer_bonus = org
                .roster
                .values()
                .filter(|r| r.rank == OrgRank::Engineer)
                .count() as u32;
            let step_days = 1 + engineer_bonus;
            let mut completed = Vec::new();
            for (idx, order) in org.production.iter_mut().enumerate() {
                order.progress_days += step_days;
                if order.progress_days >= order.total_days {
                    completed.push((idx, order.item_id.clone(), order.qty));
                }
            }
            for (idx, item_id, qty) in completed.into_iter().rev() {
                org.production.remove(idx);
                *org.warehouse.entry(item_id).or_insert(0) += qty;
            }

            let dividend = (rev / 2).min(org.treasury.max(0));
            org.treasury -= dividend;
            *payouts.entry(org.founder_id).or_insert(0) += dividend;

            if let Some(ref ticker) = org.ticker {
                let entry = market_prices.entry(ticker.clone()).or_insert(80.0);
                let delta = ((mult - 1.0) * 0.25) + if org.treasury > 10_000 { 0.01 } else { -0.005 };
                *entry = (*entry * (1.0 + delta)).clamp(10.0, 5_000.0);
            }
        }
        payouts
    }

    /// Find all organizations founded by `actor_id` of a given `OrgKind`.
    pub fn by_founder(&self, founder_id: u64, kind: OrgKind) -> Vec<&Organization> {
        self.orgs
            .values()
            .filter(|o| o.founder_id == founder_id && o.kind == kind)
            .collect()
    }

    /// Check if `actor_id` belongs to ANY organization (unified: any org can patrol/operate its deeds!).
    pub fn member_org(&self, actor_id: u64) -> Option<&Organization> {
        self.orgs.values().find(|o| o.members.contains(&actor_id))
    }

    /// Check if `actor_id` belongs to any Gang and return that gang's controlled deeds.
    pub fn member_gang(&self, actor_id: u64) -> Option<&Organization> {
        self.orgs
            .values()
            .find(|o| (o.kind == OrgKind::Gang || o.public_legitimacy < 0.0) && o.members.contains(&actor_id))
    }

    /// Emergent Org 1: Any organization with `media_reach` (or paying a PR campaign)
    /// can publish a story on `ProceduralNewsFeed` that shifts `target_org_id`'s
    /// `public_legitimacy` and moves its live stock price!
    #[allow(clippy::too_many_arguments)]
    pub fn publish_media_spin(
        &mut self,
        publisher_org_id: u64,
        target_org_id: u64,
        delta_legitimacy: f32,
        news: &mut crate::broadcast::ProceduralNewsFeed,
        market_prices: &mut BTreeMap<String, f32>,
        tick: u64,
        headline: &str,
    ) -> bool {
        let reach = self.orgs.get(&publisher_org_id).map_or(0.0, |o| o.media_reach.max(0.15));
        let pub_name = self.orgs.get(&publisher_org_id).map(|o| o.name.clone()).unwrap_or_default();
        let Some(target) = self.orgs.get_mut(&target_org_id) else {
            return false;
        };
        let shift = (delta_legitimacy * (0.5 + reach)).clamp(-0.5, 0.5);
        target.public_legitimacy = (target.public_legitimacy + shift).clamp(-1.0, 1.0);
        if let Some(ref ticker) = target.ticker {
            if let Some(price) = market_prices.get_mut(ticker) {
                *price = (*price * (1.0 + shift * 0.35)).clamp(10.0, 5_000.0);
            }
        }
        news.publish(
            tick,
            "MEDIA",
            headline.to_string(),
            format!("Broadcast by {pub_name}: {} now perceived as {}.", target.name, target.perceived_label()),
        );
        true
    }

    /// Emergent Org 1: ANY organization (even one that started underground!) can
    /// go public and IPO on the live stock exchange once legitimate enough.
    pub fn go_public_ipo(
        &mut self,
        org_id: u64,
        market_prices: &mut BTreeMap<String, f32>,
        seed: u64,
    ) -> Option<String> {
        let org = self.orgs.get_mut(&org_id)?;
        if org.ticker.is_some() || org.public_legitimacy < 0.05 || org.treasury < 5_000 {
            return None;
        }
        let (_, ticker_opt) = generate_org_identity(seed ^ org_id, OrgKind::Company, "Town");
        let mut ticker = ticker_opt.unwrap_or_else(|| format!("OR{org_id:02}"));
        if market_prices.contains_key(&ticker) {
            ticker.pop();
            ticker.push(char::from_digit((org_id % 10) as u32, 10).unwrap_or('Z'));
        }
        let share_price = ((org.treasury as f32) / 100.0).clamp(20.0, 500.0);
        market_prices.insert(ticker.clone(), share_price);
        org.ticker = Some(ticker.clone());
        Some(ticker)
    }

    /// LOTJ Real 1: Set an organization's local parcel tax rate (`0.0..=0.25`) if `actor_id` has permission.
    pub fn set_tax_rate(&mut self, org_id: u64, actor_id: u64, new_rate: f32) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        let allowed = org.founder_id == actor_id
            || org.roster.get(&actor_id).is_some_and(|r| r.rank.permissions().can_set_tax);
        if !allowed {
            return false;
        }
        org.tax_rate = new_rate.clamp(0.0, 0.25);
        true
    }

    /// LOTJ Real 1: Execute a hostile corporate takeover of a publicly traded org
    /// once `buyer_shares` represents >= 51% of `total_shares` (default float = 100).
    pub fn hostile_takeover(
        &mut self,
        buyer_actor_id: u64,
        target_org_id: u64,
        buyer_shares: i64,
        total_shares: i64,
        news: &mut crate::broadcast::ProceduralNewsFeed,
        tick: u64,
    ) -> bool {
        let Some(org) = self.orgs.get_mut(&target_org_id) else {
            return false;
        };
        if org.ticker.is_none() || org.founder_id == buyer_actor_id {
            return false;
        }
        let needed = (total_shares.max(20) / 2) + 1;
        if buyer_shares < needed {
            return false;
        }
        let old_founder = org.founder_id;
        org.founder_id = buyer_actor_id;
        if !org.members.contains(&buyer_actor_id) {
            org.members.push(buyer_actor_id);
        }
        org.roster.insert(buyer_actor_id, MemberRole { rank: OrgRank::Founder, daily_salary: 0 });
        org.roster.insert(old_founder, MemberRole { rank: OrgRank::Member, daily_salary: 100 });
        news.publish(
            tick,
            "TAKEOVER",
            format!("HOSTILE TAKEOVER: Actor #{buyer_actor_id} seizes {}!", org.name),
            format!("Controlling stake ({buyer_shares}/{total_shares} shares) ousted former founder #{old_founder}."),
        );
        true
    }

    /// LOTJ Real 1: Autonomous rival NPC organization lifecycle. Wealthy NPCs
    /// found their own orgs, hire ranked specialists, claim unclaimed parcels,
    /// sign trade pacts, and run media smear campaigns against rivals (including the player!).
    pub fn step_autonomous_orgs(
        &mut self,
        finances: &mut crate::npc_finances::NpcFinanceLedger,
        properties: &PropertyLedger,
        market_prices: &mut BTreeMap<String, f32>,
        news: &mut crate::broadcast::ProceduralNewsFeed,
        seed: u64,
        tick: u64,
    ) {
        // 1. Autonomous founding by wealthy unaligned NPCs (up to 6 active town orgs).
        if self.orgs.len() < 6 {
            let candidate = finances
                .accounts
                .values()
                .find(|a| a.actor_id > 1 && a.cash >= 6_000 && self.member_org(a.actor_id).is_none())
                .map(|a| a.actor_id);
            if let Some(founder_id) = candidate {
                if let Some(acc) = finances.accounts.get_mut(&founder_id) {
                    acc.cash -= 5_000;
                }
                let free_deed = properties
                    .deeds
                    .values()
                    .find(|d| self.orgs.values().all(|o| !o.controlled_deeds.contains(&d.id)))
                    .map(|d| (d.id, d.district.clone()));
                let (deed_id, district) = match free_deed {
                    Some((id, d)) => (Some(id), d),
                    None => (None, "Town".to_string()),
                };
                let kind = match (seed ^ founder_id) % 3 {
                    0 => OrgKind::Company,
                    1 => OrgKind::Gang,
                    _ => OrgKind::Civic,
                };
                let oid = self.found(seed ^ founder_id, kind, &district, founder_id, deed_id, 5_000, market_prices);
                if let Some(org) = self.orgs.get(&oid) {
                    news.publish(
                        tick,
                        "ORGS",
                        format!("New {}: {} founded!", org.perceived_label(), org.name),
                        format!("Led by resident #{founder_id} in {district}."),
                    );
                }
            }
        }

        // 2. Autonomous hiring, parcel expansion, and rival media smear / diplomacy!
        let org_ids: Vec<u64> = self.orgs.keys().copied().collect();
        for &oid in &org_ids {
            let (is_npc_org, treasury, member_count) = match self.orgs.get(&oid) {
                Some(o) => (o.founder_id > 1, o.treasury, o.members.len()),
                None => continue,
            };
            if !is_npc_org {
                continue;
            }
            // Hire an unaligned NPC specialist if treasury allows.
            if treasury >= 3_000 && member_count < 6 {
                let recruit = finances
                    .accounts
                    .keys()
                    .copied()
                    .find(|&aid| aid > 1 && self.member_org(aid).is_none());
                if let Some(aid) = recruit {
                    let ranks = [OrgRank::Engineer, OrgRank::Enforcer, OrgRank::Diplomat, OrgRank::Smuggler];
                    let rank = ranks[(aid as usize) % ranks.len()];
                    self.recruit_with_role(oid, aid, rank, 130);
                }
            }
            // Endgame LOTJ 1: Autonomous parcel expansion when rival org treasury is healthy!
            if treasury >= 8_000 {
                let unclaimed = properties
                    .deeds
                    .values()
                    .find(|d| self.orgs.values().all(|o| !o.controlled_deeds.contains(&d.id)))
                    .map(|d| d.id);
                if let Some(deed_id) = unclaimed {
                    let _ = self.claim_deed(oid, deed_id);
                }
            }
            // Run a media smear OR trade pact against another org deterministically.
            if org_ids.len() >= 2 && ((seed ^ oid ^ tick) % 5 == 0) {
                let target_id = org_ids[((seed ^ oid) as usize) % org_ids.len()];
                if target_id != oid {
                    let hostile = ((seed ^ oid ^ target_id) % 2) == 0;
                    if hostile {
                        self.set_relation(oid, target_id, DiplomaticStance::War);
                        let target_name = self.orgs.get(&target_id).map(|o| o.name.clone()).unwrap_or_default();
                        self.publish_media_spin(
                            oid,
                            target_id,
                            -0.18,
                            news,
                            market_prices,
                            tick,
                            &format!("EXPOSE: Questions mount over {target_name} practices"),
                        );
                    } else {
                        self.set_relation(oid, target_id, DiplomaticStance::TradePact);
                    }
                }
            }
        }
    }

    /// Endgame LOTJ 2: Withdraw finished manufactured goods from an org's warehouse into physical 3D inventory/crates.
    pub fn collect_warehouse_crate(&mut self, org_id: u64, item_id: &str, max_qty: u32) -> u32 {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return 0;
        };
        let Some(avail) = org.warehouse.get_mut(item_id) else {
            return 0;
        };
        let take = (*avail).min(max_qty);
        *avail -= take;
        if *avail == 0 {
            org.warehouse.remove(item_id);
        }
        take
    }

    /// Rev 7: Promote a member's rank inside an organization (with raised daily salary).
    pub fn promote_member(&mut self, org_id: u64, actor_id: u64, new_rank: OrgRank, new_salary: i64) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if !org.members.contains(&actor_id) {
            return false;
        }
        org.roster.insert(
            actor_id,
            MemberRole {
                rank: new_rank,
                daily_salary: new_salary.max(0),
            },
        );
        true
    }

    /// Rev 7: Compute an organization's real net worth (treasury + controlled parcel market values).
    pub fn org_net_worth(&self, org_id: u64, properties: &PropertyLedger) -> i64 {
        let Some(org) = self.orgs.get(&org_id) else {
            return 0;
        };
        let land: i64 = org
            .controlled_deeds
            .iter()
            .filter_map(|id| properties.deeds.get(id))
            .map(|d| d.market_value)
            .sum();
        org.treasury + land
    }

    /// Rev 7: Return live ranked Organization leaderboard `(org_id, name, perceived_label, net_worth)`.
    pub fn leaderboard(&self, properties: &PropertyLedger) -> Vec<(u64, String, &'static str, i64)> {
        let mut rows: Vec<_> = self
            .orgs
            .values()
            .map(|o| (o.id, o.name.clone(), o.perceived_label(), self.org_net_worth(o.id, properties)))
            .collect();
        rows.sort_by(|a, b| b.3.cmp(&a.3));
        rows
    }

    /// Rev 8: Issue a corporate expansion bond adding capital to org treasury (slight legitimacy test).
    pub fn issue_corporate_bond(&mut self, org_id: u64, amount: i64) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if org.public_legitimacy < -0.25 || amount <= 0 {
            return false;
        }
        org.treasury += amount;
        true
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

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

/// Saved alongside attendance. These are receipts, never spendable stock.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FactoryHistory {
    pub(crate) output: BTreeMap<u64, BTreeMap<String, FactoryOutput>>,
    last_work: BTreeMap<u64, String>,
    last_supplier: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FactoryOutput {
    pub completed: u64,
    pub sold: u64,
    pub engineer: Option<u64>,
}

impl FactoryHistory {
    pub fn is_empty(&self) -> bool {
        self.output.is_empty() && self.last_work.is_empty() && self.last_supplier.is_empty()
    }

    fn worked(&mut self, company: u64, item: &str, units: u32, engineer: Option<u64>) {
        item.clone_into(self.last_work.entry(company).or_default());
        let row = self
            .output
            .entry(company)
            .or_default()
            .entry(item.to_owned())
            .or_default();
        row.completed = row.completed.saturating_add(u64::from(units));
        if engineer.is_some() {
            row.engineer = engineer;
        }
    }

    pub(crate) fn sold(&mut self, company: u64, item: &str, units: u32) {
        self.last_supplier.insert(item.to_owned(), company);
        let row = self
            .output
            .entry(company)
            .or_default()
            .entry(item.to_owned())
            .or_default();
        row.sold = row.sold.saturating_add(u64::from(units));
    }

    pub fn last_work(&self, company: u64) -> Option<(&str, &FactoryOutput)> {
        let item = self.last_work.get(&company)?;
        Some((item, self.output.get(&company)?.get(item)?))
    }

    pub fn supplier(&self, item: &str) -> Option<(u64, &FactoryOutput)> {
        let company = *self.last_supplier.get(item)?;
        Some((company, self.output.get(&company)?.get(item)?))
    }
}

/// Closed attendance for one day. Ordering borrows capacity, then the
/// production pass consumes the same shifts. Unused time expires here.
pub(crate) struct FactoryDay<'a> {
    shifts: BTreeMap<u64, FactoryShift>,
    pub history: &'a mut FactoryHistory,
}

impl<'a> FactoryDay<'a> {
    pub fn close(
        orgs: &OrganizationLedger,
        assigned: &BTreeMap<u64, u64>,
        history: &'a mut FactoryHistory,
    ) -> Self {
        Self {
            shifts: Self::staff(orgs, assigned),
            history,
        }
    }

    pub(crate) fn staff(
        orgs: &OrganizationLedger,
        assigned: &BTreeMap<u64, u64>,
    ) -> BTreeMap<u64, FactoryShift> {
        let mut shifts = BTreeMap::<u64, FactoryShift>::new();
        for (&worker, &company) in assigned {
            if orgs
                .orgs
                .get(&company)
                .and_then(|org| org.role(company, worker))
                .is_some_and(|role| role.rank == OrgRank::Engineer)
            {
                shifts.entry(company).or_default().engineers.push(worker);
            }
        }
        shifts
    }

    pub fn spare(day: Option<&Self>, org: &Organization) -> u32 {
        let base = FactoryShift::default();
        day.and_then(|d| d.shifts.get(&org.id))
            .unwrap_or(&base)
            .spare(&org.production)
    }
}

/// One powered machine day and one additional day per paid engineer.
/// Consumed in queue order. No credit carries across an outage.
#[derive(Default)]
pub(crate) struct FactoryShift {
    pub(crate) engineers: smallvec::SmallVec<[u64; 4]>,
}

impl FactoryShift {
    pub(crate) fn capacity(&self) -> u32 {
        1u32.saturating_add(self.engineers.len() as u32)
    }

    fn spare(&self, orders: &[ProductionOrder]) -> u32 {
        orders.iter().fold(self.capacity(), |left, order| {
            left.saturating_sub(order.total_days.saturating_sub(order.progress_days))
        })
    }

    fn run(self, org: &mut Organization, mut history: Option<&mut FactoryHistory>) {
        let mut remaining = self.capacity();
        let mut workers = std::iter::once(None).chain(self.engineers.into_iter().map(Some));
        let id = org.id;
        let warehouse = &mut org.warehouse;
        org.production.retain_mut(|order| {
            let work = remaining.min(order.total_days.saturating_sub(order.progress_days));
            remaining -= work;
            order.progress_days += work;
            let engineer = workers.by_ref().take(work as usize).last().flatten();
            let mut completed = 0;
            if order.progress_days >= order.total_days {
                let held = warehouse.entry(order.item_id.clone()).or_default();
                if let Some(next) = held.checked_add(order.qty) {
                    *held = next;
                    completed = order.qty;
                }
            }
            if (work > 0 || completed > 0)
                && let Some(log) = history.as_deref_mut()
            {
                log.worked(id, &order.item_id, completed, engineer);
            }
            completed == 0
        });
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecialistOffer {
    pub rank: OrgRank,
    pub salary: i64,
    pub signing: i64,
    pub company_pays: bool,
}

impl Organization {
    pub fn queued_work_days(&self) -> u32 {
        self.production.iter().fold(0u32, |days, order| {
            days.saturating_add(order.total_days.saturating_sub(order.progress_days))
        })
    }

    /// A first engineer can be financed by sales or by a funded backlog.
    /// The roster itself never contributes a shift without paid attendance.
    pub fn specialist_offer(&self, autonomous: bool) -> Option<SpecialistOffer> {
        let salary = 140;
        let signing = 1_500;
        let backlog = self.queued_work_days();
        let expansion = self.kind == OrgKind::Company
            && (self.daily_revenue > 0 || backlog > 1)
            && !self.members.iter().any(|&id| {
                self.role(self.id, id)
                    .is_some_and(|r| r.rank == OrgRank::Engineer)
            });
        if expansion && self.treasury >= signing + salary {
            return Some(SpecialistOffer {
                rank: OrgRank::Engineer,
                salary,
                signing,
                company_pays: true,
            });
        }
        if autonomous && (expansion || self.treasury < 3_000) {
            return None;
        }
        let ranks = [
            OrgRank::Engineer,
            OrgRank::Enforcer,
            OrgRank::Diplomat,
            OrgRank::Smuggler,
        ];
        Some(SpecialistOffer {
            rank: if expansion {
                OrgRank::Engineer
            } else {
                ranks[self.members.len() % ranks.len()]
            },
            salary: if autonomous { 130 } else { salary },
            signing: if autonomous { 0 } else { signing },
            company_pays: false,
        })
    }

    /// A saved rank alone cannot authorize a payment or access to an employer.
    /// The organization key, membership and founder record must agree.
    pub fn role(&self, id: u64, actor: u64) -> Option<&MemberRole> {
        let role = self.roster.get(&actor)?;
        (self.id == id
            && self.members.contains(&actor)
            && (role.rank == OrgRank::Founder) == (actor == self.founder_id))
            .then_some(role)
    }

    /// Recheck use rights between daily reconciliations, with headquarters first.
    pub fn operating_sites<'a>(
        &'a self,
        properties: &'a PropertyLedger,
    ) -> impl Iterator<Item = &'a crate::property::PropertyDeed> + 'a {
        self.hq_deed_id
            .iter()
            .filter(move |id| self.controlled_deeds.contains(id))
            .chain(
                self.controlled_deeds
                    .iter()
                    .filter(move |id| Some(**id) != self.hq_deed_id),
            )
            .filter_map(move |id| {
                let deed = properties.deeds.get(id)?;
                (deed.id == *id && OrganizationLedger::entitled(self, deed)).then_some(deed)
            })
    }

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
        OrgKind::Company => [
            "Apex", "Civic", "Beacon", "Vanguard", "Summit", "Metro", "Crest", "Anchor",
        ],
        OrgKind::Gang => [
            "Iron", "Red", "Night", "Viper", "Gravel", "Cinder", "Hollow", "Razor",
        ],
        OrgKind::Civic => [
            "Public", "Suburb", "Town", "District", "Metro", "Valley", "Union", "Central",
        ],
    };
    let suffixes = match kind {
        OrgKind::Company => [
            "Holdings",
            "Logistics",
            "Industries",
            "Trading",
            "Works",
            "Ventures",
            "Supply",
            "Corp",
        ],
        OrgKind::Gang => [
            "Crew",
            "Syndicate",
            "Pack",
            "Cartel",
            "Kings",
            "Locals",
            "Outfit",
            "Claw",
        ],
        OrgKind::Civic => [
            "Board",
            "Authority",
            "Watch",
            "Council",
            "Trust",
            "Office",
            "Bureau",
            "Reserve",
        ],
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
        let (name, mut ticker) =
            generate_org_identity(seed ^ id.wrapping_mul(0x517C_C1B7), kind, district);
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
        roster.insert(
            founder_id,
            MemberRole {
                rank: OrgRank::Founder,
                daily_salary: 0,
            },
        );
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

    pub fn available_recruit(
        &self,
        accounts: &crate::npc_finances::NpcFinanceLedger,
        actor: u64,
    ) -> bool {
        accounts.available_resident(actor) && !self.has_membership(actor)
    }

    pub(crate) fn hire(
        &mut self,
        accounts: &mut crate::npc_finances::NpcFinanceLedger,
        properties: &PropertyLedger,
        id: u64,
        recruiter: u64,
        candidate: u64,
        offer: SpecialistOffer,
    ) -> bool {
        let SpecialistOffer {
            rank,
            salary,
            signing,
            company_pays,
        } = offer;
        if recruiter == candidate
            || salary < 0
            || signing < 0
            || rank == OrgRank::Founder
            || !self.available_recruit(accounts, candidate)
            || accounts.worker(recruiter).is_none()
            || !self
                .orgs
                .get(&id)
                .filter(|o| o.id == id && o.operating_sites(properties).next().is_some())
                .and_then(|o| o.role(id, recruiter))
                .is_some_and(|r| r.rank.permissions().can_hire)
        {
            return false;
        }
        if company_pays {
            let Some(org) = self.orgs.get_mut(&id) else {
                return false;
            };
            if org.founder_id != recruiter
                || org.specialist_offer(false) != Some(offer)
                || !accounts.pay_from(&mut org.treasury, candidate, signing)
            {
                return false;
            }
        } else if signing > 0 && !accounts.transfer(recruiter, candidate, signing) {
            return false;
        }
        self.recruit_with_role(id, candidate, rank, salary)
    }

    fn recruit_with_role(
        &mut self,
        org_id: u64,
        actor_id: u64,
        rank: OrgRank,
        daily_salary: i64,
    ) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if !org.members.contains(&actor_id) {
            org.members.push(actor_id);
        }
        org.roster.insert(
            actor_id,
            MemberRole {
                rank,
                daily_salary: daily_salary.max(0),
            },
        );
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
        self.relations
            .get(&key)
            .copied()
            .unwrap_or(DiplomaticStance::Neutral)
    }

    /// Queue a blueprint mass-production order at an org's HQ, deducting raw
    /// material cost from `org.treasury`.
    pub(crate) fn queue_production(
        &mut self,
        org_id: u64,
        item_id: &str,
        qty: u32,
        unit_cost: i64,
        days: u32,
    ) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        let Some(total_cost) = unit_cost.checked_mul(i64::from(qty)) else {
            return false;
        };
        if item_id.is_empty() || total_cost <= 0 || org.treasury < total_cost {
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

    /// A lease grants use, not ownership. A founder cannot pledge a tenant's home.
    fn entitled(org: &Organization, deed: &crate::property::PropertyDeed) -> bool {
        if deed.for_sale {
            return false;
        }
        let user = deed.tenant.as_deref().unwrap_or(&deed.owner);
        let matches_id = |prefix: &str, id: u64| {
            user.strip_prefix(prefix).is_some_and(|digits| {
                !digits.starts_with('+')
                    && (digits == "0" || !digits.starts_with('0'))
                    && digits.parse::<u64>() == Ok(id)
            })
        };
        matches_id("org_", org.id)
            || if org.founder_id == 1 {
                user == "player"
            } else {
                matches_id("resident_", org.founder_id)
            }
    }

    pub fn reconcile_deeds(&mut self, properties: &PropertyLedger) {
        let mut claimed = std::collections::BTreeSet::new();
        for (&key, org) in &mut self.orgs {
            if key != org.id {
                continue;
            }
            let mut deeds = std::mem::take(&mut org.controlled_deeds);
            deeds.retain(|id| {
                properties
                    .deeds
                    .get(id)
                    .is_some_and(|d| d.id == *id && Self::entitled(org, d))
                    && claimed.insert(*id)
            });
            if !org.hq_deed_id.is_some_and(|id| deeds.contains(&id)) {
                org.hq_deed_id = deeds.first().copied();
            }
            org.controlled_deeds = deeds;
        }
    }

    pub fn claim_deed(
        &mut self,
        properties: &PropertyLedger,
        org_id: u64,
        actor: u64,
        deed_id: u64,
    ) -> bool {
        let Some(deed) = properties.deeds.get(&deed_id) else {
            return false;
        };
        if self
            .orgs
            .values()
            .any(|o| o.controlled_deeds.contains(&deed_id))
        {
            return false;
        }
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if deed.id != deed_id
            || actor != org.founder_id
            || org.role(org_id, actor).is_none()
            || !Self::entitled(org, deed)
        {
            return false;
        }
        org.controlled_deeds.push(deed_id);
        org.hq_deed_id.get_or_insert(deed_id);
        true
    }

    /// Only an outright company title can change hands in a territorial dispute.
    /// The founder's home and any third-party lease remain personal property.
    pub fn transfer_site(
        &mut self,
        properties: &mut PropertyLedger,
        id: u64,
        from: u64,
        to: u64,
    ) -> bool {
        if from == to
            || self.relation(from, to) != DiplomaticStance::War
            || !self
                .orgs
                .get(&to)
                .is_some_and(|o| o.role(to, o.founder_id).is_some())
            || !self
                .orgs
                .get(&from)
                .is_some_and(|o| o.id == from && o.controlled_deeds.contains(&id))
            || self
                .orgs
                .iter()
                .any(|(&key, o)| key != from && o.controlled_deeds.contains(&id))
        {
            return false;
        }
        let Some(deed) = properties.deeds.get_mut(&id) else {
            return false;
        };
        if deed.id != id
            || deed.owner != format!("org_{from}")
            || deed.tenant.is_some()
            || deed.for_sale
            || deed.mortgage_remaining > 0
        {
            return false;
        }
        deed.owner = format!("org_{to}");
        self.reconcile_deeds(properties);
        self.claim_deed(properties, to, self.orgs[&to].founder_id, id)
    }

    pub fn start_business(
        &mut self,
        finances: &mut crate::npc_finances::NpcFinanceLedger,
        properties: &PropertyLedger,
        prices: &mut BTreeMap<String, f32>,
        charter: BusinessCharter<'_>,
    ) -> Option<u64> {
        let BusinessCharter {
            seed,
            kind,
            actor,
            capital,
            district,
        } = charter;
        if capital <= 0
            || finances.worker(actor).is_none()
            || self.has_membership(actor)
            || self
                .next_id
                .checked_add(1)
                .is_none_or(|id| self.orgs.contains_key(&id))
            || !finances.try_debit(actor, capital)
        {
            return None;
        }
        let id = self.found(seed, kind, district, actor, None, capital, prices);
        self.assign_site(properties, id);
        Some(id)
    }

    fn assign_site(&mut self, properties: &PropertyLedger, id: u64) {
        let Some(org) = self.orgs.get(&id) else {
            return;
        };
        let actor = org.founder_id;
        let site = properties
            .deeds
            .values()
            .find(|d| {
                Self::entitled(org, d)
                    && !self
                        .orgs
                        .values()
                        .any(|o| o.controlled_deeds.contains(&d.id))
            })
            .map(|d| d.id);
        if let Some(deed) = site {
            self.claim_deed(properties, id, actor, deed);
        }
    }

    /// Standalone payroll has no buyer. Only settled sales can fund dividends.
    pub fn step_pulse(
        &mut self,
        properties: &PropertyLedger,
        market_prices: &mut BTreeMap<String, f32>,
        seed: u64,
    ) -> BTreeMap<u64, i64> {
        self.reconcile_deeds(properties);
        self.step_pulse_with(
            (&BTreeMap::new(), market_prices, seed),
            |_| true,
            |_, _| true,
            None,
            |funds, _, amount, _| {
                *funds -= amount;
                true
            },
        )
    }

    /// Only a committed transfer appears in the daily report. A missing
    /// payee or full account leaves the money with the original employer.
    pub(crate) fn step_pulse_with(
        &mut self,
        market: (&BTreeMap<u64, i64>, &mut BTreeMap<String, f32>, u64),
        production_powered: impl Fn(u64) -> bool,
        assigned: impl Fn(u64, u64) -> bool,
        mut paid_on_site: Option<FactoryDay<'_>>,
        mut transfer: impl FnMut(&mut i64, u64, i64, bool) -> bool,
    ) -> BTreeMap<u64, i64> {
        let (receipts, market_prices, seed) = market;
        let relations_snapshot = self.relations.clone();
        let mut payouts: BTreeMap<u64, i64> = BTreeMap::new();
        let mut pay = |funds: &mut i64, actor: u64, amount: i64, salary: bool| {
            if amount <= 0 || *funds < amount {
                return false;
            }
            let Some(total) = payouts
                .get(&actor)
                .copied()
                .unwrap_or(0)
                .checked_add(amount)
            else {
                return false;
            };
            if !transfer(funds, actor, amount, salary) {
                return false;
            }
            payouts.insert(actor, total);
            true
        };
        for (&key, org) in &mut self.orgs {
            if key != org.id {
                continue;
            }
            // Stock and both tills already moved together in the warehouse sale.
            let rev = receipts.get(&org.id).copied().unwrap_or(0);
            org.daily_revenue = rev;
            // Diplomatic modifiers: TradePacts boost commerce, Wars drain operating margins.
            let mut diplo_mult = 1.0_f32;
            for (&(a, b), &stance) in &relations_snapshot {
                if a == org.id || b == org.id {
                    match stance {
                        DiplomaticStance::TradePact | DiplomaticStance::Alliance => {
                            diplo_mult += 0.08
                        }
                        DiplomaticStance::Embargo => diplo_mult -= 0.08,
                        DiplomaticStance::War => diplo_mult -= 0.18,
                        DiplomaticStance::Neutral => {}
                    }
                }
            }
            let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ org.id.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let mult = (0.85 + (((h >> 16) % 31) as f32 * 0.01)) * diplo_mult.clamp(0.5, 1.5);

            // Topside already settled attendance at the workplace. Standalone
            // towns must complete payroll here before a shift can contribute.
            let mut shift = FactoryShift::default();
            if let Some(day) = &mut paid_on_site {
                shift = day.shifts.remove(&key).unwrap_or_default();
            } else {
                for (&mid, role) in &org.roster {
                    if !assigned(org.id, mid) || org.role(key, mid).is_none() {
                        continue;
                    }
                    if pay(&mut org.treasury, mid, role.daily_salary, true)
                        && role.rank == OrgRank::Engineer
                    {
                        shift.engineers.push(mid);
                    }
                }
            }
            // Protect one repeat shift from discretionary distributions.
            // This is a payout ceiling, never a debit or a promise of attendance.
            let payroll = shift
                .engineers
                .iter()
                .filter_map(|&worker| org.role(key, worker))
                .fold(0i64, |sum, role| {
                    sum.saturating_add(role.daily_salary.max(0))
                });
            if !org.production.is_empty() && production_powered(key) {
                shift.run(org, paid_on_site.as_mut().map(|day| &mut *day.history));
            }

            let dividend = (rev / 2).min(org.treasury.saturating_sub(payroll).max(0));
            if org.role(key, org.founder_id).is_some() {
                pay(&mut org.treasury, org.founder_id, dividend, false);
            }

            if let Some(ref ticker) = org.ticker {
                let entry = market_prices.entry(ticker.clone()).or_insert(80.0);
                let delta =
                    ((mult - 1.0) * 0.25) + if org.treasury > 10_000 { 0.01 } else { -0.005 };
                *entry = (*entry * (1.0 + delta)).clamp(10.0, 5_000.0);
            }
        }
        payouts
    }

    /// Advance active production orders on an intra-day powered shift cycle,
    /// reusing `FactoryShift::run` without running daily payroll or dividends.
    pub(crate) fn step_intraday_factories(
        &mut self,
        assigned: &BTreeMap<u64, u64>,
        operating: &std::collections::BTreeSet<u64>,
        history: &mut FactoryHistory,
    ) -> u32 {
        let mut shifts = FactoryDay::staff(self, assigned);
        let mut completed = 0u32;
        for (&key, org) in &mut self.orgs {
            if key != org.id || org.production.is_empty() || !operating.contains(&key) {
                continue;
            }
            let before: u32 = org.warehouse.values().copied().fold(0, u32::saturating_add);
            let shift = shifts.remove(&key).unwrap_or_default();
            shift.run(org, Some(history));
            let after: u32 = org.warehouse.values().copied().fold(0, u32::saturating_add);
            completed = completed.saturating_add(after.saturating_sub(before));
        }
        completed
    }

    /// Find all organizations founded by `actor_id` of a given `OrgKind`.
    pub fn by_founder(&self, founder_id: u64, kind: OrgKind) -> Vec<&Organization> {
        self.orgs
            .values()
            .filter(|o| o.founder_id == founder_id && o.kind == kind)
            .collect()
    }

    /// Incomplete membership blocks a second hiring or civic wage, but
    /// cannot grant authority in the organization.
    pub fn has_membership(&self, actor: u64) -> bool {
        self.orgs
            .values()
            .any(|o| o.members.contains(&actor) || o.roster.contains_key(&actor))
    }

    pub fn member_org(&self, actor: u64) -> Option<&Organization> {
        self.orgs
            .iter()
            .find_map(|(&id, org)| org.role(id, actor).map(|_| org))
    }

    /// Check if `actor_id` belongs to any Gang and return that gang's controlled deeds.
    pub fn member_gang(&self, actor_id: u64) -> Option<&Organization> {
        self.orgs.iter().find_map(|(&id, org)| {
            (org.kind == OrgKind::Gang || org.public_legitimacy < 0.0)
                .then(|| org.role(id, actor_id).map(|_| org))
                .flatten()
        })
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
        let reach = self
            .orgs
            .get(&publisher_org_id)
            .map_or(0.0, |o| o.media_reach.max(0.15));
        let pub_name = self
            .orgs
            .get(&publisher_org_id)
            .map(|o| o.name.clone())
            .unwrap_or_default();
        let Some(target) = self.orgs.get_mut(&target_org_id) else {
            return false;
        };
        let shift = (delta_legitimacy * (0.5 + reach)).clamp(-0.5, 0.5);
        target.public_legitimacy = (target.public_legitimacy + shift).clamp(-1.0, 1.0);
        if let Some(ref ticker) = target.ticker
            && let Some(price) = market_prices.get_mut(ticker)
        {
            *price = (*price * (1.0 + shift * 0.35)).clamp(10.0, 5_000.0);
        }
        news.publish(
            tick,
            "MEDIA",
            headline.to_string(),
            format!(
                "Broadcast by {pub_name}: {} now perceived as {}.",
                target.name,
                target.perceived_label()
            ),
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
        if !new_rate.is_finite()
            || !org
                .role(org_id, actor_id)
                .is_some_and(|r| r.rank.permissions().can_set_tax)
        {
            return false;
        }
        org.tax_rate = new_rate.clamp(0.0, 0.25);
        true
    }

    /// LOTJ Real 1: Execute a hostile corporate takeover of a publicly traded org
    /// once `buyer_shares` represents >= 51% of `total_shares` (default float = 100).
    pub fn hostile_takeover(
        &mut self,
        finances: &crate::npc_finances::NpcFinanceLedger,
        bid: TakeoverBid,
        news: &mut crate::broadcast::ProceduralNewsFeed,
    ) -> bool {
        let TakeoverBid {
            buyer_actor_id,
            target_org_id,
            buyer_shares,
            total_shares,
            tick,
        } = bid;
        if finances.worker(buyer_actor_id).is_none()
            || self
                .orgs
                .values()
                .any(|o| o.id != target_org_id && o.members.contains(&buyer_actor_id))
        {
            return false;
        }
        let Some(org) = self.orgs.get_mut(&target_org_id) else {
            return false;
        };
        if org.id != target_org_id || org.ticker.is_none() || org.founder_id == buyer_actor_id {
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
        org.roster.insert(
            buyer_actor_id,
            MemberRole {
                rank: OrgRank::Founder,
                daily_salary: 0,
            },
        );
        if finances.account(old_founder).is_some() && org.members.contains(&old_founder) {
            org.roster.insert(
                old_founder,
                MemberRole {
                    rank: OrgRank::Member,
                    daily_salary: 100,
                },
            );
        } else {
            org.members.retain(|&id| id != old_founder);
            org.roster.remove(&old_founder);
        }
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
    pub fn step_autonomous_orgs(&mut self, world: AutonomousOrgWorld<'_>, seed: u64, tick: u64) {
        let AutonomousOrgWorld {
            sanctions,
            finances,
            properties,
            banks,
            market_prices,
            news,
        } = world;
        // 1. Autonomous founding by wealthy unaligned NPCs (up to 6 active town orgs).
        if self.orgs.len() < 6 {
            let candidate = finances
                .accounts
                .values()
                .find(|a| {
                    finances.available_resident(a.actor_id)
                        && a.cash >= 6_000
                        && !self.has_membership(a.actor_id)
                })
                .map(|a| a.actor_id);
            if let Some(founder_id) = candidate {
                let district = "Town";
                let kind = match (seed ^ founder_id) % 3 {
                    0 => OrgKind::Company,
                    1 => OrgKind::Gang,
                    _ => OrgKind::Civic,
                };
                if let Some(oid) = self.start_business(
                    finances,
                    properties,
                    market_prices,
                    BusinessCharter {
                        seed: seed ^ founder_id,
                        kind,
                        actor: founder_id,
                        capital: 5_000,
                        district,
                    },
                ) && let Some(org) = self.orgs.get(&oid)
                {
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
            let (is_npc_org, member_count) = match self.orgs.get(&oid) {
                Some(o) => (
                    o.role(oid, o.founder_id).is_some()
                        && finances.available_resident(o.founder_id),
                    o.members.len(),
                ),
                None => continue,
            };
            if !is_npc_org {
                continue;
            }
            // Hire an unaligned NPC specialist if treasury allows.
            if member_count < 6
                && !sanctions.has_frozen_assets(&self.orgs[&oid].name)
                && let Some(offer) = self.orgs[&oid].specialist_offer(true)
            {
                let recruit = finances
                    .accounts
                    .keys()
                    .copied()
                    .find(|&aid| self.available_recruit(finances, aid));
                if let Some(aid) = recruit {
                    let founder = self.orgs[&oid].founder_id;
                    self.hire(finances, properties, oid, founder, aid, offer);
                }
            }
            // Endgame LOTJ 1: Autonomous parcel expansion when rival org treasury is healthy!
            let treasury = self.orgs[&oid].treasury;
            if treasury >= 8_000 {
                self.assign_site(properties, oid);
                let offer = properties
                    .deeds
                    .values()
                    .filter(|d| d.available_listing(banks) && d.market_value <= treasury - 3_000)
                    .min_by_key(|d| d.market_value)
                    .map(|d| (d.id, d.market_value));
                if let Some((site, price)) = offer
                    && let Some(org) = self.orgs.get_mut(&oid)
                    && properties.settle_listing(
                        site,
                        &format!("org_{oid}"),
                        &mut org.treasury,
                        banks,
                        price,
                        0,
                    )
                {
                    let founder = org.founder_id;
                    self.claim_deed(properties, oid, founder, site);
                }
            }
            // Run a media smear OR trade pact against another org deterministically.
            if org_ids.len() >= 2 && (seed ^ oid ^ tick).is_multiple_of(5) {
                let target_id = org_ids[((seed ^ oid) as usize) % org_ids.len()];
                if target_id != oid {
                    let hostile = (seed ^ oid ^ target_id).is_multiple_of(2);
                    if hostile {
                        self.set_relation(oid, target_id, DiplomaticStance::War);
                        let target_name = self
                            .orgs
                            .get(&target_id)
                            .map(|o| o.name.clone())
                            .unwrap_or_default();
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

    /// Both a pickup and a paid sale settle the exact quantity quoted.
    /// A shortfall leaves the entire crate in the warehouse.
    pub(crate) fn withdraw_warehouse(
        &mut self,
        org_id: u64,
        goods: &BTreeMap<String, u32>,
    ) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if goods.is_empty()
            || goods.iter().any(|(item, &qty)| {
                qty == 0 || org.warehouse.get(item).is_none_or(|&stock| stock < qty)
            })
        {
            return false;
        }
        for (item, &qty) in goods {
            let stock = org
                .warehouse
                .get_mut(item)
                .expect("validated warehouse line");
            *stock -= qty;
            if *stock == 0 {
                org.warehouse.remove(item);
            }
        }
        true
    }

    /// Rev 7: Promote a member's rank inside an organization (with raised daily salary).
    pub fn promote_member(
        &mut self,
        org_id: u64,
        actor_id: u64,
        new_rank: OrgRank,
        new_salary: i64,
    ) -> bool {
        let Some(org) = self.orgs.get_mut(&org_id) else {
            return false;
        };
        if new_rank == OrgRank::Founder
            || actor_id == org.founder_id
            || org.role(org_id, actor_id).is_none()
        {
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
        let title = format!("org_{org_id}");
        properties
            .deeds
            .values()
            .filter(|d| d.owner == title)
            .fold(org.treasury, |value, d| {
                value.saturating_add(d.market_value.saturating_sub(d.mortgage_remaining))
            })
    }

    /// Rev 7: Return live ranked Organization leaderboard `(org_id, name, perceived_label, net_worth)`.
    pub fn leaderboard(
        &self,
        properties: &PropertyLedger,
    ) -> Vec<(u64, String, &'static str, i64)> {
        let mut rows: Vec<_> = self
            .orgs
            .values()
            .map(|o| {
                (
                    o.id,
                    o.name.clone(),
                    o.perceived_label(),
                    self.org_net_worth(o.id, properties),
                )
            })
            .collect();
        rows.sort_by_key(|a| std::cmp::Reverse(a.3));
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

/// Charter details for [`OrganizationLedger::start_business`].
#[derive(Clone, Copy, Debug)]
pub struct BusinessCharter<'a> {
    pub seed: u64,
    pub kind: OrgKind,
    pub actor: u64,
    pub capital: i64,
    pub district: &'a str,
}

/// Bid details for [`OrganizationLedger::hostile_takeover`].
#[derive(Clone, Copy, Debug)]
pub struct TakeoverBid {
    pub buyer_actor_id: u64,
    pub target_org_id: u64,
    pub buyer_shares: i64,
    pub total_shares: i64,
    pub tick: u64,
}

/// World ledgers borrowed by [`OrganizationLedger::step_autonomous_orgs`].
pub struct AutonomousOrgWorld<'a> {
    pub sanctions: &'a crate::treaty_sanctions::SanctionsBoard,
    pub finances: &'a mut crate::npc_finances::NpcFinanceLedger,
    pub properties: &'a mut PropertyLedger,
    pub banks: &'a mut crate::banking::BankingSystem,
    pub market_prices: &'a mut BTreeMap<String, f32>,
    pub news: &'a mut crate::broadcast::ProceduralNewsFeed,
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
            ParcelBounds {
                min_x: 0.0,
                min_z: 0.0,
                max_x: 15.0,
                max_z: 15.0,
            },
            2,
            false,
        );
        let co_id = ledger.found(
            42,
            OrgKind::Company,
            "downtown",
            1,
            Some(deed),
            8_000,
            &mut prices,
        );
        let co = &ledger.orgs[&co_id];
        let ticker = co
            .ticker
            .clone()
            .expect("public company gets generated ticker");
        assert!(prices.contains_key(&ticker));
        assert!(ledger.recruit_member(co_id, 17));
        assert!(!ledger.recruit_member(co_id, 17)); // no duplicate recruit
        let payouts = ledger.step_pulse(&props, &mut prices, 99);
        assert_eq!(payouts.get(&1).copied().unwrap_or(0), 0);

        let gang_id = ledger.found(
            77,
            OrgKind::Gang,
            "eastside",
            1,
            Some(deed),
            5_000,
            &mut prices,
        );
        assert!(ledger.recruit_member(gang_id, 23));
        assert_eq!(ledger.member_gang(23).map(|g| g.id), Some(gang_id));
    }
}

//! Real Estate, Leases, Mortgages & Evictions (`property.rs`).
//!
//! Pure engine-agnostic property ledger (Guild 2 / GTA 6 style): any actor or
//! faction can buy houses, storefronts, warehouses, or bunker annexes, lease
//! them to NPC tenants for daily rent, take mortgages, or face foreclosure.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Category of ownable real estate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropertyKind {
    House,
    Storefront,
    Warehouse,
    BunkerAnnex,
    SafeHouse,
}

/// Axis-aligned 2D world property lines for a deeded parcel (`min..max` metres).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ParcelBounds {
    pub min_x: f32,
    pub min_z: f32,
    pub max_x: f32,
    pub max_z: f32,
}

impl ParcelBounds {
    pub fn contains(self, x: f32, z: f32) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }

    pub fn area(self) -> f32 {
        (self.max_x - self.min_x).max(0.0) * (self.max_z - self.min_z).max(0.0)
    }
}

/// One ownable property deed with exact world property lines and recurring bills.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PropertyDeed {
    pub id: u64,
    pub name: String,
    pub district: String,
    pub kind: PropertyKind,
    pub owner: String,
    pub market_value: i64,
    pub mortgage_remaining: i64,
    pub daily_mortgage_due: i64,
    pub missed_payments: u32,
    pub tenant: Option<String>,
    pub daily_rent: i64,
    pub lender: Option<String>,
    #[serde(default)]
    pub bounds: ParcelBounds,
    #[serde(default)]
    pub tier: u32,
    #[serde(default)]
    pub daily_utility_bill: i64,
    #[serde(default)]
    pub daily_tv_bill: i64,
    #[serde(default)]
    pub for_sale: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropertyQuote {
    pub deed: u64,
    pub down: i64,
    pub financed: i64,
    pub rent: i64,
    pub utilities: i64,
}

impl PropertyQuote {
    pub fn new(deed: u64, value: i64, rent: i64, cash: i64) -> Self {
        Self::with_down_ratio(deed, value, rent, cash, 0.20)
    }

    pub fn with_down_ratio(deed: u64, value: i64, rent: i64, cash: i64, down_ratio: f32) -> Self {
        let price = value.max(250);
        let ratio = down_ratio.clamp(0.05, 0.50);
        let cap = ((price as f32) * ratio).round().max(1.0) as i64;
        let down = if cash >= price {
            price
        } else {
            cash.clamp(0, cap)
        };
        Self {
            deed,
            down,
            financed: price - down,
            rent: rent.max(15),
            utilities: 0,
        }
    }

    pub fn installment(self) -> i64 {
        installment(self.financed, 90)
    }

    pub fn utility_terms(self) -> String {
        utility_terms(self.utilities)
    }
}

fn utility_terms(amount: i64) -> String {
    if amount > 0 {
        format!(" | Utilities +${amount}/day")
    } else {
        String::new()
    }
}

fn installment(principal: i64, days: u32) -> i64 {
    if principal <= 0 {
        return 0;
    }
    1 + (principal - 1) / i64::from(days.max(1))
}

impl PropertyDeed {
    pub fn available_listing(&self, banks: &crate::banking::BankingSystem) -> bool {
        self.for_sale
            && self.tenant.is_none()
            && self.lender.is_none()
            && self.mortgage_remaining == 0
            && self.market_value > 0
            && banks.branches.contains_key(&self.owner)
    }

    pub(crate) fn resident_home(&self, actor: u64) -> bool {
        self.kind == PropertyKind::House && crate::economy::resident_id(&self.owner) == Some(actor)
    }

    pub fn quote(&self, cash: i64) -> PropertyQuote {
        self.quote_with_down_ratio(cash, 0.20)
    }

    pub fn quote_with_down_ratio(&self, cash: i64, down_ratio: f32) -> PropertyQuote {
        PropertyQuote {
            utilities: self.residential_utilities(),
            ..PropertyQuote::with_down_ratio(
                self.id,
                self.market_value,
                self.daily_rent,
                cash,
                down_ratio,
            )
        }
    }

    /// A listing quotes the cost of occupying it. Unoccupied listings
    /// never generate a bill. The tenant replaces the owner as payer.
    pub fn residential_utilities(&self) -> i64 {
        if self.kind == PropertyKind::House {
            self.utility_cost()
        } else {
            0
        }
    }

    fn utility_cost(&self) -> i64 {
        self.daily_utility_bill
            .max(0)
            .saturating_add(self.daily_tv_bill.max(0))
    }

    pub fn utility_payer(&self) -> Option<&str> {
        if self.for_sale || self.kind != PropertyKind::House {
            return None;
        }
        Some(self.tenant.as_deref().unwrap_or(&self.owner))
    }

    pub fn utility_terms_for(&self, payer: &str) -> String {
        if self.utility_payer() == Some(payer) {
            utility_terms(self.residential_utilities())
        } else {
            String::new()
        }
    }

    pub fn next_payment(&self) -> i64 {
        self.daily_mortgage_due.min(self.mortgage_remaining).max(0)
    }

    pub(crate) fn foreclose(&mut self, lender: String) {
        self.owner = lender;
        self.lender = None;
        self.mortgage_remaining = 0;
        self.daily_mortgage_due = 0;
        self.missed_payments = 0;
        self.tenant = None;
        self.for_sale = true;
    }
}

/// Complete real-estate ledger across all districts and factions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PropertyLedger {
    pub next_id: u64,
    pub deeds: BTreeMap<u64, PropertyDeed>,
}

impl PropertyLedger {
    pub fn list_property(
        &mut self,
        name: impl Into<String>,
        district: impl Into<String>,
        kind: PropertyKind,
        owner: impl Into<String>,
        market_value: i64,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.deeds.insert(
            id,
            PropertyDeed {
                id,
                name: name.into(),
                district: district.into(),
                kind,
                owner: owner.into(),
                market_value: market_value.max(50),
                mortgage_remaining: 0,
                daily_mortgage_due: 0,
                missed_payments: 0,
                tenant: None,
                daily_rent: 0,
                lender: None,
                bounds: ParcelBounds::default(),
                tier: 1,
                daily_utility_bill: 8,
                daily_tv_bill: 4,
                for_sale: true,
            },
        );
        id
    }

    /// Register a deeded world parcel with exact 2D property lines and tier-scaled bills.
    #[allow(clippy::too_many_arguments)]
    pub fn register_parcel(
        &mut self,
        name: impl Into<String>,
        district: impl Into<String>,
        kind: PropertyKind,
        owner: impl Into<String>,
        bounds: ParcelBounds,
        tier: u32,
        for_sale: bool,
    ) -> u64 {
        let t = tier.max(1);
        let value = (18_000.0 * (1.55f32).powi((t - 1).min(20) as i32)) as i64;
        let id = self.list_property(name, district, kind, owner, value);
        if let Some(d) = self.deeds.get_mut(&id) {
            d.bounds = bounds;
            d.tier = t;
            d.daily_utility_bill = (6 * t as i64).max(4);
            d.daily_tv_bill = (3 * t as i64).max(2);
            d.for_sale = for_sale;
        }
        id
    }

    /// Look up which deeded parcel owns world point `(x, z)` by exact property lines.
    pub fn parcel_at(&self, x: f32, z: f32) -> Option<&PropertyDeed> {
        self.deeds
            .values()
            .find(|d| d.bounds.area() > 0.0 && d.bounds.contains(x, z))
    }

    /// Direct deed sale transferring ownership cleanly and clearing `for_sale`.
    pub fn sell_deed(
        &mut self,
        deed_id: u64,
        buyer: impl Into<String>,
        price: i64,
    ) -> Option<(String, i64)> {
        let deed = self.deeds.get_mut(&deed_id)?;
        if !deed.for_sale || price < deed.market_value {
            return None;
        }
        let prev_owner = std::mem::replace(&mut deed.owner, buyer.into());
        deed.for_sale = false;
        deed.missed_payments = 0;
        Some((prev_owner, price))
    }

    /// Total daily living bills (mortgage/rent + power/water + TV) due on a parcel.
    pub fn daily_bills_due(&self, deed_id: u64) -> i64 {
        let Some(d) = self.deeds.get(&deed_id) else {
            return 0;
        };
        let housing = if d.tenant.is_some() {
            d.daily_rent
        } else {
            d.next_payment()
        };
        housing.saturating_add(d.utility_cost())
    }

    /// The bank selling its own parcel keeps the down payment and holds
    /// the remaining principal on the deed. No second personal loan.
    pub fn buy_listing(
        &mut self,
        id: u64,
        buyer: &str,
        account: &mut crate::npc_finances::NpcFinanceAccount,
        banks: &mut crate::banking::BankingSystem,
        down: i64,
        financed: i64,
    ) -> bool {
        if !account.represents(buyer) {
            return false;
        }
        if !self.settle_listing(id, buyer, &mut account.cash, banks, down, financed) {
            return false;
        }
        // A new residential purchase can establish a primary home. Never
        // substitute a second parcel for an existing registered address.
        if account.deed_id.is_none() && self.deeds[&id].kind == PropertyKind::House {
            account.deed_id = Some(id);
            account.status = crate::npc_finances::SocialStatus::Housed;
        }
        true
    }

    pub(crate) fn settle_listing(
        &mut self,
        id: u64,
        buyer: &str,
        funds: &mut i64,
        banks: &mut crate::banking::BankingSystem,
        down: i64,
        financed: i64,
    ) -> bool {
        let Some(deed) = self.deeds.get(&id) else {
            return false;
        };
        if deed.id != id
            || !deed.available_listing(banks)
            || buyer.is_empty()
            || buyer == deed.owner
            || down < 0
            || financed < 0
            || down.checked_add(financed) != Some(deed.market_value)
            || *funds < down
        {
            return false;
        }
        let seller = deed.owner.clone();
        let Some(bank) = banks.branches.get_mut(&seller) else {
            return false;
        };
        let Ok(deposit) = u32::try_from(down) else {
            return false;
        };
        let Some(vault) = bank.vault_cash.checked_add(deposit) else {
            return false;
        };
        if financed > 0 && bank.insolvent {
            return false;
        }
        if !self.buy_with_mortgage(id, buyer, seller, down, 90) {
            return false;
        }
        bank.vault_cash = vault;
        *funds -= down;
        true
    }

    pub fn buy_with_mortgage(
        &mut self,
        deed_id: u64,
        buyer: impl Into<String>,
        lender: impl Into<String>,
        down_payment: i64,
        days: u32,
    ) -> bool {
        let Some(deed) = self.deeds.get_mut(&deed_id) else {
            return false;
        };
        let principal = (deed.market_value - down_payment.max(0)).max(0);
        deed.owner = buyer.into();
        deed.lender = if principal > 0 {
            Some(lender.into())
        } else {
            None
        };
        deed.mortgage_remaining = principal;
        deed.daily_mortgage_due = installment(principal, days);
        deed.missed_payments = 0;
        deed.for_sale = false;
        true
    }

    pub fn lease_to_tenant(
        &mut self,
        deed_id: u64,
        tenant: impl Into<String>,
        daily_rent: i64,
    ) -> bool {
        let Some(deed) = self.deeds.get_mut(&deed_id) else {
            return false;
        };
        deed.for_sale = false;
        deed.tenant = Some(tenant.into());
        deed.daily_rent = daily_rent.max(1);
        true
    }

    pub fn evict_tenant(&mut self, deed_id: u64) -> Option<String> {
        let deed = self.deeds.get_mut(&deed_id)?;
        deed.daily_rent = 0;
        deed.tenant.take()
    }

    /// Standalone faction simulations use the same deed rules without personal accounts.
    pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> (u32, Vec<u64>) {
        self.settle_day(
            &mut crate::economy::Accounts {
                credits,
                banks: &mut Default::default(),
                ledger: &mut Default::default(),
                household: None,
                tills: &mut BTreeMap::new(),
            },
            &mut Vec::new(),
        )
    }

    pub(crate) fn settle_day(
        &mut self,
        funds: &mut crate::economy::Accounts<'_>,
        notices: &mut Vec<String>,
    ) -> (u32, Vec<u64>) {
        self.settle_day_with_multiplier(funds, notices, 1.0)
    }

    pub(crate) fn settle_day_with_multiplier(
        &mut self,
        funds: &mut crate::economy::Accounts<'_>,
        notices: &mut Vec<String>,
        rent_mult: f32,
    ) -> (u32, Vec<u64>) {
        let mut total_rent = 0u32;
        let mut foreclosed = Vec::new();
        let mult = if rent_mult.is_finite() {
            rent_mult.max(1.0)
        } else {
            1.0
        };
        for (&key, deed) in &mut self.deeds {
            if key != deed.id {
                continue;
            }
            if let Some(tenant) = &deed.tenant {
                let due_rent = ((deed.daily_rent as f32) * mult).round() as i64;
                let rent = funds.settle(tenant, &deed.owner, due_rent);
                if rent.is_ok() {
                    total_rent =
                        total_rent.saturating_add(u32::try_from(due_rent).unwrap_or(u32::MAX));
                    if deed.mortgage_remaining == 0 {
                        deed.missed_payments = 0;
                    }
                } else if rent == Err(crate::economy::PaymentFailure::InsufficientFunds)
                    && funds.banks.branches.contains_key(&deed.owner)
                    && deed.mortgage_remaining == 0
                {
                    deed.missed_payments = deed.missed_payments.saturating_add(1);
                    let ended = deed.missed_payments >= 3;
                    if funds
                        .household
                        .is_some_and(|(name, _)| name == tenant.as_str())
                    {
                        notices.push(if ended {
                            format!(
                                "{}: lease ended after three missed rent payments.",
                                deed.name
                            )
                        } else {
                            format!(
                                "{}: missed rent ({} of 3). Next rent ${}.",
                                deed.name, deed.missed_payments, deed.daily_rent
                            )
                        });
                    }
                    if ended {
                        deed.tenant = None;
                        deed.missed_payments = 0;
                        deed.for_sale = true;
                    }
                }
            }
            if deed.mortgage_remaining <= 0 {
                continue;
            }
            let Some(lender) = deed.lender.as_deref() else {
                continue;
            };
            // Standalone economies settle in credits. A live town finances
            // deeds through a branch, never an invented fallback balance.
            if funds.household.is_some() && !funds.banks.branches.contains_key(lender) {
                continue;
            }
            let due = deed.next_payment();
            let payment = funds.settle(&deed.owner, lender, due);
            if payment.is_ok() {
                deed.mortgage_remaining -= due;
                deed.missed_payments = 0;
                if deed.mortgage_remaining == 0 {
                    deed.daily_mortgage_due = 0;
                    deed.lender = None;
                }
            } else if payment == Err(crate::economy::PaymentFailure::InsufficientFunds) {
                deed.missed_payments = deed.missed_payments.saturating_add(1);
                if funds
                    .household
                    .is_some_and(|(name, _)| name == deed.owner.as_str())
                {
                    notices.push(if deed.missed_payments >= 3 {
                        format!("{}: foreclosed after three missed payments.", deed.name)
                    } else {
                        format!(
                            "{}: missed mortgage ({} of 3). Next payment ${due}.",
                            deed.name, deed.missed_payments
                        )
                    });
                }
                if deed.missed_payments >= 3 {
                    if let Some(id) = funds.actor(&deed.owner)
                        && let Some(account) = funds.ledger.accounts.get_mut(&id)
                        && account.deed_id == Some(deed.id)
                    {
                        account.deed_id = None;
                        account.status = crate::npc_finances::SocialStatus::Homeless;
                    }
                    deed.foreclose(lender.to_owned());
                    foreclosed.push(deed.id);
                }
            }
        }
        (total_rent, foreclosed)
    }

    /// Apply a live building-component value delta (from placing or upgrading a modular piece)
    /// to the parcel deed covering `(world_x, world_z)`, recalculating market value, daily rent,
    /// and recurring property tax/utilities in place (`Real-Estate 1`).
    pub fn apply_component_delta(
        &mut self,
        world_x: f32,
        world_z: f32,
        delta_value: i64,
    ) -> Option<(String, i64, i64)> {
        let deed = self
            .deeds
            .values_mut()
            .find(|d| d.bounds.contains(world_x, world_z))?;
        deed.market_value = (deed.market_value + delta_value).max(250);
        deed.daily_rent = ((deed.market_value as f32) * 0.018).round().max(12.0) as i64;
        let tax_delta = ((delta_value as f32) * 0.003).round() as i64;
        deed.daily_utility_bill = (deed.daily_utility_bill + tax_delta).max(8);
        Some((deed.name.clone(), deed.market_value, deed.daily_rent))
    }
}

/// Component-driven real-estate appraisal derived from actual modular building pieces,
/// structural material grade, installed appliances/fixtures, and parcel land area (`Real-Estate 1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentAppraisal {
    pub piece_count: u32,
    pub fixture_count: u32,
    pub structure_value: i64,
    pub fixture_value: i64,
    pub land_value: i64,
    pub market_value: i64,
    pub daily_rent: i64,
    pub daily_property_tax: i64,
    pub daily_utilities: i64,
    pub down_payment: i64,
    pub daily_mortgage_payment: i64,
}

/// Appraise a parcel from its actual modular building components and installed fixtures (`Real-Estate 1`).
/// Adding rooms, upgrading wall grade (Wood -> Stone -> Metal), or installing appliances directly
/// increases market value, daily rent, property tax, and utilities.
pub fn appraise_structure_components(
    pieces: &[crate::structure::ModularPieceSpec],
    fixtures: &[&str],
    district_tier: u32,
    land_area_m2: f32,
) -> ComponentAppraisal {
    use crate::building::{Grade, Kind};
    use crate::structure::ModularPieceKind as MK;

    let mut structure_value = 0i64;
    for p in pieces {
        let kind = match p.kind {
            MK::Foundation => Kind::Foundation,
            MK::Floor => Kind::Floor,
            MK::Wall => Kind::Wall,
            MK::Doorway => Kind::Doorway,
            MK::Window => Kind::Window,
            MK::Roof => Kind::Roof,
            MK::Stairs => Kind::Stairs,
        };
        let grade = Grade::from_tier(p.grade as u32);
        structure_value +=
            ((kind.base_appraisal_value() as f32) * grade.value_multiplier()).round() as i64;
    }

    let mut fixture_value = 0i64;
    for &fx in fixtures {
        let v = match fx {
            "safe" => 280,
            "fireplace" | "wood stove" | "furnace" => 220,
            "stove" | "fridge" | "freezer" | "pizza oven" => 160,
            "bathtub" | "washer" | "dryer" | "air conditioner" | "heater" => 140,
            "breaker box" | "garden bed" | "garage workbench" | "baking bench"
            | "craft_n_bench" => 110,
            _ => 70,
        };
        fixture_value += v;
    }

    let land_value = (land_area_m2.max(25.0) * (4.0 + district_tier as f32 * 2.5)).round() as i64;
    let market_value = (land_value + structure_value + fixture_value).max(250);
    let daily_rent = ((market_value as f32) * 0.018).round().max(12.0) as i64;
    let daily_property_tax = ((market_value as f32) * 0.003).round().max(2.0) as i64;
    let daily_utilities = 8 + (fixtures.len() as i64 * 3) + (district_tier as i64 * 4);
    let down_payment = (market_value / 5).max(50);
    let principal = (market_value - down_payment).max(0);
    let daily_mortgage_payment = installment(principal, 90);

    ComponentAppraisal {
        piece_count: pieces.len() as u32,
        fixture_count: fixtures.len() as u32,
        structure_value,
        fixture_value,
        land_value,
        market_value,
        daily_rent,
        daily_property_tax,
        daily_utilities,
        down_payment,
        daily_mortgage_payment,
    }
}

impl PropertyDeed {
    /// Apply a `ComponentAppraisal` to this deed so its price, rent, and utilities reflect
    /// the real 3D building components standing on the parcel (`Real-Estate 1`).
    pub fn apply_appraisal(&mut self, a: ComponentAppraisal) {
        self.market_value = a.market_value;
        self.daily_rent = a.daily_rent;
        self.daily_utility_bill = a.daily_utilities + a.daily_property_tax;
    }

    /// Concise Rent vs Buy comparison line for UI panels (`Real-Estate 1`).
    pub fn rent_vs_buy_summary(&self, cash: i64) -> String {
        let q = self.quote(cash);
        let purchase = if q.financed == 0 {
            format!("${} cash", q.down)
        } else {
            format!("${} down + ${}/day", q.down, q.installment())
        };
        format!(
            "{} | Rent ${}/day | Buy {purchase}{}",
            self.name,
            q.rent,
            q.utility_terms()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_appraisal_scales_monotonically_with_pieces_grade_and_fixtures() {
        use crate::structure::{ModularPieceKind as MK, ModularPieceSpec};
        let wood_cabin = vec![
            ModularPieceSpec {
                kind: MK::Foundation,
                cell_x: 0,
                cell_z: 0,
                level: 0,
                edge: 0,
                grade: 1,
            },
            ModularPieceSpec {
                kind: MK::Wall,
                cell_x: 0,
                cell_z: 0,
                level: 0,
                edge: 0,
                grade: 1,
            },
            ModularPieceSpec {
                kind: MK::Doorway,
                cell_x: 0,
                cell_z: 0,
                level: 0,
                edge: 2,
                grade: 1,
            },
            ModularPieceSpec {
                kind: MK::Roof,
                cell_x: 0,
                cell_z: 0,
                level: 1,
                edge: 0,
                grade: 1,
            },
        ];
        let mut stone_home = wood_cabin.clone();
        for p in &mut stone_home {
            p.grade = 2;
        }
        stone_home.push(ModularPieceSpec {
            kind: MK::Window,
            cell_x: 0,
            cell_z: 0,
            level: 0,
            edge: 1,
            grade: 2,
        });

        let a_basic = appraise_structure_components(&wood_cabin, &[], 1, 100.0);
        let a_upgraded =
            appraise_structure_components(&stone_home, &["stove", "fridge", "safe"], 1, 100.0);
        assert!(a_upgraded.market_value > a_basic.market_value);
        assert!(a_upgraded.daily_rent > a_basic.daily_rent);
        assert!(a_upgraded.daily_utilities > a_basic.daily_utilities);
        assert!(a_upgraded.daily_property_tax >= a_basic.daily_property_tax);

        let mut ledger = PropertyLedger::default();
        let did = ledger.register_parcel(
            "Oak St #1",
            "residential",
            PropertyKind::House,
            "player",
            ParcelBounds {
                min_x: -10.0,
                min_z: -10.0,
                max_x: 10.0,
                max_z: 10.0,
            },
            1,
            false,
        );
        ledger.deeds.get_mut(&did).unwrap().apply_appraisal(a_basic);
        let before_val = ledger.deeds[&did].market_value;
        let before_rent = ledger.deeds[&did].daily_rent;
        let updated = ledger
            .apply_component_delta(0.0, 0.0, 150)
            .expect("parcel must match");
        assert_eq!(updated.1, before_val + 150);
        assert!(
            updated.2 > before_rent,
            "building components must raise daily rent"
        );
    }

    #[test]
    fn real_estate_leases_mortgages_and_foreclosure_work_dry() {
        let mut ledger = PropertyLedger::default();
        let shop = ledger.list_property(
            "Main St Bakery",
            "town",
            PropertyKind::Storefront,
            "town",
            1000,
        );
        let loft = ledger.list_property("Deadbeat Loft", "town", PropertyKind::House, "town", 500);

        assert!(ledger.buy_with_mortgage(shop, "player", "town_bank", 200, 10));
        assert!(ledger.lease_to_tenant(shop, "baker_npc", 120));
        assert!(ledger.buy_with_mortgage(loft, "broke_npc", "town_bank", 0, 5));

        let mut credits = BTreeMap::new();
        credits.insert("baker_npc".into(), 1000);
        credits.insert("player".into(), 0);
        credits.insert("broke_npc".into(), 0);

        let mut foreclosed_all = Vec::new();
        for _ in 0..3 {
            let (rent, fc) = ledger.step_day(&mut credits);
            assert_eq!(rent, 120);
            foreclosed_all.extend(fc);
        }
        assert!(credits["player"] > 0);
        assert_eq!(foreclosed_all, vec![loft]);
        assert_eq!(ledger.deeds[&loft].owner, "town_bank");
    }
}

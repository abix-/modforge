//! Unified data-driven site upgrades shared by players and autonomous NPCs.
//! One persistent ledger on `UniverseSim`, real `MunicipalGrid` power loads,
//! and atomic conserved cash + material settlement with zero shadow ledgers.
use crate::power::{MunicipalGrid, UtilityKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::UniverseSim;
use super::trade::{Representative, SupplyHistory};

pub const WOOD_STOCK: &[&str] = &["wood", "market_wood", "lumber_rack"];
pub const SCRAP_STOCK: &[&str] = &["scrap", "flea_market", "foundry_ingots"];
pub const SITE_REPAIR_KEY: &str = "site/repair";
pub const UNDERGROUND_VEIN: &str = "underground/vein";
pub const SITE_REPAIR_COST: i64 = 20;
pub const STORM_SITE_DAMAGE: u32 = 25;
pub const TIER1_MAX_HP: u32 = 60;
pub const TIER2_MAX_HP: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalCondition {
    pub hp: u32,
    pub max_hp: u32,
}

impl PhysicalCondition {
    pub const fn intact(max_hp: u32) -> Self {
        Self { hp: max_hp, max_hp }
    }

    pub const fn is_damaged(&self) -> bool {
        self.hp < self.max_hp
    }

    pub const fn is_broken(&self) -> bool {
        self.hp == 0
    }

    pub fn ratio(&self) -> f32 {
        if self.max_hp == 0 {
            0.0
        } else {
            (self.hp as f32 / self.max_hp as f32).clamp(0.0, 1.0)
        }
    }

    pub fn apply_damage(&mut self, dmg: u32) -> u32 {
        let before = self.hp;
        self.hp = self.hp.saturating_sub(dmg);
        before - self.hp
    }

    pub fn repair(&mut self, amount: u32) -> u32 {
        let before = self.hp;
        self.hp = self.hp.saturating_add(amount).min(self.max_hp);
        self.hp - before
    }

    pub fn upgrade_capacity(&mut self, new_max_hp: u32) {
        let bonus = new_max_hp.saturating_sub(self.max_hp);
        self.max_hp = new_max_hp;
        self.hp = self.hp.saturating_add(bonus).min(self.max_hp);
    }
}

/// Unified physical structure contract shared across site upgrades,
/// building windows, and municipal facility deficits.
pub trait Structural {
    fn condition(&self) -> PhysicalCondition;
    fn apply_structural_damage(&mut self, dmg: u32) -> u32;
    fn repair_structural(&mut self, amount: u32) -> u32;

    fn is_damaged(&self) -> bool {
        self.condition().is_damaged()
    }

    fn is_broken(&self) -> bool {
        self.condition().is_broken()
    }

    fn integrity_ratio(&self) -> f32 {
        self.condition().ratio()
    }

    fn status_tag(&self) -> &'static str {
        let c = self.condition();
        if c.is_broken() {
            " [BROKEN]"
        } else if c.is_damaged() {
            " [DAMAGED]"
        } else {
            ""
        }
    }
}

fn default_condition() -> PhysicalCondition {
    PhysicalCondition::intact(TIER1_MAX_HP)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SiteKind {
    BarnTrough,
    CivicWatch,
    LandmarkBroadcast,
    Workplace,
    PracticeGym,
    BikeRack,
    GameHall,
    MineShaft,
}

impl SiteKind {
    pub const ALL: [Self; 8] = [
        Self::BarnTrough,
        Self::CivicWatch,
        Self::LandmarkBroadcast,
        Self::Workplace,
        Self::PracticeGym,
        Self::BikeRack,
        Self::GameHall,
        Self::MineShaft,
    ];

    pub fn spec(self) -> &'static UpgradeSpec {
        match self {
            Self::BarnTrough => &BARN_TROUGH_SPEC,
            Self::CivicWatch => &CIVIC_WATCH_SPEC,
            Self::LandmarkBroadcast => &LANDMARK_BROADCAST_SPEC,
            Self::Workplace => &WORKPLACE_SPEC,
            Self::PracticeGym => &PRACTICE_GYM_SPEC,
            Self::BikeRack => &BIKE_RACK_SPEC,
            Self::GameHall => &GAME_HALL_SPEC,
            Self::MineShaft => &MINE_SHAFT_SPEC,
        }
    }

    pub fn grid_load_key(self) -> Option<(&'static str, f32)> {
        let kw = self.spec().tier2_power_kw;
        if kw <= 0.0 {
            return None;
        }
        let key = match self {
            Self::BarnTrough => return None,
            Self::CivicWatch => "site_civic_watch",
            Self::LandmarkBroadcast => "site_broadcast_relay",
            Self::Workplace => "site_workplace_t2",
            Self::PracticeGym => "site_gym_t2",
            Self::BikeRack => "site_bike_rack_t2",
            Self::GameHall => "site_game_hall_t2",
            Self::MineShaft => "site_mine_shaft_t2",
        };
        Some((key, kw))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UpgradeSpec {
    pub kind: SiteKind,
    pub history_key: &'static str,
    pub payee_till: &'static str,
    pub tier1_cash: i64,
    pub tier1_material: Option<&'static [&'static str]>,
    pub tier2_cash: i64,
    pub tier2_material: Option<&'static [&'static str]>,
    pub tier2_power_kw: f32,
    pub needs_power: bool,
    pub needs_cell: bool,
}

pub const BARN_TROUGH_SPEC: UpgradeSpec = UpgradeSpec {
    kind: SiteKind::BarnTrough,
    history_key: "farm/trough",
    payee_till: "hardware",
    tier1_cash: 50,
    tier1_material: Some(WOOD_STOCK),
    tier2_cash: 80,
    tier2_material: Some(SCRAP_STOCK),
    tier2_power_kw: 0.0,
    needs_power: false,
    needs_cell: false,
};

pub const CIVIC_WATCH_SPEC: UpgradeSpec = UpgradeSpec {
    kind: SiteKind::CivicWatch,
    history_key: "civic/watch",
    payee_till: "town_civic",
    tier1_cash: 60,
    tier1_material: None,
    tier2_cash: 90,
    tier2_material: Some(SCRAP_STOCK),
    tier2_power_kw: 1.5,
    needs_power: false,
    needs_cell: false,
};

pub const LANDMARK_BROADCAST_SPEC: UpgradeSpec = UpgradeSpec {
    kind: SiteKind::LandmarkBroadcast,
    history_key: "landmark/broadcast",
    payee_till: "town_civic",
    tier1_cash: 45,
    tier1_material: None,
    tier2_cash: 75,
    tier2_material: Some(SCRAP_STOCK),
    tier2_power_kw: 2.5,
    needs_power: true,
    needs_cell: true,
};

pub const WORKPLACE_SPEC: UpgradeSpec = UpgradeSpec {
    kind: SiteKind::Workplace,
    history_key: "work/bench",
    payee_till: "hardware",
    tier1_cash: 55,
    tier1_material: Some(WOOD_STOCK),
    tier2_cash: 85,
    tier2_material: Some(SCRAP_STOCK),
    tier2_power_kw: 2.0,
    needs_power: false,
    needs_cell: false,
};

pub const PRACTICE_GYM_SPEC: UpgradeSpec = UpgradeSpec {
    kind: SiteKind::PracticeGym,
    history_key: "practice/gear",
    payee_till: "hardware",
    tier1_cash: 50,
    tier1_material: Some(WOOD_STOCK),
    tier2_cash: 80,
    tier2_material: Some(SCRAP_STOCK),
    tier2_power_kw: 1.5,
    needs_power: false,
    needs_cell: false,
};

pub const BIKE_RACK_SPEC: UpgradeSpec = UpgradeSpec {
    kind: SiteKind::BikeRack,
    history_key: "site/bike_rack",
    payee_till: "town_civic",
    tier1_cash: 45,
    tier1_material: Some(WOOD_STOCK),
    tier2_cash: 75,
    tier2_material: Some(SCRAP_STOCK),
    tier2_power_kw: 1.0,
    needs_power: false,
    needs_cell: false,
};

pub const GAME_HALL_SPEC: UpgradeSpec = UpgradeSpec {
    kind: SiteKind::GameHall,
    history_key: "site/game_hall",
    payee_till: "market",
    tier1_cash: 40,
    tier1_material: Some(WOOD_STOCK),
    tier2_cash: 70,
    tier2_material: Some(SCRAP_STOCK),
    tier2_power_kw: 1.0,
    needs_power: false,
    needs_cell: false,
};

pub const MINE_SHAFT_SPEC: UpgradeSpec = UpgradeSpec {
    kind: SiteKind::MineShaft,
    history_key: "site/mine_shaft",
    payee_till: "hardware",
    tier1_cash: 55,
    tier1_material: Some(WOOD_STOCK),
    tier2_cash: 90,
    tier2_material: Some(SCRAP_STOCK),
    tier2_power_kw: 2.0,
    needs_power: false,
    needs_cell: false,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteImprovement {
    pub kind: SiteKind,
    pub site: [i32; 3],
    pub tier: u8,
    pub owner: u64,
    pub owner_name: String,
    pub invested: i64,
    pub tick: u64,
    #[serde(default = "default_condition")]
    pub condition: PhysicalCondition,
}

impl Structural for SiteImprovement {
    fn condition(&self) -> PhysicalCondition {
        self.condition
    }

    fn apply_structural_damage(&mut self, dmg: u32) -> u32 {
        self.condition.apply_damage(dmg)
    }

    fn repair_structural(&mut self, amount: u32) -> u32 {
        self.condition.repair(amount)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteUpgrades {
    pub(super) entries: BTreeMap<(SiteKind, [i32; 3]), SiteImprovement>,
}

impl SiteUpgrades {
    pub fn iter(&self) -> impl Iterator<Item = &SiteImprovement> {
        self.entries.values()
    }

    pub fn get(&self, kind: SiteKind, site: [i32; 3]) -> Option<&SiteImprovement> {
        self.entries.get(&(kind, site))
    }

    pub fn tier_of(&self, kind: SiteKind, site: [i32; 3]) -> u8 {
        self.entries.get(&(kind, site)).map_or(0, |e| e.tier)
    }

    pub fn max_tier(&self, kind: SiteKind) -> u8 {
        self.entries
            .values()
            .filter(|e| e.kind == kind)
            .map(|e| e.tier)
            .max()
            .unwrap_or(0)
    }

    pub fn latest_of(&self, kind: SiteKind) -> Option<&SiteImprovement> {
        self.entries
            .values()
            .filter(|e| e.kind == kind)
            .max_by_key(|e| (e.tick, e.tier))
    }

    fn effective_for(kind: SiteKind, saved: u8, grid: &MunicipalGrid) -> u8 {
        if saved == 0 {
            return 0;
        }
        match kind {
            SiteKind::LandmarkBroadcast => {
                if grid.is_utility_online(UtilityKind::Power)
                    && grid.is_utility_online(UtilityKind::Cell)
                {
                    saved
                } else {
                    0
                }
            }
            SiteKind::Workplace
            | SiteKind::PracticeGym
            | SiteKind::BikeRack
            | SiteKind::GameHall
            | SiteKind::MineShaft => {
                if saved >= 2 && grid.is_utility_online(UtilityKind::Power) {
                    2
                } else {
                    saved.min(1)
                }
            }
            SiteKind::BarnTrough | SiteKind::CivicWatch => saved,
        }
    }

    pub fn effective_tier(&self, kind: SiteKind, site: [i32; 3], grid: &MunicipalGrid) -> u8 {
        let Some(entry) = self.get(kind, site) else {
            return 0;
        };
        if entry.condition.is_broken() {
            return 0;
        }
        Self::effective_for(kind, entry.tier, grid)
    }

    pub fn effective_max_tier(&self, kind: SiteKind, grid: &MunicipalGrid) -> u8 {
        self.entries
            .values()
            .filter(|e| e.kind == kind && !e.condition.is_broken())
            .map(|e| Self::effective_for(kind, e.tier, grid))
            .max()
            .unwrap_or(0)
    }

    /// Reconstruct real powered Tier 2 equipment loads on `MunicipalGrid`.
    /// Safe to call on every upgrade and on save/load restore without double-counting.
    pub fn sync_grid_loads(&self, grid: &mut MunicipalGrid) {
        for kind in SiteKind::ALL {
            let Some((key, kw)) = kind.grid_load_key() else {
                continue;
            };
            let count = self
                .entries
                .values()
                .filter(|e| e.kind == kind && e.tier >= 2 && !e.condition.is_broken())
                .count() as u32;
            if count > 0 {
                grid.loads.entry(key.into()).or_insert(kw);
            }
            if grid.loads.contains_key(key) {
                grid.set_units(key, count);
            }
        }
    }
}

impl super::CitizenHistory for SiteUpgrades {
    fn relocate(&mut self, change: super::CitizenMove) {
        for entry in self.entries.values_mut() {
            change.remap(&mut entry.owner);
        }
    }
}

impl SupplyHistory {
    pub fn site_upgrades_for(&self, key: &str) -> Option<(u64, &super::trade::SiteTotals)> {
        let recent = self.latest_withdrawal(key)?;
        Some((self.withdrawals(key), recent))
    }
}

impl UniverseSim {
    /// Single shared citizen-symmetric site upgrade commit across all 5 site kinds.
    /// Pre-checks utility state, funds, and conserved materials before mutating.
    #[allow(clippy::too_many_arguments)]
    pub fn upgrade_site(
        &mut self,
        spec: &UpgradeSpec,
        site: [i32; 3],
        actor: Representative,
        name: &str,
        tick: u64,
    ) -> Result<u8, &'static str> {
        if !self.npc_finances.represents_worker(actor) {
            return Err("Citizen unavailable.");
        }
        if spec.needs_power && !self.municipal_grid.is_utility_online(UtilityKind::Power) {
            return Err("Restore town power first.");
        }
        if spec.needs_cell && !self.municipal_grid.is_utility_online(UtilityKind::Cell) {
            return Err("Restore cell tower first.");
        }
        let current = self.site_upgrades.tier_of(spec.kind, site);
        if current >= 2 {
            return Err("Already upgraded to Tier 2.");
        }
        if let Some(existing) = self.site_upgrades.get(spec.kind, site)
            && existing.condition.is_damaged()
        {
            return Err("Repair damaged structure before upgrading.");
        }
        let (next_tier, cost, materials) = if current == 0 {
            (1u8, spec.tier1_cash, spec.tier1_material)
        } else {
            (2u8, spec.tier2_cash, spec.tier2_material)
        };
        if !self.can_purchase(actor.account, cost, Some(spec.payee_till), None) {
            return Err("Insufficient funds for this upgrade.");
        }
        let stock = match materials {
            Some(keys) => {
                let key = keys
                    .iter()
                    .copied()
                    .find(|k| self.town_stock.stock_of(k) > 0)
                    .ok_or("Required conserved material is out of stock.")?;
                Some((key, 1u32))
            }
            None => None,
        };
        if !self.purchase(actor.account, cost, Some(spec.payee_till), stock) {
            return Err("Upgrade unavailable. No charge.");
        }
        let (prev_invested, mut condition) = self
            .site_upgrades
            .get(spec.kind, site)
            .map(|e| (e.invested, e.condition))
            .unwrap_or((0, PhysicalCondition::intact(TIER1_MAX_HP)));
        if next_tier >= 2 {
            condition.upgrade_capacity(TIER2_MAX_HP);
        } else {
            condition = PhysicalCondition::intact(TIER1_MAX_HP);
        }
        self.site_upgrades.entries.insert(
            (spec.kind, site),
            SiteImprovement {
                kind: spec.kind,
                site,
                tier: next_tier,
                owner: actor.citizen,
                owner_name: name.to_owned(),
                invested: prev_invested.saturating_add(cost),
                tick,
                condition,
            },
        );
        self.site_upgrades.sync_grid_loads(&mut self.municipal_grid);
        let units = u32::try_from(cost.max(0)).unwrap_or(u32::MAX);
        self.supply_history
            .record(spec.history_key, site, actor.citizen, name, units, 1)
            .last_taken = Some(tick);
        self.credit_service(actor.citizen);
        if spec.kind == SiteKind::LandmarkBroadcast {
            let d = self.flourishing.drives_mut(actor.citizen);
            d.community += 0.12;
            d.purpose += 0.12;
            d.clamp();
        }
        Ok(next_tier)
    }

    /// Apply storm damage to exposed outdoor site upgrades.
    /// Returns `(kind, site, damage_dealt, broke_now)` for each hit entry.
    pub fn storm_damage_sites(
        &mut self,
        mut exposed_impact: impl FnMut([i32; 3]) -> Option<f32>,
    ) -> Vec<(SiteKind, [i32; 3], u32, bool)> {
        let mut hits = Vec::new();
        let mut any_broken = false;
        for entry in self.site_upgrades.entries.values_mut() {
            if entry.condition.is_broken() || exposed_impact(entry.site).is_none() {
                continue;
            }
            let dealt = entry.condition.apply_damage(STORM_SITE_DAMAGE);
            if dealt > 0 {
                let broke = entry.condition.is_broken();
                if broke {
                    any_broken = true;
                }
                hits.push((entry.kind, entry.site, dealt, broke));
            }
        }
        if any_broken {
            self.site_upgrades.sync_grid_loads(&mut self.municipal_grid);
        }
        hits
    }

    /// Citizen-symmetric repair for a damaged or broken site upgrade.
    /// Costs $20 into the spec payee till + 1 conserved wood (Tier 1) or scrap (Tier 2).
    #[allow(clippy::too_many_arguments)]
    pub fn repair_site(
        &mut self,
        kind: SiteKind,
        site: [i32; 3],
        actor: Representative,
        name: &str,
        tick: u64,
    ) -> Result<u32, &'static str> {
        if !self.npc_finances.represents_worker(actor) {
            return Err("Repairer unavailable.");
        }
        let tier = {
            let entry = self
                .site_upgrades
                .get(kind, site)
                .ok_or("No upgraded structure here.")?;
            if !entry.condition.is_damaged() {
                return Err("Structure is already intact.");
            }
            entry.tier
        };
        let spec = kind.spec();
        if !self.can_purchase(actor.account, SITE_REPAIR_COST, Some(spec.payee_till), None) {
            return Err("Need $20 to repair this structure.");
        }
        let materials = if tier >= 2 { SCRAP_STOCK } else { WOOD_STOCK };
        let stock_key = materials
            .iter()
            .copied()
            .find(|k| self.town_stock.stock_of(k) > 0)
            .ok_or("Required conserved repair material is out of stock.")?;
        if !self.purchase(
            actor.account,
            SITE_REPAIR_COST,
            Some(spec.payee_till),
            Some((stock_key, 1)),
        ) {
            return Err("Repair unavailable. No charge.");
        }
        let restored = {
            let entry = self
                .site_upgrades
                .entries
                .get_mut(&(kind, site))
                .expect("validated site");
            let missing = entry.condition.max_hp.saturating_sub(entry.condition.hp);
            entry.condition.repair(missing)
        };
        self.site_upgrades.sync_grid_loads(&mut self.municipal_grid);
        self.supply_history
            .record(SITE_REPAIR_KEY, site, actor.citizen, name, restored, 1)
            .last_taken = Some(tick);
        self.credit_service(actor.citizen);
        let is_player = self
            .npc_finances
            .worker(actor.account)
            .is_some_and(|a| a.player_controlled);
        let skills = if is_player {
            &mut self.perks
        } else {
            self.actor_skills.entry(actor.account).or_default()
        };
        let _ = skills.gain_xp(crate::skill_tree::Discipline::Engineering, 20.0);
        Ok(restored)
    }

    pub fn witness_report_lifetime(&self, base: u64) -> u64 {
        match self
            .site_upgrades
            .effective_max_tier(SiteKind::CivicWatch, &self.municipal_grid)
        {
            0 => base,
            1 => base.saturating_mul(13) / 10,
            _ => base.saturating_mul(16) / 10,
        }
    }

    pub fn civic_rent_multiplier(&self) -> f32 {
        match self
            .site_upgrades
            .effective_max_tier(SiteKind::CivicWatch, &self.municipal_grid)
        {
            0 => 1.0,
            1 => 1.05,
            _ => 1.10,
        }
    }

    pub fn bicycle_speed_multiplier(&self) -> f32 {
        match self
            .site_upgrades
            .effective_max_tier(SiteKind::BikeRack, &self.municipal_grid)
        {
            0 => 1.0,
            1 => 1.15,
            _ => 1.30,
        }
    }

    pub fn express_delivery_bonus(&self) -> i64 {
        match self
            .site_upgrades
            .effective_max_tier(SiteKind::BikeRack, &self.municipal_grid)
        {
            0 => 0,
            1 => 5,
            _ => 15,
        }
    }

    pub fn social_game_xp_multiplier(&self) -> f32 {
        match self
            .site_upgrades
            .effective_max_tier(SiteKind::GameHall, &self.municipal_grid)
        {
            0 => 1.0,
            1 => 1.20,
            _ => 1.45,
        }
    }

    pub fn mine_vein_yield_bonus(&self) -> u32 {
        match self
            .site_upgrades
            .effective_max_tier(SiteKind::MineShaft, &self.municipal_grid)
        {
            0 => 0,
            1 => 1,
            _ => 2,
        }
    }

    /// Citizen-symmetric finite underground vein prospecting.
    /// Rejects already-mined `cell`, inserts into `self.mined_veins`, deposits
    /// `ore_yield + mine_vein_yield_bonus()` `"scrap"` into conserved `self.town_stock`
    /// when `deposit_to_town`, pays a Tier 2 `$15` smelter buyout from `"hardware"` till,
    /// records `UNDERGROUND_VEIN` attribution in `self.supply_history`, awards
    /// Engineering XP, and credits town service.
    #[allow(clippy::too_many_arguments)]
    pub fn prospect_vein(
        &mut self,
        cell: (i32, i32, u32),
        site: [i32; 3],
        actor: Representative,
        name: &str,
        ore_yield: u32,
        deposit_to_town: bool,
        tick: u64,
    ) -> Result<u32, &'static str> {
        if ore_yield == 0 || !self.npc_finances.represents_worker(actor) {
            return Err("Prospector unavailable.");
        }
        if !self.mined_veins.insert(cell) {
            return Err("This vein has already been mined.");
        }
        let mine_tier = self
            .site_upgrades
            .effective_max_tier(SiteKind::MineShaft, &self.municipal_grid);
        let total_yield = ore_yield.saturating_add(self.mine_vein_yield_bonus());
        if deposit_to_town {
            self.town_stock.add_stock("scrap", total_yield);
        }
        if mine_tier >= 2 {
            let _ = self.pay_from_treasury("hardware", actor.account, 15);
        }
        self.supply_history
            .record(UNDERGROUND_VEIN, site, actor.citizen, name, total_yield, 1)
            .last_taken = Some(tick);
        self.credit_service(actor.citizen);
        let is_player = self
            .npc_finances
            .worker(actor.account)
            .is_some_and(|a| a.player_controlled);
        let skills = if is_player {
            &mut self.perks
        } else {
            self.actor_skills.entry(actor.account).or_default()
        };
        let _ = skills.gain_xp(crate::skill_tree::Discipline::Engineering, 35.0);
        Ok(total_yield)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::craft_engine::{CraftedDevice, MaterialSample, PartNode, PartSocket};
    use crate::structure::WindowState;
    use crate::world_lifecycle::{DeficitKind, FacilityDeficitDef, FacilityDeficitState};

    #[test]
    fn structural_trait_unifies_site_window_and_deficit() {
        let mut site = SiteImprovement {
            kind: SiteKind::Workplace,
            site: [0, 0, 0],
            tier: 1,
            owner: 1,
            owner_name: "Alice".into(),
            invested: 40,
            tick: 1,
            condition: PhysicalCondition::intact(TIER1_MAX_HP),
        };
        assert_eq!(site.status_tag(), "");
        assert_eq!(site.apply_structural_damage(25), 25);
        assert!(site.is_damaged());
        assert!(!site.is_broken());
        assert_eq!(site.status_tag(), " [DAMAGED]");
        assert_eq!(site.apply_structural_damage(100), TIER1_MAX_HP - 25);
        assert!(site.is_broken());
        assert_eq!(site.status_tag(), " [BROKEN]");
        assert_eq!(site.repair_structural(TIER1_MAX_HP), TIER1_MAX_HP);
        assert!(!site.is_damaged());

        let mut win = WindowState::intact();
        assert_eq!(win.status_tag(), "");
        assert!(win.apply_structural_damage(10) > 0);
        assert!(win.is_damaged());
        assert!(win.apply_structural_damage(50) > 0);
        assert!(win.is_broken());
        assert_eq!(win.status_tag(), " [BROKEN]");
        assert!(win.repair_structural(50) > 0);
        assert!(!win.is_broken());

        let mut deficit = FacilityDeficitState {
            def: FacilityDeficitDef {
                id: "purifier".into(),
                facility: "bunker".into(),
                label: "Air Purifier".into(),
                kind: DeficitKind::Power,
                required_item: "scrap".into(),
                required_qty: 1,
                watts_restored: 10.0,
                seal_restored: 0.0,
                comfort_bonus: 0.1,
                allowed_paths: Vec::new(),
            },
            resolved: false,
            resolved_by: None,
            resolved_via: None,
            materials: Default::default(),
        };
        assert!(deficit.is_broken());
        assert_eq!(deficit.repair_structural(1), 100);
        assert!(!deficit.is_damaged());
        assert_eq!(deficit.apply_structural_damage(1), 100);
        assert!(deficit.is_broken());
    }

    #[test]
    fn site_upgrade_storm_damage_and_repair_sync_grid_loads() {
        let mut u = UniverseSim::default();
        u.municipal_grid.substation_output_kw = 50.0;
        u.municipal_grid.breaker_closed = true;
        u.municipal_grid
            .set_utility_online(UtilityKind::Power, true);
        u.municipal_grid.set_utility_online(UtilityKind::Cell, true);
        u.ensure_account(1, 1, "bank", 500);
        u.npc_finances.bind_control(1, Some(1));
        u.town_stock.add_stock("wood", 5);
        u.town_stock.add_stock("scrap", 5);

        let actor = Representative {
            account: 1,
            citizen: 1,
        };
        let site = [10, 0, 20];
        let spec = SiteKind::Workplace.spec();
        let (grid_key, _) = SiteKind::Workplace.grid_load_key().unwrap();

        assert_eq!(u.upgrade_site(spec, site, actor, "Player", 10), Ok(1));
        assert_eq!(
            u.site_upgrades
                .effective_tier(SiteKind::Workplace, site, &u.municipal_grid),
            1
        );
        assert!(!u.municipal_grid.loads.contains_key(grid_key));

        let hits = u.storm_damage_sites(|_| Some(1.0));
        assert_eq!(hits.len(), 1);
        assert!(
            u.site_upgrades
                .get(SiteKind::Workplace, site)
                .unwrap()
                .is_damaged()
        );
        assert!(u.upgrade_site(spec, site, actor, "Player", 20).is_err());

        assert_eq!(
            u.repair_site(SiteKind::Workplace, site, actor, "Player", 30),
            Ok(STORM_SITE_DAMAGE)
        );
        assert_eq!(u.upgrade_site(spec, site, actor, "Player", 40), Ok(2));
        assert_eq!(
            u.site_upgrades
                .effective_tier(SiteKind::Workplace, site, &u.municipal_grid),
            2
        );
        assert_eq!(u.municipal_grid.units(grid_key), 1);

        for _ in 0..4 {
            u.storm_damage_sites(|_| Some(1.0));
        }
        assert!(
            u.site_upgrades
                .get(SiteKind::Workplace, site)
                .unwrap()
                .is_broken()
        );
        assert_eq!(
            u.site_upgrades
                .effective_tier(SiteKind::Workplace, site, &u.municipal_grid),
            0
        );
        assert_eq!(u.municipal_grid.units(grid_key), 0);

        assert_eq!(
            u.repair_site(SiteKind::Workplace, site, actor, "Player", 50),
            Ok(TIER2_MAX_HP)
        );
        assert_eq!(
            u.site_upgrades
                .effective_tier(SiteKind::Workplace, site, &u.municipal_grid),
            2
        );
        assert_eq!(u.municipal_grid.units(grid_key), 1);
    }

    #[test]
    fn standby_output_requires_conductive_or_power_cell_part() {
        let mut dev = CraftedDevice::bakery_blackout_backup(1, [0.0; 3], 1);
        dev.logic.rules[0].scope = crate::rules::Scope::PowerGrid;
        dev.assembly.rules = dev.logic.clone();
        assert!(UniverseSim::standby_output(&dev) > 0.0);

        let mut wood = MaterialSample::sample_from_origin(7, "Olive Wood", "Plaza Grove", 1, 0);
        wood.matter.conductivity = 0.0;
        dev.assembly.parts = vec![PartNode {
            socket: PartSocket::Frame,
            sample: wood,
            dims_m: [0.3, 0.3, 0.3],
            offset_m: [0.0; 3],
            integrity: 1.0,
        }];
        assert_eq!(UniverseSim::standby_output(&dev), 0.0);
    }

    #[test]
    fn building_piece_structural_and_storm_damage_exposed() {
        use crate::building::{Build, Grade, Kind, Piece, Slot};

        let mut piece = Piece {
            kind: Kind::Wall,
            grade: Grade::Twig,
            health: Grade::Twig.health(),
            soft: (0, 0),
        };
        assert_eq!(piece.status_tag(), "");
        assert!(piece.apply_structural_damage(5) > 0);
        assert!(piece.is_damaged());
        assert!(piece.repair_structural(10) > 0);
        assert!(!piece.is_damaged());

        let mut build = Build::default();
        let slot = Slot::cell(0, 0, 0);
        build
            .place("player", Kind::Foundation, slot, (0, 0))
            .unwrap();
        let hits = build.storm_damage_exposed(|_| true, 100.0);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].1);
        assert!(build.pieces.is_empty());
    }

    #[test]
    fn prospect_vein_enforces_finite_competition() {
        let mut u = UniverseSim::default();
        u.ensure_account(1, 1, "bank", 100);
        u.npc_finances.bind_control(1, Some(1));
        u.ensure_account(2, 1, "bank", 100);
        let a1 = Representative {
            account: 1,
            citizen: 1,
        };
        let a2 = Representative {
            account: 2,
            citizen: 2,
        };
        let cell = (0, 0, 1);
        let site = [0, -50, 0];

        assert_eq!(u.prospect_vein(cell, site, a1, "Alice", 3, true, 10), Ok(3));
        assert_eq!(u.town_stock.stock_of("scrap"), 3);
        assert!(u.supply_history.at(UNDERGROUND_VEIN, site).is_some());
        assert!(u.prospect_vein(cell, site, a2, "Bob", 3, true, 11).is_err());
    }

    #[test]
    fn civic_watch_rent_multiplier_and_barn_surplus_dividend_compound() {
        let mut u = UniverseSim::default();
        u.municipal_grid.substation_output_kw = 50.0;
        u.municipal_grid.breaker_closed = true;
        u.municipal_grid
            .set_utility_online(UtilityKind::Power, true);
        u.municipal_grid.set_utility_online(UtilityKind::Cell, true);
        u.ensure_account(1, 1, "bank", 600);
        u.npc_finances.bind_control(1, Some(1));
        u.town_stock.add_stock("wood", 5);
        u.town_stock.add_stock("scrap", 5);
        u.town_stock.shop_treasury.insert("market".into(), 200);
        let actor = Representative {
            account: 1,
            citizen: 1,
        };

        // Witnesses -> Property rent multiplier
        assert!((u.civic_rent_multiplier() - 1.0).abs() < 1e-5);
        assert_eq!(
            u.upgrade_site(SiteKind::CivicWatch.spec(), [5, 0, 5], actor, "Alice", 1),
            Ok(1)
        );
        assert!((u.civic_rent_multiplier() - 1.05).abs() < 1e-5);
        assert_eq!(
            u.upgrade_site(SiteKind::CivicWatch.spec(), [5, 0, 5], actor, "Alice", 2),
            Ok(2)
        );
        assert!((u.civic_rent_multiplier() - 1.10).abs() < 1e-5);

        // Animal care -> BarnTrough surplus milk + market dividend
        let barn_site = [20, 0, 20];
        assert_eq!(
            u.upgrade_site(SiteKind::BarnTrough.spec(), barn_site, actor, "Alice", 3),
            Ok(1)
        );
        let mut cow = crate::wildlife::CreatureState::spawn(
            3001,
            crate::wildlife::CreatureKind::DairyCow,
            [0.0; 3],
        );
        cow.hunger = 0.95;
        cow.hydration = 0.95;
        u.animals.restore(cow);
        u.animals.shelter(3001, true);
        let cash_before = u.npc_finances.cash_of(1);
        u.settle_animals(1, false, &crate::ecosystem::FarmSupply::default());
        assert!(u.town_stock.stock_of("milk") >= 1);
        assert!(u.npc_finances.cash_of(1) > cash_before);
        assert!(u.supply_history.at("farm/surplus", barn_site).is_some());
    }

    #[test]
    fn bike_rack_compounds_speed_and_express_delivery_bonus() {
        let mut u = UniverseSim::default();
        u.municipal_grid.substation_output_kw = 50.0;
        u.municipal_grid.breaker_closed = true;
        u.municipal_grid
            .set_utility_online(UtilityKind::Power, true);
        u.ensure_account(1, 1, "bank", 500);
        u.npc_finances.bind_control(1, Some(1));
        u.town_stock.add_stock("wood", 5);
        u.town_stock.add_stock("scrap", 5);
        let actor = Representative {
            account: 1,
            citizen: 1,
        };
        let site = [12, 0, 14];

        assert!((u.bicycle_speed_multiplier() - 1.0).abs() < 1e-5);
        assert_eq!(u.express_delivery_bonus(), 0);
        assert_eq!(
            u.upgrade_site(SiteKind::BikeRack.spec(), site, actor, "Alice", 1),
            Ok(1)
        );
        assert!((u.bicycle_speed_multiplier() - 1.15).abs() < 1e-5);
        assert_eq!(u.express_delivery_bonus(), 5);
        assert_eq!(
            u.upgrade_site(SiteKind::BikeRack.spec(), site, actor, "Alice", 2),
            Ok(2)
        );
        assert!((u.bicycle_speed_multiplier() - 1.30).abs() < 1e-5);
        assert_eq!(u.express_delivery_bonus(), 15);
    }

    #[test]
    fn game_hall_compounds_social_game_xp_multiplier() {
        let mut u = UniverseSim::default();
        u.municipal_grid.substation_output_kw = 50.0;
        u.municipal_grid.breaker_closed = true;
        u.municipal_grid
            .set_utility_online(UtilityKind::Power, true);
        u.ensure_account(1, 1, "bank", 500);
        u.npc_finances.bind_control(1, Some(1));
        u.town_stock.add_stock("wood", 5);
        u.town_stock.add_stock("scrap", 5);
        let actor = Representative {
            account: 1,
            citizen: 1,
        };
        let site = [30, 0, 12];

        assert!((u.social_game_xp_multiplier() - 1.0).abs() < 1e-5);
        assert_eq!(
            u.upgrade_site(SiteKind::GameHall.spec(), site, actor, "Alice", 1),
            Ok(1)
        );
        assert!((u.social_game_xp_multiplier() - 1.20).abs() < 1e-5);
        assert_eq!(
            u.upgrade_site(SiteKind::GameHall.spec(), site, actor, "Alice", 2),
            Ok(2)
        );
        assert!((u.social_game_xp_multiplier() - 1.45).abs() < 1e-5);
    }

    #[test]
    fn mine_shaft_compounds_ore_yield_and_tier2_smelter_buyout() {
        let mut u = UniverseSim::default();
        u.municipal_grid.substation_output_kw = 50.0;
        u.municipal_grid.breaker_closed = true;
        u.municipal_grid
            .set_utility_online(UtilityKind::Power, true);
        u.ensure_account(1, 1, "bank", 500);
        u.npc_finances.bind_control(1, Some(1));
        u.town_stock.add_stock("wood", 5);
        u.town_stock.add_stock("scrap", 5);
        u.town_stock.shop_treasury.insert("hardware".into(), 200);
        let actor = Representative {
            account: 1,
            citizen: 1,
        };
        let site = [40, 0, 40];

        assert_eq!(u.mine_vein_yield_bonus(), 0);
        assert_eq!(
            u.prospect_vein((0, 0, 1), [0, -10, 0], actor, "Alice", 3, true, 1),
            Ok(3)
        );

        assert_eq!(
            u.upgrade_site(SiteKind::MineShaft.spec(), site, actor, "Alice", 2),
            Ok(1)
        );
        assert_eq!(u.mine_vein_yield_bonus(), 1);
        assert_eq!(
            u.prospect_vein((1, 0, 1), [10, -10, 0], actor, "Alice", 3, true, 3),
            Ok(4)
        );

        assert_eq!(
            u.upgrade_site(SiteKind::MineShaft.spec(), site, actor, "Alice", 4),
            Ok(2)
        );
        assert_eq!(u.mine_vein_yield_bonus(), 2);
        let cash_before = u.npc_finances.cash_of(1);
        assert_eq!(
            u.prospect_vein((2, 0, 1), [20, -10, 0], actor, "Alice", 3, true, 5),
            Ok(5)
        );
        assert_eq!(u.npc_finances.cash_of(1), cash_before + 15);
    }
}

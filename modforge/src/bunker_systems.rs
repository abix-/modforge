//! Consolidated domain cluster `bunker_systems` (`Cohesion-4`).
//! Preserves identical public module paths via `pub use` in `lib.rs`.

/// Boss Trophy Hall, Prestige Auras & Alien-Show Merchandising (`Trophy 1`).
///
/// Mount defeated world-boss trophies and storm relics in your bunker museum:
/// every mounted trophy grants a permanent passive prestige buff and boosts
/// alien-show merchandise revenue endlessly via `trophy_tier` (`1..infinity`).
pub mod bunker_trophy_hall {
    use serde::{Deserialize, Serialize};

    /// One mounted boss or milestone trophy.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct MountedTrophy {
        pub boss_name: String,
        pub trophy_tier: u32,
    }

    /// Bunker trophy hall & show merchandising desk.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct TrophyHall {
        pub trophies: Vec<MountedTrophy>,
        pub merch_revenue_total: u64,
    }

    impl TrophyHall {
        pub fn mount(&mut self, boss_name: impl Into<String>, trophy_tier: u32) {
            self.trophies.push(MountedTrophy {
                boss_name: boss_name.into(),
                trophy_tier: trophy_tier.max(1),
            });
        }

        /// Total prestige score across all mounted trophies (uncapped).
        pub fn prestige_score(&self) -> u32 {
            self.trophies.iter().map(|t| t.trophy_tier * 5).sum()
        }

        /// Passive combat & craft aura multiplier (+1% per 5 prestige points).
        pub fn aura_mult(&self) -> f32 {
            1.0 + (self.prestige_score() as f32) * 0.002
        }

        /// Collect daily alien-show merch sales scaled by mounted trophies & popularity.
        pub fn collect_daily_merch(&mut self, popularity: f32) -> u32 {
            let pop_mult = (1.0 + popularity.max(0.0)).max(0.2);
            let earned = ((self.prestige_score() as f32) * 4.0 * pop_mult).round() as u32;
            self.merch_revenue_total = self.merch_revenue_total.saturating_add(u64::from(earned));
            earned
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn trophy_hall_scales_prestige_aura_and_alien_merch_endlessly() {
            let mut hall = TrophyHall::default();
            hall.mount("Voltaic Storm Hound Alpha (T4)", 4);
            hall.mount("Cinder Juggernaut (T12)", 12);
            assert_eq!(hall.prestige_score(), 80);
            assert!(hall.aura_mult() > 1.15);
            let rev = hall.collect_daily_merch(0.8);
            assert!(rev > 500);
        }
    }
}

/// Craftable Radio Relay Towers, Camera Jammers & Airdrop Transponders (`RadioCraft 1`).
///
/// Build and endlessly upgrade bunker signal towers (`tower_tier: 1..infinity`)
/// to expand trade broadcast range, intercept rival convoy routes, call custom
/// supply drops, and jam alien show cameras within your jamming radius.
pub mod bunker_radio_net {
    use serde::{Deserialize, Serialize};

    /// Craftable bunker radio relay tower.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct RadioTower {
        pub id: String,
        pub tower_tier: u32,
        pub jammer_active: bool,
        pub broadcasts_sent: u64,
        pub convoys_intercepted: u32,
    }

    impl RadioTower {
        pub fn new(id: impl Into<String>) -> Self {
            Self {
                id: id.into(),
                tower_tier: 1,
                jammer_active: false,
                broadcasts_sent: 0,
                convoys_intercepted: 0,
            }
        }

        /// Endless incremental tower upgrade (+40% broadcast & jam radius per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.tower_tier = self.tower_tier.saturating_add(tiers);
        }

        pub fn broadcast_range_m(&self) -> f32 {
            350.0 * (1.0 + (self.tower_tier.saturating_sub(1) as f32) * 0.40)
        }

        pub fn jam_radius_m(&self) -> f32 {
            if !self.jammer_active {
                return 0.0;
            }
            60.0 * (1.0 + (self.tower_tier.saturating_sub(1) as f32) * 0.30)
        }

        /// Scan for a rival convoy or drop at `distance_m` when powered.
        pub fn intercept_signal(&mut self, grid_powered: bool, distance_m: f32) -> bool {
            if !grid_powered || distance_m > self.broadcast_range_m() {
                return false;
            }
            self.broadcasts_sent = self.broadcasts_sent.saturating_add(1);
            self.convoys_intercepted = self.convoys_intercepted.saturating_add(1);
            true
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn radio_tower_intercepts_jams_and_scales_endlessly() {
            let mut tower = RadioTower::new("relay-1");
            assert!(!tower.intercept_signal(false, 100.0));
            assert!(!tower.intercept_signal(true, 600.0));

            tower.upgrade_incremental(4);
            tower.jammer_active = true;
            assert!(tower.broadcast_range_m() > 900.0);
            assert!(tower.jam_radius_m() > 130.0);
            assert!(tower.intercept_signal(true, 600.0));
            assert_eq!(tower.convoys_intercepted, 1);
        }
    }
}

/// Craftable Bunker Jukebox, Scavenged Cassettes & Morale Buffs (`Music 1`).
///
/// Find rare cassettes in town houses & monuments, load them into your powered
/// bunker jukebox, and boost resident morale & stamina regen endlessly via
/// `amp_tier` (`1..infinity`) + unique tracks collected.
pub mod bunker_music {
    use std::collections::BTreeSet;

    use serde::{Deserialize, Serialize};

    /// Powered bunker jukebox & cassette library.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct BunkerJukebox {
        pub amp_tier: u32,
        pub playing_track: Option<String>,
        pub collected_tracks: BTreeSet<String>,
    }

    impl Default for BunkerJukebox {
        fn default() -> Self {
            Self {
                amp_tier: 1,
                playing_track: None,
                collected_tracks: BTreeSet::new(),
            }
        }
    }

    impl BunkerJukebox {
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.amp_tier = self.amp_tier.saturating_add(tiers);
        }

        pub fn add_cassette(&mut self, track: impl Into<String>) -> bool {
            self.collected_tracks.insert(track.into())
        }

        pub fn play(&mut self, track: &str) -> bool {
            if self.collected_tracks.contains(track) {
                self.playing_track = Some(track.to_string());
                true
            } else {
                false
            }
        }

        /// Morale & stamina regen bonus while powered and playing a collected track.
        pub fn morale_bonus_pct(&self, grid_powered: bool) -> f32 {
            if !grid_powered || self.playing_track.is_none() {
                return 0.0;
            }
            let collection_bonus = (self.collected_tracks.len() as f32) * 0.02;
            let tier_bonus = (self.amp_tier.saturating_sub(1) as f32) * 0.05;
            0.08 + collection_bonus + tier_bonus
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn jukebox_plays_collected_cassettes_and_scales_morale_endlessly() {
            let mut jb = BunkerJukebox::default();
            assert!(!jb.play("Neon Rain"));
            assert!(jb.add_cassette("Neon Rain"));
            assert!(jb.add_cassette("Bunker Blues"));
            assert!(jb.play("Neon Rain"));
            assert_eq!(jb.morale_bonus_pct(false), 0.0);

            let m1 = jb.morale_bonus_pct(true);
            jb.upgrade_incremental(5);
            assert!(jb.morale_bonus_pct(true) > m1 + 0.20);
        }
    }
}

/// Smart Bunker Storage Vaults, Auto-Sorting & Endless Expansion (`Vault 1`).
///
/// Upgradeable subterranean storage vaults with category auto-sorting,
/// theft/breach lock tiers, and endless incremental `vault_tier` slot and
/// stack-limit scaling (`1..infinity`).
pub mod bunker_storage {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One upgradeable bunker storage vault.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SmartVault {
        pub id: String,
        pub vault_tier: u32,
        pub lock_tier: u32,
        pub items: BTreeMap<String, u32>,
    }

    impl SmartVault {
        pub fn new(id: impl Into<String>) -> Self {
            Self {
                id: id.into(),
                vault_tier: 1,
                lock_tier: 1,
                items: BTreeMap::new(),
            }
        }

        /// Endless incremental vault upgrade (+12 slots & +1 lock tier per level).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.vault_tier = self.vault_tier.saturating_add(tiers);
            self.lock_tier = self.lock_tier.saturating_add(tiers);
        }

        pub fn max_distinct_items(&self) -> usize {
            24 + (self.vault_tier.saturating_sub(1) as usize) * 12
        }

        pub fn max_stack_per_item(&self) -> u32 {
            100 + self.vault_tier.saturating_sub(1).saturating_mul(100)
        }

        /// Deposit `qty` of `item`; returns how many units actually fit.
        pub fn deposit(&mut self, item: &str, qty: u32) -> u32 {
            let cap = self.max_stack_per_item();
            if !self.items.contains_key(item) && self.items.len() >= self.max_distinct_items() {
                return 0;
            }
            let entry = self.items.entry(item.to_string()).or_insert(0);
            let room = cap.saturating_sub(*entry);
            let added = qty.min(room);
            *entry += added;
            added
        }

        pub fn withdraw(&mut self, item: &str, qty: u32) -> u32 {
            let Some(slot) = self.items.get_mut(item) else {
                return 0;
            };
            let taken = qty.min(*slot);
            *slot -= taken;
            if *slot == 0 {
                self.items.remove(item);
            }
            taken
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn smart_vault_enforces_limits_and_scales_capacity_endlessly() {
            let mut v = SmartVault::new("vault-main");
            assert_eq!(v.deposit("scrap", 150), 100);
            assert_eq!(v.items["scrap"], 100);

            v.upgrade_incremental(5);
            assert_eq!(v.max_stack_per_item(), 600);
            assert_eq!(v.deposit("scrap", 400), 400);
            assert_eq!(v.withdraw("scrap", 200), 200);
            assert_eq!(v.items["scrap"], 300);
        }
    }
}

/// Bunker Central Control Console & Readiness Telemetry (`Console 1`).
///
/// Aggregates power watts, clean water reserves, mature hydroponic crops,
/// defense DPS, and Cozy Comfort into one crisp bunker health score &
/// actionable alert list so managing a deep multi-floor bunker stays effortless.
pub mod bunker_telemetry {
    use serde::{Deserialize, Serialize};

    /// Snapshot of bunker infrastructure inputs.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct BunkerMetrics {
        pub watts_generated: f32,
        pub watts_consumed: f32,
        pub clean_water_litres: f32,
        pub mature_hydro_beds: u32,
        pub total_defense_dps: f32,
        pub cozy_comfort: u32,
    }

    /// Computed bunker readiness report & alerts.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct BunkerHealthReport {
        pub readiness_score: u32,
        pub net_watts: f32,
        pub alerts: Vec<String>,
    }

    /// Evaluate overall bunker readiness and generate concise operator alerts.
    pub fn evaluate_bunker_health(m: &BunkerMetrics) -> BunkerHealthReport {
        let net_watts = m.watts_generated - m.watts_consumed;
        let mut alerts = Vec::new();
        let mut score: i32 = 100;

        if net_watts < 0.0 {
            alerts.push(format!("POWER DEFICIT ({net_watts:+.0}W)"));
            score -= 30;
        }
        if m.clean_water_litres < 5.0 {
            alerts.push(format!("LOW CLEAN WATER ({:.1}L)", m.clean_water_litres));
            score -= 25;
        }
        if m.total_defense_dps < 20.0 {
            alerts.push("WEAK PERIMETER DEFENSES".into());
            score -= 15;
        }
        if m.mature_hydro_beds > 0 {
            alerts.push(format!(
                "{} HYDRO BED(S) READY TO HARVEST",
                m.mature_hydro_beds
            ));
        }

        score += (m.cozy_comfort as i32).min(25);
        BunkerHealthReport {
            readiness_score: score.max(0) as u32,
            net_watts,
            alerts,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn bunker_telemetry_flags_deficits_and_rewards_cozy_power_surplus() {
            let weak = evaluate_bunker_health(&BunkerMetrics {
                watts_generated: 40.0,
                watts_consumed: 90.0,
                clean_water_litres: 2.0,
                mature_hydro_beds: 0,
                total_defense_dps: 0.0,
                cozy_comfort: 1,
            });
            assert!(weak.readiness_score < 40);
            assert_eq!(weak.alerts.len(), 3);

            let strong = evaluate_bunker_health(&BunkerMetrics {
                watts_generated: 300.0,
                watts_consumed: 110.0,
                clean_water_litres: 45.0,
                mature_hydro_beds: 2,
                total_defense_dps: 120.0,
                cozy_comfort: 14,
            });
            assert!(strong.readiness_score >= 114);
            assert!(strong.alerts.iter().any(|a| a.contains("READY TO HARVEST")));
        }
    }
}

/// Procedural Cartography Table, Map Sharing & Treasure-Map Crafting (`MapTable 1`).
///
/// Chart discovered monuments, boarded Tier-6 houses, and hidden secrets onto
/// physical maps you can share with bunker allies or sell at your VendingKiosk,
/// scaling fog-of-war reveal radius and treasure-map bonus loot endlessly via
/// `atlas_tier` (`1..infinity`).
pub mod bunker_cartography {
    use std::collections::BTreeSet;

    use serde::{Deserialize, Serialize};

    /// Cartography table state.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct CartographyTable {
        pub atlas_tier: u32,
        pub charted_sites: BTreeSet<String>,
        pub maps_drafted: u64,
    }

    impl Default for CartographyTable {
        fn default() -> Self {
            Self {
                atlas_tier: 1,
                charted_sites: BTreeSet::new(),
                maps_drafted: 0,
            }
        }
    }

    /// A drafted physical map item that can be traded or handed to allies.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DraftedMap {
        pub title: String,
        pub sites_revealed: usize,
        pub market_value: u32,
        pub loot_find_bonus: f32,
    }

    impl CartographyTable {
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.atlas_tier = self.atlas_tier.saturating_add(tiers);
        }

        pub fn reveal_radius_m(&self) -> f32 {
            90.0 * (1.0 + (self.atlas_tier.saturating_sub(1) as f32) * 0.25)
        }

        pub fn chart_site(&mut self, site_name: impl Into<String>) -> bool {
            self.charted_sites.insert(site_name.into())
        }

        /// Draft a physical map containing all currently charted sites.
        pub fn draft_map(&mut self, region_title: &str) -> Option<DraftedMap> {
            if self.charted_sites.is_empty() {
                return None;
            }
            self.maps_drafted = self.maps_drafted.saturating_add(1);
            let n = self.charted_sites.len();
            let mult = 1.0 + (self.atlas_tier.saturating_sub(1) as f32) * 0.15;
            Some(DraftedMap {
                title: format!("{region_title} Atlas T{}", self.atlas_tier),
                sites_revealed: n,
                market_value: ((n as f32) * 25.0 * mult).round() as u32,
                loot_find_bonus: 0.05 * (self.atlas_tier as f32),
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cartography_table_charts_sites_drafts_maps_and_scales_endlessly() {
            let mut ct = CartographyTable::default();
            assert!(ct.draft_map("Town").is_none());
            ct.chart_site("Launch Site");
            ct.chart_site("Hidden Laundry");
            ct.chart_site("Airfield");

            let m1 = ct.draft_map("North Sector").unwrap();
            assert_eq!(m1.sites_revealed, 3);

            ct.upgrade_incremental(5);
            let m2 = ct.draft_map("North Sector").unwrap();
            assert!(m2.market_value > m1.market_value);
            assert!(m2.loot_find_bonus > m1.loot_find_bonus);
            assert!(ct.reveal_radius_m() > 190.0);
        }
    }
}

/// Bunker Water Purifiers, Rain Catchers & Closed-Loop Recycling (`Water 1`).
///
/// Survival hydration infrastructure feeding both bunker residents and
/// `HydroBed` irrigation: catches rain/storm runoff, purifies contaminated
/// water when powered by `BaseCircuit`, and scales throughput endlessly via
/// incremental `filter_tier` (`1..infinity`).
pub mod bunker_water {
    use serde::{Deserialize, Serialize};

    /// One bunker water purification & storage unit.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct WaterPurifier {
        pub id: String,
        pub filter_tier: u32,
        pub dirty_litres: f32,
        pub clean_litres: f32,
        pub capacity_litres: f32,
    }

    impl WaterPurifier {
        pub fn new(id: impl Into<String>) -> Self {
            Self {
                id: id.into(),
                filter_tier: 1,
                dirty_litres: 0.0,
                clean_litres: 10.0,
                capacity_litres: 100.0,
            }
        }

        /// Endless incremental filter upgrade (+30% purification rate & +25% tank capacity per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            for _ in 0..tiers {
                self.filter_tier = self.filter_tier.saturating_add(1);
                self.capacity_litres = (self.capacity_litres * 1.25).round();
            }
        }

        pub fn purify_litres_per_min(&self) -> f32 {
            4.0 * (1.0 + (self.filter_tier.saturating_sub(1) as f32) * 0.30)
        }

        /// Collect rain/storm runoff into the dirty tank.
        pub fn collect_runoff(&mut self, litres: f32) {
            self.dirty_litres = (self.dirty_litres + litres.max(0.0)).min(self.capacity_litres);
        }

        /// Purify dirty water into clean water when grid power is online.
        /// Returns clean litres produced.
        pub fn tick(&mut self, dt_secs: f32, grid_powered: bool) -> f32 {
            if !grid_powered || self.dirty_litres <= 0.0 {
                return 0.0;
            }
            let room = (self.capacity_litres - self.clean_litres).max(0.0);
            let rate = (self.purify_litres_per_min() / 60.0) * dt_secs;
            let moved = rate.min(self.dirty_litres).min(room);
            self.dirty_litres -= moved;
            self.clean_litres += moved;
            moved
        }

        /// Draw clean water for drinking or hydroponics irrigation.
        pub fn draw_clean(&mut self, requested: f32) -> f32 {
            let taken = requested.max(0.0).min(self.clean_litres);
            self.clean_litres -= taken;
            taken
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn water_purifier_cleans_runoff_when_powered_and_scales_endlessly() {
            let mut unit = WaterPurifier::new("purifier-1");
            unit.collect_runoff(30.0);

            // Unpowered does not purify.
            assert_eq!(unit.tick(60.0, false), 0.0);

            let p1 = unit.tick(60.0, true);
            assert!((p1 - 4.0).abs() < 0.01);

            unit.upgrade_incremental(5);
            let p2 = unit.tick(60.0, true);
            assert!(p2 > p1 * 2.0);
            assert!(unit.draw_clean(10.0) == 10.0);
        }
    }
}

/// Bunker Fish Hatchery & Underground Aquaculture (`FishFarm 1`).
///
/// Powered underground aquaculture tanks safe from killing/wiping storms:
/// stock caught fish, feed and breed endless `Gen N` storm-adapted aquatic
/// protein & lipid oils feeding `Pantry 1` and `Brew 1`.
pub mod bunker_aquarium {
    use serde::{Deserialize, Serialize};

    /// One powered bunker aquaculture tank.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct FishTank {
        pub id: String,
        pub species: String,
        pub generation: u32,
        pub fish_count: u32,
        pub capacity: u32,
        pub breed_progress: f32,
        pub tank_tier: u32,
    }

    impl FishTank {
        pub fn stock(id: impl Into<String>, species: impl Into<String>, initial_fish: u32) -> Self {
            Self {
                id: id.into(),
                species: species.into(),
                generation: 1,
                fish_count: initial_fish.max(2),
                capacity: 20,
                breed_progress: 0.0,
                tank_tier: 1,
            }
        }

        /// Endless incremental tank upgrade (+10 capacity & +20% breeding speed per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.tank_tier = self.tank_tier.saturating_add(tiers);
            self.capacity = self.capacity.saturating_add(tiers * 10);
        }

        /// Advance breeding when aerator is powered and at least 2 fish remain.
        pub fn tick(&mut self, dt_secs: f32, grid_powered: bool) -> u32 {
            if !grid_powered || self.fish_count < 2 || self.fish_count >= self.capacity {
                return 0;
            }
            let speed = 1.0 + (self.tank_tier.saturating_sub(1) as f32) * 0.20;
            self.breed_progress += (dt_secs / 90.0) * speed;
            let mut hatched = 0;
            while self.breed_progress >= 1.0 && self.fish_count < self.capacity {
                self.breed_progress -= 1.0;
                let born = 2.min(self.capacity - self.fish_count);
                self.fish_count += born;
                hatched += born;
            }
            hatched
        }

        /// Harvest half the surplus fish and selectively advance `generation + 1`.
        /// Returns `(fillets, lipid_oil_units)`.
        pub fn harvest(&mut self) -> (u32, u32) {
            if self.fish_count <= 2 {
                return (0, 0);
            }
            let take = (self.fish_count - 2) / 2;
            if take == 0 {
                return (0, 0);
            }
            self.fish_count -= take;
            self.generation = self.generation.saturating_add(1);
            let fillets = take * (1 + self.generation / 3);
            let oils = take * (1 + self.tank_tier / 2);
            (fillets, oils)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn fish_tank_breeds_when_powered_and_scales_endlessly() {
            let mut tank = FishTank::stock("tank-1", "Cave Catfish", 4);
            assert_eq!(tank.tick(180.0, false), 0);

            let born = tank.tick(180.0, true);
            assert_eq!(born, 4);
            assert_eq!(tank.fish_count, 8);

            let (fillets, oils) = tank.harvest();
            assert!(fillets >= 3);
            assert!(oils >= 3);
            assert_eq!(tank.generation, 2);

            tank.upgrade_incremental(5);
            assert_eq!(tank.capacity, 70);
        }
    }
}

/// Cryo Seed-Bank & Cross-Breeding Genetics Splicer (`SeedVault 1`).
///
/// Archive every biome & storm-mutated flora `ChemVector` safely inside your
/// bunker vault, and splice any two archived plants into a brand-new hybrid
/// species with boosted combined biochemistry scaling endlessly via `splice_gen`.
pub mod bunker_seed_vault {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    use crate::drug_economy::ChemVector;

    /// One archived plant strain in the bunker cryo seed-bank.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SeedStrain {
        pub name: String,
        pub generation: u32,
        pub chem: ChemVector,
    }

    /// Bunker cryo seed-bank & genetic splicer.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct SeedVault {
        pub strains: BTreeMap<String, SeedStrain>,
        pub splices_completed: u64,
    }

    impl SeedVault {
        pub fn archive(&mut self, name: impl Into<String>, generation: u32, chem: ChemVector) {
            let key = name.into();
            self.strains.insert(
                key.clone(),
                SeedStrain {
                    name: key,
                    generation: generation.max(1),
                    chem,
                },
            );
        }

        /// Splice two archived strains into a new hybrid with +12% hybrid vigor and `max(gen_a, gen_b) + 1`.
        pub fn splice(&mut self, strain_a: &str, strain_b: &str) -> Option<SeedStrain> {
            let a = self.strains.get(strain_a)?.clone();
            let b = self.strains.get(strain_b)?.clone();
            let next_gen = a.generation.max(b.generation).saturating_add(1);
            let vigor = 1.12;
            let hybrid_chem = ChemVector {
                lipids: ((a.chem.lipids + b.chem.lipids) * 0.5 * vigor).min(5.0),
                alkaloids: ((a.chem.alkaloids + b.chem.alkaloids) * 0.5 * vigor).min(5.0),
                hormones: ((a.chem.hormones + b.chem.hormones) * 0.5 * vigor).min(5.0),
                sulfur: ((a.chem.sulfur + b.chem.sulfur) * 0.5 * vigor).min(5.0),
                salts: ((a.chem.salts + b.chem.salts) * 0.5 * vigor).min(5.0),
            };
            let hybrid_name = format!("{}x{} G{next_gen}", a.name, b.name);
            let strain = SeedStrain {
                name: hybrid_name.clone(),
                generation: next_gen,
                chem: hybrid_chem,
            };
            self.strains.insert(hybrid_name, strain.clone());
            self.splices_completed = self.splices_completed.saturating_add(1);
            Some(strain)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn seed_vault_splices_hybrids_with_vigor_endlessly() {
            let mut vault = SeedVault::default();
            vault.archive(
                "Storm-Moss",
                1,
                ChemVector {
                    lipids: 0.8,
                    alkaloids: 0.2,
                    ..Default::default()
                },
            );
            vault.archive(
                "Ash-Bean",
                2,
                ChemVector {
                    lipids: 0.2,
                    alkaloids: 0.9,
                    ..Default::default()
                },
            );

            let h1 = vault.splice("Storm-Moss", "Ash-Bean").unwrap();
            assert_eq!(h1.generation, 3);
            assert!(h1.chem.lipids > 0.5);
            assert!(h1.chem.alkaloids > 0.6);

            let h2 = vault.splice(&h1.name, "Ash-Bean").unwrap();
            assert_eq!(h2.generation, 4);
            assert!(h2.chem.alkaloids > h1.chem.alkaloids);
        }
    }
}

/// Bunker Auto-Doc, Bio-Pod & Cybernetic Implant Bench (`MedBay 1`).
///
/// RimWorld/Cyberpunk bunker medical station powered by `BaseCircuit`:
/// treats wounds, radiation, and sickness rapidly, and fabricates cybernetic
/// implants (`ReflexChip`, `SubdermalPlate`, `NightOptics`, `StormLungs`)
/// scaling stat bonuses endlessly via `implant_tier` (`1..infinity`).
pub mod bunker_medbay {
    use serde::{Deserialize, Serialize};

    /// Cybernetic implant archetype.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum ImplantKind {
        ReflexChip,
        SubdermalPlate,
        NightOptics,
        StormLungs,
    }

    /// One installed cybernetic implant.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct CyberImplant {
        pub kind: ImplantKind,
        pub implant_tier: u32,
    }

    impl CyberImplant {
        pub fn new(kind: ImplantKind, implant_tier: u32) -> Self {
            Self {
                kind,
                implant_tier: implant_tier.max(1),
            }
        }

        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.implant_tier = self.implant_tier.saturating_add(tiers);
        }

        /// Percentage stat bonus contributed by this implant (+12% base, +6% per tier).
        pub fn bonus_pct(&self) -> f32 {
            0.12 + (self.implant_tier.saturating_sub(1) as f32) * 0.06
        }
    }

    /// Powered bunker medical bay.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct MedBay {
        pub bay_tier: u32,
        pub medgel_units: f32,
        pub patients_treated: u64,
    }

    impl Default for MedBay {
        fn default() -> Self {
            Self {
                bay_tier: 1,
                medgel_units: 20.0,
                patients_treated: 0,
            }
        }
    }

    impl MedBay {
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.bay_tier = self.bay_tier.saturating_add(tiers);
        }

        /// Treat a patient when powered; returns `(hp_healed, rad_cleared)`.
        pub fn treat(&mut self, grid_powered: bool, missing_hp: f32, rad_level: f32) -> (f32, f32) {
            if !grid_powered || self.medgel_units < 1.0 {
                return (0.0, 0.0);
            }
            let mult = 1.0 + (self.bay_tier.saturating_sub(1) as f32) * 0.25;
            let heal = (35.0 * mult).min(missing_hp.max(0.0));
            let rad = (25.0 * mult).min(rad_level.max(0.0));
            self.medgel_units = (self.medgel_units - 1.0).max(0.0);
            self.patients_treated = self.patients_treated.saturating_add(1);
            (heal, rad)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn medbay_treats_when_powered_and_implants_scale_endlessly() {
            let mut bay = MedBay::default();
            assert_eq!(bay.treat(false, 80.0, 40.0), (0.0, 0.0));

            let (h1, r1) = bay.treat(true, 80.0, 40.0);
            assert_eq!(h1, 35.0);
            assert_eq!(r1, 25.0);

            bay.upgrade_incremental(4);
            let (h2, _) = bay.treat(true, 80.0, 0.0);
            assert_eq!(h2, 70.0);

            let mut chip = CyberImplant::new(ImplantKind::ReflexChip, 1);
            chip.upgrade_incremental(10);
            assert!(chip.bonus_pct() > 0.70);
        }
    }
}

/// Multi-Source Bunker Power Generators & Storm-Surge Reactors (`PowerCraft 1`).
///
/// Craftable survival generators (SolarArray, WindTurbine, BioFuelGen,
/// GeothermalTap, StormCapacitor, MicroFusion) with weather/storm/fuel
/// logic and endless incremental `gen_tier` (`1..infinity`) watt scaling.
pub mod bunker_reactor {
    use serde::{Deserialize, Serialize};

    /// Generator archetype.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum GeneratorKind {
        SolarArray,
        WindTurbine,
        BioFuelGen,
        GeothermalTap,
        StormCapacitor,
        MicroFusion,
    }

    /// One crafted bunker power generator.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct PowerGenerator {
        pub id: String,
        pub kind: GeneratorKind,
        pub gen_tier: u32,
        pub fuel_units: f32,
        pub online: bool,
    }

    impl PowerGenerator {
        pub fn build(id: impl Into<String>, kind: GeneratorKind) -> Self {
            Self {
                id: id.into(),
                kind,
                gen_tier: 1,
                fuel_units: 20.0,
                online: true,
            }
        }

        /// Endless incremental generator upgrade (+35% watt output per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.gen_tier = self.gen_tier.saturating_add(tiers);
        }

        /// Compute live watt output given current `is_day`, `wind_factor`, and `storm_active`.
        pub fn watts_now(&self, is_day: bool, wind_factor: f32, storm_active: bool) -> f32 {
            if !self.online {
                return 0.0;
            }
            let base = match self.kind {
                GeneratorKind::SolarArray => {
                    if is_day && !storm_active {
                        85.0
                    } else {
                        0.0
                    }
                }
                GeneratorKind::WindTurbine => {
                    60.0 * wind_factor.clamp(0.1, 3.0) * if storm_active { 1.8 } else { 1.0 }
                }
                GeneratorKind::BioFuelGen => {
                    if self.fuel_units > 0.0 {
                        140.0
                    } else {
                        0.0
                    }
                }
                GeneratorKind::GeothermalTap => 220.0,
                GeneratorKind::StormCapacitor => {
                    if storm_active {
                        600.0
                    } else {
                        20.0
                    }
                }
                GeneratorKind::MicroFusion => 500.0,
            };
            base * (1.0 + (self.gen_tier.saturating_sub(1) as f32) * 0.35)
        }

        pub fn tick(&mut self, dt_secs: f32) {
            if self.online && self.kind == GeneratorKind::BioFuelGen && self.fuel_units > 0.0 {
                self.fuel_units = (self.fuel_units - dt_secs * 0.04).max(0.0);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn generators_follow_weather_storm_fuel_and_scale_endlessly() {
            let solar = PowerGenerator::build("sol-1", GeneratorKind::SolarArray);
            assert!(solar.watts_now(true, 1.0, false) > 80.0);
            assert_eq!(solar.watts_now(false, 1.0, false), 0.0);

            let mut cap = PowerGenerator::build("cap-1", GeneratorKind::StormCapacitor);
            let calm = cap.watts_now(true, 1.0, false);
            let raging = cap.watts_now(true, 1.0, true);
            assert!(raging > calm * 20.0);

            cap.upgrade_incremental(5);
            assert!(cap.watts_now(true, 1.0, true) > raging * 2.5);
        }
    }
}

/// Valheim/Atlas Bunker Comfort, Furniture & Trophy Synergy (`Cozy 1`).
///
/// Computes a room's dynamic Comfort Score from unique crafted furniture
/// categories + endless `craftsmanship_tier` scaling, directly feeding
/// `craft_feel::rested_buff` for longer Rested duration, faster stamina regen,
/// and higher crafting XP!
pub mod bunker_decor {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Furniture & decor category (only the highest-tier piece per category counts,
    /// encouraging building a genuinely cozy home like Valheim).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    pub enum DecorKind {
        Bed,
        Hearth,
        Rug,
        Table,
        Chair,
        Bookshelf,
        Jukebox,
        TrophyMount,
        StormLamp,
    }

    /// One placed piece of crafted bunker furniture.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DecorItem {
        pub kind: DecorKind,
        pub label: String,
        pub craftsmanship_tier: u32,
    }

    impl DecorItem {
        /// Comfort contributed by this item: base category score + endless craftsmanship scaling.
        pub fn comfort_value(&self) -> u32 {
            let base = match self.kind {
                DecorKind::Bed | DecorKind::Hearth => 2,
                DecorKind::TrophyMount | DecorKind::StormLamp => 2,
                DecorKind::Rug
                | DecorKind::Table
                | DecorKind::Chair
                | DecorKind::Bookshelf
                | DecorKind::Jukebox => 1,
            };
            base + self.craftsmanship_tier.saturating_sub(1)
        }
    }

    /// Cozy room state tracking placed decor and computed Comfort Score.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct CozyRoom {
        pub items: Vec<DecorItem>,
    }

    impl CozyRoom {
        pub fn place(&mut self, item: DecorItem) {
            self.items.push(item);
        }

        /// Compute total Valheim-style Comfort Score (best piece per unique category,
        /// plus +1 base for being sheltered).
        pub fn comfort_score(&self) -> u32 {
            let mut best_by_kind: BTreeMap<DecorKind, u32> = BTreeMap::new();
            for item in &self.items {
                let v = item.comfort_value();
                let entry = best_by_kind.entry(item.kind).or_insert(0);
                if v > *entry {
                    *entry = v;
                }
            }
            1 + best_by_kind.values().sum::<u32>()
        }

        /// Bonus crafting XP multiplier earned while working in this room.
        pub fn xp_bonus_mult(&self) -> f32 {
            1.0 + (self.comfort_score() as f32) * 0.04
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cozy_room_deduplicates_categories_and_scales_with_craftsmanship() {
            let mut room = CozyRoom::default();
            room.place(DecorItem {
                kind: DecorKind::Rug,
                label: "Wolf Rug".into(),
                craftsmanship_tier: 1,
            });
            room.place(DecorItem {
                kind: DecorKind::Rug,
                label: "Second Rug".into(),
                craftsmanship_tier: 1,
            });
            // Duplicate tier-1 rugs do not cheese comfort.
            assert_eq!(room.comfort_score(), 2);

            // Diverse furniture + high craftsmanship tier scales comfort & XP bonus endlessly.
            room.place(DecorItem {
                kind: DecorKind::Hearth,
                label: "Masterwork Hearth".into(),
                craftsmanship_tier: 5,
            });
            room.place(DecorItem {
                kind: DecorKind::TrophyMount,
                label: "Storm Hunter Skull".into(),
                craftsmanship_tier: 8,
            });
            assert_eq!(room.comfort_score(), 1 + 1 + 6 + 9);
            assert!(room.xp_bonus_mult() > 1.65);
        }
    }
}

/// One-Click Bunker Armory Loadout Lockers & Auto-Restock (`Armory 1`).
///
/// Store named full-kit presets ("Storm-Raid", "Stealth-Heist", "Monument-Breach")
/// on bunker mannequins, swap loadouts instantaneously, and auto-restock
/// consumables from `LogisticsNetwork` with endless `armory_tier` scaling.
pub mod bunker_armory {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    use crate::bunker_logistics::LogisticsNetwork;

    /// One saved gear & consumable loadout preset.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct LoadoutPreset {
        pub name: String,
        pub weapon: String,
        pub armor: String,
        pub desired_consumables: BTreeMap<String, u32>,
    }

    /// Bunker armory locker station.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct ArmoryLocker {
        pub armory_tier: u32,
        pub presets: Vec<LoadoutPreset>,
        pub swaps_completed: u64,
    }

    impl Default for ArmoryLocker {
        fn default() -> Self {
            Self {
                armory_tier: 1,
                presets: Vec::new(),
                swaps_completed: 0,
            }
        }
    }

    impl ArmoryLocker {
        /// Endless incremental armory upgrade (+2 preset slots & faster auto-repair per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.armory_tier = self.armory_tier.saturating_add(tiers);
        }

        pub fn max_presets(&self) -> usize {
            3 + (self.armory_tier.saturating_sub(1) as usize) * 2
        }

        pub fn save_preset(&mut self, preset: LoadoutPreset) -> bool {
            if self.presets.len() >= self.max_presets() {
                return false;
            }
            self.presets.push(preset);
            true
        }

        /// Equip preset `name` and auto-restock its consumables from `source_vault` in `LogisticsNetwork`.
        /// Returns map of restocked item quantities.
        pub fn equip_and_restock(
            &mut self,
            name: &str,
            source_vault: &str,
            net: &mut LogisticsNetwork,
        ) -> Option<BTreeMap<String, u32>> {
            let preset = self.presets.iter().find(|p| p.name == name)?.clone();
            self.swaps_completed = self.swaps_completed.saturating_add(1);
            let mut restocked = BTreeMap::new();
            for (item, &want) in &preset.desired_consumables {
                let avail = net.count(source_vault, item);
                let take = want.min(avail);
                if take > 0 {
                    if let Some(inv) = net.inventories.get_mut(source_vault)
                        && let Some(slot) = inv.get_mut(item)
                    {
                        *slot -= take;
                    }
                    restocked.insert(item.clone(), take);
                }
            }
            Some(restocked)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn armory_locker_auto_restocks_from_logistics_and_scales_slots() {
            let mut net = LogisticsNetwork::default();
            net.deposit("armory", "shotgun_shell", 30);
            net.deposit("armory", "bandage", 10);

            let mut locker = ArmoryLocker::default();
            let mut want = BTreeMap::new();
            want.insert("shotgun_shell".into(), 12);
            want.insert("bandage".into(), 4);
            assert!(locker.save_preset(LoadoutPreset {
                name: "Storm-Raid".into(),
                weapon: "Pipe Shotgun".into(),
                armor: "Road Sign Vest".into(),
                desired_consumables: want,
            }));

            let kit = locker
                .equip_and_restock("Storm-Raid", "armory", &mut net)
                .unwrap();
            assert_eq!(kit["shotgun_shell"], 12);
            assert_eq!(kit["bandage"], 4);
            assert_eq!(net.count("armory", "shotgun_shell"), 18);

            locker.upgrade_incremental(5);
            assert_eq!(locker.max_presets(), 13);
        }
    }
}

/// Automated Bunker Vending Machine & Player Trade Kiosk (`Vending 1`).
///
/// Rust/Atlas player-run automated shop: stock crafted heirlooms, Gen-N crops,
/// or cross-species alchemy balms into a bunker kiosk so autonomous NPCs and
/// rival traders buy while you are out scavenging, scaling shop reputation and
/// price premiums endlessly via `shop_tier` (`1..infinity`).
pub mod bunker_vending {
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
        pub fn sell_to_npc(
            &mut self,
            item: &str,
            wanted_qty: u32,
            buyer_budget: u32,
        ) -> (u32, u32) {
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
}

/// Powered 3D Nano-Fabricator & Blueprint Duplicator (`Printer 1`).
///
/// Takes any unlocked item from `BlueprintTable` (`SalvageBP 1`) plus raw
/// feedstock and prints exact copies inside your bunker while powered by
/// `BaseCircuit`, scaling print speed & material efficiency endlessly via
/// `printer_tier` (`1..infinity`).
pub mod bunker_printer {
    use serde::{Deserialize, Serialize};

    use crate::salvage_blueprint::BlueprintTable;

    /// Active 3D print job.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct PrintJob {
        pub item_id: String,
        pub total_secs: f32,
        pub progress_secs: f32,
        pub quality_mult: f32,
    }

    /// Powered bunker 3D fabricator.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct NanoPrinter {
        pub id: String,
        pub printer_tier: u32,
        pub feedstock_units: u32,
        pub current_job: Option<PrintJob>,
        pub completed_prints: Vec<(String, f32)>,
    }

    impl NanoPrinter {
        pub fn new(id: impl Into<String>) -> Self {
            Self {
                id: id.into(),
                printer_tier: 1,
                feedstock_units: 0,
                current_job: None,
                completed_prints: Vec::new(),
            }
        }

        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.printer_tier = self.printer_tier.saturating_add(tiers);
        }

        pub fn speed_mult(&self) -> f32 {
            1.0 + (self.printer_tier.saturating_sub(1) as f32) * 0.25
        }

        /// Queue a print job for `item_id` if unlocked in `BlueprintTable` and feedstock suffices.
        pub fn start_print(
            &mut self,
            item_id: &str,
            base_cost: u32,
            base_secs: f32,
            table: &BlueprintTable,
        ) -> bool {
            if self.current_job.is_some() {
                return false;
            }
            let unlocked = table.entries.get(item_id).is_some_and(|e| e.unlocked);
            if !unlocked || self.feedstock_units < base_cost {
                return false;
            }
            self.feedstock_units -= base_cost;
            let q = table.stat_mult(item_id)
                * (1.0 + (self.printer_tier.saturating_sub(1) as f32) * 0.03);
            self.current_job = Some(PrintJob {
                item_id: item_id.to_string(),
                total_secs: base_secs.max(1.0),
                progress_secs: 0.0,
                quality_mult: q,
            });
            true
        }

        /// Advance printing by `dt_secs` when grid-powered. Returns `Some((item_id, quality_mult))` on finish.
        pub fn tick(&mut self, dt_secs: f32, grid_powered: bool) -> Option<(String, f32)> {
            if !grid_powered {
                return None;
            }
            let speed = self.speed_mult();
            let done = if let Some(job) = self.current_job.as_mut() {
                job.progress_secs += dt_secs * speed;
                job.progress_secs >= job.total_secs
            } else {
                false
            };
            if done && let Some(job) = self.current_job.take() {
                let res = (job.item_id, job.quality_mult);
                self.completed_prints.push(res.clone());
                Some(res)
            } else {
                None
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn nano_printer_requires_unlocked_blueprint_and_scales_endlessly() {
            let mut table = BlueprintTable::default();
            let mut printer = NanoPrinter::new("print-1");
            printer.feedstock_units = 50;

            // Cannot print locked item.
            assert!(!printer.start_print("xeno_rifle", 10, 20.0, &table));

            // Unlock blueprint via dismantle, upgrade printer, then print!
            for _ in 0..4 {
                table.dismantle("xeno_rifle", 2, 2);
            }
            printer.upgrade_incremental(4);
            assert!(printer.start_print("xeno_rifle", 10, 20.0, &table));
            assert!(printer.tick(25.0, false).is_none());

            let (id, q) = printer
                .tick(10.0, true)
                .expect("upgraded printer should finish in 10s");
            assert_eq!(id, "xeno_rifle");
            assert!(q > 1.10);
        }
    }
}

/// Automated Bunker Factory Assembler & Endless Overclock Queue (`Factory 1`).
///
/// Factorio/Satisfactory-lite automated fabrication powered by `BaseCircuit`
/// and fed by `LogisticsNetwork`: pull raw inputs from a bunker vault,
/// assemble any target item on a timer, and scale speed endlessly via
/// `assembler_tier` (`1..infinity`).
pub mod bunker_workshop {
    use serde::{Deserialize, Serialize};

    use crate::bunker_logistics::LogisticsNetwork;

    /// One automated fabrication recipe.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct AutoRecipe {
        pub input_item: String,
        pub input_qty: u32,
        pub output_item: String,
        pub output_qty: u32,
        pub craft_secs: f32,
    }

    /// One powered bunker auto-assembler.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct AutoAssembler {
        pub id: String,
        pub source_vault: String,
        pub target_vault: String,
        pub assembler_tier: u32,
        pub progress_secs: f32,
        pub total_crafted: u64,
        pub recipe: AutoRecipe,
    }

    impl AutoAssembler {
        pub fn new(
            id: impl Into<String>,
            source_vault: impl Into<String>,
            target_vault: impl Into<String>,
            recipe: AutoRecipe,
        ) -> Self {
            Self {
                id: id.into(),
                source_vault: source_vault.into(),
                target_vault: target_vault.into(),
                assembler_tier: 1,
                progress_secs: 0.0,
                total_crafted: 0,
                recipe,
            }
        }

        /// Endless incremental speed upgrade (+30% craft speed per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.assembler_tier = self.assembler_tier.saturating_add(tiers);
        }

        pub fn speed_mult(&self) -> f32 {
            1.0 + (self.assembler_tier.saturating_sub(1) as f32) * 0.30
        }

        /// Advance fabrication by `dt_secs` if grid-powered and `source_vault` holds enough inputs.
        /// Returns number of output items deposited into `target_vault`.
        pub fn tick(
            &mut self,
            dt_secs: f32,
            grid_powered: bool,
            net: &mut LogisticsNetwork,
        ) -> u32 {
            if !grid_powered {
                return 0;
            }
            let avail = net.count(&self.source_vault, &self.recipe.input_item);
            if avail < self.recipe.input_qty {
                return 0;
            }
            self.progress_secs += dt_secs * self.speed_mult();
            let mut produced = 0;
            while self.progress_secs >= self.recipe.craft_secs {
                let cur = net.count(&self.source_vault, &self.recipe.input_item);
                if cur < self.recipe.input_qty {
                    break;
                }
                if let Some(inv) = net.inventories.get_mut(&self.source_vault)
                    && let Some(slot) = inv.get_mut(&self.recipe.input_item)
                {
                    *slot -= self.recipe.input_qty;
                }
                net.deposit(
                    &self.target_vault,
                    &self.recipe.output_item,
                    self.recipe.output_qty,
                );
                self.progress_secs -= self.recipe.craft_secs;
                self.total_crafted = self
                    .total_crafted
                    .saturating_add(u64::from(self.recipe.output_qty));
                produced += self.recipe.output_qty;
            }
            produced
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn auto_assembler_pulls_from_logistics_and_scales_endlessly() {
            let mut net = LogisticsNetwork::default();
            net.deposit("ammo-vault", "sulfur", 20);

            let mut fab = AutoAssembler::new(
                "fab-1",
                "ammo-vault",
                "armory",
                AutoRecipe {
                    input_item: "sulfur".into(),
                    input_qty: 2,
                    output_item: "shotgun_shell".into(),
                    output_qty: 6,
                    craft_secs: 10.0,
                },
            );

            assert_eq!(fab.tick(10.0, false, &mut net), 0);
            assert_eq!(fab.tick(10.0, true, &mut net), 6);
            assert_eq!(net.count("armory", "shotgun_shell"), 6);

            fab.upgrade_incremental(10);
            let fast = fab.tick(10.0, true, &mut net);
            assert!(fast >= 24);
        }
    }
}

/// Bunker Hydroponics & Selective-Breeding Crop Genetics (`Hydro 1`).
///
/// Underground food & biochemical cultivation powered by `BaseCircuit` lamps:
/// grows any `ForageSpecimen` safely inside the bunker during killing/wiping
/// storms, and supports endless selective breeding (`generation: 1..infinity`)
/// so each harvest yields stronger `ChemVector` potency and higher biomass.
pub mod bunker_hydro {
    use serde::{Deserialize, Serialize};

    use crate::drug_economy::ChemVector;

    /// One underground hydroponic planter bed.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct HydroBed {
        pub bed_id: String,
        pub species_name: String,
        pub generation: u32,
        pub chem: ChemVector,
        pub growth: f32,
        pub water_litres: f32,
        pub fertilizer_level: u32,
        pub watts_required: f32,
    }

    /// Output harvested from a mature hydroponic bed.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct HydroHarvest {
        pub species_name: String,
        pub generation: u32,
        pub yield_units: u32,
        pub chem: ChemVector,
        pub next_gen_seed: u32,
    }

    impl HydroBed {
        pub fn plant(
            bed_id: impl Into<String>,
            species_name: impl Into<String>,
            chem: ChemVector,
            generation: u32,
        ) -> Self {
            Self {
                bed_id: bed_id.into(),
                species_name: species_name.into(),
                generation: generation.max(1),
                chem,
                growth: 0.0,
                water_litres: 5.0,
                fertilizer_level: 0,
                watts_required: 18.0,
            }
        }

        /// Add water and optional compost/fertilizer boost (endlessly stackable).
        pub fn tend(&mut self, water_litres: f32, fertilizer_boost: u32) {
            self.water_litres = (self.water_litres + water_litres.max(0.0)).min(25.0);
            self.fertilizer_level = self.fertilizer_level.saturating_add(fertilizer_boost);
        }

        /// Advance growth by `dt_secs` when hydro-lamps are powered and water is available.
        pub fn tick(&mut self, dt_secs: f32, lamp_powered: bool) {
            if !lamp_powered || self.water_litres <= 0.01 || self.growth >= 1.0 {
                return;
            }
            let speed_mult = 1.0
                + (self.fertilizer_level as f32) * 0.12
                + (self.generation.saturating_sub(1) as f32) * 0.03;
            let delta = (dt_secs / 120.0) * speed_mult;
            self.growth = (self.growth + delta).min(1.0);
            self.water_litres = (self.water_litres - dt_secs * 0.015).max(0.0);
        }

        /// Harvest a mature bed (`growth >= 1.0`), producing biomass + a selectively bred
        /// `generation + 1` seed with +6% richer active compounds and cleaner sulfur profile.
        pub fn harvest(&mut self) -> Option<HydroHarvest> {
            if self.growth < 1.0 {
                return None;
            }
            let yield_units = 2 + (self.generation / 2) + (self.fertilizer_level / 2);
            let next_gen = self.generation.saturating_add(1);
            let bred_chem = ChemVector {
                lipids: (self.chem.lipids * 1.06).min(5.0),
                alkaloids: (self.chem.alkaloids * 1.05).min(5.0),
                hormones: (self.chem.hormones * 1.05).min(5.0),
                sulfur: (self.chem.sulfur * 0.96).max(0.0),
                salts: (self.chem.salts * 1.04).min(5.0),
            };
            let harvest = HydroHarvest {
                species_name: self.species_name.clone(),
                generation: self.generation,
                yield_units,
                chem: self.chem,
                next_gen_seed: next_gen,
            };
            self.generation = next_gen;
            self.chem = bred_chem;
            self.growth = 0.0;
            Some(harvest)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn hydroponics_requires_power_and_selectively_breeds_endlessly() {
            let base_chem = ChemVector {
                lipids: 0.6,
                alkaloids: 0.4,
                hormones: 0.2,
                sulfur: 0.3,
                salts: 0.25,
            };
            let mut bed = HydroBed::plant("hydro-1", "Storm-Moss", base_chem, 1);

            // Unpowered lamps do not grow crops.
            bed.tick(200.0, false);
            assert_eq!(bed.growth, 0.0);

            // Powered + fertilized grows to maturity and breeds stronger generations.
            bed.tend(10.0, 4);
            bed.tick(120.0, true);
            let h1 = bed.harvest().expect("bed should be mature");
            assert_eq!(h1.generation, 1);
            assert_eq!(h1.next_gen_seed, 2);
            assert!(bed.chem.lipids > base_chem.lipids);
            assert!(bed.chem.sulfur < base_chem.sulfur);
        }
    }
}

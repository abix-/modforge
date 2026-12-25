//! Consolidated domain cluster `conflict_and_storm_systems` (`Cohesion-4`).
//! Preserves identical public module paths via `pub use` in `lib.rs`.

/// Craftable Bunker Weather Radar & Storm Forecast Dish (`Forecast 1`).
///
/// Powered rooftop barometer/radar that extends storm warning lead-time,
/// passively decodes unknown incoming storm signatures (`Storm Gen 2`), and
/// pinpoints storm-born rare crystal/drone drops, scaling endlessly via
/// `radar_tier` (`1..infinity`).
pub mod storm_weather_vane {
    use serde::{Deserialize, Serialize};

    /// Powered bunker storm forecast radar.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct StormRadar {
        pub id: String,
        pub radar_tier: u32,
        pub decode_progress: f32,
        pub storms_decoded: u32,
    }

    impl StormRadar {
        pub fn new(id: impl Into<String>) -> Self {
            Self {
                id: id.into(),
                radar_tier: 1,
                decode_progress: 0.0,
                storms_decoded: 0,
            }
        }

        /// Endless incremental radar upgrade (+25% decode speed & +15s warning lead-time per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.radar_tier = self.radar_tier.saturating_add(tiers);
        }

        /// Extra advance warning seconds before a storm hits.
        pub fn extra_warning_secs(&self) -> f32 {
            15.0 * (self.radar_tier as f32)
        }

        /// Crystal/drone drop scan range in metres.
        pub fn drop_scan_range_m(&self) -> f32 {
            180.0 * (1.0 + (self.radar_tier.saturating_sub(1) as f32) * 0.30)
        }

        /// Advance passive storm signature decoding while powered; returns `true` when decoded!
        pub fn tick_decode(&mut self, dt_secs: f32, grid_powered: bool) -> bool {
            if !grid_powered {
                return false;
            }
            let speed = 1.0 + (self.radar_tier.saturating_sub(1) as f32) * 0.25;
            self.decode_progress += (dt_secs / 60.0) * speed;
            if self.decode_progress >= 1.0 {
                self.decode_progress = 0.0;
                self.storms_decoded = self.storms_decoded.saturating_add(1);
                true
            } else {
                false
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn storm_radar_decodes_when_powered_and_scales_warning_endlessly() {
            let mut radar = StormRadar::new("radar-1");
            assert!(!radar.tick_decode(60.0, false));
            assert!(radar.tick_decode(60.0, true));
            assert_eq!(radar.storms_decoded, 1);

            radar.upgrade_incremental(4);
            assert!(radar.extra_warning_secs() >= 75.0);
            assert!(radar.drop_scan_range_m() > 380.0);
            assert!(radar.tick_decode(30.0, true));
        }
    }
}

/// Diablo-2-style stacked storm affix composer (`storm_composer.rs`).
///
/// Composes all 10 storm effects (`Storm effect 1-10`: Bounty, Shuffle, Rot,
/// Arrival, Static, Forgetting, Changing, Hunting, Deep, Wipe) and stacks
/// additional affixes endlessly as storm count rises (`1..infinity`).
pub mod storm_composer {
    use serde::{Deserialize, Serialize};

    /// Individual storm effect affix.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum StormAffix {
        Bounty,
        Shuffle,
        Rot,
        Arrival,
        Static,
        Forgetting,
        Changing,
        Hunting,
        Deep,
        Wipe,
    }

    const ALL_AFFIXES: [StormAffix; 10] = [
        StormAffix::Bounty,
        StormAffix::Shuffle,
        StormAffix::Rot,
        StormAffix::Arrival,
        StormAffix::Static,
        StormAffix::Forgetting,
        StormAffix::Changing,
        StormAffix::Hunting,
        StormAffix::Deep,
        StormAffix::Wipe,
    ];

    /// A composed storm with `1..N` stacked affixes and an endless intensity multiplier.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct StackedStorm {
        pub storm_number: u32,
        pub affixes: Vec<StormAffix>,
        pub intensity_mult: f32,
    }

    impl StackedStorm {
        /// Deterministically compose a storm for `storm_number` (`1..infinity`),
        /// stacking more affixes on later storms like Diablo 2 rare modifiers.
        pub fn roll(seed: u64, storm_number: u32) -> Self {
            let n = storm_number.max(1);
            let affix_count = (1 + (n / 3)).min(5) as usize;
            let mut affixes = Vec::with_capacity(affix_count);
            for k in 0..affix_count {
                let h = crate::ground::tile_hash(seed ^ 0x570A_A01F, (n as i32, k as i32), 0xA11F);
                let pick = ALL_AFFIXES[(h as usize) % ALL_AFFIXES.len()];
                if !affixes.contains(&pick) {
                    affixes.push(pick);
                }
            }
            Self {
                storm_number: n,
                affixes,
                intensity_mult: 1.0 + (n - 1) as f32 * 0.22,
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn later_storms_stack_multiple_affixes_and_scale_intensity() {
            let early = StackedStorm::roll(77, 1);
            let late = StackedStorm::roll(77, 12);
            assert_eq!(early.affixes.len(), 1);
            assert!(late.affixes.len() >= 2);
            assert!(late.intensity_mult > early.intensity_mult);
        }
    }
}

/// Living weather & seasonal flora ecology (`weather_ecology.rs`).
///
/// Connects weather (rain, drought, cold snap, storms) to `modforge::grow`
/// soil moisture, plant vigor, seasonal foliage tint, and post-storm regrowth.
pub mod weather_ecology {
    use serde::{Deserialize, Serialize};

    /// Four seasons cycling smoothly across simulation days.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Season {
        Spring,
        Summer,
        Autumn,
        Winter,
    }

    /// World-level soil and seasonal flora state.
    #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
    pub struct WeatherEcology {
        pub soil_moisture: f32,
        pub season: Season,
        pub day_of_year: u32,
        pub days_per_season: u32,
    }

    impl Default for WeatherEcology {
        fn default() -> Self {
            Self {
                soil_moisture: 0.65,
                season: Season::Spring,
                day_of_year: 0,
                days_per_season: 14,
            }
        }
    }

    impl WeatherEcology {
        /// Step ecology by one day given precipitation (`0.0..1.0`) and heat (`0.0..1.0`).
        pub fn step_day(&mut self, rain_intensity: f32, heat_stress: f32) {
            self.day_of_year = self.day_of_year.wrapping_add(1);
            let idx = (self.day_of_year / self.days_per_season.max(1)) % 4;
            self.season = match idx {
                0 => Season::Spring,
                1 => Season::Summer,
                2 => Season::Autumn,
                _ => Season::Winter,
            };
            self.soil_moisture =
                (self.soil_moisture + rain_intensity * 0.35 - 0.08 - heat_stress * 0.18)
                    .clamp(0.05, 1.0);
        }

        /// Unified growth vigor multiplier fed into `modforge::grow::PlantInstance::vigor`.
        pub fn plant_vigor(&self) -> f32 {
            let season_mult = match self.season {
                Season::Spring => 1.35,
                Season::Summer => 1.15,
                Season::Autumn => 0.75,
                Season::Winter => 0.30,
            };
            let moisture_mult = 0.45 + self.soil_moisture * 1.15;
            (season_mult * moisture_mult).clamp(0.15, 2.2)
        }

        /// Seasonal foliage RGB multiplier for trees and bushes.
        pub fn foliage_tint(&self) -> [f32; 3] {
            match self.season {
                Season::Spring => [0.92, 1.08, 0.90],
                Season::Summer => [1.00, 1.00, 0.96],
                Season::Autumn => [1.18, 0.88, 0.58],
                Season::Winter => [0.78, 0.84, 0.92],
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn rain_boosts_vigor_and_seasons_rotate() {
            let mut eco = WeatherEcology::default();
            let dry_v = eco.plant_vigor();
            eco.step_day(1.0, 0.0);
            assert!(eco.plant_vigor() > dry_v);
            for _ in 0..30 {
                eco.step_day(0.2, 0.2);
            }
            assert_eq!(eco.season, Season::Autumn);
        }
    }
}

/// Layered Survival Insulation, Hazmat & Storm-Suit Crafting (`Suit 1`).
///
/// Craft and endlessly upgrade modular hazard linings (Thermal, Radiation,
/// BioFilter, ShockGround, StormWeave) on any outfit, dynamically computing
/// damage mitigation against cold, heat, fallout, toxin, and storm fronts.
pub mod weather_gear {
    use serde::{Deserialize, Serialize};

    /// Environmental hazard type.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum HazardKind {
        Cold,
        Heat,
        Radiation,
        Toxin,
        StormShock,
    }

    /// One crafted protective lining installed in a survival suit.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SuitLayer {
        pub hazard: HazardKind,
        pub label: String,
        pub layer_tier: u32,
    }

    impl SuitLayer {
        /// Asymptotic mitigation from 0.25 at tier 1 up to 0.96 at high tiers (endless scaling).
        pub fn mitigation(&self) -> f32 {
            let t = self.layer_tier.max(1) as f32;
            (1.0 - 0.75 / (1.0 + (t - 1.0) * 0.22)).min(0.96)
        }

        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.layer_tier = self.layer_tier.saturating_add(tiers);
        }
    }

    /// Complete layered survival suit.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct SurvivalSuit {
        pub name: String,
        pub layers: Vec<SuitLayer>,
    }

    impl SurvivalSuit {
        pub fn new(name: impl Into<String>) -> Self {
            Self {
                name: name.into(),
                layers: Vec::new(),
            }
        }

        pub fn install(&mut self, layer: SuitLayer) {
            self.layers.push(layer);
        }

        /// Combined mitigation against `hazard` (multiplicative stacking, capped at 0.98).
        pub fn mitigation_for(&self, hazard: HazardKind) -> f32 {
            let pass_through = self
                .layers
                .iter()
                .filter(|l| l.hazard == hazard)
                .fold(1.0_f32, |acc, l| acc * (1.0 - l.mitigation()));
            (1.0 - pass_through).min(0.98)
        }

        /// Apply suit protection to incoming environmental damage.
        pub fn filter_damage(&self, hazard: HazardKind, raw_damage: f32) -> f32 {
            raw_damage * (1.0 - self.mitigation_for(hazard))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn layered_storm_suit_mitigates_and_scales_endlessly() {
            let mut suit = SurvivalSuit::new("Vanguard Storm-Rig");
            suit.install(SuitLayer {
                hazard: HazardKind::Radiation,
                label: "Lead Weave".into(),
                layer_tier: 1,
            });
            let dmg_t1 = suit.filter_damage(HazardKind::Radiation, 100.0);
            assert!((dmg_t1 - 75.0).abs() < 1.0);

            suit.layers[0].upgrade_incremental(12);
            let dmg_t13 = suit.filter_damage(HazardKind::Radiation, 100.0);
            assert!(dmg_t13 < 25.0);

            // Uncovered hazard still deals full damage.
            assert_eq!(suit.filter_damage(HazardKind::Cold, 40.0), 40.0);
        }
    }
}

/// Geo-Engineering, Storm Dampeners & Alien Weather Towers (`weather_control.rs`).
///
/// Pure engine-agnostic atmospheric control layer: factions construct power-hungry
/// storm dampener pylons to shield a district or alien weather arrays to steer
/// storms toward rival bunkers.
pub mod weather_control {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Role of a weather-control structure.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum WeatherArrayKind {
        StormDampener,
        LightningAttractor,
        StormWeaponizer,
    }

    /// One deployed atmospheric control array.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct WeatherArray {
        pub id: u64,
        pub owner: String,
        pub district: String,
        pub kind: WeatherArrayKind,
        pub power_output: f32,
        pub online: bool,
    }

    /// Complete weather-control grid.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct WeatherControlGrid {
        pub next_id: u64,
        pub arrays: BTreeMap<u64, WeatherArray>,
    }

    impl WeatherControlGrid {
        pub fn build_array(
            &mut self,
            owner: impl Into<String>,
            district: impl Into<String>,
            kind: WeatherArrayKind,
            power_output: f32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.arrays.insert(
                id,
                WeatherArray {
                    id,
                    owner: owner.into(),
                    district: district.into(),
                    kind,
                    power_output: power_output.clamp(0.1, 1.0),
                    online: true,
                },
            );
            id
        }

        pub fn set_online(&mut self, id: u64, online: bool) {
            if let Some(a) = self.arrays.get_mut(&id) {
                a.online = online;
            }
        }

        /// Compute the net storm severity multiplier for `district` (0.25..=2.0).
        pub fn district_storm_multiplier(&self, district: &str) -> f32 {
            let mut mult = 1.0f32;
            for a in self.arrays.values() {
                if !a.online || a.district != district {
                    continue;
                }
                match a.kind {
                    WeatherArrayKind::StormDampener => mult -= a.power_output * 0.5,
                    WeatherArrayKind::StormWeaponizer => mult += a.power_output * 0.6,
                    WeatherArrayKind::LightningAttractor => {}
                }
            }
            mult.clamp(0.25, 2.0)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn storm_dampeners_soften_storms_and_weaponizers_amplify_them() {
            let mut grid = WeatherControlGrid::default();
            let d = grid.build_array("player", "town", WeatherArrayKind::StormDampener, 0.8);
            assert!(grid.district_storm_multiplier("town") < 0.7);

            let _w = grid.build_array(
                "alien_network",
                "bunker_east",
                WeatherArrayKind::StormWeaponizer,
                1.0,
            );
            assert!(grid.district_storm_multiplier("bunker_east") >= 1.5);

            grid.set_online(d, false);
            assert!((grid.district_storm_multiplier("town") - 1.0).abs() < 1e-5);
        }
    }
}

/// Post-Storm Refugees, Shelters, Rationing & Humanitarian Aid (`disaster_relief.rs`).
///
/// Pure engine-agnostic crisis relief layer: wiping/killing storms displace
/// survivors who seek shelter at bunkers and towns; admitting them grows
/// population and public goodwill at the cost of daily rations.
pub mod disaster_relief {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One displaced refugee group seeking shelter.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct RefugeeWave {
        pub id: u64,
        pub origin: String,
        pub headcount: u32,
        pub skilled_workers: u32,
        pub settled_in: Option<String>,
    }

    /// Complete disaster-relief & shelter ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct ReliefBoard {
        pub next_id: u64,
        pub waves: BTreeMap<u64, RefugeeWave>,
        /// Faction -> cumulative humanitarian goodwill score.
        pub goodwill: BTreeMap<String, f32>,
    }

    impl ReliefBoard {
        pub fn spawn_wave(
            &mut self,
            origin: impl Into<String>,
            headcount: u32,
            skilled_workers: u32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.waves.insert(
                id,
                RefugeeWave {
                    id,
                    origin: origin.into(),
                    headcount: headcount.max(1),
                    skilled_workers: skilled_workers.min(headcount.max(1)),
                    settled_in: None,
                },
            );
            id
        }

        /// Admit a refugee wave into `host_faction`, returning `(admitted_people, daily_ration_cost)`.
        pub fn admit_wave(&mut self, wave_id: u64, host_faction: &str) -> Option<(u32, u32)> {
            let w = self.waves.get_mut(&wave_id)?;
            if w.settled_in.is_some() {
                return None;
            }
            w.settled_in = Some(host_faction.to_string());
            let gw = self.goodwill.entry(host_faction.to_string()).or_insert(0.0);
            *gw += w.headcount as f32 * 0.5;
            Some((w.headcount, w.headcount * 2))
        }

        /// Turn away a refugee wave, hurting humanitarian goodwill.
        pub fn turn_away(&mut self, wave_id: u64, refuser_faction: &str) -> bool {
            let Some(w) = self.waves.get(&wave_id) else {
                return false;
            };
            if w.settled_in.is_some() {
                return false;
            }
            let gw = self
                .goodwill
                .entry(refuser_faction.to_string())
                .or_insert(0.0);
            *gw -= w.headcount as f32 * 0.4;
            true
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn refugee_waves_boost_goodwill_when_admitted_and_penalize_refusal() {
            let mut relief = ReliefBoard::default();
            let w1 = relief.spawn_wave("outer_suburb", 10, 4);
            assert!(relief.turn_away(w1, "raider_clan"));
            assert!(relief.goodwill["raider_clan"] < 0.0);

            let (count, rations) = relief.admit_wave(w1, "player").unwrap();
            assert_eq!(count, 10);
            assert_eq!(rations, 20);
            assert!(relief.goodwill["player"] > 0.0);
        }
    }
}

/// Multi-role NPC tactical siege & raid coordination (`tactical_siege.rs`).
///
/// Covers `Events 4`: coordinated siege campers watching exits, sappers digging
/// or breaching walls, and power-cutters sabotaging lights/generators.
pub mod tactical_siege {
    use serde::{Deserialize, Serialize};

    /// Tactical role assigned to an attacking NPC during an event raid.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum RaidRole {
        SiegeCamper,
        Sapper,
        PowerSaboteur,
        AssaultFlanker,
    }

    /// One coordinated raid squad targeting a bunker or compound.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SiegeSquad {
        pub target_bunker: String,
        pub tier: u32,
        pub roles: Vec<(u64, RaidRole)>,
        pub wall_breach_pct: f32,
        pub power_cut: bool,
    }

    impl SiegeSquad {
        /// Assemble a balanced raid squad for `tier` (`1..infinity`).
        pub fn form(target_bunker: impl Into<String>, tier: u32, member_ids: &[u64]) -> Self {
            let cycle = [
                RaidRole::SiegeCamper,
                RaidRole::Sapper,
                RaidRole::PowerSaboteur,
                RaidRole::AssaultFlanker,
            ];
            let roles = member_ids
                .iter()
                .enumerate()
                .map(|(i, &id)| (id, cycle[i % cycle.len()]))
                .collect();
            Self {
                target_bunker: target_bunker.into(),
                tier: tier.max(1),
                roles,
                wall_breach_pct: 0.0,
                power_cut: false,
            }
        }

        /// Tick siege operations: sappers advance breach progress, saboteurs cut power.
        pub fn tick(&mut self, dt_secs: f32) -> bool {
            let sappers = self
                .roles
                .iter()
                .filter(|(_, r)| *r == RaidRole::Sapper)
                .count() as f32;
            if sappers > 0.0 {
                self.wall_breach_pct = (self.wall_breach_pct
                    + sappers * dt_secs * 0.04 * (1.0 + self.tier as f32 * 0.1))
                    .min(1.0);
            }
            if self
                .roles
                .iter()
                .any(|(_, r)| *r == RaidRole::PowerSaboteur)
                && self.wall_breach_pct >= 0.4
            {
                self.power_cut = true;
            }
            self.wall_breach_pct >= 1.0
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn siege_squad_coordinates_sappers_and_power_sabotage() {
            let mut sq = SiegeSquad::form("player", 3, &[10, 11, 12, 13]);
            assert!(!sq.tick(5.0));
            assert!(sq.tick(25.0));
            assert!(sq.power_cut);
        }
    }
}

/// Sekiro / Smash-Bros Posture-Break, Guard-Crush & Execution Finishers (`Finisher 1`).
///
/// Tracks enemy posture/stagger buildup from melee combos, Perfect Parries,
/// and heavy hits. Breaking posture opens a vulnerable execution window with
/// massive Smash-Bros launch knockback, Style Meter bonus, and guaranteed
/// bonus loot scaling endlessly with `weapon_tier`.
pub mod combat_finishers {
    use serde::{Deserialize, Serialize};

    /// Per-target posture/stagger state.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct PostureState {
        pub current: f32,
        pub max: f32,
        pub staggered_secs: f32,
    }

    impl PostureState {
        pub fn new(max: f32) -> Self {
            Self {
                current: 0.0,
                max: max.max(10.0),
                staggered_secs: 0.0,
            }
        }

        pub fn is_staggered(&self) -> bool {
            self.staggered_secs > 0.0
        }

        /// Apply posture pressure (e.g. from a Perfect Parry or heavy combo hit).
        /// Returns `true` if this hit just triggered a posture break!
        pub fn apply_pressure(&mut self, amount: f32) -> bool {
            if self.is_staggered() {
                return false;
            }
            self.current = (self.current + amount.max(0.0)).min(self.max);
            if self.current >= self.max {
                self.current = 0.0;
                self.staggered_secs = 2.0;
                true
            } else {
                false
            }
        }

        /// Decay posture slowly while not staggered, or tick down stagger window.
        pub fn tick(&mut self, dt_secs: f32) {
            if self.staggered_secs > 0.0 {
                self.staggered_secs = (self.staggered_secs - dt_secs).max(0.0);
            } else {
                self.current = (self.current - dt_secs * 8.0).max(0.0);
            }
        }
    }

    /// Resolution of executing a staggered target.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct FinisherResult {
        pub damage: f32,
        pub smash_launch: f32,
        pub style_points: f32,
        pub camera_trauma: f32,
    }

    /// Execute a staggered target with a weapon of `base_damage` and endless `weapon_tier`.
    pub fn execute_finisher(
        posture: &mut PostureState,
        base_damage: f32,
        weapon_tier: u32,
    ) -> Option<FinisherResult> {
        if !posture.is_staggered() {
            return None;
        }
        posture.staggered_secs = 0.0;
        let tier_mult = 1.0 + (weapon_tier.saturating_sub(1) as f32) * 0.15;
        Some(FinisherResult {
            damage: base_damage * 2.8 * tier_mult,
            smash_launch: 3.4 * (1.0 + (weapon_tier.saturating_sub(1) as f32) * 0.05),
            style_points: 65.0,
            camera_trauma: 0.78,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn posture_break_opens_sekiro_finisher_and_scales_endlessly() {
            let mut p = PostureState::new(100.0);
            assert!(!p.apply_pressure(60.0));
            assert!(execute_finisher(&mut p, 30.0, 1).is_none());

            assert!(p.apply_pressure(45.0));
            assert!(p.is_staggered());

            let fin =
                execute_finisher(&mut p, 30.0, 5).expect("staggered target should be executable");
            assert!(fin.damage > 130.0);
            assert!(fin.smash_launch > 3.5);
            assert!(!p.is_staggered());
        }
    }
}

/// Stealth Takedowns, Backstabs & Distraction Lures (`stealth_takedown.rs`).
///
/// Pure engine-agnostic stealth-fun layer (FUN 10):
/// - **Easy to play:** Approaching an unaware target from behind enables a
///   silent takedown (`2.2x` backstab or instant non-lethal knockout) with
///   zero noise if no other witness has line of sight.
/// - **Hard to master:** Tossing distraction lures (stones, coins, bottles)
///   pulls guards off patrol routes or away from CCTV DVRs & vault doors,
///   and crouching in low light/storms multiplies stealth concealment.
pub mod stealth_takedown {
    use serde::{Deserialize, Serialize};

    /// Outcome of a stealth strike from behind an enemy.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum TakedownOutcome {
        SilentKnockout,
        BackstabCrit,
        DetectedNormalHit,
    }

    /// Resolution of a stealth approach/strike.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct TakedownResult {
        pub outcome: TakedownOutcome,
        pub damage_mult: f32,
        pub noise_radius_m: f32,
        pub style_points: f32,
    }

    /// A tossed distraction lure (coin, bottle, stone) pulling nearby guards.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DistractionLure {
        pub at: [f32; 2],
        pub hear_radius_m: f32,
        pub duration_secs: f32,
    }

    /// Compute whether an attacker at `attacker_xz` is behind a target at
    /// `target_xz` facing unit direction `target_facing_xz`.
    pub fn is_behind_target(
        attacker_xz: [f32; 2],
        target_xz: [f32; 2],
        target_facing_xz: [f32; 2],
    ) -> bool {
        let dx = attacker_xz[0] - target_xz[0];
        let dz = attacker_xz[1] - target_xz[1];
        let len = (dx * dx + dz * dz).sqrt();
        if len < 1e-4 {
            return false;
        }
        let dot = (dx / len) * target_facing_xz[0] + (dz / len) * target_facing_xz[1];
        // Behind = opposite to where target is facing (dot < -0.35).
        dot < -0.35
    }

    /// Resolve a stealth takedown or backstab strike.
    pub fn resolve_takedown(
        behind: bool,
        target_alerted: bool,
        non_lethal: bool,
    ) -> TakedownResult {
        if behind && !target_alerted {
            if non_lethal {
                TakedownResult {
                    outcome: TakedownOutcome::SilentKnockout,
                    damage_mult: 1.0,
                    noise_radius_m: 1.5,
                    style_points: 30.0,
                }
            } else {
                TakedownResult {
                    outcome: TakedownOutcome::BackstabCrit,
                    damage_mult: 2.2,
                    noise_radius_m: 3.0,
                    style_points: 35.0,
                }
            }
        } else {
            TakedownResult {
                outcome: TakedownOutcome::DetectedNormalHit,
                damage_mult: 1.0,
                noise_radius_m: 14.0,
                style_points: 5.0,
            }
        }
    }

    /// Check whether a guard at `guard_xz` hears and investigates `lure`.
    pub fn lure_attracts_guard(guard_xz: [f32; 2], lure: &DistractionLure) -> bool {
        let dx = guard_xz[0] - lure.at[0];
        let dz = guard_xz[1] - lure.at[1];
        (dx * dx + dz * dz).sqrt() <= lure.hear_radius_m
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn stealth_backstabs_silent_knockouts_and_distraction_lures_work_dry() {
            // Target faces +X ([1, 0]); attacker at [-1.5, 0] is behind!
            assert!(is_behind_target([-1.5, 0.0], [0.0, 0.0], [1.0, 0.0]));
            assert!(!is_behind_target([1.5, 0.0], [0.0, 0.0], [1.0, 0.0]));

            let ko = resolve_takedown(true, false, true);
            assert_eq!(ko.outcome, TakedownOutcome::SilentKnockout);
            assert!(ko.noise_radius_m < 2.0);

            let stab = resolve_takedown(true, false, false);
            assert_eq!(stab.outcome, TakedownOutcome::BackstabCrit);
            assert!((stab.damage_mult - 2.2).abs() < 1e-5);

            let lure = DistractionLure {
                at: [10.0, 0.0],
                hear_radius_m: 12.0,
                duration_secs: 6.0,
            };
            assert!(lure_attracts_guard([4.0, 2.0], &lure));
            assert!(!lure_attracts_guard([30.0, 0.0], &lure));
        }
    }
}

/// Multi-Style Breaching, Lockpicking, Crowbar & Explosives Engine (`Breach 1`).
///
/// Powers Tier-4 boarded-up houses, monument vaults, and rival bunker raids:
/// choose between quiet lockpicking (low noise, high skill), crowbar prying,
/// satchel/C4 explosives (loud, fast, high armor penetration), or plasma
/// cutters. Scaling endlessly against `armor_tier` (`1..infinity`).
pub mod raid_breach {
    use serde::{Deserialize, Serialize};

    /// Method used to force open a locked door, boarded window, or vault wall.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum BreachMethod {
        Lockpick,
        Crowbar,
        Sledgehammer,
        SatchelCharge,
        C4Explosive,
        PlasmaCutter,
    }

    /// Resolution of one breach attempt.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct BreachOutcome {
        pub breached: bool,
        pub damage_dealt: f32,
        pub noise_radius_m: f32,
        pub time_secs: f32,
        pub silent: bool,
    }

    /// Endless incremental breaching mastery tracker.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct BreachSkill {
        pub breaches_completed: u64,
        pub skill_level: u32,
    }

    impl BreachSkill {
        pub fn power_mult(&self) -> f32 {
            1.0 + (self.skill_level as f32) * 0.08
        }

        pub fn record_breach(&mut self, barrier_tier: u32) {
            self.breaches_completed = self.breaches_completed.saturating_add(1);
            if self.breaches_completed.is_multiple_of(2) || barrier_tier >= self.skill_level + 2 {
                self.skill_level = self.skill_level.saturating_add(1);
            }
        }
    }

    /// Resolve a breach attempt against a barrier with `barrier_hp` and `barrier_tier` (`1..infinity`).
    pub fn attempt_breach(
        method: BreachMethod,
        tool_tier: u32,
        barrier_hp: &mut f32,
        barrier_tier: u32,
        skill: &mut BreachSkill,
    ) -> BreachOutcome {
        let (base_dmg, noise_radius_m, time_secs, silent) = match method {
            BreachMethod::Lockpick => (45.0, 2.5, 6.0, true),
            BreachMethod::Crowbar => (55.0, 12.0, 4.5, false),
            BreachMethod::Sledgehammer => (75.0, 22.0, 3.0, false),
            BreachMethod::SatchelCharge => (180.0, 70.0, 5.0, false),
            BreachMethod::C4Explosive => (340.0, 110.0, 4.0, false),
            BreachMethod::PlasmaCutter => (220.0, 18.0, 5.5, false),
        };
        let tool_mult = 1.0 + (tool_tier.saturating_sub(1) as f32) * 0.25;
        let armor_div = 1.0 + (barrier_tier.saturating_sub(1) as f32) * 0.20;
        let damage_dealt = (base_dmg * tool_mult * skill.power_mult()) / armor_div;

        *barrier_hp = (*barrier_hp - damage_dealt).max(0.0);
        let breached = *barrier_hp <= 0.0;
        if breached {
            skill.record_breach(barrier_tier);
        }
        BreachOutcome {
            breached,
            damage_dealt,
            noise_radius_m,
            time_secs,
            silent,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn stealth_lockpick_vs_loud_c4_and_endless_breach_skill_work() {
            let mut skill = BreachSkill::default();
            let mut door_hp = 40.0;
            let pick = attempt_breach(BreachMethod::Lockpick, 1, &mut door_hp, 1, &mut skill);
            assert!(pick.breached);
            assert!(pick.silent);
            assert!(pick.noise_radius_m < 5.0);

            let mut vault_hp = 500.0;
            let c4 = attempt_breach(BreachMethod::C4Explosive, 5, &mut vault_hp, 6, &mut skill);
            assert!(c4.damage_dealt > 250.0);
            assert!(!c4.silent);
            assert!(c4.noise_radius_m >= 100.0);
        }
    }
}

/// Craftable Grappling Hook, Zip-Line Anchors & Parkour Slide-Boost (`Parkour 1`).
///
/// Apex / Dying Light / Smash-Bros fluid traversal for monument climbing and
/// secret-hunting (`Secrets 2`): craft and endlessly upgrade grapple hooks,
/// zip-lines, and slide-boosters via `rig_tier` (`1..infinity`).
pub mod grapple_parkour {
    use serde::{Deserialize, Serialize};

    /// Craftable traversal rig state.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct TraversalRig {
        pub rig_tier: u32,
        pub grapple_cooldown_secs: f32,
        pub slide_momentum: f32,
        pub zip_lines_placed: u32,
    }

    impl Default for TraversalRig {
        fn default() -> Self {
            Self {
                rig_tier: 1,
                grapple_cooldown_secs: 0.0,
                slide_momentum: 0.0,
                zip_lines_placed: 0,
            }
        }
    }

    /// Impulse returned when firing the grapple or triggering a parkour vault/slide.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct TraversalImpulse {
        pub launch_speed_mps: f32,
        pub stamina_cost: f32,
        pub style_points: f32,
    }

    impl TraversalRig {
        /// Endless incremental rig upgrade (+10% reach & launch speed, faster cooldown per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.rig_tier = self.rig_tier.saturating_add(tiers);
        }

        pub fn max_grapple_range_m(&self) -> f32 {
            18.0 * (1.0 + (self.rig_tier.saturating_sub(1) as f32) * 0.12)
        }

        pub fn base_cooldown_secs(&self) -> f32 {
            (6.0 / (1.0 + (self.rig_tier.saturating_sub(1) as f32) * 0.15)).max(1.2)
        }

        /// Fire grappling hook at a ledge/anchor `distance_m` away.
        pub fn fire_grapple(&mut self, distance_m: f32) -> Option<TraversalImpulse> {
            if self.grapple_cooldown_secs > 0.0
                || distance_m > self.max_grapple_range_m()
                || distance_m < 2.0
            {
                return None;
            }
            self.grapple_cooldown_secs = self.base_cooldown_secs();
            let launch_speed_mps = 14.0 * (1.0 + (self.rig_tier.saturating_sub(1) as f32) * 0.08);
            Some(TraversalImpulse {
                launch_speed_mps,
                stamina_cost: 12.0,
                style_points: 18.0,
            })
        }

        /// Trigger a crouch-slide boost while sprinting (Apex-style momentum burst).
        pub fn trigger_slide_boost(&mut self, current_speed_mps: f32) -> TraversalImpulse {
            let boost = (current_speed_mps * 1.35 + 2.5)
                * (1.0 + (self.rig_tier.saturating_sub(1) as f32) * 0.04);
            self.slide_momentum = boost;
            TraversalImpulse {
                launch_speed_mps: boost,
                stamina_cost: 6.0,
                style_points: 10.0,
            }
        }

        pub fn tick(&mut self, dt_secs: f32) {
            if self.grapple_cooldown_secs > 0.0 {
                self.grapple_cooldown_secs = (self.grapple_cooldown_secs - dt_secs).max(0.0);
            }
            self.slide_momentum = (self.slide_momentum - dt_secs * 6.0).max(0.0);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn grapple_and_slide_boost_scale_endlessly_with_rig_tier() {
            let mut rig = TraversalRig::default();
            assert!(rig.fire_grapple(25.0).is_none());

            let g1 = rig.fire_grapple(15.0).unwrap();
            assert!(g1.launch_speed_mps >= 14.0);
            assert!(rig.fire_grapple(10.0).is_none()); // on cooldown

            rig.tick(10.0);
            rig.upgrade_incremental(5);
            assert!(rig.max_grapple_range_m() > 28.0);
            let g2 = rig.fire_grapple(25.0).unwrap();
            assert!(g2.launch_speed_mps > g1.launch_speed_mps * 1.35);

            let slide = rig.trigger_slide_boost(7.0);
            assert!(slide.launch_speed_mps > 12.0);
        }
    }
}

/// Industrial Espionage, Patents & Poisoned Blueprints (`espionage_tech.rs`).
///
/// Pure engine-agnostic IP & tech-theft layer: factions register patents to
/// collect licensing royalties; rival spies steal blueprints or fall into
/// counter-intel honeypot traps containing sabotaged schematics.
pub mod espionage_tech {
    use std::collections::{BTreeMap, BTreeSet};

    use serde::{Deserialize, Serialize};

    /// One registered technology patent.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct PatentRecord {
        pub tech_name: String,
        pub owner: String,
        pub royalty_per_day: u32,
        pub licensees: BTreeSet<String>,
        pub honeypot_sabotaged: bool,
    }

    /// Outcome of an industrial espionage blueprint theft attempt.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum TheftOutcome {
        StolenClean(String),
        TriggerHoneypotSabotage(String),
        NotFound,
    }

    /// Complete patent & industrial espionage ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct PatentOffice {
        pub patents: BTreeMap<String, PatentRecord>,
    }

    impl PatentOffice {
        pub fn register_patent(
            &mut self,
            tech_name: impl Into<String>,
            owner: impl Into<String>,
            royalty_per_day: u32,
            honeypot_sabotaged: bool,
        ) -> bool {
            let t = tech_name.into();
            let owner = owner.into();
            if t.is_empty() || owner.is_empty() || self.patents.contains_key(&t) {
                return false;
            }
            self.patents.insert(
                t.clone(),
                PatentRecord {
                    tech_name: t,
                    owner,
                    royalty_per_day,
                    licensees: BTreeSet::new(),
                    honeypot_sabotaged,
                },
            );
            true
        }

        pub fn license(&mut self, tech_name: &str, licensee: impl Into<String>) -> bool {
            let Some(p) = self.patents.get_mut(tech_name) else {
                return false;
            };
            let payer = licensee.into();
            !payer.is_empty() && payer != p.owner && p.licensees.insert(payer)
        }

        pub fn steal_blueprint(&self, tech_name: &str) -> TheftOutcome {
            let Some(p) = self.patents.get(tech_name) else {
                return TheftOutcome::NotFound;
            };
            if p.honeypot_sabotaged {
                TheftOutcome::TriggerHoneypotSabotage(p.tech_name.clone())
            } else {
                TheftOutcome::StolenClean(p.tech_name.clone())
            }
        }

        /// Collect daily patent royalties from licensees into `credits`.
        pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> u32 {
            self.settle(|_, payer, owner, due| {
                let amount = credits.get(payer).copied().unwrap_or(0).min(due);
                if crate::economy::transfer(credits, payer, owner, amount) {
                    amount
                } else {
                    0
                }
            })
        }

        pub(crate) fn settle(&self, mut pay: impl FnMut(&str, &str, &str, u32) -> u32) -> u32 {
            let mut total = 0u32;
            for p in self.patents.values() {
                for lic in &p.licensees {
                    total =
                        total.saturating_add(pay(&p.tech_name, lic, &p.owner, p.royalty_per_day));
                }
            }
            total
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn patents_collect_royalties_and_honeypots_catch_blueprint_thieves() {
            let mut office = PatentOffice::default();
            office.register_patent("fusion_cell", "bunker_east", 30, false);
            office.register_patent("fake_shield", "alien_network", 0, true);
            assert!(office.license("fusion_cell", "town"));

            let mut credits = BTreeMap::new();
            credits.insert("town".into(), 100);
            assert_eq!(office.step_day(&mut credits), 30);
            assert_eq!(credits["bunker_east"], 30);

            assert_eq!(
                office.steal_blueprint("fusion_cell"),
                TheftOutcome::StolenClean("fusion_cell".into())
            );
            assert_eq!(
                office.steal_blueprint("fake_shield"),
                TheftOutcome::TriggerHoneypotSabotage("fake_shield".into())
            );
        }
    }
}

/// Street Gangs, Turf Wars, Informants & RICO Crackdowns (`crime_gangs.rs`).
///
/// Pure engine-agnostic organized-crime layer: rival street/bunker gangs claim
/// blocks, collect drug/protection cuts, fight turf wars, flip informants
/// under police pressure, and face multi-target RICO indictments.
pub mod crime_gangs {
    use std::collections::{BTreeMap, BTreeSet};

    use serde::{Deserialize, Serialize};

    /// One organized crime crew or cartel.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct GangCrew {
        pub name: String,
        pub leader: String,
        pub members: BTreeSet<String>,
        pub turf_blocks: BTreeSet<String>,
        pub strength: f32,
        /// Accumulated federal/town RICO evidence (0.0..=1.0). At 1.0 -> RICO sweep!
        pub rico_evidence: f32,
        pub informants: u32,
    }

    /// Complete gang & turf-war registry.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct GangWorld {
        pub crews: BTreeMap<String, GangCrew>,
    }

    impl GangWorld {
        pub fn form_crew(
            &mut self,
            name: impl Into<String>,
            leader: impl Into<String>,
            starting_turf: impl Into<String>,
        ) -> bool {
            let n = name.into();
            if self.crews.contains_key(&n) {
                return false;
            }
            let l = leader.into();
            let mut members = BTreeSet::new();
            members.insert(l.clone());
            let mut turf_blocks = BTreeSet::new();
            turf_blocks.insert(starting_turf.into());
            self.crews.insert(
                n.clone(),
                GangCrew {
                    name: n,
                    leader: l,
                    members,
                    turf_blocks,
                    strength: 30.0,
                    rico_evidence: 0.0,
                    informants: 0,
                },
            );
            true
        }

        pub fn flip_informant(&mut self, crew: &str) -> bool {
            let Some(c) = self.crews.get_mut(crew) else {
                return false;
            };
            c.informants += 1;
            c.rico_evidence = (c.rico_evidence + 0.35).min(1.0);
            true
        }

        /// Contest a turf block between two crews; stronger crew takes the block.
        pub fn contest_turf(&mut self, attacker: &str, defender: &str, block: &str) -> bool {
            let Some(atk_str) = self.crews.get(attacker).map(|c| c.strength) else {
                return false;
            };
            let Some(def_str) = self.crews.get(defender).map(|c| c.strength) else {
                return false;
            };
            if atk_str > def_str {
                if let Some(d) = self.crews.get_mut(defender) {
                    d.turf_blocks.remove(block);
                    d.strength = (d.strength * 0.8).max(5.0);
                }
                if let Some(a) = self.crews.get_mut(attacker) {
                    a.turf_blocks.insert(block.to_string());
                    a.rico_evidence = (a.rico_evidence + 0.15).min(1.0);
                }
                true
            } else {
                false
            }
        }

        /// Return all crews currently eligible for a RICO crackdown (`rico_evidence >= 1.0`).
        pub fn rico_targets(&self) -> Vec<String> {
            self.crews
                .values()
                .filter(|c| c.rico_evidence >= 1.0)
                .map(|c| c.name.clone())
                .collect()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn gangs_contest_turf_and_informants_build_rico_cases() {
            let mut gw = GangWorld::default();
            assert!(gw.form_crew("Red Vipers", "boss_a", "east_block"));
            assert!(gw.form_crew("Alley Kings", "boss_b", "west_block"));
            gw.crews.get_mut("Red Vipers").unwrap().strength = 50.0;

            assert!(gw.contest_turf("Red Vipers", "Alley Kings", "west_block"));
            assert!(gw.crews["Red Vipers"].turf_blocks.contains("west_block"));

            assert!(gw.flip_informant("Red Vipers"));
            assert!(gw.flip_informant("Red Vipers"));
            assert!(gw.flip_informant("Red Vipers"));
            assert_eq!(gw.rico_targets(), vec!["Red Vipers".to_string()]);
        }
    }
}

/// Waterways, Barges, Dive Salvage & Sea-Lab Raids (`smuggle_sub.rs`).
///
/// Pure engine-agnostic maritime layer supporting harbors, oil rigs,
/// underwater labs, cargo ships, and smuggling vessels with fuel, hull
/// integrity, and storm sea-state risk.
pub mod smuggle_sub {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Type of maritime vessel.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum VesselKind {
        Skiff,
        CargoBarge,
        MiniSub,
        PatrolBoat,
    }

    /// One registered watercraft or submersible.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Vessel {
        pub id: u64,
        pub name: String,
        pub owner: String,
        pub kind: VesselKind,
        pub fuel: f32,
        pub hull: f32,
        pub cargo_capacity: u32,
        pub submerged: bool,
    }

    /// Complete maritime & underwater operations registry.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct MaritimeBoard {
        pub next_id: u64,
        pub vessels: BTreeMap<u64, Vessel>,
    }

    impl MaritimeBoard {
        pub fn launch_vessel(
            &mut self,
            name: impl Into<String>,
            owner: impl Into<String>,
            kind: VesselKind,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            let cap = match kind {
                VesselKind::Skiff => 15,
                VesselKind::CargoBarge => 120,
                VesselKind::MiniSub => 25,
                VesselKind::PatrolBoat => 30,
            };
            self.vessels.insert(
                id,
                Vessel {
                    id,
                    name: name.into(),
                    owner: owner.into(),
                    kind,
                    fuel: 1.0,
                    hull: 1.0,
                    cargo_capacity: cap,
                    submerged: false,
                },
            );
            id
        }

        pub fn set_submerged(&mut self, id: u64, sub: bool) -> bool {
            let Some(v) = self.vessels.get_mut(&id) else {
                return false;
            };
            if v.kind != VesselKind::MiniSub {
                return false;
            }
            v.submerged = sub;
            true
        }

        /// Navigate `distance_km` under `sea_roughness` (0.0..=1.0). Submerged subs ignore surface roughness!
        pub fn voyage(&mut self, id: u64, distance_km: f32, sea_roughness: f32) -> bool {
            let Some(v) = self.vessels.get_mut(&id) else {
                return false;
            };
            let burn = (distance_km.max(0.0) * 0.05).min(1.0);
            if v.fuel < burn || v.hull <= 0.0 {
                return false;
            }
            v.fuel -= burn;
            if !v.submerged {
                v.hull = (v.hull - sea_roughness.clamp(0.0, 1.0) * 0.25).max(0.0);
            }
            v.hull > 0.0
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn submerged_minisubs_bypass_storm_seas_while_surface_boats_take_hull_wear() {
            let mut sea = MaritimeBoard::default();
            let sub = sea.launch_vessel("Nautilus", "player", VesselKind::MiniSub);
            let boat = sea.launch_vessel("Rust Skiff", "raider", VesselKind::Skiff);

            assert!(sea.set_submerged(sub, true));
            assert!(!sea.set_submerged(boat, true));

            assert!(sea.voyage(sub, 5.0, 1.0));
            assert!(sea.voyage(boat, 5.0, 1.0));
            assert!((sea.vessels[&sub].hull - 1.0).abs() < 1e-5);
            assert!(sea.vessels[&boat].hull < 1.0);
        }
    }
}

/// Sanctions, Asset Freezes & Blockade Running (`treaty_sanctions.rs`).
///
/// Pure engine-agnostic geopolitical pressure layer: factions and coalitions
/// impose economic sanctions and asset freezes on rogue bunkers or syndicates,
/// inflating their import costs until lifted or bypassed by smugglers.
pub mod treaty_sanctions {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One active economic sanction order.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SanctionOrder {
        pub id: u64,
        pub issuer: String,
        pub target: String,
        /// Import price multiplier penalty (e.g. 0.5 = +50% cost).
        pub price_penalty: f32,
        pub assets_frozen: bool,
        pub active: bool,
    }

    /// Complete sanctions registry.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct SanctionsBoard {
        pub next_id: u64,
        pub orders: BTreeMap<u64, SanctionOrder>,
    }

    impl SanctionsBoard {
        pub fn impose(
            &mut self,
            issuer: impl Into<String>,
            target: impl Into<String>,
            price_penalty: f32,
            freeze_assets: bool,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.orders.insert(
                id,
                SanctionOrder {
                    id,
                    issuer: issuer.into(),
                    target: target.into(),
                    price_penalty: price_penalty.clamp(0.0, 2.0),
                    assets_frozen: freeze_assets,
                    active: true,
                },
            );
            id
        }

        pub fn lift(&mut self, order_id: u64) -> bool {
            let Some(o) = self.orders.get_mut(&order_id) else {
                return false;
            };
            o.active = false;
            true
        }

        pub fn import_multiplier_for(&self, target: &str) -> f32 {
            let extra: f32 = self
                .orders
                .values()
                .filter(|o| o.active && o.target == target)
                .map(|o| o.price_penalty)
                .sum();
            1.0 + extra
        }

        pub fn has_frozen_assets(&self, target: &str) -> bool {
            self.orders
                .values()
                .any(|o| o.active && o.target == target && o.assets_frozen)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn sanctions_inflate_import_costs_freeze_assets_and_lift_cleanly() {
            let mut board = SanctionsBoard::default();
            let s1 = board.impose("town", "raider_clan", 0.5, true);
            let _s2 = board.impose("bunker_east", "raider_clan", 0.25, false);

            assert!((board.import_multiplier_for("raider_clan") - 1.75).abs() < 1e-5);
            assert!(board.has_frozen_assets("raider_clan"));

            assert!(board.lift(s1));
            assert!((board.import_multiplier_for("raider_clan") - 1.25).abs() < 1e-5);
            assert!(!board.has_frozen_assets("raider_clan"));
        }
    }
}

/// Civic Unrest, Protests, Riots, Martial Law & Coups (`power_politics.rs`).
///
/// Pure engine-agnostic regime-stability layer: tracks district unrest from
/// food shortages, high taxes, bank runs, and lab raids; escalates cleanly from
/// `Calm -> Protests -> Riots -> MartialLaw -> Coup` and can overthrow a
/// faction's `Government::ruler`.
pub mod power_politics {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Escalation tier of civic stability in a district.
    #[derive(
        Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize,
    )]
    pub enum StabilityTier {
        #[default]
        Calm,
        Protests,
        Riots,
        MartialLaw,
        Revolution,
    }

    /// Civic stability tracker for one district.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct DistrictStability {
        /// 0.0 (peaceful) ..= 1.0 (full revolution).
        pub unrest: f32,
        pub curfew_active: bool,
        pub tier: StabilityTier,
    }

    /// Complete civic stability & coup engine across all districts.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct CivicStabilityBoard {
        pub districts: BTreeMap<String, DistrictStability>,
    }

    impl CivicStabilityBoard {
        fn tier_for(unrest: f32) -> StabilityTier {
            if unrest >= 0.9 {
                StabilityTier::Revolution
            } else if unrest >= 0.7 {
                StabilityTier::MartialLaw
            } else if unrest >= 0.45 {
                StabilityTier::Riots
            } else if unrest >= 0.25 {
                StabilityTier::Protests
            } else {
                StabilityTier::Calm
            }
        }

        pub fn add_unrest(&mut self, district: &str, delta: f32) -> StabilityTier {
            let d = self.districts.entry(district.to_string()).or_default();
            d.unrest = (d.unrest + delta).clamp(0.0, 1.0);
            d.tier = Self::tier_for(d.unrest);
            d.curfew_active = d.tier >= StabilityTier::MartialLaw;
            d.tier
        }

        pub fn calm_unrest(&mut self, district: &str, amount: f32) -> StabilityTier {
            self.add_unrest(district, -amount.abs())
        }

        pub fn is_curfew_active(&self, district: &str) -> bool {
            self.districts
                .get(district)
                .is_some_and(|d| d.curfew_active)
        }

        /// Natural daily unrest decay unless already in active revolution.
        pub fn step_day(&mut self) -> Vec<String> {
            let mut revolutions = Vec::new();
            for (name, d) in &mut self.districts {
                if d.tier == StabilityTier::Revolution {
                    revolutions.push(name.clone());
                } else {
                    d.unrest = (d.unrest - 0.04).max(0.0);
                    d.tier = Self::tier_for(d.unrest);
                    d.curfew_active = d.tier >= StabilityTier::MartialLaw;
                }
            }
            revolutions
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn civic_unrest_escalates_to_martial_law_curfew_and_revolution() {
            let mut board = CivicStabilityBoard::default();
            assert_eq!(board.add_unrest("town", 0.3), StabilityTier::Protests);
            assert!(!board.is_curfew_active("town"));

            assert_eq!(board.add_unrest("town", 0.45), StabilityTier::MartialLaw);
            assert!(board.is_curfew_active("town"));

            assert_eq!(board.add_unrest("town", 0.2), StabilityTier::Revolution);
            assert_eq!(board.step_day(), vec!["town".to_string()]);
        }
    }
}

/// Social Bonds, Marriages, Apprenticeships, Accomplices & Vendettas
/// (Mega-Batch #4, Guild 2 / RimWorld / Living MUD depth).
///
/// Tracks interpersonal ties between any two living `ActorId`s (human or alien):
/// Family, Spouse, Mentor, Rival, Accomplice, Debtor, Informant. Killing a
/// spouse/family member triggers vendettas; marrying into a rival dynasty merges
/// prestige and votes; mentoring transfers skills.
pub mod court_drama {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    use crate::actor::ActorId;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum BondKind {
        Family,
        Spouse,
        Mentor,
        Rival,
        Accomplice,
        Debtor,
        Informant,
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SocialBond {
        pub kind: BondKind,
        /// -1.0 (blood enemy) to +1.0 (devoted).
        pub affinity: f32,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct SocialGraph {
        pub bonds: BTreeMap<(ActorId, ActorId), SocialBond>,
    }

    impl SocialGraph {
        fn key(a: ActorId, b: ActorId) -> (ActorId, ActorId) {
            if a <= b { (a, b) } else { (b, a) }
        }

        pub fn set_bond(&mut self, a: ActorId, b: ActorId, kind: BondKind, affinity: f32) {
            if a == b {
                return;
            }
            self.bonds.insert(
                Self::key(a, b),
                SocialBond {
                    kind,
                    affinity: affinity.clamp(-1.0, 1.0),
                },
            );
        }

        pub fn bond_between(&self, a: ActorId, b: ActorId) -> Option<&SocialBond> {
            self.bonds.get(&Self::key(a, b))
        }

        /// When `killer` kills `victim`, every living Family/Spouse/Accomplice of
        /// `victim` becomes a sworn `Rival` (-1.0 affinity) of `killer`!
        pub fn on_killing(&mut self, killer: ActorId, victim: ActorId) -> Vec<ActorId> {
            let avengers: Vec<ActorId> = self
                .bonds
                .iter()
                .filter_map(|(&(x, y), b)| {
                    let other = if x == victim {
                        Some(y)
                    } else if y == victim {
                        Some(x)
                    } else {
                        None
                    }?;
                    if other != killer
                        && matches!(
                            b.kind,
                            BondKind::Family | BondKind::Spouse | BondKind::Accomplice
                        )
                    {
                        Some(other)
                    } else {
                        None
                    }
                })
                .collect();
            for &av in &avengers {
                self.set_bond(av, killer, BondKind::Rival, -1.0);
            }
            avengers
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn killing_an_actors_spouse_turns_them_into_a_sworn_rival() {
            let mut g = SocialGraph::default();
            let a = ActorId(1);
            let b = ActorId(2);
            let k = ActorId(9);
            g.set_bond(a, b, BondKind::Spouse, 0.9);
            let avengers = g.on_killing(k, b);
            assert_eq!(avengers, vec![a]);
            let vendetta = g.bond_between(a, k).unwrap();
            assert_eq!(vendetta.kind, BondKind::Rival);
            assert_eq!(vendetta.affinity, -1.0);
        }
    }
}

//! Consolidated domain cluster `frontier_and_show_systems` (`Cohesion-4`).
//! Preserves identical public module paths via `pub use` in `lib.rs`.

/// Generative Biome Foraging, Seasonal Flora & Storm-Mutated Nodes (`biome_forage.rs`).
///
/// Pure engine-agnostic wild foraging generator (`Forage 1`): deterministically
/// generates biome flora with real `ChemVector` biochemistry (connecting wild
/// herbs, mushrooms, and storm-mutated crystals straight into `Cooking 1` and
/// `DrugEconomy` cross-species reactions!).
pub mod biome_forage {
    use serde::{Deserialize, Serialize};

    use crate::drug_economy::ChemVector;

    /// One generative wild-foraged specimen found in a biome.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct ForageSpecimen {
        pub name: String,
        pub biome: String,
        pub tier: u32,
        pub nutrition: f32,
        pub chem: ChemVector,
        pub storm_mutated: bool,
    }

    /// Deterministically generate a wild forage specimen for `(seed, biome, storm_count)`.
    pub fn generate_forage(seed: u64, biome: &str, storm_count: u32) -> ForageSpecimen {
        let mut h = seed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(storm_count as u64 * 97);
        for b in biome.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        const PREFIXES: [&str; 6] = ["Frost", "Ember", "Glow", "Bitter", "Honey", "Storm"];
        const FORMS: [&str; 6] = ["Moss", "Cap", "Root", "Berry", "Pod", "Spore"];
        let p = PREFIXES[(h as usize) % PREFIXES.len()];
        let f = FORMS[((h >> 8) as usize) % FORMS.len()];
        let storm_mutated = storm_count >= 2 && (h & 1) == 1;
        let tier = 1 + storm_count / 2;

        let chem = ChemVector {
            lipids: (((h >> 16) % 100) as f32) / 100.0,
            alkaloids: (((h >> 24) % 100) as f32) / 100.0,
            hormones: if storm_mutated { 0.65 } else { 0.1 },
            sulfur: if biome.contains("ash") || storm_mutated {
                0.7
            } else {
                0.15
            },
            salts: (((h >> 32) % 100) as f32) / 100.0,
        };

        ForageSpecimen {
            name: format!("{p} {f}"),
            biome: biome.to_string(),
            tier,
            nutrition: 10.0 + (tier as f32 * 4.0),
            chem,
            storm_mutated,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn biome_forage_generates_deterministic_chem_specimens_scaling_with_storms() {
            let f1 = generate_forage(42, "forest", 0);
            let f2 = generate_forage(42, "forest", 0);
            assert_eq!(f1, f2);
            let late = generate_forage(42, "ash_wastes", 10);
            assert!(late.tier > f1.tier);
            assert!(late.chem.sulfur >= 0.7);
        }
    }
}

/// Rust-style monument keycard, fuse & radiation puzzle loops (`monument_puzzles_v2.rs`).
///
/// Scales from Green (tier 1) -> Blue (tier 2) -> Red (tier 3) -> Endless Tier-N
/// keycards/fuses with radiation pockets, circuit timers, and tiered loot respawns.
pub mod monument_puzzles_v2 {
    use serde::{Deserialize, Serialize};

    /// One active monument puzzle circuit.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct MonumentCircuit {
        pub monument: String,
        pub tier: u32,
        pub fuse_inserted: bool,
        pub fuse_remaining_secs: f32,
        pub door_unlocked: bool,
        pub radiation_rad_per_sec: f32,
        pub loot_respawn_secs: f32,
    }

    impl MonumentCircuit {
        /// Generate a monument circuit for any tier (`1..infinity`).
        pub fn new(monument: impl Into<String>, tier: u32) -> Self {
            let t = tier.max(1);
            Self {
                monument: monument.into(),
                tier: t,
                fuse_inserted: false,
                fuse_remaining_secs: 0.0,
                door_unlocked: false,
                radiation_rad_per_sec: (t as f32 - 1.0) * 1.8,
                loot_respawn_secs: 0.0,
            }
        }

        /// Insert a fuse to power the card reader for `duration_secs`.
        pub fn insert_fuse(&mut self, duration_secs: f32) {
            self.fuse_inserted = true;
            self.fuse_remaining_secs = duration_secs.max(30.0);
        }

        /// Swipe a keycard of `card_tier`; succeeds when powered and `card_tier >= self.tier`.
        pub fn swipe_card(&mut self, card_tier: u32) -> bool {
            if self.fuse_inserted && self.fuse_remaining_secs > 0.0 && card_tier >= self.tier {
                self.door_unlocked = true;
                true
            } else {
                false
            }
        }

        /// Tick circuit timers and loot respawn cooldowns.
        pub fn tick(&mut self, dt_secs: f32) {
            if self.fuse_inserted {
                self.fuse_remaining_secs = (self.fuse_remaining_secs - dt_secs).max(0.0);
                if self.fuse_remaining_secs <= 0.0 {
                    self.fuse_inserted = false;
                }
            }
            if self.loot_respawn_secs > 0.0 {
                self.loot_respawn_secs = (self.loot_respawn_secs - dt_secs).max(0.0);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn monument_circuit_requires_fuse_and_matching_card_tier() {
            let mut c = MonumentCircuit::new("water treatment plant", 4);
            assert!(!c.swipe_card(4));
            c.insert_fuse(120.0);
            assert!(!c.swipe_card(3));
            assert!(c.swipe_card(4));
            assert!(c.door_unlocked);
        }
    }
}

/// Dynamic Open-World Encounter, Downed Drone & Convoy Generator (`EventGen 1`).
///
/// Deterministically spawns emergent open-world events (Downed Alien Drone,
/// Armed Supply Convoy, Ghost-Ship Drift, Mutant Ambush, High-Tier Airdrop)
/// scaling risk, defenders, and loot tier endlessly with `storm_shifts` & distance.
pub mod world_events_gen {
    use serde::{Deserialize, Serialize};

    /// Open-world dynamic event archetype.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum DynamicEventKind {
        DownedAlienDrone,
        RivalSupplyConvoy,
        HighTierAirdrop,
        GhostShipWreck,
        RaiderAmbush,
    }

    /// One spawned dynamic world encounter.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DynamicEncounter {
        pub id: u64,
        pub kind: DynamicEventKind,
        pub title: String,
        pub at: [f32; 2],
        pub event_tier: u32,
        pub defender_count: u32,
        pub loot_boxes: u32,
        pub time_limit_secs: f32,
        pub claimed: bool,
    }

    impl DynamicEncounter {
        /// Generate a deterministic encounter for `(id, seed, at, storm_shifts)`.
        pub fn generate(id: u64, seed: u64, at: [f32; 2], storm_shifts: u32) -> Self {
            let h = seed
                ^ id.wrapping_mul(0x9e3779b97f4a7c15)
                ^ u64::from(storm_shifts).wrapping_mul(0xbf58476d1ce4e5b9);
            let dist = at[0].hypot(at[1]);
            let event_tier = 1 + (dist / 220.0) as u32 + storm_shifts;
            let (kind, title) = match h % 5 {
                0 => (
                    DynamicEventKind::DownedAlienDrone,
                    "Downed Vakkex Spy-Drone",
                ),
                1 => (
                    DynamicEventKind::RivalSupplyConvoy,
                    "Rival Bunker Supply Convoy",
                ),
                2 => (DynamicEventKind::HighTierAirdrop, "Sponsored Whale Airdrop"),
                3 => (DynamicEventKind::GhostShipWreck, "Storm-Washed Ghost Wreck"),
                _ => (DynamicEventKind::RaiderAmbush, "Highway Raider Checkpoint"),
            };
            Self {
                id,
                kind,
                title: format!("{title} (T{event_tier})"),
                at,
                event_tier,
                defender_count: 2 + (event_tier / 2).min(12),
                loot_boxes: 1 + (event_tier / 3).min(6),
                time_limit_secs: 300.0,
                claimed: false,
            }
        }

        pub fn tick(&mut self, dt_secs: f32) -> bool {
            self.time_limit_secs = (self.time_limit_secs - dt_secs).max(0.0);
            self.time_limit_secs > 0.0 && !self.claimed
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn dynamic_encounters_scale_tier_defenders_and_loot_endlessly() {
            let e1 = DynamicEncounter::generate(1, 42, [80.0, 20.0], 0);
            let mut e2 = DynamicEncounter::generate(2, 42, [500.0, 400.0], 6);
            assert!(e2.event_tier > e1.event_tier);
            assert!(e2.defender_count >= e1.defender_count);
            assert!(e2.loot_boxes >= e1.loot_boxes);
            assert!(e2.tick(100.0));
            assert!(!e2.tick(250.0));
        }
    }
}

/// Alien game-show challenges & 24-hour rule twists (`alien_challenges.rs`).
///
/// Covers `Events 6`: daily challenges with endless-scaling rewards (`1..infinity`),
/// temporary world-rule twists (double loot, low gravity, no trading, open bounties),
/// and special alien broadcasts.
pub mod alien_challenges {
    use serde::{Deserialize, Serialize};

    /// Temporary 24-hour rule twist imposed by the alien showrunners.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum RuleTwist {
        DoubleLoot,
        LowGravity,
        BountyFrenzy,
        BlackoutNight,
        ScarcityTax,
    }

    /// Active alien challenge with tiered reward scaling (`1..infinity`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct AlienChallenge {
        pub title: String,
        pub tier: u32,
        pub twist: RuleTwist,
        pub progress: u32,
        pub goal: u32,
        pub reward_credits: u32,
        pub completed: bool,
    }

    impl AlienChallenge {
        /// Roll a deterministic challenge for `(seed, episode, tier)`.
        pub fn roll(seed: u64, episode: u32, tier: u32) -> Self {
            let t = tier.max(1);
            let h =
                crate::ground::tile_hash(seed ^ 0xA11E_C4A1, (episode as i32, t as i32), 0xC4A1);
            let twists = [
                RuleTwist::DoubleLoot,
                RuleTwist::LowGravity,
                RuleTwist::BountyFrenzy,
                RuleTwist::BlackoutNight,
                RuleTwist::ScarcityTax,
            ];
            let twist = twists[(h as usize) % twists.len()];
            Self {
                title: format!("Episode {episode} Trial T{t} ({twist:?})"),
                tier: t,
                twist,
                progress: 0,
                goal: 2 + t * 2,
                reward_credits: 150 * t * t,
                completed: false,
            }
        }

        /// Advance challenge progress; returns reward credits once completed.
        pub fn advance(&mut self, amount: u32) -> u32 {
            if self.completed {
                return 0;
            }
            self.progress = self.progress.saturating_add(amount);
            if self.progress >= self.goal {
                self.completed = true;
                self.reward_credits
            } else {
                0
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn alien_challenge_scales_rewards_endlessly_and_pays_on_completion() {
            let mut ch = AlienChallenge::roll(99, 3, 5);
            assert_eq!(ch.advance(1), 0);
            let payout = ch.advance(ch.goal);
            assert_eq!(payout, 150 * 25);
            assert!(ch.completed);
        }
    }
}

/// Generative streetscape & civic infrastructure engine (`streetscape_gen.rs`).
///
/// Pure engine-agnostic generator for town street furniture, sidewalks,
/// crosswalks, utility poles, park benches, and municipal water/power mains
/// scaled by neighborhood tier (`1..infinity`).
pub mod streetscape_gen {
    use serde::{Deserialize, Serialize};

    /// Kind of streetscape prop placed along a town block.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum StreetPropKind {
        SidewalkSlab,
        CrosswalkStripe,
        ParkBench,
        YardFence,
        StoreAwning,
        BusStop,
        StreetSign,
    }

    /// One placed streetscape feature in 2D ground coordinates.
    #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
    pub struct StreetProp {
        pub kind: StreetPropKind,
        pub x: f32,
        pub z: f32,
        pub yaw: f32,
        pub tier: u32,
    }

    /// Generate curb-aligned streetscape props along a street segment for a given
    /// neighborhood tier (`1..infinity`).
    pub fn generate_block_props(
        from: [f32; 2],
        to: [f32; 2],
        width: f32,
        commercial: bool,
        tier: u32,
    ) -> Vec<StreetProp> {
        let dx = to[0] - from[0];
        let dz = to[1] - from[1];
        let len = (dx * dx + dz * dz).sqrt();
        if len < 4.0 {
            return Vec::new();
        }
        let ax = dx / len;
        let az = dz / len;
        let ox = -az;
        let oz = ax;
        let yaw = (-oz).atan2(ox);
        let mut out = Vec::new();
        let step = if commercial { 12.0 } else { 18.0 };
        let count = (len / step) as u32;
        for k in 1..count {
            let d = k as f32 * step;
            let curb = width * 0.5 + 1.15;
            let x = from[0] + ax * d + ox * curb;
            let z = from[1] + az * d + oz * curb;
            let kind = if commercial {
                if k % 2 == 0 {
                    StreetPropKind::StoreAwning
                } else {
                    StreetPropKind::ParkBench
                }
            } else if k % 3 == 0 {
                StreetPropKind::StreetSign
            } else {
                StreetPropKind::YardFence
            };
            out.push(StreetProp {
                kind,
                x,
                z,
                yaw,
                tier: tier.max(1),
            });
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn generates_commercial_and_residential_streetscape_props() {
            let com = generate_block_props([0.0, 0.0], [60.0, 0.0], 8.0, true, 3);
            let res = generate_block_props([0.0, 0.0], [60.0, 0.0], 6.0, false, 1);
            assert!(!com.is_empty());
            assert!(!res.is_empty());
            assert!(com.iter().any(|p| p.kind == StreetPropKind::StoreAwning));
            assert!(res.iter().any(|p| p.kind == StreetPropKind::YardFence));
        }
    }
}

/// World-Aware Gossip & Rumor Dialogue Generator (`dialogue_live.rs`).
///
/// Pure engine-agnostic diegetic chatter generator: turns live `UniverseSim`
/// state (`CausalBus` history, `WantedWorld`, `RumorBoard`, `ElectionBoard`,
/// and `DrugEconomy` poacher contracts) into natural spoken lines NPCs say on
/// Main Street so the player *hears* the living universe instead of reading tables.
pub mod dialogue_live {
    use crate::causal_bus::WorldImpulse;
    use crate::universe::UniverseSim;

    /// Generate one grounded, diegetic gossip line from the live `UniverseSim`
    /// (never spoiling undiscovered alien secrets unless `listener` knows them).
    pub fn gossip_line(sim: &UniverseSim, listener: &str, salt: u64) -> String {
        let knows_aliens = sim.knowledge.knows_alien_show(listener);

        // 1. Prioritize fresh causal butterfly-effect impulses.
        if let Some((_, imp)) = sim.causal.history.back() {
            match imp {
                WorldImpulse::CropWiped { district, crop, .. } => {
                    return format!(
                        "Heard the storm wiped out the {crop} over in {district} - groceries are gonna double."
                    );
                }
                WorldImpulse::LabRaided {
                    district,
                    substance,
                    ..
                } => {
                    return format!(
                        "Deputies just kicked down a {substance} lab in {district} last night!"
                    );
                }
                WorldImpulse::BankInsolvent { branch, .. } => {
                    return format!(
                        "People are lined up outside {branch} - word is the vault is empty."
                    );
                }
                WorldImpulse::ForensicsSolved { suspect, .. } => {
                    return format!(
                        "County lab matched prints to {suspect}. Sheriff's got a warrant out."
                    );
                }
                WorldImpulse::PoacherDemand {
                    substance, bounty, ..
                } if knows_aliens => {
                    return format!(
                        "Off-world buyers are paying {bounty} cr a jar for {substance}. Crazy times."
                    );
                }
                _ => {}
            }
        }

        // 2. Active wanted alerts in town.
        if let Some(((society, suspect), prof)) =
            sim.wanted.profiles.iter().find(|(_, p)| p.stars > 0)
        {
            return format!(
                "Keep your head down - {suspect} has {} stars in {society} right now.",
                prof.stars
            );
        }

        // 3. Active election race.
        if let Some(camp) = sim.elections.campaigns.first() {
            return format!(
                "Vote for {:?} in {} is in {} days. Everyone's slinging mud.",
                camp.office, camp.faction, camp.days_until_vote
            );
        }

        // 4. Fresh rumor from the rumor board.
        if let Some(r) = sim.rumors.rumors.last() {
            return r.text.clone();
        }

        // 5. Mundane ordinary-morning fallback.
        const ORDINARY: [&str; 3] = [
            "Quiet morning on Main Street. Coffee's fresh at the diner.",
            "Sky looked a little strange earlier, didn't it? Probably nothing.",
            "Same old routine - keep your head down and pay your rent.",
        ];
        ORDINARY[(salt as usize) % ORDINARY.len()].to_string()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn gossip_reflects_live_causal_impulses_and_respects_epistemic_fog() {
            let mut sim = UniverseSim::default();
            sim.causal.history.push_back((
                1,
                WorldImpulse::PoacherDemand {
                    buyer_faction: "alien_cartel".into(),
                    substance: "human_earwax".into(),
                    bounty: 90,
                },
            ));
            // Player doesn't know aliens yet -> must NOT spoil alien poacher rumor!
            let blind = gossip_line(&sim, "player", 0);
            assert!(!blind.contains("Off-world"));

            // Once player discovers alien show -> hears the alien poacher gossip!
            sim.knowledge.discover_alien_show("player");
            let aware = gossip_line(&sim, "player", 0);
            assert!(aware.contains("human_earwax"));
        }
    }
}

/// Waypoint Beacons, Supply-Drop Flares & Perimeter Tripwire Alarms (`Beacon 1`).
///
/// Craftable survival signaling gear: drop named map beacons for boarded-house
/// or monument runs, toss colored smoke flares to summon supply drops or
/// alien-show Whale Sponsors, and wire tripwire alarms that ping your HUD
/// with endless incremental `signal_tier` range scaling (`1..infinity`).
pub mod sign_beacon {
    use serde::{Deserialize, Serialize};

    /// Archetype of a deployed survival beacon or signal device.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum BeaconKind {
        MapWaypoint,
        SupplyFlare,
        PerimeterAlarm,
        DistressTransponder,
    }

    /// One placed beacon or triggered signal.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SignalBeacon {
        pub id: String,
        pub kind: BeaconKind,
        pub label: String,
        pub at: [f32; 2],
        pub signal_tier: u32,
        pub active: bool,
        pub alerts_triggered: u32,
    }

    impl SignalBeacon {
        pub fn deploy(
            id: impl Into<String>,
            kind: BeaconKind,
            label: impl Into<String>,
            at: [f32; 2],
        ) -> Self {
            Self {
                id: id.into(),
                kind,
                label: label.into(),
                at,
                signal_tier: 1,
                active: true,
                alerts_triggered: 0,
            }
        }

        /// Endless incremental broadcast range upgrade (+35% range per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.signal_tier = self.signal_tier.saturating_add(tiers);
        }

        /// Broadcast / detection radius in metres.
        pub fn range_m(&self) -> f32 {
            let base = match self.kind {
                BeaconKind::PerimeterAlarm => 25.0,
                BeaconKind::MapWaypoint => 250.0,
                BeaconKind::SupplyFlare => 400.0,
                BeaconKind::DistressTransponder => 600.0,
            };
            base * (1.0 + (self.signal_tier.saturating_sub(1) as f32) * 0.35)
        }

        /// Check if an intruder at `pos` trips this perimeter alarm.
        pub fn check_intruder(&mut self, pos: [f32; 2]) -> bool {
            if !self.active || self.kind != BeaconKind::PerimeterAlarm {
                return false;
            }
            let dist = (self.at[0] - pos[0]).hypot(self.at[1] - pos[1]);
            if dist <= self.range_m() {
                self.alerts_triggered = self.alerts_triggered.saturating_add(1);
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
        fn perimeter_alarm_and_signal_beacon_scale_range_endlessly() {
            let mut alarm =
                SignalBeacon::deploy("a1", BeaconKind::PerimeterAlarm, "North Hatch", [0.0, 0.0]);
            assert!(!alarm.check_intruder([40.0, 0.0]));

            alarm.upgrade_incremental(4);
            assert!(alarm.range_m() > 55.0);
            assert!(alarm.check_intruder([40.0, 0.0]));
            assert_eq!(alarm.alerts_triggered, 1);
        }
    }
}

/// Living Bounty Hunters, Legal Defense Lawyers & Bail Bonds
/// (Mega-Batch #5, Guild 2 + GTA depth).
///
/// Connects `Government`, `TrialVerdict`, `DiplomacyBoard`, and `EconomyWorld`:
/// - Hire a defense lawyer (`legal_defense_bonus`) to swing public trials.
/// - Post bail to free a jailed actor before their trial date.
/// - Autonomous bounty hunter squads track wanted offenders across societies.
pub mod bounty_board {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    use crate::faction::{FactionWorld, TrialVerdict};

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct BountyHunterSquad {
        pub id: u64,
        pub name: String,
        pub skill: f32,
        pub hunting_offender: Option<String>,
        pub earned_credits: u32,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct LegalAndBountyBoard {
        pub hunters: Vec<BountyHunterSquad>,
        pub bail_bonds: BTreeMap<String, u32>,
    }

    impl LegalAndBountyBoard {
        /// Post bail for `actor` from `payer_faction`'s credits.
        pub fn post_bail(
            &mut self,
            actor: &str,
            payer: &str,
            amount: u32,
            credits: &mut BTreeMap<String, u32>,
        ) -> bool {
            let bal = credits.entry(payer.to_string()).or_default();
            if *bal < amount {
                return false;
            }
            *bal -= amount;
            *self.bail_bonds.entry(actor.to_string()).or_default() += amount;
            true
        }

        /// Run a trial with a hired defense lawyer (reduces effective case score!).
        pub fn defend_in_trial(
            factions: &mut FactionWorld,
            society: &str,
            accused: &str,
            lawyer_fee: u32,
        ) -> Option<TrialVerdict> {
            let gov = factions.governments.get_mut(society)?;
            Some(gov.run_trial(accused, lawyer_fee))
        }

        /// Assign idle bounty hunters to the highest-bounty offender in `factions`.
        pub fn dispatch_hunters(&mut self, factions: &FactionWorld) -> usize {
            let top = factions
                .crimes
                .iter()
                .max_by_key(|c| c.bounty_credits)
                .map(|c| c.offender.clone());
            let Some(target) = top else {
                return 0;
            };
            let mut assigned = 0;
            for h in &mut self.hunters {
                if h.hunting_offender.is_none() {
                    h.hunting_offender = Some(target.clone());
                    assigned += 1;
                }
            }
            assigned
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::faction::{Government, LawKind};

        #[test]
        fn bail_bonds_defense_lawyers_and_bounty_hunters_work_dry() {
            let mut board = LegalAndBountyBoard::default();
            board.hunters.push(BountyHunterSquad {
                id: 1,
                name: "Pale Riders".into(),
                skill: 0.8,
                hunting_offender: None,
                earned_credits: 0,
            });

            let mut credits = BTreeMap::new();
            credits.insert("player".into(), 1000);
            assert!(board.post_bail("Roxanne", "player", 250, &mut credits));
            assert_eq!(credits["player"], 750);

            let mut fw = FactionWorld::default();
            let mut gov = Government::town_default("town", "settlers");
            gov.file_evidence("town", "player", LawKind::NoTheft, 1.2, false);
            fw.governments.insert("town".into(), gov);
            fw.report_crime("town", "raiders", LawKind::LifeSacred);

            assert_eq!(board.dispatch_hunters(&fw), 1);
            assert_eq!(
                board.hunters[0].hunting_offender.as_deref(),
                Some("raiders")
            );
            let verdict =
                LegalAndBountyBoard::defend_in_trial(&mut fw, "town", "player", 600).unwrap();
            assert_eq!(
                verdict,
                TrialVerdict::Acquitted,
                "top defense lawyer wins acquittal"
            );
        }
    }
}

/// Brokered Contracts: Sabotage, Extraction, Kidnapping & Rescue (`bounty_contracts.rs`).
///
/// Pure engine-agnostic contract-broker board: factions, syndicates, and alien
/// fixers post escrowed missions (sabotage a rival lab, rescue a hostage,
/// extract a target) that any actor can accept and complete for payout.
pub mod bounty_contracts {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Type of brokered contract.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ContractKind {
        SabotageFacility,
        RescueHostage,
        ExtractTarget,
        EliminateRival,
        SmugglePackage,
    }

    /// One escrowed contract on the board.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct BrokerContract {
        pub id: u64,
        pub client: String,
        pub kind: ContractKind,
        pub target: String,
        pub reward: u32,
        pub accepted_by: Option<String>,
        pub completed: bool,
    }

    /// Complete brokered contract board.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct ContractBoard {
        pub next_id: u64,
        pub contracts: BTreeMap<u64, BrokerContract>,
    }

    impl ContractBoard {
        pub fn post(
            &mut self,
            client: impl Into<String>,
            kind: ContractKind,
            target: impl Into<String>,
            reward: u32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.contracts.insert(
                id,
                BrokerContract {
                    id,
                    client: client.into(),
                    kind,
                    target: target.into(),
                    reward: reward.max(25),
                    accepted_by: None,
                    completed: false,
                },
            );
            id
        }

        pub fn accept(&mut self, id: u64, contractor: impl Into<String>) -> bool {
            let Some(c) = self.contracts.get_mut(&id) else {
                return false;
            };
            if c.completed || c.accepted_by.is_some() {
                return false;
            }
            c.accepted_by = Some(contractor.into());
            true
        }

        /// Complete an accepted contract, paying its escrowed reward into `credits`.
        pub fn complete(
            &mut self,
            id: u64,
            credits: &mut BTreeMap<String, u32>,
        ) -> Option<(String, u32)> {
            let c = self.contracts.get_mut(&id)?;
            if c.completed {
                return None;
            }
            let contractor = c.accepted_by.clone()?;
            c.completed = true;
            let bal = credits.entry(contractor.clone()).or_default();
            *bal = bal.saturating_add(c.reward);
            Some((contractor, c.reward))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn brokered_contracts_accept_and_pay_escrow_on_completion() {
            let mut board = ContractBoard::default();
            let cid = board.post("bunker_east", ContractKind::RescueHostage, "scout_7", 450);
            assert!(board.accept(cid, "player"));
            assert!(!board.accept(cid, "other_merc"));

            let mut credits = BTreeMap::new();
            let paid = board.complete(cid, &mut credits);
            assert_eq!(paid, Some(("player".into(), 450)));
            assert_eq!(credits["player"], 450);
        }
    }
}

/// Truman-Show Camera-Play Stunts, Viral Clips & Showman Fame (`Stunts 1`).
///
/// Rewards playing to the alien cameras (`!camera_blackout`): stylish parries,
/// grapple takedowns, elemental chain kills, and storm-forging during live
/// broadcasts spawn viral clips, surge viewer counts, and tip credits.
/// scaling endlessly via `showman_tier` (`1..infinity`).
pub mod show_stunts {
    use serde::{Deserialize, Serialize};

    /// Type of camera-worthy stunt performed.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum StuntKind {
        PerfectParryKill,
        GrappleAirTakedown,
        ElementalChainMulti,
        StormEdgeLoot,
        BossSoloClear,
    }

    /// Viral clip reward generated by a televised stunt.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct ViralClip {
        pub headline: String,
        pub viewer_surge: u32,
        pub popularity_gain: f32,
        pub sponsor_tips: u32,
    }

    /// Player's showmanship & viral highlight reel tracker.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct ShowmanCareer {
        pub showman_tier: u32,
        pub viral_clips: u64,
        pub total_tips_earned: u64,
    }

    impl Default for ShowmanCareer {
        fn default() -> Self {
            Self {
                showman_tier: 1,
                viral_clips: 0,
                total_tips_earned: 0,
            }
        }
    }

    impl ShowmanCareer {
        /// Record a stunt; yields `None` during a camera blackout (stealth window!).
        pub fn record_stunt(
            &mut self,
            stunt: StuntKind,
            camera_blackout: bool,
            style_mult: f32,
        ) -> Option<ViralClip> {
            if camera_blackout {
                return None;
            }
            self.viral_clips = self.viral_clips.saturating_add(1);
            if self.viral_clips.is_multiple_of(5) {
                self.showman_tier = self.showman_tier.saturating_add(1);
            }
            let tier_mult = 1.0 + (self.showman_tier.saturating_sub(1) as f32) * 0.20;
            let sm = style_mult.max(1.0);
            let (headline, base_viewers, base_pop, base_tips) = match stunt {
                StuntKind::PerfectParryKill => ("FRAME-PERFECT PARRY EXECUTION!", 450, 0.08, 60),
                StuntKind::GrappleAirTakedown => ("MID-AIR GRAPPLE TAKEDOWN!", 650, 0.11, 95),
                StuntKind::ElementalChainMulti => ("CHAIN-REACTION WIPEOUT!", 900, 0.14, 140),
                StuntKind::StormEdgeLoot => ("STORM-EDGE DAREDEVIL HEIST!", 750, 0.12, 120),
                StuntKind::BossSoloClear => ("SOLO ALPHA BOSS SLAYER!", 1500, 0.22, 260),
            };
            let viewer_surge = ((base_viewers as f32) * tier_mult * sm).round() as u32;
            let sponsor_tips = ((base_tips as f32) * tier_mult * sm).round() as u32;
            self.total_tips_earned = self
                .total_tips_earned
                .saturating_add(u64::from(sponsor_tips));

            Some(ViralClip {
                headline: headline.to_string(),
                viewer_surge,
                popularity_gain: (base_pop * sm).min(0.5),
                sponsor_tips,
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn camera_stunts_pay_viral_tips_when_broadcasting_and_silent_in_blackout() {
            let mut career = ShowmanCareer::default();
            assert!(
                career
                    .record_stunt(StuntKind::PerfectParryKill, true, 1.5)
                    .is_none()
            );

            let c1 = career
                .record_stunt(StuntKind::PerfectParryKill, false, 1.5)
                .unwrap();
            assert!(c1.viewer_surge >= 600);
            assert!(c1.sponsor_tips >= 80);

            for _ in 0..10 {
                let _ = career.record_stunt(StuntKind::ElementalChainMulti, false, 2.0);
            }
            assert!(career.showman_tier >= 3);
            let c2 = career
                .record_stunt(StuntKind::PerfectParryKill, false, 1.5)
                .unwrap();
            assert!(c2.sponsor_tips > c1.sponsor_tips);
        }
    }
}

/// Alien TV live production, edited recaps, sponsors & pay-per-view (`show_production.rs`).
///
/// Covers `Show 2, 4, 5, 6, 7, 8` in one DRY engine: live camera framing,
/// sensationalized recaps, sponsor product drops, ratings-driven director
/// trouble, per-person popularity favor/torment, and pay-per-view spy channels.
pub mod show_production {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One alien sponsor commercial whose product actually spawns in surface loot.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SponsorSpot {
        pub brand: String,
        pub item: String,
        pub drop_count: u32,
    }

    /// Complete TV broadcast production state.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct ShowProduction {
        pub live_target_actor: u64,
        pub ratings: f32,
        pub dull_ticks: u32,
        pub popularity: BTreeMap<u64, f32>,
        pub active_sponsors: Vec<SponsorSpot>,
        pub ppv_unlocked_bunkers: Vec<String>,
        pub edited_recaps: Vec<String>,
    }

    impl ShowProduction {
        /// Dramatically edit a raw deed into a sensationalized "LAST TIME ON TOPSIDE" recap.
        pub fn edit_recap(&mut self, actor: &str, raw_deed: &str) -> String {
            let line = format!("EXCLUSIVE DRAMA: {actor} shocked the galaxy - \"{raw_deed}\"!");
            self.edited_recaps.push(line.clone());
            if self.edited_recaps.len() > 16 {
                self.edited_recaps.remove(0);
            }
            line
        }

        /// Record a sponsor commercial that seeds real items into surface loot tables.
        pub fn air_sponsor(
            &mut self,
            brand: impl Into<String>,
            item: impl Into<String>,
            drop_count: u32,
        ) {
            self.active_sponsors.push(SponsorSpot {
                brand: brand.into(),
                item: item.into(),
                drop_count: drop_count.max(1),
            });
        }

        /// Step viewer ratings: dull stretches drop ratings and return `true` when
        /// the Alien Director should send trouble (`Show 6`).
        pub fn tick_ratings(&mut self, exciting_deed: bool) -> bool {
            if exciting_deed {
                self.dull_ticks = 0;
                self.ratings = (self.ratings + 0.15).clamp(0.1, 5.0);
                false
            } else {
                self.dull_ticks = self.dull_ticks.saturating_add(1);
                self.ratings = (self.ratings - 0.02).max(0.1);
                if self.dull_ticks >= 12 {
                    self.dull_ticks = 0;
                    true
                } else {
                    false
                }
            }
        }

        /// Shift a contestant's popularity (`Show 7`: favorites get gifts, hated get hard storms).
        pub fn shift_popularity(&mut self, actor_id: u64, delta: f32) -> f32 {
            let p = self.popularity.entry(actor_id).or_insert(0.0);
            *p = (*p + delta).clamp(-10.0, 10.0);
            *p
        }

        /// Unlock a rival bunker's live pay-per-view spy channel (`Show 8`).
        pub fn unlock_ppv(&mut self, bunker_id: impl Into<String>) -> bool {
            let id = bunker_id.into();
            if self.ppv_unlocked_bunkers.contains(&id) {
                return false;
            }
            self.ppv_unlocked_bunkers.push(id);
            true
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn show_production_edits_recaps_tracks_dull_trouble_and_ppv() {
            let mut prod = ShowProduction {
                ratings: 1.0,
                ..Default::default()
            };
            assert!(
                prod.edit_recap("Player", "raided the clinic")
                    .contains("EXCLUSIVE DRAMA")
            );
            prod.air_sponsor("Zorg Cola", "soda", 4);
            assert_eq!(prod.active_sponsors.len(), 1);
            let mut trouble = false;
            for _ in 0..12 {
                if prod.tick_ratings(false) {
                    trouble = true;
                }
            }
            assert!(trouble);
            assert!(prod.shift_popularity(1, 3.5) > 3.0);
            assert!(prod.unlock_ppv("bunker_east"));
        }
    }
}

/// Pirate Radio Stations, Propaganda & Signal Triangulation (`radio_pirate.rs`).
///
/// Pure engine-agnostic rebel broadcasting layer: run illicit transmitters
/// that shift district morale or expose alien secrets while faction hunter
/// teams gradually triangulate your signal unless you relocate.
pub mod radio_pirate {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One active pirate radio transmitter.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct PirateStation {
        pub id: u64,
        pub callsign: String,
        pub operator: String,
        pub district: String,
        pub power_watts: f32,
        /// Triangulation progress (0.0..=1.0). At 1.0, enforcers pinpoint the site!
        pub triangulation: f32,
        pub raided: bool,
    }

    /// Complete pirate broadcast registry.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct PirateBroadcastBoard {
        pub next_id: u64,
        pub stations: BTreeMap<u64, PirateStation>,
    }

    impl PirateBroadcastBoard {
        pub fn start_station(
            &mut self,
            callsign: impl Into<String>,
            operator: impl Into<String>,
            district: impl Into<String>,
            power_watts: f32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.stations.insert(
                id,
                PirateStation {
                    id,
                    callsign: callsign.into(),
                    operator: operator.into(),
                    district: district.into(),
                    power_watts: power_watts.clamp(10.0, 5000.0),
                    triangulation: 0.0,
                    raided: false,
                },
            );
            id
        }

        /// Broadcast one propaganda/truth show; returns audience reach and whether triangulated.
        pub fn broadcast(&mut self, id: u64, hunter_intensity: f32) -> (u32, bool) {
            let Some(s) = self.stations.get_mut(&id) else {
                return (0, false);
            };
            if s.raided {
                return (0, true);
            }
            let reach = (s.power_watts * 0.4).round() as u32;
            let trace_gain = (s.power_watts / 2500.0) * hunter_intensity.clamp(0.1, 2.0) * 0.35;
            s.triangulation = (s.triangulation + trace_gain).min(1.0);
            if s.triangulation >= 1.0 {
                s.raided = true;
            }
            (reach, s.raided)
        }

        /// Relocate the mobile transmitter to reset triangulation progress.
        pub fn relocate(&mut self, id: u64, new_district: impl Into<String>) -> bool {
            let Some(s) = self.stations.get_mut(&id) else {
                return false;
            };
            if s.raided {
                return false;
            }
            s.district = new_district.into();
            s.triangulation = 0.0;
            true
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn pirate_radio_reaches_listeners_and_resets_triangulation_on_relocation() {
            let mut board = PirateBroadcastBoard::default();
            let st = board.start_station("FREE-99", "player", "town", 2000.0);
            let (reach, raided) = board.broadcast(st, 1.0);
            assert!(reach >= 800);
            assert!(!raided);
            assert!(board.stations[&st].triangulation > 0.0);

            assert!(board.relocate(st, "industrial"));
            assert_eq!(board.stations[&st].triangulation, 0.0);
        }
    }
}

/// Recruitable NPC Squad Tactics, Stances & Endless Leadership (`Squad 1`).
///
/// Command bunker allies, rescued wanderers, or hired mercs during monument
/// raids and boarded-house assaults with instant stances (`Aggressive`,
/// `StealthFollow`, `Flank`, `HoldPosition`, `LootSweep`) and endless
/// incremental `leadership_tier` scaling squad capacity and synergy buffs.
pub mod companion_squad {
    use serde::{Deserialize, Serialize};

    /// Tactical stance for an active squadmate.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum SquadStance {
        Aggressive,
        StealthFollow,
        Flank,
        HoldPosition,
        LootSweep,
    }

    /// One recruited squad member.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SquadMember {
        pub actor_id: u64,
        pub name: String,
        pub stance: SquadStance,
        pub morale: f32,
        pub kills: u32,
    }

    /// Player or faction tactical squad roster.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct TacticalSquad {
        pub leadership_tier: u32,
        pub members: Vec<SquadMember>,
    }

    impl Default for TacticalSquad {
        fn default() -> Self {
            Self {
                leadership_tier: 1,
                members: Vec::new(),
            }
        }
    }

    impl TacticalSquad {
        /// Endless incremental leadership upgrade (+1 max squad slot every 2 tiers & +5% damage synergy per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.leadership_tier = self.leadership_tier.saturating_add(tiers);
        }

        pub fn max_members(&self) -> usize {
            2 + (self.leadership_tier / 2) as usize
        }

        pub fn synergy_damage_mult(&self) -> f32 {
            let count_bonus = (self.members.len() as f32) * 0.06;
            let tier_bonus = (self.leadership_tier.saturating_sub(1) as f32) * 0.05;
            1.0 + count_bonus + tier_bonus
        }

        pub fn recruit(&mut self, actor_id: u64, name: impl Into<String>) -> bool {
            if self.members.len() >= self.max_members()
                || self.members.iter().any(|m| m.actor_id == actor_id)
            {
                return false;
            }
            self.members.push(SquadMember {
                actor_id,
                name: name.into(),
                stance: SquadStance::StealthFollow,
                morale: 0.85,
                kills: 0,
            });
            true
        }

        /// Issue one stance command to the entire squad.
        pub fn order_all(&mut self, stance: SquadStance) {
            for m in &mut self.members {
                m.stance = stance;
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn tactical_squad_recruits_orders_and_scales_leadership_endlessly() {
            let mut sq = TacticalSquad::default();
            assert!(sq.recruit(10, "Roxanne"));
            assert!(sq.recruit(11, "Cole"));
            assert!(!sq.recruit(12, "Pearl")); // cap 2 at tier 1

            sq.upgrade_incremental(4);
            assert!(sq.recruit(12, "Pearl"));
            sq.order_all(SquadStance::Flank);
            assert!(sq.members.iter().all(|m| m.stance == SquadStance::Flank));
            assert!(sq.synergy_damage_mult() > 1.35);
        }
    }
}

/// Craftable Companion Drones, Pack-Hounds & Storm-Scouts (`Drone 1`).
///
/// Autonomous survival-craft helpers built at the workbench: carry extra
/// monument loot, scan for hidden switches/secrets within sensor radius,
/// and scale endlessly via incremental `module_tier` upgrades (`1..infinity`).
pub mod companion_craft {
    use serde::{Deserialize, Serialize};

    /// Archetype of a crafted autonomous companion.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum CompanionRole {
        ScavengerDrone,
        PackHound,
        StormScout,
        ShieldBot,
    }

    /// One crafted companion unit with endless incremental module scaling.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct CraftedCompanion {
        pub id: String,
        pub role: CompanionRole,
        pub module_tier: u32,
        pub battery_pct: f32,
        pub cargo_kg: f32,
        pub secrets_detected: u32,
    }

    impl CraftedCompanion {
        pub fn build(id: impl Into<String>, role: CompanionRole) -> Self {
            Self {
                id: id.into(),
                role,
                module_tier: 1,
                battery_pct: 100.0,
                cargo_kg: 0.0,
                secrets_detected: 0,
            }
        }

        /// Endless incremental module upgrade (+15% capacity, sensor radius, and shield/laser output per tier).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.module_tier = self.module_tier.saturating_add(tiers);
        }

        fn tier_mult(&self) -> f32 {
            1.0 + (self.module_tier.saturating_sub(1) as f32) * 0.15
        }

        pub fn max_cargo_kg(&self) -> f32 {
            let base = match self.role {
                CompanionRole::PackHound => 90.0,
                CompanionRole::ScavengerDrone => 45.0,
                CompanionRole::StormScout => 20.0,
                CompanionRole::ShieldBot => 30.0,
            };
            base * self.tier_mult()
        }

        pub fn scan_radius_m(&self) -> f32 {
            let base = match self.role {
                CompanionRole::StormScout => 35.0,
                CompanionRole::ScavengerDrone => 22.0,
                CompanionRole::PackHound => 16.0,
                CompanionRole::ShieldBot => 12.0,
            };
            base * self.tier_mult()
        }

        /// Load loot into this companion's pack; returns true if accepted.
        pub fn load_loot(&mut self, weight_kg: f32) -> bool {
            if self.cargo_kg + weight_kg > self.max_cargo_kg() {
                return false;
            }
            self.cargo_kg += weight_kg;
            true
        }

        /// Perform an active scan ping for hidden switches or caches within `scan_radius_m`.
        pub fn scan_for_secret(&mut self, secret_distance_m: f32) -> bool {
            if self.battery_pct < 5.0 || secret_distance_m > self.scan_radius_m() {
                return false;
            }
            self.battery_pct = (self.battery_pct - 5.0).max(0.0);
            self.secrets_detected = self.secrets_detected.saturating_add(1);
            true
        }

        /// Recharge battery from a powered bunker circuit.
        pub fn recharge(&mut self, dt_secs: f32, grid_powered: bool) {
            if grid_powered {
                self.battery_pct = (self.battery_pct + dt_secs * 2.5).min(100.0);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn companion_drone_scans_secrets_hauls_loot_and_scales_endlessly() {
            let mut scout = CraftedCompanion::build("scout-1", CompanionRole::StormScout);
            assert!(!scout.scan_for_secret(50.0));

            scout.upgrade_incremental(5);
            assert!(scout.scan_radius_m() > 60.0);
            assert!(scout.scan_for_secret(50.0));
            assert_eq!(scout.secrets_detected, 1);

            let mut hound = CraftedCompanion::build("hound-1", CompanionRole::PackHound);
            hound.upgrade_incremental(4);
            assert!(hound.load_loot(130.0));
            assert!(!hound.load_loot(50.0));
        }
    }
}

/// Portable Field Camps, Spread-Out Bedroll Network & Hidden Stashes (`Camp 1`).
///
/// Supports spreading respawn beds across the map ("protect your bed at all
/// costs, or spread your bed around"), burying stealth loot stashes with
/// concealment checks, and endlessly upgrading camp comfort/cooldowns via
/// incremental `camp_tier` (`1..infinity`).
pub mod camp_blueprint {
    use serde::{Deserialize, Serialize};

    /// One deployed field bedroll or forward camp.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct FieldBed {
        pub id: String,
        pub label: String,
        pub at: [f32; 2],
        pub camp_tier: u32,
        pub cooldown_secs: f32,
        pub concealed: f32,
        pub intact: bool,
    }

    impl FieldBed {
        pub fn deploy(
            id: impl Into<String>,
            label: impl Into<String>,
            at: [f32; 2],
            concealed: f32,
        ) -> Self {
            Self {
                id: id.into(),
                label: label.into(),
                at,
                camp_tier: 1,
                cooldown_secs: 0.0,
                concealed: concealed.clamp(0.0, 1.0),
                intact: true,
            }
        }

        /// Endless incremental camp upgrade (reduces respawn cooldown & boosts concealment).
        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.camp_tier = self.camp_tier.saturating_add(tiers);
            self.concealed = (self.concealed + (tiers as f32) * 0.04).min(0.98);
        }

        /// Base respawn cooldown shrinks asymptotically with `camp_tier`.
        pub fn respawn_cooldown_secs(&self) -> f32 {
            (180.0 / (1.0 + (self.camp_tier.saturating_sub(1) as f32) * 0.15)).max(15.0)
        }

        /// Use this bed for respawn; returns true if intact and off cooldown.
        pub fn respawn_here(&mut self) -> bool {
            if !self.intact || self.cooldown_secs > 0.0 {
                return false;
            }
            self.cooldown_secs = self.respawn_cooldown_secs();
            true
        }

        pub fn tick(&mut self, dt_secs: f32) {
            if self.cooldown_secs > 0.0 {
                self.cooldown_secs = (self.cooldown_secs - dt_secs).max(0.0);
            }
        }
    }

    /// Network of spread-out beds and buried stashes owned by one survivor/faction.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct CampNetwork {
        pub beds: Vec<FieldBed>,
    }

    impl CampNetwork {
        /// Pick the nearest intact, off-cooldown bed to `death_pos`.
        pub fn nearest_ready_bed(&mut self, death_pos: [f32; 2]) -> Option<&mut FieldBed> {
            let idx = self
                .beds
                .iter()
                .enumerate()
                .filter(|(_, b)| b.intact && b.cooldown_secs <= 0.0)
                .min_by(|(_, a), (_, b)| {
                    let da = (a.at[0] - death_pos[0]).hypot(a.at[1] - death_pos[1]);
                    let db = (b.at[0] - death_pos[0]).hypot(b.at[1] - death_pos[1]);
                    da.total_cmp(&db)
                })?
                .0;
            Some(&mut self.beds[idx])
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn spread_bed_network_selects_nearest_ready_and_scales_cooldown() {
            let mut net = CampNetwork::default();
            let mut b1 = FieldBed::deploy("b1", "Ridge Bag", [100.0, 0.0], 0.4);
            b1.upgrade_incremental(5);
            let b2 = FieldBed::deploy("b2", "Bunker Cot", [0.0, 0.0], 0.9);
            net.beds.push(b1);
            net.beds.push(b2);

            let chosen = net.nearest_ready_bed([85.0, 10.0]).unwrap();
            assert_eq!(chosen.id, "b1");
            assert!(chosen.respawn_cooldown_secs() < 120.0);
            assert!(chosen.respawn_here());

            // While b1 is on cooldown, fallback automatically picks b2.
            let fallback = net.nearest_ready_bed([85.0, 10.0]).unwrap();
            assert_eq!(fallback.id, "b2");
        }
    }
}

/// Rust-Style Repair Bench, Recycler & Weapon Mod Attachments (`repair_bench.rs`).
///
/// Pure engine-agnostic gear-maintenance & salvaging layer (`Repair 1`):
/// - **Repair Bench:** Restores durability for partial material cost with slight
///   max-durability wear so veteran weapons carry history.
/// - **Recycler:** Breaks down unwanted looted items into 50% of their recipe
///   materials + scrap so EVERY piece of loot feels valuable!
/// - **Modular Attachments:** Snap silencers, scopes, extended mags, and
///   elemental coils onto weapons dynamically.
pub mod repair_bench {
    use std::collections::BTreeSet;

    use serde::{Deserialize, Serialize};

    /// One modular attachment snapped onto a weapon or tool.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    pub enum AttachmentKind {
        Silencer,
        HoloSight,
        ExtendedMag,
        Foregrip,
        ShockCoil,
        ThermalBarrel,
    }

    /// Durability & attachment state of one crafted/looted gear piece.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct GearMaintenance {
        pub item_name: String,
        pub durability: f32,
        pub max_durability: f32,
        pub attachments: BTreeSet<AttachmentKind>,
    }

    impl GearMaintenance {
        pub fn new(item_name: impl Into<String>, max_durability: f32) -> Self {
            let m = max_durability.max(10.0);
            Self {
                item_name: item_name.into(),
                durability: m,
                max_durability: m,
                attachments: BTreeSet::new(),
            }
        }

        pub fn wear(&mut self, amount: f32) -> bool {
            self.durability = (self.durability - amount.abs()).max(0.0);
            self.durability <= 0.0
        }

        /// Repair to full current max durability, slightly reducing max durability (5% Rust wear).
        /// Returns fraction of base craft cost required (0.0..=0.5).
        pub fn repair(&mut self) -> f32 {
            if self.durability >= self.max_durability {
                return 0.0;
            }
            let missing_frac =
                ((self.max_durability - self.durability) / self.max_durability).clamp(0.0, 1.0);
            self.max_durability = (self.max_durability * 0.95).max(10.0);
            self.durability = self.max_durability;
            (missing_frac * 0.5).max(0.05)
        }

        pub fn attach(&mut self, mod_kind: AttachmentKind) -> bool {
            self.attachments.insert(mod_kind)
        }

        /// Effective `(noise_mult, accuracy_mult, mag_mult)` from snapped attachments.
        pub fn stat_multipliers(&self) -> (f32, f32, f32) {
            let noise = if self.attachments.contains(&AttachmentKind::Silencer) {
                0.25
            } else {
                1.0
            };
            let acc =
                1.0 + if self.attachments.contains(&AttachmentKind::HoloSight) {
                    0.2
                } else {
                    0.0
                } + if self.attachments.contains(&AttachmentKind::Foregrip) {
                    0.15
                } else {
                    0.0
                };
            let mag = if self.attachments.contains(&AttachmentKind::ExtendedMag) {
                1.5
            } else {
                1.0
            };
            (noise, acc, mag)
        }
    }

    /// Recycle an item's recipe inputs into recovered scrap/components (50% yield, minimum 1).
    pub fn recycle_yield(
        recipe_inputs: &[(&str, u32)],
        durability_frac: f32,
    ) -> Vec<(String, u32)> {
        let scale = (0.35 + durability_frac.clamp(0.0, 1.0) * 0.25).clamp(0.35, 0.6);
        recipe_inputs
            .iter()
            .filter_map(|&(item, qty)| {
                let out = ((qty as f32) * scale).floor() as u32;
                (out > 0).then(|| (item.to_string(), out))
            })
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn repair_bench_attachments_and_recycler_yield_work_dry() {
            let mut gun = GearMaintenance::new("pipe_shotgun", 100.0);
            assert!(!gun.wear(60.0));
            let cost = gun.repair();
            assert!(cost > 0.25 && cost <= 0.5);
            assert!((gun.max_durability - 95.0).abs() < 1e-4);

            assert!(gun.attach(AttachmentKind::Silencer));
            assert!(gun.attach(AttachmentKind::ExtendedMag));
            let (noise, _, mag) = gun.stat_multipliers();
            assert!(noise < 0.3);
            assert!((mag - 1.5).abs() < 1e-4);

            let rec = recycle_yield(&[("metal_fragments", 20), ("wood", 10)], 1.0);
            assert_eq!(
                rec,
                vec![("metal_fragments".into(), 12), ("wood".into(), 6)]
            );
        }
    }
}

/// Generative Relics, Artifacts, Reverse-Engineering & Cursed Tech
/// (Mega-Batch #3, topside-goal North Star).
///
/// Ordinary gear, alien devices, and Chaos remnants accumulate real history,
/// `MatterProps`, and chained `RuleGraph` rules to become legendary Relics
/// (Caves of Qud / Dwarf Fortress principle), and any faction can reverse-
/// engineer a captured relic into a mass-producible `ChainRecipe` blueprint.
pub mod relics {
    use serde::{Deserialize, Serialize};

    use crate::chemistry::MatterProps;
    use crate::economy::ChainRecipe;
    use crate::roll::salted_index;
    use crate::rules::RuleGraph;

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Relic {
        pub id: u64,
        pub name: String,
        pub origin_item: String,
        pub creator: String,
        pub tier: u32,
        pub matter: MatterProps,
        pub rules: RuleGraph,
        pub history: Vec<String>,
        pub corrupted: bool,
        pub reverse_engineered_by: Vec<String>,
    }

    impl Relic {
        /// Elevate an ordinary item/device into a named Relic from real world deeds.
        pub fn forge_from_history(
            seed: u64,
            origin_item: &str,
            creator: &str,
            tier: u32,
            matter: MatterProps,
            deed: &str,
        ) -> Self {
            const EPITHETS: [&str; 8] = [
                "Sun-Scarred",
                "Static",
                "Oathbound",
                "Rift",
                "Cinder",
                "Gilded",
                "Hollow",
                "Void",
            ];
            let ep = EPITHETS[salted_index(seed, 1, EPITHETS.len() as u64) as usize];
            let id = salted_index(seed, 9, 1_000_000) + 1;
            Self {
                id,
                name: format!("{ep} {origin_item}"),
                origin_item: origin_item.to_string(),
                creator: creator.to_string(),
                tier: tier.max(1),
                matter,
                rules: RuleGraph::generate(seed ^ 0x7E11, (tier.min(3)) as usize),
                history: vec![format!("Forged by {creator}: {deed}")],
                corrupted: false,
                reverse_engineered_by: Vec::new(),
            }
        }

        /// Record another historic event (kill, heist, storm survival) onto this relic.
        pub fn record_legend(&mut self, event: impl Into<String>) {
            self.history.push(event.into());
        }

        /// Chaos exposure corrupts the relic, mutating a wild new `RuleGraph` rule.
        pub fn corrupt_by_chaos(&mut self, seed: u64) {
            self.corrupted = true;
            self.rules.mutate(seed ^ self.id);
            self.history
                .push("Touched by The Other (Chaos-mutated)".to_string());
        }

        /// Reverse-engineer this relic into a reusable `ChainRecipe` for factories
        /// once `tech_level >= self.tier`.
        pub fn reverse_engineer(&mut self, faction: &str, tech_level: u32) -> Option<ChainRecipe> {
            if tech_level < self.tier {
                return None;
            }
            if !self.reverse_engineered_by.iter().any(|f| f == faction) {
                self.reverse_engineered_by.push(faction.to_string());
                self.history
                    .push(format!("Reverse-engineered by {faction}"));
            }
            let input_mat = if self.matter.conductivity > 0.7 {
                "broadcast crystal"
            } else if self.matter.flammability > 0.6 {
                "sulfur"
            } else {
                "scrap"
            };
            Some(ChainRecipe {
                name: format!("manufacture {}", self.origin_item),
                inputs: vec![(input_mat.to_string(), self.tier.max(1) * 2)],
                output: (format!("replica_{}", self.origin_item), 1),
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn relic_accumulates_history_corrupts_and_reverse_engineers_into_factory_recipe() {
            let mut r = Relic::forge_from_history(
                42,
                "plasma_cutter",
                "Mina",
                3,
                MatterProps::electronics(),
                "cut open alien vault",
            );
            assert_eq!(r.rules.rules.len(), 3);
            assert!(
                r.reverse_engineer("player", 2).is_none(),
                "tech level too low"
            );
            let recipe = r
                .reverse_engineer("player", 3)
                .expect("tech level 3 unlocks blueprint");
            assert_eq!(recipe.output.0, "replica_plasma_cutter");
            r.corrupt_by_chaos(99);
            assert!(r.corrupted && r.rules.rules.len() == 4);
            assert!(r.history.len() >= 3);
        }
    }
}

/// Cooking, Spoilage, Preservation & Storm-Ready Meal Buffs (`cooking_sim.rs`).
///
/// Pure engine-agnostic culinary & preservation layer (`Cooking 1`):
/// - Raw food spoils over time (accelerated by Rot Storms); smoking, salting,
///   or canning extends shelf-life for long bunker winters.
/// - Cooking ingredients together produces multi-buff meals (warmth vs cold
///   storms, radiation resistance, stamina regen, HP regen).
pub mod cooking_sim {
    use serde::{Deserialize, Serialize};

    /// Preservation state of a food item.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Preservation {
        Raw,
        Cooked,
        SmokedOrSalted,
        Canned,
    }

    /// Active dietary buff granted by eating a cooked meal.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct MealBuff {
        pub name: String,
        pub duration_secs: f32,
        pub warmth_bonus_c: f32,
        pub rad_resist: f32,
        pub stamina_mult: f32,
        pub heal_total: f32,
    }

    /// One perishable food stack tracked for spoilage.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct PerishableStack {
        pub item: String,
        pub preservation: Preservation,
        /// Freshness (1.0 = fresh, 0.0 = rotten).
        pub freshness: f32,
    }

    impl PerishableStack {
        /// Advance spoilage by `hours` (`rot_storm_mult` = 1.0 normal, 4.0 during Rot Storm).
        /// Returns `true` if the food spoiled completely.
        pub fn age(&mut self, hours: f32, rot_storm_mult: f32) -> bool {
            let rate_per_hour = match self.preservation {
                Preservation::Raw => 0.04,
                Preservation::Cooked => 0.02,
                Preservation::SmokedOrSalted => 0.004,
                Preservation::Canned => 0.0,
            };
            self.freshness = (self.freshness
                - hours.max(0.0) * rate_per_hour * rot_storm_mult.max(0.1))
            .max(0.0);
            self.freshness <= 0.0
        }
    }

    /// Combine 1..=3 ingredients at a stove/campfire into a multi-buff meal!
    pub fn cook_meal(ingredients: &[&str]) -> MealBuff {
        let mut buff = MealBuff {
            name: "Hearty Camp Stew".into(),
            duration_secs: 300.0,
            warmth_bonus_c: 4.0,
            rad_resist: 0.0,
            stamina_mult: 1.1,
            heal_total: 15.0,
        };
        for &ing in ingredients {
            match ing {
                "meat" | "venison" => {
                    buff.heal_total += 25.0;
                    buff.duration_secs += 120.0;
                }
                "pepper" | "coffee" => {
                    buff.warmth_bonus_c += 8.0;
                    buff.stamina_mult += 0.2;
                }
                "kelp" | "rad_herb" | "alien_spore" => {
                    buff.rad_resist = (buff.rad_resist + 0.35).min(0.8);
                }
                "grain" | "potato" => {
                    buff.duration_secs += 180.0;
                    buff.stamina_mult += 0.1;
                }
                _ => {
                    buff.heal_total += 8.0;
                }
            }
        }
        buff
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn raw_food_spoils_in_rot_storm_while_canned_endures_and_cooking_stacks_buffs() {
            let mut raw = PerishableStack {
                item: "raw_meat".into(),
                preservation: Preservation::Raw,
                freshness: 1.0,
            };
            let mut canned = PerishableStack {
                item: "canned_beans".into(),
                preservation: Preservation::Canned,
                freshness: 1.0,
            };
            assert!(raw.age(8.0, 4.0));
            assert!(!canned.age(48.0, 4.0));

            let stew = cook_meal(&["meat", "pepper", "kelp"]);
            assert!(stew.heal_total >= 40.0);
            assert!(stew.warmth_bonus_c >= 12.0);
            assert!(stew.rad_resist >= 0.35);
        }
    }
}

/// Fishing Rhythm, Snare Traps & Field Butchering (`fishing_hunting.rs`).
///
/// Pure engine-agnostic wilderness survival-craft layer (`Wild 1`):
/// - **Fishing Tension Minigame:** Reeling inside the sweetspot builds catch
///   progress; over-reeling spikes line tension until it snaps; storm fishing
///   can hook rare sunken loot!
/// - **Snare & Box Traps:** Baited traps left in the woods catch game overnight.
/// - **Field Skinning:** Harvesting carcasses yields meat, hide, bone, and tallow.
pub mod fishing_hunting {
    use serde::{Deserialize, Serialize};

    /// Live state of a fishing cast.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct FishingCast {
        pub fish_name: String,
        pub fish_tier: u8,
        pub catch_progress: f32,
        pub line_tension: f32,
        pub snapped: bool,
        pub landed: bool,
    }

    impl FishingCast {
        pub fn start(fish_name: impl Into<String>, fish_tier: u8) -> Self {
            Self {
                fish_name: fish_name.into(),
                fish_tier: fish_tier.max(1),
                catch_progress: 0.0,
                line_tension: 0.2,
                snapped: false,
                landed: false,
            }
        }

        /// Step one reel/slack tick (`reeling`: player holding reel; `fish_pulling`: fish thrashing).
        pub fn step(&mut self, reeling: bool, fish_pulling: bool, dt_secs: f32) {
            if self.snapped || self.landed {
                return;
            }
            let dt = dt_secs.max(0.0);
            if reeling {
                let tension_gain = if fish_pulling { 0.55 } else { 0.15 };
                self.line_tension = (self.line_tension + tension_gain * dt).min(1.0);
                self.catch_progress =
                    (self.catch_progress + if fish_pulling { 0.2 } else { 0.45 } * dt).min(1.0);
            } else {
                self.line_tension = (self.line_tension - 0.4 * dt).max(0.0);
                if fish_pulling {
                    self.catch_progress = (self.catch_progress - 0.1 * dt).max(0.0);
                }
            }
            if self.line_tension >= 1.0 {
                self.snapped = true;
            } else if self.catch_progress >= 1.0 {
                self.landed = true;
            }
        }
    }

    /// Placed wilderness snare/box trap.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct WildTrap {
        pub baited: bool,
        pub durability: u8,
        pub caught: Option<String>,
    }

    impl WildTrap {
        pub fn new(baited: bool) -> Self {
            Self {
                baited,
                durability: 5,
                caught: None,
            }
        }

        /// Check trap overnight (`wildlife_density`: 0.0..=1.0).
        pub fn step_night(&mut self, wildlife_density: f32) -> Option<String> {
            if !self.baited || self.durability == 0 || self.caught.is_some() {
                return self.caught.clone();
            }
            if wildlife_density >= 0.3 {
                self.baited = false;
                self.durability -= 1;
                self.caught = Some(if wildlife_density >= 0.7 {
                    "wild_wolf".into()
                } else {
                    "rabbit".into()
                });
            }
            self.caught.clone()
        }
    }

    /// Harvest raw survival-craft materials from a hunted carcass.
    pub fn butcher_carcass(species: &str, tool_tier: u8) -> Vec<(String, u32)> {
        let mult = (1 + (tool_tier / 2)) as u32;
        match species {
            "rabbit" => vec![("meat".into(), mult), ("hide".into(), 1)],
            "wild_wolf" | "wolf" => vec![
                ("meat".into(), 2 * mult),
                ("hide".into(), 2 * mult),
                ("animal_fat".into(), mult),
                ("bone".into(), 2),
            ],
            _ => vec![("alien_meat".into(), 2 * mult), ("chitin".into(), 2 * mult)],
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn fishing_tension_snare_traps_and_butchering_work_dry() {
            let mut cast = FishingCast::start("Storm Bass", 3);
            cast.step(true, false, 1.0);
            cast.step(false, true, 0.5);
            cast.step(true, false, 1.5);
            assert!(cast.landed);
            assert!(!cast.snapped);

            let mut trap = WildTrap::new(true);
            let prey = trap.step_night(0.8).unwrap();
            assert_eq!(prey, "wild_wolf");

            let drops = butcher_carcass(&prey, 2);
            assert!(drops.iter().any(|(k, v)| k == "animal_fat" && *v >= 2));
        }
    }
}

/// Hydroponics, Crop Genetics, Soil Fertility & Famine (`agriculture.rs`).
///
/// Pure engine-agnostic farming layer: surface plots (vulnerable to storms/rot)
/// vs subterranean bunker hydroponics (powered & shielded), selective seed
/// breeding for storm/radiation resistance, and soil fertility rotation.
pub mod agriculture {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Growing environment for a crop plot.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum PlotKind {
        SurfaceField,
        Greenhouse,
        BunkerHydroponics,
    }

    /// One active crop plot.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct CropPlot {
        pub id: u64,
        pub owner: String,
        pub crop: String,
        pub kind: PlotKind,
        pub growth: f32,
        pub fertility: f32,
        /// Genetic resilience to storms/radiation (0.0..=1.0).
        pub resilience: f32,
        pub powered: bool,
        pub alive: bool,
    }

    /// Complete agricultural grid across all factions.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct FarmGrid {
        pub next_id: u64,
        pub plots: BTreeMap<u64, CropPlot>,
    }

    impl FarmGrid {
        pub fn plant(
            &mut self,
            owner: impl Into<String>,
            crop: impl Into<String>,
            kind: PlotKind,
            resilience: f32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.plots.insert(
                id,
                CropPlot {
                    id,
                    owner: owner.into(),
                    crop: crop.into(),
                    kind,
                    growth: 0.0,
                    fertility: 1.0,
                    resilience: resilience.clamp(0.0, 1.0),
                    powered: true,
                    alive: true,
                },
            );
            id
        }

        /// Breed a hardier seed strain from two parent resilience scores.
        pub fn breed_strain(parent_a: f32, parent_b: f32) -> f32 {
            ((parent_a + parent_b) * 0.5 + 0.08).clamp(0.0, 1.0)
        }

        /// Advance all plots by one day; returns harvested `(owner, crop, qty)`.
        pub fn step_day(&mut self, storm_severity: f32) -> Vec<(String, String, u32)> {
            let mut harvests = Vec::new();
            for p in self.plots.values_mut() {
                if !p.alive {
                    continue;
                }
                if p.kind == PlotKind::BunkerHydroponics && !p.powered {
                    p.growth = (p.growth - 0.1).max(0.0);
                    continue;
                }
                if p.kind == PlotKind::SurfaceField && storm_severity > p.resilience + 0.25 {
                    p.alive = false;
                    continue;
                }
                let rate = match p.kind {
                    PlotKind::SurfaceField => 0.35 * p.fertility,
                    PlotKind::Greenhouse => 0.45 * p.fertility,
                    PlotKind::BunkerHydroponics => 0.55,
                };
                p.growth += rate;
                if p.growth >= 1.0 {
                    let qty = (4.0 + p.fertility * 6.0).round() as u32;
                    harvests.push((p.owner.clone(), p.crop.clone(), qty));
                    p.growth = 0.0;
                    if p.kind != PlotKind::BunkerHydroponics {
                        p.fertility = (p.fertility - 0.15).max(0.2);
                    }
                }
            }
            harvests
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn bunker_hydroponics_survives_storm_that_wipes_surface_crops() {
            let mut farms = FarmGrid::default();
            let surf = farms.plant("town", "wheat", PlotKind::SurfaceField, 0.2);
            let hydro = farms.plant("player", "algae_grain", PlotKind::BunkerHydroponics, 0.2);

            let _ = farms.step_day(0.8);
            assert!(!farms.plots[&surf].alive);
            assert!(farms.plots[&hydro].alive);

            let harvests = farms.step_day(0.0);
            assert_eq!(harvests.len(), 1);
            assert_eq!(harvests[0].0, "player");
            assert!(FarmGrid::breed_strain(0.4, 0.6) > 0.5);
        }
    }
}

/// Trauma, Cybernetics, Mutations & Black-Market Clinics (`medical_sim.rs`).
///
/// Pure engine-agnostic medical & augmentation layer: localized injuries
/// (bleeding, fracture, radiation burn), field triage vs clinic surgery,
/// cybernetic/alien implants, and storm-induced mutations.
pub mod medical_sim {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// A localized injury or condition on an actor.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum TraumaKind {
        Bleeding,
        Fracture,
        RadiationBurn,
        Concussion,
        Infection,
    }

    /// Installed cybernetic or alien biological augmentation.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Augment {
        pub name: String,
        pub speed_bonus: f32,
        pub armor_bonus: f32,
        pub stealth_bonus: f32,
        pub rejection_risk: f32,
    }

    /// Complete medical chart for one living actor.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct MedicalChart {
        pub traumas: Vec<TraumaKind>,
        pub augments: Vec<Augment>,
        pub mutations: Vec<String>,
        pub stability: f32,
    }

    /// Complete medical & augmentation ledger across all actors.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct MedicalSystem {
        pub charts: BTreeMap<String, MedicalChart>,
    }

    impl MedicalSystem {
        fn chart_mut(&mut self, actor: &str) -> &mut MedicalChart {
            self.charts
                .entry(actor.to_string())
                .or_insert_with(|| MedicalChart {
                    stability: 1.0,
                    ..Default::default()
                })
        }

        pub fn inflict_trauma(&mut self, actor: &str, trauma: TraumaKind) {
            let c = self.chart_mut(actor);
            if !c.traumas.contains(&trauma) {
                c.traumas.push(trauma);
            }
            c.stability = (c.stability - 0.15).max(0.0);
        }

        pub fn treat_trauma(&mut self, actor: &str, trauma: &TraumaKind) -> bool {
            let Some(c) = self.charts.get_mut(actor) else {
                return false;
            };
            let before = c.traumas.len();
            c.traumas.retain(|t| t != trauma);
            if c.traumas.len() < before {
                c.stability = (c.stability + 0.15).min(1.0);
                true
            } else {
                false
            }
        }

        pub fn install_augment(&mut self, actor: &str, augment: Augment) -> bool {
            let c = self.chart_mut(actor);
            if c.augments.iter().any(|a| a.name == augment.name) {
                return false;
            }
            c.stability = (c.stability - augment.rejection_risk.clamp(0.0, 0.5)).max(0.1);
            c.augments.push(augment);
            true
        }

        pub fn record_mutation(&mut self, actor: &str, mutation: impl Into<String>) {
            let m = mutation.into();
            let c = self.chart_mut(actor);
            if !c.mutations.contains(&m) {
                c.mutations.push(m);
            }
        }

        pub fn total_bonuses(&self, actor: &str) -> (f32, f32, f32) {
            let Some(c) = self.charts.get(actor) else {
                return (0.0, 0.0, 0.0);
            };
            c.augments.iter().fold((0.0, 0.0, 0.0), |(sp, ar, st), a| {
                (sp + a.speed_bonus, ar + a.armor_bonus, st + a.stealth_bonus)
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn trauma_triage_cybernetics_and_storm_mutations_work_dry() {
            let mut med = MedicalSystem::default();
            med.inflict_trauma("player", TraumaKind::Bleeding);
            med.inflict_trauma("player", TraumaKind::Fracture);
            assert!(med.treat_trauma("player", &TraumaKind::Bleeding));
            assert_eq!(med.charts["player"].traumas, vec![TraumaKind::Fracture]);

            assert!(med.install_augment(
                "player",
                Augment {
                    name: "subdermal_weave".into(),
                    speed_bonus: 0.1,
                    armor_bonus: 15.0,
                    stealth_bonus: 0.05,
                    rejection_risk: 0.1,
                }
            ));
            med.record_mutation("player", "rad_resistant_skin");
            let (sp, ar, st) = med.total_bonuses("player");
            assert!((sp - 0.1).abs() < 1e-5);
            assert!((ar - 15.0).abs() < 1e-5);
            assert!((st - 0.05).abs() < 1e-5);
            assert_eq!(
                med.charts["player"].mutations,
                vec!["rad_resistant_skin".to_string()]
            );
        }
    }
}

/// Emergent Cults, Sects, Rituals & Heresy (`cult_sim.rs`).
///
/// Pure engine-agnostic belief & cult simulation: apocalyptic storm cults,
/// anti-alien resistance cells, and civic sects that recruit followers, collect
/// tithes, perform rituals, and split in ideological schisms.
pub mod cult_sim {
    use std::collections::{BTreeMap, BTreeSet};

    use serde::{Deserialize, Serialize};

    /// Core doctrine of a movement or cult.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum DoctrineKind {
        StormWorship,
        AntiAlienResistance,
        TechAscension,
        CivicHarmony,
        ChaosVeneration,
    }

    /// One active sect or movement.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct CultMovement {
        pub name: String,
        pub founder: String,
        pub doctrine: DoctrineKind,
        pub followers: BTreeSet<String>,
        pub fervor: f32,
        pub tithe_rate: i64,
        pub treasury: i64,
    }

    /// Complete belief and cult network.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct CultNetwork {
        pub movements: BTreeMap<String, CultMovement>,
    }

    impl CultNetwork {
        pub fn found_movement(
            &mut self,
            name: impl Into<String>,
            founder: impl Into<String>,
            doctrine: DoctrineKind,
            tithe_rate: i64,
        ) -> bool {
            let name_s = name.into();
            if self.movements.contains_key(&name_s) {
                return false;
            }
            let founder_s = founder.into();
            let mut followers = BTreeSet::new();
            followers.insert(founder_s.clone());
            self.movements.insert(
                name_s.clone(),
                CultMovement {
                    name: name_s,
                    founder: founder_s,
                    doctrine,
                    followers,
                    fervor: 0.4,
                    tithe_rate: tithe_rate.max(0),
                    treasury: 0,
                },
            );
            true
        }

        pub fn recruit(&mut self, movement: &str, actor: impl Into<String>) -> bool {
            let Some(m) = self.movements.get_mut(movement) else {
                return false;
            };
            m.followers.insert(actor.into())
        }

        pub fn hold_ritual(&mut self, movement: &str, storm_active: bool) -> f32 {
            let Some(m) = self.movements.get_mut(movement) else {
                return 0.0;
            };
            let bonus = if storm_active && m.doctrine == DoctrineKind::StormWorship {
                0.35
            } else {
                0.15
            };
            m.fervor = (m.fervor + bonus).min(1.0);
            m.fervor
        }

        /// Collect daily tithes from followers and return total collected per movement.
        pub fn step_day(&mut self) -> Vec<(String, i64)> {
            let mut collected = Vec::new();
            for m in self.movements.values_mut() {
                let take = m.followers.len() as i64 * m.tithe_rate;
                if take > 0 {
                    m.treasury += take;
                    collected.push((m.name.clone(), take));
                }
                m.fervor = (m.fervor - 0.02).max(0.05);
            }
            collected
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cults_recruit_hold_storm_rituals_and_collect_tithes_dry() {
            let mut net = CultNetwork::default();
            assert!(net.found_movement(
                "Children of the Front",
                "prophet",
                DoctrineKind::StormWorship,
                15
            ));
            assert!(net.recruit("Children of the Front", "townsfolk_1"));
            assert!(net.recruit("Children of the Front", "townsfolk_2"));

            let fervor = net.hold_ritual("Children of the Front", true);
            assert!(fervor >= 0.7);

            let tithes = net.step_day();
            assert_eq!(tithes, vec![("Children of the Front".to_string(), 45)]);
            assert_eq!(net.movements["Children of the Front"].treasury, 45);
        }
    }
}

/// Mercenary Companies, Bodyguards & Payroll Mutinies (`mercenary.rs`).
///
/// Pure engine-agnostic hired-gun layer: hire bodyguards or assault squads
/// from independent mercenary outfits, pay daily retainer wages, track unit
/// morale, and trigger mutiny/contract abandonment when unpaid.
pub mod mercenary {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Role of a hired mercenary unit.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum MercRole {
        Bodyguard,
        AssaultSquad,
        ReconSniper,
        ConvoyEscort,
    }

    /// Active mercenary contract.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct MercContract {
        pub id: u64,
        pub company: String,
        pub employer: String,
        pub role: MercRole,
        pub strength: f32,
        pub daily_wage: i64,
        pub morale: f32,
        pub unpaid_days: u32,
        pub active: bool,
    }

    /// Complete mercenary registry across the world.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct MercenaryBoard {
        pub next_id: u64,
        pub contracts: BTreeMap<u64, MercContract>,
    }

    impl MercenaryBoard {
        pub fn hire(
            &mut self,
            company: impl Into<String>,
            employer: impl Into<String>,
            role: MercRole,
            strength: f32,
            daily_wage: i64,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.contracts.insert(
                id,
                MercContract {
                    id,
                    company: company.into(),
                    employer: employer.into(),
                    role,
                    strength: strength.max(5.0),
                    daily_wage: daily_wage.max(10),
                    morale: 0.85,
                    unpaid_days: 0,
                    active: true,
                },
            );
            id
        }

        /// Process daily payroll against `credits`. Returns `(paid_total, mutinied_contract_ids)`.
        pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> (u32, Vec<u64>) {
            let mut paid_total = 0u32;
            let mut mutinies = Vec::new();
            for c in self.contracts.values_mut() {
                if !c.active {
                    continue;
                }
                if let Ok(wage) = u32::try_from(c.daily_wage)
                    && crate::economy::transfer(credits, &c.employer, &c.company, wage)
                {
                    paid_total = paid_total.saturating_add(wage);
                    c.unpaid_days = 0;
                    c.morale = (c.morale + 0.05).min(1.0);
                } else {
                    c.unpaid_days += 1;
                    c.morale = (c.morale - 0.35).max(0.0);
                    if c.unpaid_days >= 2 || c.morale <= 0.15 {
                        c.active = false;
                        mutinies.push(c.id);
                    }
                }
            }
            (paid_total, mutinies)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn mercenary_payroll_keeps_loyal_and_unpaid_triggers_mutiny() {
            let mut board = MercenaryBoard::default();
            let paid_id = board.hire("Iron Wolves", "player", MercRole::Bodyguard, 40.0, 100);
            let broke_id = board.hire(
                "Red Hawks",
                "raider_boss",
                MercRole::AssaultSquad,
                60.0,
                200,
            );

            let mut credits = BTreeMap::new();
            credits.insert("player".into(), 500);
            credits.insert("raider_boss".into(), 0);

            let (p1, m1) = board.step_day(&mut credits);
            assert_eq!(p1, 100);
            assert!(m1.is_empty());

            let (p2, m2) = board.step_day(&mut credits);
            assert_eq!(p2, 100);
            assert_eq!(m2, vec![broke_id]);
            assert!(board.contracts[&paid_id].active);
            assert!(!board.contracts[&broke_id].active);
        }
    }
}

/// Autonomous Drones, Defense Turrets & Factory Bots (`robotics.rs`).
///
/// Pure engine-agnostic robotics layer: deployable scout drones, bunker
/// turrets, and hauling bots with battery charge, firmware tier, EMP
/// disablement, and maintenance wear.
pub mod robotics {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Role of an autonomous robotic unit.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum BotKind {
        ScoutDrone,
        BunkerTurret,
        HaulerBot,
        MedicDrone,
    }

    /// One deployed robotic unit.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct RobotUnit {
        pub id: u64,
        pub owner: String,
        pub kind: BotKind,
        pub firmware_tier: u8,
        pub battery: f32,
        pub emp_disabled_secs: f32,
        pub active: bool,
    }

    /// Complete robotics fleet across all bunkers and alien security.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct RoboticsFleet {
        pub next_id: u64,
        pub units: BTreeMap<u64, RobotUnit>,
    }

    impl RoboticsFleet {
        pub fn deploy(
            &mut self,
            owner: impl Into<String>,
            kind: BotKind,
            firmware_tier: u8,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.units.insert(
                id,
                RobotUnit {
                    id,
                    owner: owner.into(),
                    kind,
                    firmware_tier: firmware_tier.max(1),
                    battery: 1.0,
                    emp_disabled_secs: 0.0,
                    active: true,
                },
            );
            id
        }

        pub fn apply_emp(&mut self, duration_secs: f32, shielded_owner: Option<&str>) {
            for u in self.units.values_mut() {
                if shielded_owner.is_some_and(|s| s == u.owner) {
                    continue;
                }
                u.emp_disabled_secs = u.emp_disabled_secs.max(duration_secs.max(0.0));
            }
        }

        pub fn recharge(&mut self, unit_id: u64, amount: f32) -> bool {
            let Some(u) = self.units.get_mut(&unit_id) else {
                return false;
            };
            u.battery = (u.battery + amount.abs()).min(1.0);
            true
        }

        pub fn operational_count(&self, owner: &str) -> usize {
            self.units
                .values()
                .filter(|u| {
                    u.owner == owner && u.active && u.battery > 0.05 && u.emp_disabled_secs <= 0.0
                })
                .count()
        }

        pub fn step_day(&mut self, drain: f32) {
            for u in self.units.values_mut() {
                if !u.active {
                    continue;
                }
                u.emp_disabled_secs = (u.emp_disabled_secs - 60.0).max(0.0);
                if u.emp_disabled_secs <= 0.0 {
                    u.battery = (u.battery - drain.clamp(0.0, 1.0)).max(0.0);
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn robotics_fleet_handles_emp_shielding_and_battery_drain() {
            let mut fleet = RoboticsFleet::default();
            let u1 = fleet.deploy("player", BotKind::BunkerTurret, 2);
            let _u2 = fleet.deploy("raiders", BotKind::ScoutDrone, 1);

            fleet.apply_emp(30.0, Some("player"));
            assert_eq!(fleet.operational_count("player"), 1);
            assert_eq!(fleet.operational_count("raiders"), 0);

            fleet.step_day(0.2);
            assert!(fleet.units[&u1].battery < 1.0);
            assert!(fleet.recharge(u1, 0.5));
            assert_eq!(fleet.units[&u1].battery, 1.0);
        }
    }
}

/// Generic YAML-driven world lifecycle frameworks (`First-Hour 1` through `First-Hour 6`):
/// facility/shelter deficits, diegetic anomaly clues, conserved systemic tension,
/// shelter-tier capability ladders, compositional hazard foreshadowing, and
/// world-shift aftermath diffs. Zero episode hardcodes; full player and NPC parity.
pub mod world_lifecycle {
    use std::collections::{BTreeMap, BTreeSet};

    use serde::{Deserialize, Serialize};

    /// Category of conserved physical deficit on any home, bunker, or facility (`First-Hour 1`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum DeficitKind {
        Parts,
        Power,
        Seal,
    }

    /// Conserved simulation paths that can satisfy a facility deficit (`First-Hour 1`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ResolutionPath {
        Buy,
        Craft,
        Trade,
        Scavenge,
        Theft,
        // Append to preserve the saved discriminants of older lots.
        Mined,
    }

    impl ResolutionPath {
        /// Mining is a specific source of scavenged material. Existing
        /// collection permissions still apply to the same physical goods.
        pub fn allowed_by(self, paths: &[Self]) -> bool {
            paths.is_empty()
                || paths.contains(&self)
                || (self == Self::Mined && paths.contains(&Self::Scavenge))
        }
    }

    /// Declarative YAML definition for one physical facility or shelter deficit (`First-Hour 1`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct FacilityDeficitDef {
        pub id: String,
        pub facility: String,
        pub label: String,
        pub kind: DeficitKind,
        pub required_item: String,
        pub required_qty: u32,
        #[serde(default)]
        pub watts_restored: f32,
        #[serde(default)]
        pub seal_restored: f32,
        #[serde(default)]
        pub comfort_bonus: f32,
        #[serde(default)]
        pub allowed_paths: Vec<ResolutionPath>,
    }

    /// Live runtime state of a facility deficit.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct FacilityDeficitState {
        pub def: FacilityDeficitDef,
        pub resolved: bool,
        pub resolved_by: Option<u64>,
        pub resolved_via: Option<ResolutionPath>,
        #[serde(default)]
        pub materials: crate::universe::recovery::MaterialLots,
    }

    impl FacilityDeficitState {
        pub fn operating(&self, powered: bool) -> bool {
            self.resolved && (powered || self.def.watts_restored <= 0.0)
        }
    }

    impl crate::universe::Structural for FacilityDeficitState {
        fn condition(&self) -> crate::universe::site_upgrades::PhysicalCondition {
            crate::universe::site_upgrades::PhysicalCondition {
                hp: u32::from(self.resolved) * 100,
                max_hp: 100,
            }
        }

        fn apply_structural_damage(&mut self, dmg: u32) -> u32 {
            if dmg > 0 && self.resolved {
                self.resolved = false;
                100
            } else {
                0
            }
        }

        fn repair_structural(&mut self, amount: u32) -> u32 {
            if amount > 0 && !self.resolved {
                self.resolved = true;
                100
            } else {
                0
            }
        }
    }

    /// Immediate physical payoff returned when a deficit is resolved.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DeficitResolution {
        pub id: String,
        pub facility: String,
        pub label: String,
        pub watts_restored: f32,
        pub seal_restored: f32,
        pub comfort_bonus: f32,
    }

    /// Generic registry of active and resolved facility deficits across all homes, bunkers, and facilities.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct FacilityDeficitBoard {
        pub entries: BTreeMap<String, FacilityDeficitState>,
    }

    impl FacilityDeficitBoard {
        pub fn from_defs(defs: &[FacilityDeficitDef]) -> Self {
            let mut entries = BTreeMap::new();
            for def in defs {
                entries.insert(
                    def.id.clone(),
                    FacilityDeficitState {
                        def: def.clone(),
                        resolved: false,
                        resolved_by: None,
                        resolved_via: None,
                        materials: Default::default(),
                    },
                );
            }
            Self { entries }
        }

        /// Spend the definition's actual material cost once. Validate the path
        /// against a staged repair before touching either inventory.
        pub fn install(
            &mut self,
            id: &str,
            actor: u64,
            bag: &mut crate::item::Inventory,
            belt: Option<&mut crate::item::Inventory>,
        ) -> Result<DeficitResolution, String> {
            let state = self
                .entries
                .get_mut(id)
                .ok_or_else(|| format!("unknown facility deficit '{id}'"))?;
            let mut staged = state.clone();
            let def = &state.def;
            if state.resolved {
                return Err(format!("facility deficit '{id}' is already resolved"));
            }
            let materials = state.parts(bag, belt.as_deref()).ok_or_else(|| {
                format!(
                    "{} requires {}x {} from accepted sources.",
                    def.label, def.required_qty, def.required_item
                )
            })?;
            let via = match materials.units() {
                [(source, _)] => *source,
                _ => None,
            };
            let result = Self::resolve(
                &mut staged,
                id,
                actor,
                via,
                &def.required_item,
                def.required_qty,
            )?;
            staged.materials = materials;
            if !crate::universe::recovery::spend_parts(
                bag,
                belt,
                &def.required_item,
                def.required_qty,
            ) {
                return Err(format!(
                    "{} requires {}x {}.",
                    def.label, def.required_qty, def.required_item
                ));
            }
            *state = staged;
            Ok(result)
        }

        pub fn resolve_deficit(
            &mut self,
            id: &str,
            actor_id: u64,
            path: ResolutionPath,
            supplied_item: &str,
            supplied_qty: u32,
        ) -> Result<DeficitResolution, String> {
            let Some(state) = self.entries.get_mut(id) else {
                return Err(format!("unknown facility deficit '{id}'"));
            };
            Self::resolve(state, id, actor_id, Some(path), supplied_item, supplied_qty)
        }

        fn resolve(
            state: &mut FacilityDeficitState,
            id: &str,
            actor_id: u64,
            path: Option<ResolutionPath>,
            supplied_item: &str,
            supplied_qty: u32,
        ) -> Result<DeficitResolution, String> {
            if state.resolved {
                return Err(format!("facility deficit '{id}' is already resolved"));
            }
            if let Some(path) = path
                && !path.allowed_by(&state.def.allowed_paths)
            {
                return Err(format!("path {path:?} is not allowed for deficit '{id}'"));
            }
            if !supplied_item.eq_ignore_ascii_case(&state.def.required_item) {
                return Err(format!(
                    "deficit '{id}' requires '{}', got '{supplied_item}'",
                    state.def.required_item
                ));
            }
            if supplied_qty < state.def.required_qty {
                return Err(format!(
                    "deficit '{id}' requires {}x {}, got {}",
                    state.def.required_qty, state.def.required_item, supplied_qty
                ));
            }
            state.resolved = true;
            state.resolved_by = Some(actor_id);
            state.resolved_via = path;
            Ok(DeficitResolution {
                id: state.def.id.clone(),
                facility: state.def.facility.clone(),
                label: state.def.label.clone(),
                watts_restored: state.def.watts_restored,
                seal_restored: state.def.seal_restored,
                comfort_bonus: state.def.comfort_bonus,
            })
        }

        pub fn active_for(&self, facility: &str) -> Vec<&FacilityDeficitState> {
            self.entries
                .values()
                .filter(|e| !e.resolved && e.def.facility == facility)
                .collect()
        }

        pub fn is_resolved(&self, id: &str) -> bool {
            self.entries.get(id).is_some_and(|e| e.resolved)
        }

        /// Sum of `(watts_restored, seal_restored, comfort_bonus)` across all resolved deficits for `facility`.
        /// A restored powered filter contributes to the seal only with supply.
        /// Passive repairs keep working during a blackout.
        pub fn restored_bonuses_for(&self, facility: &str) -> (f32, f32, f32) {
            self.operating_bonuses_for(facility, true)
        }

        pub fn operating_bonuses_for(&self, facility: &str, powered: bool) -> (f32, f32, f32) {
            self.entries
                .values()
                .filter(|e| e.def.facility == facility && e.operating(powered))
                .fold((0.0, 0.0, 0.0), |(w, s, c), e| {
                    (
                        w + e.def.watts_restored,
                        s + e.def.seal_restored,
                        c + e.def.comfort_bonus,
                    )
                })
        }
    }

    /// Physical diegetic channel through which an anomaly crumb surfaces (`First-Hour 2`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum CrumbChannel {
        RadioStaticBleed,
        GridMeterAnomaly,
        SerializedWorldDrop,
        NpcSlipUp,
    }

    /// Declarative YAML anomaly or curiosity clue definition (`First-Hour 2`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct AnomalyCrumbDef {
        pub id: String,
        pub channel: CrumbChannel,
        #[serde(default)]
        pub min_shift: u32,
        #[serde(default)]
        pub max_shift: Option<u32>,
        #[serde(default)]
        pub min_hour: Option<f32>,
        #[serde(default)]
        pub max_hour: Option<f32>,
        pub location_tag: String,
        pub title: String,
        pub diegetic_text: String,
        pub knowledge_topic: String,
        #[serde(default = "default_true")]
        pub spoiler_free: bool,
    }

    fn default_true() -> bool {
        true
    }

    /// Outcome returned the first time an actor discovers a given anomaly crumb.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct DiscoveryResult {
        pub id: String,
        pub title: String,
        pub diegetic_text: String,
        pub knowledge_topic: String,
        pub memory_entry: String,
    }

    /// Generic board tracking YAML-defined anomaly crumbs and per-actor discoveries (`First-Hour 2`).
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct DiscoveryClueBoard {
        pub defs: Vec<AnomalyCrumbDef>,
        pub discovered: BTreeMap<u64, BTreeSet<String>>,
    }

    impl DiscoveryClueBoard {
        pub fn from_defs(defs: &[AnomalyCrumbDef]) -> Self {
            Self {
                defs: defs.to_vec(),
                discovered: BTreeMap::new(),
            }
        }

        pub fn eligible_crumbs(
            &self,
            shift: u32,
            hour: f32,
            channel: Option<CrumbChannel>,
        ) -> Vec<&AnomalyCrumbDef> {
            self.defs
                .iter()
                .filter(|d| {
                    shift >= d.min_shift
                        && d.max_shift.is_none_or(|m| shift <= m)
                        && d.min_hour.is_none_or(|h| hour >= h)
                        && d.max_hour.is_none_or(|h| hour <= h)
                        && channel.is_none_or(|c| d.channel == c)
                })
                .collect()
        }

        /// Record discovery of `id` for `actor_id`, writing `knowledge_topic` into `KnowledgeLedger`.
        pub fn discover(
            &mut self,
            id: &str,
            actor_id: u64,
            faction: &str,
            knowledge: &mut crate::gen_world::KnowledgeLedger,
        ) -> Option<DiscoveryResult> {
            let def = self.defs.iter().find(|d| d.id == id)?.clone();
            let entry = self.discovered.entry(actor_id).or_default();
            if !entry.insert(def.id.clone()) {
                return None;
            }
            knowledge.discover_society(faction, &def.knowledge_topic);
            let memory_entry = format!("noticed {}: {}", def.title, def.diegetic_text);
            Some(DiscoveryResult {
                id: def.id,
                title: def.title,
                diegetic_text: def.diegetic_text,
                knowledge_topic: def.knowledge_topic,
                memory_entry,
            })
        }

        /// Record discovery of `id` for `actor_id` without requiring mutable `KnowledgeLedger` access.
        pub fn discover_actor_only(&mut self, id: &str, actor_id: u64) -> Option<DiscoveryResult> {
            let def = self.defs.iter().find(|d| d.id == id)?.clone();
            let entry = self.discovered.entry(actor_id).or_default();
            if !entry.insert(def.id.clone()) {
                return None;
            }
            let memory_entry = format!("noticed {}: {}", def.title, def.diegetic_text);
            Some(DiscoveryResult {
                id: def.id,
                title: def.title,
                diegetic_text: def.diegetic_text,
                knowledge_topic: def.knowledge_topic,
                memory_entry,
            })
        }

        pub fn discovered_count_for(&self, actor_id: u64) -> usize {
            self.discovered.get(&actor_id).map_or(0, BTreeSet::len)
        }

        /// Outer-Wilds-style pull-based rumor/clue thread web (`First-Hour 2`):
        /// returns empty when an actor stays cozy (0 or 1 clues) and links sequential
        /// discovered clues only when the actor actively investigates 2+ anomalies.
        pub fn connected_threads(&self, actor_id: u64) -> Vec<(&str, &str)> {
            let Some(found) = self.discovered.get(&actor_id) else {
                return Vec::new();
            };
            if found.len() < 2 {
                return Vec::new();
            }
            let ordered: Vec<&str> = self
                .defs
                .iter()
                .filter(|d| found.contains(&d.id))
                .map(|d| d.id.as_str())
                .collect();
            ordered.windows(2).map(|w| (w[0], w[1])).collect()
        }
    }

    /// Cozy-vs-Chaos pacing curve (`First-Hour 3`): returns 0.0 (warm & peaceful) when
    /// playing inside town rules, escalating smoothly 0.0..=1.0 when breaking rules,
    /// pushing Icarus risk, or letting audience ratings flatline.
    pub fn cozy_chaos_escalation(
        wanted_stars: u8,
        icarus_risk: f32,
        ratings_flatline: bool,
    ) -> f32 {
        let crime = (f32::from(wanted_stars) * 0.22).clamp(0.0, 0.70);
        let risk = (icarus_risk - 0.10).max(0.0) * 0.60;
        let flatline = if ratings_flatline { 0.25 } else { 0.0 };
        (crime + risk + flatline).clamp(0.0, 1.0)
    }

    /// YAML-driven equilibrium and tension tuning parameters (`First-Hour 3`).
    #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
    pub struct SystemicTensionConfig {
        pub shop_buffer_target_ratio: f32,
        pub restock_shortage_threshold: f32,
        pub peak_hour_start: f32,
        pub peak_hour_end: f32,
        pub peak_grid_load_mult: f32,
        pub appliance_heat_rate_c_per_min: f32,
        pub overheat_temp_c: f32,
        pub brownout_voltage_floor: f32,
        pub scarcity_price_mult: f32,
        pub theft_desperation_threshold: f32,
        pub witness_alert_radius_m: f32,
    }

    impl Default for SystemicTensionConfig {
        fn default() -> Self {
            Self {
                shop_buffer_target_ratio: 0.35,
                restock_shortage_threshold: 0.20,
                peak_hour_start: 17.0,
                peak_hour_end: 21.0,
                peak_grid_load_mult: 1.45,
                appliance_heat_rate_c_per_min: 1.8,
                overheat_temp_c: 42.0,
                brownout_voltage_floor: 0.78,
                scarcity_price_mult: 1.40,
                theft_desperation_threshold: 0.72,
                witness_alert_radius_m: 18.0,
            }
        }
    }

    /// Conserved live world inputs for `evaluate_systemic_tension` (`First-Hour 3`).
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct SystemicTensionInputs {
        pub hour: f32,
        pub grid_supply_watts: f32,
        pub grid_demand_watts: f32,
        pub room_temp_c: f32,
        pub shop_stock_ratio: f32,
        pub actor_hunger: f32,
        pub actor_cash: i64,
    }

    /// Non-scripted emergent systemic pressure snapshot (`First-Hour 3`).
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct SystemicTensionSnapshot {
        pub effective_grid_demand_watts: f32,
        pub voltage_ratio: f32,
        pub brownout_active: bool,
        pub overheat_risk: bool,
        pub market_shortage_active: bool,
        pub dynamic_price_mult: f32,
        pub npc_desperation_score: f32,
        pub theft_urge_triggered: bool,
    }

    /// Pure, zero-allocation evaluation of conserved grid, heat, market, and actor tension (`First-Hour 3`).
    pub fn evaluate_systemic_tension(
        cfg: &SystemicTensionConfig,
        inp: &SystemicTensionInputs,
    ) -> SystemicTensionSnapshot {
        let in_peak = inp.hour >= cfg.peak_hour_start && inp.hour <= cfg.peak_hour_end;
        let load_mult = if in_peak {
            cfg.peak_grid_load_mult.max(1.0)
        } else {
            1.0
        };
        let effective_grid_demand_watts = inp.grid_demand_watts.max(0.0) * load_mult;
        let voltage_ratio = if effective_grid_demand_watts <= 1.0 {
            1.0
        } else {
            (inp.grid_supply_watts.max(0.0) / effective_grid_demand_watts).clamp(0.0, 1.2)
        };
        let brownout_active = voltage_ratio < cfg.brownout_voltage_floor;
        let overheat_risk = inp.room_temp_c >= cfg.overheat_temp_c;
        let stock = inp.shop_stock_ratio.clamp(0.0, 1.0);
        let market_shortage_active = stock <= cfg.restock_shortage_threshold;
        let scarcity_t = if cfg.shop_buffer_target_ratio > 0.0 {
            ((cfg.shop_buffer_target_ratio - stock) / cfg.shop_buffer_target_ratio).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dynamic_price_mult = 1.0 + scarcity_t * (cfg.scarcity_price_mult - 1.0).max(0.0);
        let cash_pressure = if inp.actor_cash <= 10 {
            1.0
        } else if inp.actor_cash >= 100 {
            0.0
        } else {
            1.0 - ((inp.actor_cash - 10) as f32 / 90.0)
        };
        let hunger_pressure = (1.0 - inp.actor_hunger.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let npc_desperation_score = (hunger_pressure * 0.65 + cash_pressure * 0.35).clamp(0.0, 1.0);
        let theft_urge_triggered = npc_desperation_score >= cfg.theft_desperation_threshold;
        SystemicTensionSnapshot {
            effective_grid_demand_watts,
            voltage_ratio,
            brownout_active,
            overheat_risk,
            market_shortage_active,
            dynamic_price_mult,
            npc_desperation_score,
            theft_urge_triggered,
        }
    }

    /// One tier on the generic shelter readiness ladder (`First-Hour 4`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct ShelterTierDef {
        pub id: String,
        pub rank: u32,
        pub label: String,
        #[serde(default)]
        pub min_watts: f32,
        #[serde(default)]
        pub min_seal: f32,
        #[serde(default)]
        pub min_comfort: f32,
        #[serde(default = "default_one")]
        pub rested_bonus_mult: f32,
    }

    fn default_one() -> f32 {
        1.0
    }

    /// One optional pinned capability milestone on the progression ladder (`First-Hour 4`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct CapabilityStepDef {
        pub id: String,
        pub label: String,
        pub required_capability: String,
        pub suggested_recipe: String,
        #[serde(default)]
        pub tier_hint: u32,
    }

    /// Derived shelter readiness & capability progress report (`First-Hour 4`).
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct ShelterReadinessReport {
        pub tier_id: String,
        pub tier_rank: u32,
        pub tier_label: String,
        pub rested_bonus_mult: f32,
        pub next_tier_label: Option<String>,
        pub next_step_id: Option<String>,
        pub next_step_label: Option<String>,
        pub suggested_recipe: Option<String>,
        pub completed_steps: usize,
        pub total_steps: usize,
    }

    /// Generic shelter tier and capability ladder scaling from Day-1 basement to endgame citadels (`First-Hour 4`).
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct CapabilityLadder {
        pub tiers: Vec<ShelterTierDef>,
        pub steps: Vec<CapabilityStepDef>,
    }

    impl CapabilityLadder {
        pub fn evaluate(
            &self,
            watts_supplied: f32,
            seal_integrity: f32,
            comfort_score: f32,
            owned_capabilities: &[&str],
        ) -> ShelterReadinessReport {
            let mut sorted_tiers: Vec<&ShelterTierDef> = self.tiers.iter().collect();
            sorted_tiers.sort_by_key(|t| t.rank);

            let mut active: Option<&ShelterTierDef> = None;
            let mut next_tier: Option<&ShelterTierDef> = None;
            for t in &sorted_tiers {
                if watts_supplied >= t.min_watts
                    && seal_integrity >= t.min_seal
                    && comfort_score >= t.min_comfort
                {
                    active = Some(*t);
                } else if next_tier.is_none() {
                    next_tier = Some(*t);
                }
            }
            let chosen = active.or_else(|| sorted_tiers.first().copied());
            let (tier_id, tier_rank, tier_label, rested_bonus_mult) = match chosen {
                Some(t) => (t.id.clone(), t.rank, t.label.clone(), t.rested_bonus_mult),
                None => ("unrated".to_string(), 0, "Unrated Shelter".to_string(), 1.0),
            };

            let mut completed_steps = 0usize;
            let mut next_step: Option<&CapabilityStepDef> = None;
            for step in &self.steps {
                let has = owned_capabilities
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(&step.required_capability));
                if has {
                    completed_steps += 1;
                } else if next_step.is_none() {
                    next_step = Some(step);
                }
            }

            ShelterReadinessReport {
                tier_id,
                tier_rank,
                tier_label,
                rested_bonus_mult,
                next_tier_label: next_tier.map(|t| t.label.clone()),
                next_step_id: next_step.map(|s| s.id.clone()),
                next_step_label: next_step.map(|s| s.label.clone()),
                suggested_recipe: next_step.map(|s| s.suggested_recipe.clone()),
                completed_steps,
                total_steps: self.steps.len(),
            }
        }
    }

    /// Hazard family driven by compositional foreshadowing curves (`First-Hour 5`).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum HazardKind {
        #[default]
        Storm,
        Drought,
        Raid,
        Emp,
        Chaos,
    }

    /// Per-hazard YAML escalation curve parameters (`First-Hour 5`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct HazardForeshadowRule {
        pub kind: HazardKind,
        pub barometer_drop_hpa: f32,
        pub sky_amber_peak: f32,
        pub sky_darkness_peak: f32,
        pub wind_gain_peak: f32,
        pub radio_override_progress: f32,
        pub npc_prep_progress: f32,
    }

    /// Root YAML config for compositional hazard foreshadowing (`First-Hour 5`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct HazardForeshadowConfig {
        pub barometer_base_hpa: f32,
        pub rules: Vec<HazardForeshadowRule>,
    }

    impl Default for HazardForeshadowConfig {
        fn default() -> Self {
            Self {
                barometer_base_hpa: 1013.25,
                rules: vec![HazardForeshadowRule {
                    kind: HazardKind::Storm,
                    barometer_drop_hpa: 48.0,
                    sky_amber_peak: 0.85,
                    sky_darkness_peak: 0.70,
                    wind_gain_peak: 1.0,
                    radio_override_progress: 0.55,
                    npc_prep_progress: 0.35,
                }],
            }
        }
    }

    /// Live evaluated foreshadowing outputs driving sky, wind acoustics, radio, and NPC shelter urges (`First-Hour 5`).
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct ForeshadowState {
        pub active: bool,
        pub kind: HazardKind,
        pub progress: f32,
        pub barometer_hpa: f32,
        pub sky_amber_blend: f32,
        pub sky_darkness: f32,
        pub wind_acoustic_gain: f32,
        pub radio_override_active: bool,
        pub radio_storm_pressure: f32,
        pub shelter_prep_urgency: f32,
    }

    /// Pure, zero-allocation evaluation of compositional hazard foreshadowing curves (`First-Hour 5`).
    pub fn evaluate_foreshadow(
        cfg: &HazardForeshadowConfig,
        kind: HazardKind,
        eta_secs: f32,
        warning_window_secs: f32,
        severity: f32,
    ) -> ForeshadowState {
        let sev = severity.clamp(0.25, 2.0);
        if warning_window_secs <= 0.0 || eta_secs > warning_window_secs {
            return ForeshadowState {
                active: false,
                kind,
                progress: 0.0,
                barometer_hpa: cfg.barometer_base_hpa,
                sky_amber_blend: 0.0,
                sky_darkness: 0.0,
                wind_acoustic_gain: 0.0,
                radio_override_active: false,
                radio_storm_pressure: 0.0,
                shelter_prep_urgency: 0.0,
            };
        }
        let raw_p = (1.0 - (eta_secs.max(0.0) / warning_window_secs)).clamp(0.0, 1.0);
        let smooth_p = raw_p * raw_p * (3.0 - 2.0 * raw_p);
        let rule = cfg
            .rules
            .iter()
            .find(|r| r.kind == kind)
            .or_else(|| cfg.rules.first());
        let (drop_hpa, amber_pk, dark_pk, wind_pk, radio_thr, prep_thr) = match rule {
            Some(r) => (
                r.barometer_drop_hpa,
                r.sky_amber_peak,
                r.sky_darkness_peak,
                r.wind_gain_peak,
                r.radio_override_progress,
                r.npc_prep_progress,
            ),
            None => (45.0, 0.8, 0.65, 1.0, 0.55, 0.35),
        };
        let barometer_hpa = cfg.barometer_base_hpa - drop_hpa * smooth_p * sev.min(1.5);
        let sky_amber_blend = (amber_pk * smooth_p * sev).clamp(0.0, 1.0);
        let sky_darkness = (dark_pk * smooth_p * sev).clamp(0.0, 1.0);
        let wind_acoustic_gain = (wind_pk * smooth_p * sev).clamp(0.0, 1.0);
        let radio_override_active = raw_p >= radio_thr;
        let radio_storm_pressure = (smooth_p * sev).clamp(0.0, 1.0);
        let shelter_prep_urgency = if raw_p >= prep_thr {
            ((raw_p - prep_thr) / (1.0 - prep_thr).max(0.05) * sev).clamp(0.0, 1.0)
        } else {
            0.0
        };
        ForeshadowState {
            active: true,
            kind,
            progress: raw_p,
            barometer_hpa,
            sky_amber_blend,
            sky_darkness,
            wind_acoustic_gain,
            radio_override_active,
            radio_storm_pressure,
            shelter_prep_urgency,
        }
    }

    /// YAML config for generic world-shift aftermath diffing & beat hooks (`First-Hour 6`).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct WorldShiftAftermathConfig {
        pub mourning_weight: f32,
        pub scavenge_weight: f32,
        pub rebuild_weight: f32,
        pub demo_cta_min_shift: u32,
        pub demo_cta_require_outside_inspect: bool,
        pub headline_blackout: String,
        pub headline_crater: String,
        pub headline_calm_rebuild: String,
    }

    impl Default for WorldShiftAftermathConfig {
        fn default() -> Self {
            Self {
                mourning_weight: 0.20,
                scavenge_weight: 0.25,
                rebuild_weight: 0.15,
                demo_cta_min_shift: 1,
                demo_cta_require_outside_inspect: true,
                headline_blackout:
                    "Emergency frequency: municipal grid offline after surface shift.".to_string(),
                headline_crater:
                    "Survey alert: fresh scorched craters and salvage reported topside.".to_string(),
                headline_calm_rebuild:
                    "All-clear sounded: citizens emerging to assess surface damage.".to_string(),
            }
        }
    }

    /// Snapshot of real world state captured before or after any storm shift (`First-Hour 6`).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub struct ShiftSnapshot {
        pub shift_num: u32,
        pub living_actors: usize,
        pub intact_windows: usize,
        pub grid_powered: bool,
        pub active_craters: usize,
    }

    /// Computed real before/after shift diff driving mourning, scavenging, rebuilding, and broadcasts (`First-Hour 6`).
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct AftermathReport {
        pub shift_num: u32,
        pub permadeath_losses: usize,
        pub damaged_windows: usize,
        #[serde(default)]
        pub damaged_generators: usize,
        pub grid_blackout_occurred: bool,
        pub new_craters: usize,
        pub mourning_urge: f32,
        pub scavenge_urge: f32,
        pub rebuild_urge: f32,
        pub broadcast_headline: String,
    }

    /// Generic post-shift aftermath engine (`First-Hour 6`).
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct WorldShiftAftermath {
        pub config: WorldShiftAftermathConfig,
        pub last_report: Option<AftermathReport>,
        pub inspected_outside: bool,
        pub inspected_feature: Option<String>,
    }

    impl WorldShiftAftermath {
        pub fn new(config: WorldShiftAftermathConfig) -> Self {
            Self {
                config,
                last_report: None,
                inspected_outside: false,
                inspected_feature: None,
            }
        }

        pub fn record_shift_diff(
            &mut self,
            before: ShiftSnapshot,
            after: ShiftSnapshot,
        ) -> &AftermathReport {
            let damaged_windows = before.intact_windows.saturating_sub(after.intact_windows);
            self.record_shift_with_damage(before, after, damaged_windows)
        }

        /// Prefer confirmed storm breakage when a world can replace buildings
        /// or residents can repair glass between the two snapshots.
        pub fn record_shift_with_damage(
            &mut self,
            before: ShiftSnapshot,
            after: ShiftSnapshot,
            damaged_windows: usize,
        ) -> &AftermathReport {
            self.record_impacts(before, after, damaged_windows, 0)
        }

        pub fn record_impacts(
            &mut self,
            before: ShiftSnapshot,
            after: ShiftSnapshot,
            damaged_windows: usize,
            damaged_generators: usize,
        ) -> &AftermathReport {
            self.record_observations(
                before,
                after,
                damaged_windows,
                damaged_generators,
                false,
                after.active_craters.saturating_sub(before.active_craters),
            )
        }

        /// A restored outage still happened. Address-aware observers can also
        /// distinguish a new impact from an older site that left the survey.
        pub fn record_observations(
            &mut self,
            before: ShiftSnapshot,
            after: ShiftSnapshot,
            damaged_windows: usize,
            damaged_generators: usize,
            witnessed_outage: bool,
            new_craters: usize,
        ) -> &AftermathReport {
            let permadeath_losses = before.living_actors.saturating_sub(after.living_actors);
            let grid_blackout_occurred =
                witnessed_outage || (before.grid_powered && !after.grid_powered);

            let mourning_urge =
                ((permadeath_losses as f32) * self.config.mourning_weight).clamp(0.0, 1.0);
            let scavenge_urge = ((new_craters as f32 + usize::from(grid_blackout_occurred) as f32)
                * self.config.scavenge_weight)
                .clamp(0.0, 1.0);
            let rebuild_urge = ((damaged_windows as f32
                + usize::from(grid_blackout_occurred) as f32)
                * self.config.rebuild_weight)
                .clamp(0.0, 1.0);

            let broadcast_headline = if grid_blackout_occurred {
                self.config.headline_blackout.clone()
            } else if new_craters > 0 {
                self.config.headline_crater.clone()
            } else {
                self.config.headline_calm_rebuild.clone()
            };

            self.inspected_outside = false;
            self.inspected_feature = None;
            self.last_report.insert(AftermathReport {
                shift_num: after.shift_num,
                permadeath_losses,
                damaged_windows,
                damaged_generators,
                grid_blackout_occurred,
                new_craters,
                mourning_urge,
                scavenge_urge,
                rebuild_urge,
                broadcast_headline,
            })
        }

        pub fn mark_outside_inspection(&mut self, feature: impl Into<String>) {
            self.inspected_outside = true;
            self.inspected_feature = Some(feature.into());
        }

        /// Thin demo beat hook: triggers only after the configured shift and (when required)
        /// once the player walks outside into the aftermath and inspects a crater, outage, or clue.
        pub fn report_for(&self, shift: u32) -> Option<&AftermathReport> {
            self.last_report
                .as_ref()
                .filter(|report| report.shift_num == shift)
        }

        /// A saved inspection and a later report must not combine to unlock an ending.
        pub fn inspected_report(&self, shift: u32, feature: &str) -> bool {
            self.report_for(shift).is_some()
                && self.inspected_feature.as_deref() == Some(feature)
                && self.should_trigger_demo_cta(shift)
        }

        pub fn should_trigger_demo_cta(&self, shifts: u32) -> bool {
            if shifts < self.config.demo_cta_min_shift {
                return false;
            }
            if self.config.demo_cta_require_outside_inspect {
                self.inspected_outside && self.inspected_feature.is_some()
            } else {
                true
            }
        }
    }

    /// Aggregate YAML schema for `content/world_lifecycle.yaml` (`First-Hour 1` through `First-Hour 6`).
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct WorldLifecycleConfig {
        #[serde(default)]
        pub facility_deficits: Vec<FacilityDeficitDef>,
        #[serde(default)]
        pub anomaly_crumbs: Vec<AnomalyCrumbDef>,
        #[serde(default)]
        pub systemic_tension: SystemicTensionConfig,
        #[serde(default)]
        pub shelter_tiers: Vec<ShelterTierDef>,
        #[serde(default)]
        pub capability_steps: Vec<CapabilityStepDef>,
        #[serde(default)]
        pub hazard_foreshadow: HazardForeshadowConfig,
        #[serde(default)]
        pub shift_aftermath: WorldShiftAftermathConfig,
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn first_hour_1_facility_deficit_supports_four_plus_paths_and_restores_bonuses() {
            let def = FacilityDeficitDef {
                id: "basement_breaker_purifier".into(),
                facility: "home_basement".into(),
                label: "Tripped Basement Breaker & Air Purifier".into(),
                kind: DeficitKind::Power,
                required_item: "scrap".into(),
                required_qty: 2,
                watts_restored: 600.0,
                seal_restored: 0.35,
                comfort_bonus: 15.0,
                allowed_paths: vec![
                    ResolutionPath::Buy,
                    ResolutionPath::Craft,
                    ResolutionPath::Trade,
                    ResolutionPath::Scavenge,
                    ResolutionPath::Theft,
                ],
            };
            assert!(def.allowed_paths.len() >= 4);
            let mut board = FacilityDeficitBoard::from_defs(&[def]);
            assert_eq!(board.active_for("home_basement").len(), 1);
            assert!(
                board
                    .resolve_deficit(
                        "basement_breaker_purifier",
                        1,
                        ResolutionPath::Craft,
                        "wood",
                        2
                    )
                    .is_err()
            );
            assert!(
                board
                    .resolve_deficit(
                        "basement_breaker_purifier",
                        1,
                        ResolutionPath::Craft,
                        "scrap",
                        1
                    )
                    .is_err()
            );
            let res = board
                .resolve_deficit(
                    "basement_breaker_purifier",
                    2,
                    ResolutionPath::Trade,
                    "scrap",
                    2,
                )
                .expect("NPC or player can resolve");
            assert_eq!(res.watts_restored, 600.0);
            assert!(board.is_resolved("basement_breaker_purifier"));
            assert_eq!(
                board.restored_bonuses_for("home_basement"),
                (600.0, 0.35, 15.0)
            );
        }

        #[test]
        fn first_hour_2_anomaly_crumbs_write_into_knowledge_ledger_once_per_actor() {
            let crumbs = vec![AnomalyCrumbDef {
                id: "radio_941_bleed".into(),
                channel: CrumbChannel::RadioStaticBleed,
                min_shift: 0,
                max_shift: Some(1),
                min_hour: Some(6.0),
                max_hour: Some(12.0),
                location_tag: "home_kitchen".into(),
                title: "94.1 FM Time-Code Bleed".into(),
                diegetic_text:
                    "A clean three-tone pulse interrupts the morning jazz for half a second.".into(),
                knowledge_topic: "anomaly_radio_timecode".into(),
                spoiler_free: true,
            }];
            let mut board = DiscoveryClueBoard::from_defs(&crumbs);
            assert_eq!(
                board
                    .eligible_crumbs(0, 8.5, Some(CrumbChannel::RadioStaticBleed))
                    .len(),
                1
            );
            let mut ledger = crate::gen_world::KnowledgeLedger::default();
            let first = board.discover("radio_941_bleed", 1, "player", &mut ledger);
            assert!(first.is_some());
            assert!(ledger.knows_society("player", "anomaly_radio_timecode"));
            assert!(
                board
                    .discover("radio_941_bleed", 1, "player", &mut ledger)
                    .is_none()
            );
            assert_eq!(board.discovered_count_for(1), 1);
            assert!(
                board.connected_threads(1).is_empty(),
                "single clue stays unlinked"
            );
            assert_eq!(cozy_chaos_escalation(0, 0.0, false), 0.0);
            assert!(cozy_chaos_escalation(2, 0.5, true) > 0.5);
        }

        #[test]
        fn first_hour_3_systemic_tension_triggers_brownout_shortage_and_desperation() {
            let cfg = SystemicTensionConfig::default();
            let snap = evaluate_systemic_tension(
                &cfg,
                &SystemicTensionInputs {
                    hour: 19.0,
                    grid_supply_watts: 1000.0,
                    grid_demand_watts: 1200.0,
                    room_temp_c: 45.0,
                    shop_stock_ratio: 0.10,
                    actor_hunger: 0.15,
                    actor_cash: 5,
                },
            );
            assert!(snap.brownout_active);
            assert!(snap.overheat_risk);
            assert!(snap.market_shortage_active);
            assert!(snap.dynamic_price_mult > 1.2);
            assert!(snap.theft_urge_triggered);
        }

        #[test]
        fn first_hour_4_5_6_ladder_foreshadow_and_aftermath_demo_hook() {
            let ladder = CapabilityLadder {
                tiers: vec![
                    ShelterTierDef {
                        id: "t0".into(),
                        rank: 0,
                        label: "Cold Cellar".into(),
                        min_watts: 0.0,
                        min_seal: 0.0,
                        min_comfort: 0.0,
                        rested_bonus_mult: 1.0,
                    },
                    ShelterTierDef {
                        id: "t1".into(),
                        rank: 1,
                        label: "Powered Shelter".into(),
                        min_watts: 500.0,
                        min_seal: 0.5,
                        min_comfort: 10.0,
                        rested_bonus_mult: 1.15,
                    },
                ],
                steps: vec![
                    CapabilityStepDef {
                        id: "tool".into(),
                        label: "Acquire a Tool or Bike".into(),
                        required_capability: "tool".into(),
                        suggested_recipe: "wrench".into(),
                        tier_hint: 0,
                    },
                    CapabilityStepDef {
                        id: "power".into(),
                        label: "Restore Shelter Power".into(),
                        required_capability: "powered_shelter".into(),
                        suggested_recipe: "breaker box".into(),
                        tier_hint: 1,
                    },
                ],
            };
            let rep = ladder.evaluate(600.0, 0.7, 18.0, &["tool"]);
            assert_eq!(rep.tier_rank, 1);
            assert_eq!(rep.completed_steps, 1);
            assert_eq!(rep.next_step_id.as_deref(), Some("power"));

            let f_cfg = HazardForeshadowConfig::default();
            let fs = evaluate_foreshadow(&f_cfg, HazardKind::Storm, 120.0, 600.0, 1.0);
            assert!(fs.active);
            assert!(fs.radio_override_active);
            assert!(fs.barometer_hpa < 990.0);
            assert!(fs.shelter_prep_urgency > 0.5);

            let mut aftermath = WorldShiftAftermath::new(WorldShiftAftermathConfig::default());
            let diff = aftermath.record_shift_diff(
                ShiftSnapshot {
                    shift_num: 0,
                    living_actors: 90,
                    intact_windows: 24,
                    grid_powered: true,
                    active_craters: 0,
                },
                ShiftSnapshot {
                    shift_num: 1,
                    living_actors: 82,
                    intact_windows: 19,
                    grid_powered: false,
                    active_craters: 2,
                },
            );
            assert_eq!(diff.permadeath_losses, 8);
            assert_eq!(diff.damaged_windows, 5);
            assert!(diff.grid_blackout_occurred);
            assert_eq!(diff.new_craters, 2);
            assert!(!aftermath.should_trigger_demo_cta(1));
            aftermath.mark_outside_inspection("crater_plaza");
            assert!(aftermath.should_trigger_demo_cta(1));
        }
    }
}

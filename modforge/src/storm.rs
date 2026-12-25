//! The storm (topside design.md "The storm", MISERY's emission): after
//! a while the sky warns, then the storm hits, and anyone caught in
//! the open dies; when it passes the world has shifted to another
//! reality. When it comes is the episode's (topside design.md "The
//! session rhythm": each episode's data gives a range in game days, rolled
//! when it starts); the clock is plain arithmetic toward that moment; the
//! consumer decides what counts as shelter and rolls the new world.

use serde::{Deserialize, Serialize};

/// How long each part of a storm lasts, in seconds; read from a game's
/// content (topside's content/storm.yaml).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StormDef {
    /// How long the sky warns before the storm hits.
    pub warning_secs: f32,
    /// How long the storm lasts.
    pub storm_secs: f32,
}

/// Where the world is in the storm's coming.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StormPhase {
    Calm,
    /// The sky has changed: get under a roof.
    Warning,
    /// Anyone in the open dies.
    Storm,
}

impl StormDef {
    /// The phase at `secs` on the clock, the storm hitting at `at`: the
    /// sky warns `warning_secs` before it, the storm lasts `storm_secs`.
    pub fn phase(&self, secs: f32, at: f32) -> StormPhase {
        if secs < at - self.warning_secs {
            StormPhase::Calm
        } else if secs < at {
            StormPhase::Warning
        } else if secs < at + self.storm_secs {
            StormPhase::Storm
        } else {
            StormPhase::Calm
        }
    }

    /// Whether the storm hitting at `at` has passed by `secs`: the world
    /// shifts.
    pub fn passed(&self, secs: f32, at: f32) -> bool {
        secs >= at + self.storm_secs
    }

    /// The storm brought now (the consumer's `storm` order): it hits at
    /// this second, so the sky warns from `secs` on.
    pub fn now(&self, secs: f32) -> f32 {
        secs + self.warning_secs
    }
}

/// What a storm rolls anew when it passes (topside-town "The storms":
/// "Maybe there's different types of storms that changes what re-rolls").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum Reroll {
    /// Another reality is handed over.
    Reality,
    /// The ground, what stands on it, the things lying outside and the
    /// topside people: the world rolled from a new seed.
    World,
}

/// What else a storm does, beyond killing and rolling anew (topside todo
/// "Storm 3", Claude's list the operator took, 2026-11-24: "Oh, I like
/// the sound of that. Yeah, that's good."). Each is carried out by the
/// game when the storm passes. Loot, new people and hunters are events
/// now, not storms (`event::Does`; operator, 2026-11-24: "events and
/// storms are different"); an event can still do any of these
/// (`event::Does::Storm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Effect {
    /// The places swap lots: the same town, the map wrong.
    Shuffle,
    /// Everything outside ages: food spoils, built pieces weaken.
    Rot,
    /// People caught outside come back changed, hostile.
    Changing,
    /// Electronics die until fixed.
    Static,
    /// Those outside lose their map and what they remember of the place.
    Forgetting,
    /// It reaches the top level of every bunker.
    Deep,
}

/// A type of storm, told apart by its colours (topside-town "The storms":
/// "there should be different types of storms, and maybe we could
/// colorize that"), read from a game's content. Its sky's colours while
/// it warns and while it rages, red, green, blue and how much it covers,
/// 0 to 1; whether it kills whoever is in the open; what it rolls anew;
/// the least storm it can be (0 the first, so later storms can do more:
/// "an escalating series of things"); how likely against the others (100
/// when left out).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StormType {
    pub name: String,
    pub warning: [f32; 4],
    pub storm: [f32; 4],
    #[serde(default = "yes")]
    pub kills: bool,
    #[serde(default)]
    pub rolls: Vec<Reroll>,
    /// What else it does (`Effect`).
    #[serde(default)]
    pub does: Vec<Effect>,
    #[serde(default)]
    pub from_storm: u32,
    #[serde(default = "usual_weight")]
    pub weight: u32,
    /// The research topic that teaches what it does (topside-town "The
    /// storms": "You don't understand the storm until you get to research
    /// down"); none when nothing teaches it.
    #[serde(default)]
    pub learned_by: Option<String>,
    /// The weather it brings while it rages (the normal storm's rain:
    /// "just rain and thunder"); none for its own sky alone.
    #[serde(default)]
    pub weather: Option<crate::weather::Weather>,
}

fn yes() -> bool {
    true
}

fn usual_weight() -> u32 {
    100
}

impl StormType {
    /// Whether it rolls `what` anew.
    pub fn rolls(&self, what: Reroll) -> bool {
        self.rolls.contains(&what)
    }

    /// What it does, in words, for one who has learned it.
    pub fn says(&self) -> String {
        let kills = if self.kills {
            "kills whoever is outside"
        } else {
            "kills nobody"
        };
        let rolls = match (self.rolls(Reroll::Reality), self.rolls(Reroll::World)) {
            (true, true) => "and makes another world under other rules",
            (true, false) => "and changes the rules, leaving the world standing",
            (false, true) => "and makes another world under the same rules",
            (false, false) => "and leaves the world as it was",
        };
        let more: String = self
            .does
            .iter()
            .map(|e| match e {
                Effect::Shuffle => ", and moves the places about",
                Effect::Rot => ", and ages all that is outside",
                Effect::Changing => ", and changes those caught outside",
                Effect::Static => ", and kills the electronics",
                Effect::Forgetting => ", and makes those outside forget",
                Effect::Deep => ", and reaches into the bunkers",
            })
            .collect();
        format!("the {}: it {kills} {rolls}{more}", self.name)
    }
}

/// The type storm number `storm` (0 the first) is, rolled from `seed`
/// among the types it can be, by their weights; none when no type can.
pub fn pick_type(types: &[StormType], storm: u32, seed: u64) -> Option<&StormType> {
    let can: Vec<&StormType> = types
        .iter()
        .filter(|t| t.from_storm <= storm && t.weight > 0)
        .collect();
    let total: u64 = can.iter().map(|t| u64::from(t.weight)).sum();
    if total == 0 {
        return None;
    }
    let mut left = crate::roll::salted_index(seed ^ u64::from(storm), 0x5707_7E00, total);
    for t in &can {
        let w = u64::from(t.weight);
        if left < w {
            return Some(t);
        }
        left -= w;
    }
    can.last().copied()
}

/// The storm number `storm` is, as `pick_type` rolls it; from storm
/// `stack_from` on, one in three also stacks a second type on it, as
/// Diablo 2's rare monsters stack affixes (topside todo "Storm effect
/// 10"): it kills if either does, rolls and does what both do, keeps the
/// first's colours and teaching topic, and is named for both.
pub fn pick(types: &[StormType], storm: u32, seed: u64, stack_from: u32) -> Option<StormType> {
    let first = pick_type(types, storm, seed)?.clone();
    if storm < stack_from || crate::roll::salted_index(seed ^ u64::from(storm), 0x5707_5700, 3) != 0
    {
        return Some(first);
    }
    let others: Vec<StormType> = types
        .iter()
        .filter(|t| t.name != first.name)
        .cloned()
        .collect();
    let Some(second) = pick_type(&others, storm, seed.rotate_left(29)) else {
        return Some(first);
    };
    Some(first.stacked(second))
}

impl StormType {
    /// This type with `other` stacked on it (`pick`).
    pub fn stacked(mut self, other: &StormType) -> StormType {
        self.name = format!("{} and {}", self.name, other.name);
        self.kills |= other.kills;
        for r in &other.rolls {
            if !self.rolls.contains(r) {
                self.rolls.push(*r);
            }
        }
        for e in &other.does {
            if !self.does.contains(e) {
                self.does.push(*e);
            }
        }
        self.weather = self.weather.or(other.weather);
        self
    }
}

/// When the storm hits, in seconds on the clock: `days` game days (a range,
/// as an episode's data gives it) after `from`, rolled from `seed`
/// (`roll::salted_index`, the same every time for the same seed), a game
/// day being `day_secs`.
pub fn storm_at(from: f32, days: (f32, f32), day_secs: f32, seed: u64) -> f32 {
    let (low, high) = (days.0.min(days.1), days.0.max(days.1));
    let share = crate::roll::salted_index(seed, 0x5707_4D00, 10_001) as f32 / 10_000.0;
    from + (low + (high - low) * share) * day_secs
}

// ---------------------------------------------------------------------------
// Storm Gen 1 & 2: compositional unpredictable storms + unknown-until-researched
// ---------------------------------------------------------------------------

/// What a compositional storm targets (todo Storm Gen 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StormTarget {
    EveryoneOutside,
    LivestockOnly,
    ElectronicsOnly,
    OpenDoorsOnly,
    MetalGearOnly,
    TopsideStructuresOnly,
    Everything,
}

impl StormTarget {
    pub const ALL: [StormTarget; 7] = [
        StormTarget::EveryoneOutside,
        StormTarget::LivestockOnly,
        StormTarget::ElectronicsOnly,
        StormTarget::OpenDoorsOnly,
        StormTarget::MetalGearOnly,
        StormTarget::TopsideStructuresOnly,
        StormTarget::Everything,
    ];
}

/// How a compositional storm penetrates shelters and bunkers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StormPenetration {
    SurfaceOnly,
    /// Seeps into bunkers unless exterior/room doors are closed.
    OpenDoorSeepage,
    /// Vertical lightning column punching 4+ subterranean levels down.
    VerticalBolt {
        depth_levels: u32,
    },
    /// Slow thermal / fire seepage into shallow bunker floors.
    ThermalSeep,
    /// Electromagnetic pulse knocking out unshielded power grids.
    EmpPulse,
    /// Full reality shift wiping topside while deep bunkers endure.
    RealityShift,
}

/// Concrete hazard delivered by a compositional storm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StormHazard {
    ScorchSurface,
    FireSeep,
    LightningColumn,
    PowerKnockout,
    WorldWipe,
    LivestockCull,
    Corrosion,
    MemoryFog,
}

impl StormHazard {
    pub const ALL: [StormHazard; 8] = [
        StormHazard::ScorchSurface,
        StormHazard::FireSeep,
        StormHazard::LightningColumn,
        StormHazard::PowerKnockout,
        StormHazard::WorldWipe,
        StormHazard::LivestockCull,
        StormHazard::Corrosion,
        StormHazard::MemoryFog,
    ];
}

/// Spatial footprint of a compositional storm (not always map-wide).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum StormShape {
    MapWide,
    SweepingFront {
        dir_x: f32,
        dir_z: f32,
        width_m: f32,
    },
    LocalizedEye {
        centre: [f32; 2],
        radius_m: f32,
    },
    HighGroundOnly,
    ValleyFog,
}

/// What a storm is drawn toward (rewards bunker dark-mode stealth).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StormAttractor {
    None,
    ActivePower,
    RadioBroadcast,
    MetalStockpile,
    CrowdHeat,
}

impl StormAttractor {
    pub const ALL: [StormAttractor; 5] = [
        StormAttractor::None,
        StormAttractor::ActivePower,
        StormAttractor::RadioBroadcast,
        StormAttractor::MetalStockpile,
        StormAttractor::CrowdHeat,
    ];
}

/// High-risk, high-gain opportunity opened by an active storm (todo Risk 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StormOpportunity {
    FulguriteCrystals,
    DownedAlienDrone,
    ExposedCache,
    CapacitorHarvest,
    StealthWindow,
    LiveResearchBoost,
}

impl StormOpportunity {
    pub const ALL: [StormOpportunity; 6] = [
        StormOpportunity::FulguriteCrystals,
        StormOpportunity::DownedAlienDrone,
        StormOpportunity::ExposedCache,
        StormOpportunity::CapacitorHarvest,
        StormOpportunity::StealthWindow,
        StormOpportunity::LiveResearchBoost,
    ];
}

/// DRY variable timing, intensity curve, false-eye rhythm, and risk-reward
/// envelope rolled uniquely for every storm (never predictable).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StormEnvelope {
    pub warning_secs: f32,
    pub duration_secs: f32,
    pub base_intensity: f32,
    /// Fraction of duration (0.2..=0.85) where a mid-storm surge spikes.
    pub surge_at: f32,
    pub surge_mult: f32,
    /// True = storm has a deceptive calm eye in the middle before wave 2 hits harder.
    pub has_false_eye: bool,
    pub shape: StormShape,
    pub attractor: StormAttractor,
    /// True = alien cameras and studio telemetry are blinded (stealth window!).
    pub camera_blackout: bool,
    pub opportunity: StormOpportunity,
}

/// One compositionally generated storm with atmospheric tells and hidden mechanics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratedStorm {
    pub signature_id: u64,
    pub sky_tell: String,
    pub sound_tell: String,
    pub target: StormTarget,
    pub penetration: StormPenetration,
    pub hazards: Vec<StormHazard>,
    pub envelope: StormEnvelope,
}

impl GeneratedStorm {
    /// Roll an unpredictable storm from `seed` and `storm_num` (the only pattern
    /// is the lack of a pattern; deterministic for the same seed and storm).
    pub fn roll(seed: u64, storm_num: u32) -> Self {
        const SKIES: [&str; 8] = [
            "bruised violet",
            "ash amber",
            "sickly green",
            "bleached white",
            "copper red",
            "static blue",
            "pitch black",
            "oil-slick iridescence",
        ];
        const SOUNDS: [&str; 8] = [
            "low metallic hum",
            "crackling glass wind",
            "distant thunder choir",
            "dead silence",
            "hissing steam roar",
            "high-pitched whine",
            "sub-bass thumping",
            "sizzling static",
        ];
        let s = seed ^ (u64::from(storm_num).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let target = StormTarget::ALL
            [crate::roll::salted_index(s, 1, StormTarget::ALL.len() as u64) as usize];
        let penetration = match crate::roll::salted_index(s, 2, 6) {
            0 => StormPenetration::SurfaceOnly,
            1 => StormPenetration::OpenDoorSeepage,
            2 => StormPenetration::VerticalBolt {
                depth_levels: 4 + (crate::roll::salted_index(s, 3, 4) as u32),
            },
            3 => StormPenetration::ThermalSeep,
            4 => StormPenetration::EmpPulse,
            _ => StormPenetration::RealityShift,
        };
        let hazard_count = 1 + (crate::roll::salted_index(s, 4, 3) as usize);
        let mut hazards = Vec::with_capacity(hazard_count);
        for i in 0..hazard_count {
            let h = StormHazard::ALL[crate::roll::salted_index(
                s,
                10 + i as u64,
                StormHazard::ALL.len() as u64,
            ) as usize];
            if !hazards.contains(&h) {
                hazards.push(h);
            }
        }
        let sky_tell =
            SKIES[crate::roll::salted_index(s, 20, SKIES.len() as u64) as usize].to_string();
        let sound_tell =
            SOUNDS[crate::roll::salted_index(s, 21, SOUNDS.len() as u64) as usize].to_string();
        let signature_id = crate::roll::salted_index(s, 99, 1_000_000) + 1;

        let warning_secs = 15.0 + (crate::roll::salted_index(s, 30, 180) as f32);
        let duration_secs = 20.0 + (crate::roll::salted_index(s, 31, 160) as f32);
        let base_intensity = 0.6 + (crate::roll::salted_index(s, 32, 180) as f32) / 100.0;
        let surge_at = 0.25 + (crate::roll::salted_index(s, 33, 55) as f32) / 100.0;
        let surge_mult = 1.25 + (crate::roll::salted_index(s, 34, 175) as f32) / 100.0;
        let has_false_eye = crate::roll::salted_index(s, 35, 3) == 0;
        let shape = match crate::roll::salted_index(s, 36, 5) {
            0 => StormShape::MapWide,
            1 => {
                let ang = (crate::roll::salted_index(s, 37, 360) as f32).to_radians();
                StormShape::SweepingFront {
                    dir_x: ang.cos(),
                    dir_z: ang.sin(),
                    width_m: 120.0 + (crate::roll::salted_index(s, 38, 160) as f32),
                }
            }
            2 => {
                let cx = (crate::roll::salted_index(s, 39, 400) as f32) - 200.0;
                let cz = (crate::roll::salted_index(s, 40, 400) as f32) - 200.0;
                StormShape::LocalizedEye {
                    centre: [cx, cz],
                    radius_m: 140.0 + (crate::roll::salted_index(s, 41, 180) as f32),
                }
            }
            3 => StormShape::HighGroundOnly,
            _ => StormShape::ValleyFog,
        };
        let attractor = StormAttractor::ALL
            [crate::roll::salted_index(s, 42, StormAttractor::ALL.len() as u64) as usize];
        let camera_blackout =
            penetration == StormPenetration::EmpPulse || crate::roll::salted_index(s, 43, 4) == 0;
        let opportunity = match penetration {
            StormPenetration::VerticalBolt { .. } => StormOpportunity::FulguriteCrystals,
            StormPenetration::EmpPulse => StormOpportunity::DownedAlienDrone,
            _ if camera_blackout => StormOpportunity::StealthWindow,
            _ => {
                StormOpportunity::ALL
                    [crate::roll::salted_index(s, 44, StormOpportunity::ALL.len() as u64) as usize]
            }
        };
        let envelope = StormEnvelope {
            warning_secs,
            duration_secs,
            base_intensity,
            surge_at,
            surge_mult,
            has_false_eye,
            shape,
            attractor,
            camera_blackout,
            opportunity,
        };
        Self {
            signature_id,
            sky_tell,
            sound_tell,
            target,
            penetration,
            hazards,
            envelope,
        }
    }

    /// Evaluate live storm intensity at `elapsed_secs` and world position `[x, y, z]`,
    /// factoring in false-eye dips, mid-storm surges, spatial shape, and dark-mode stealth.
    pub fn intensity_at(&self, elapsed_secs: f32, pos: [f32; 3], power_active: bool) -> f32 {
        let dur = self.envelope.duration_secs.max(1.0);
        let frac = (elapsed_secs / dur).clamp(0.0, 1.0);
        // False eye: deceptive calm between 42% and 56% of duration, then wave 2 hits harder.
        if self.envelope.has_false_eye && (0.42..=0.56).contains(&frac) {
            return 0.05;
        }
        let mut mult = self.envelope.base_intensity;
        if (frac - self.envelope.surge_at).abs() <= 0.12 {
            mult *= self.envelope.surge_mult;
        }
        if self.envelope.has_false_eye && frac > 0.56 {
            mult *= 1.35;
        }
        // Spatial shape modifier
        let spatial = match self.envelope.shape {
            StormShape::MapWide => 1.0,
            StormShape::LocalizedEye { centre, radius_m } => {
                let dx = pos[0] - centre[0];
                let dz = pos[2] - centre[1];
                let dist = (dx * dx + dz * dz).sqrt();
                if dist <= radius_m {
                    1.0 + 0.8 * (1.0 - dist / radius_m.max(1.0))
                } else {
                    0.25
                }
            }
            StormShape::SweepingFront {
                dir_x,
                dir_z,
                width_m,
            } => {
                let front_pos = (frac - 0.5) * 600.0;
                let proj = pos[0] * dir_x + pos[2] * dir_z;
                if (proj - front_pos).abs() <= width_m * 0.5 {
                    1.4
                } else {
                    0.3
                }
            }
            StormShape::HighGroundOnly => {
                if pos[1] > 2.0 {
                    1.4
                } else {
                    0.4
                }
            }
            StormShape::ValleyFog => {
                if pos[1] <= 1.0 {
                    1.4
                } else {
                    0.35
                }
            }
        };
        // Attractor modifier: cutting power (dark-mode) cuts ActivePower storm intensity in half.
        let attr = if self.envelope.attractor == StormAttractor::ActivePower && !power_active {
            0.45
        } else if self.envelope.attractor == StormAttractor::ActivePower && power_active {
            1.35
        } else {
            1.0
        };
        (mult * spatial * attr).max(0.0)
    }

    /// Kilowatts harvestable by a bunker's lightning rods / capacitor banks during this storm.
    pub fn harvestable_kw(&self, rod_count: usize) -> f32 {
        if rod_count == 0 {
            return 0.0;
        }
        let electrical = matches!(
            self.penetration,
            StormPenetration::VerticalBolt { .. } | StormPenetration::EmpPulse
        ) || self.hazards.contains(&StormHazard::LightningColumn)
            || self.envelope.opportunity == StormOpportunity::CapacitorHarvest;
        if electrical {
            (rod_count as f32) * 25.0 * self.envelope.base_intensity
        } else {
            (rod_count as f32) * 4.0 * self.envelope.base_intensity
        }
    }

    /// Whether this storm hits a target at subterranean `depth` (0 = topside),
    /// given whether doors are sealed, whether the target is livestock, or electronics.
    pub fn hits(
        &self,
        depth: u32,
        doors_sealed: bool,
        is_livestock: bool,
        is_electronics: bool,
    ) -> bool {
        let target_match = match self.target {
            StormTarget::LivestockOnly => is_livestock,
            StormTarget::ElectronicsOnly => is_electronics,
            StormTarget::OpenDoorsOnly => !doors_sealed,
            StormTarget::EveryoneOutside => depth == 0,
            StormTarget::MetalGearOnly | StormTarget::TopsideStructuresOnly => depth == 0,
            StormTarget::Everything => true,
        };
        if !target_match {
            return false;
        }
        match self.penetration {
            StormPenetration::SurfaceOnly | StormPenetration::RealityShift => depth == 0,
            StormPenetration::OpenDoorSeepage => depth == 0 || !doors_sealed,
            StormPenetration::VerticalBolt { depth_levels } => depth <= depth_levels,
            StormPenetration::ThermalSeep => depth <= 1 || !doors_sealed,
            StormPenetration::EmpPulse => is_electronics && depth <= 2,
        }
    }

    /// True if this storm knocks out power grids at `depth`.
    /// Resolve the outgoing forecast against built infrastructure. A storm
    /// aimed at people outdoors cannot also shatter a protected building.
    pub fn hits_structure(&self) -> bool {
        matches!(
            self.target,
            StormTarget::TopsideStructuresOnly | StormTarget::Everything
        ) && self.hits(0, true, false, false)
    }

    pub fn hits_generator(&self, depth: u32, shielded: bool) -> bool {
        !shielded
            && matches!(
                self.target,
                StormTarget::ElectronicsOnly | StormTarget::Everything
            )
            && self.hits(depth, true, false, true)
    }

    pub fn knocks_out_power(&self, depth: u32) -> bool {
        (self.penetration == StormPenetration::EmpPulse
            || self.hazards.contains(&StormHazard::PowerKnockout))
            && depth <= 2
    }

    /// Only a penetrating, scorching bolt can disturb soil at a direct
    /// strike. A power outage or an electrical fault is insufficient.
    pub fn scorches_ground_on_strike(&self) -> bool {
        self.scorches_surface() && matches!(self.penetration, StormPenetration::VerticalBolt { .. })
    }

    pub fn scorches_surface(&self) -> bool {
        self.hazards.contains(&StormHazard::ScorchSurface)
    }

    pub fn wipes_topside(&self) -> bool {
        self.penetration == StormPenetration::RealityShift
            || self.hazards.contains(&StormHazard::WorldWipe)
    }

    pub fn targets_livestock_only(&self) -> bool {
        self.target == StormTarget::LivestockOnly
            || self.hazards.contains(&StormHazard::LivestockCull)
    }

    /// Sky tint RGB matching this storm's atmospheric tell (visual cue before research).
    pub fn sky_rgb(&self) -> [f32; 3] {
        match self.sky_tell.as_str() {
            "bruised violet" => [0.38, 0.20, 0.48],
            "ash amber" => [0.76, 0.46, 0.18],
            "sickly green" => [0.32, 0.56, 0.22],
            "bleached white" => [0.92, 0.92, 0.88],
            "copper red" => [0.74, 0.26, 0.16],
            "static blue" => [0.18, 0.48, 0.82],
            "pitch black" => [0.06, 0.06, 0.09],
            _ => [0.42, 0.36, 0.52],
        }
    }

    /// Pure sensory atmospheric tells (sky hue, sound, pressure) with zero spoilers
    /// before a faction has survived or researched this storm signature.
    pub fn atmospheric_tells(&self) -> String {
        format!(
            "{} sky; {} (barometer dropping)",
            self.sky_tell, self.sound_tell
        )
    }

    /// Describe this storm for a faction that may or may not have researched its signature (Storm Gen 2).
    pub fn describe(&self, known: bool) -> String {
        if !known {
            format!("Unknown storm: {} sky, {}", self.sky_tell, self.sound_tell)
        } else {
            format!(
                "Storm #{} ({} sky, {}): target {:?}, penetration {:?}, hazards {:?}",
                self.signature_id,
                self.sky_tell,
                self.sound_tell,
                self.target,
                self.penetration,
                self.hazards
            )
        }
    }
}

/// How an informed faction prepares for a coming storm once it knows the signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StormPrep {
    Unprepared,
    SealDoors,
    DisconnectPower,
    RetreatDeep,
    ShelterLivestock,
    BraceForWipe,
}

/// Per-faction memory of researched or survived storm signatures (todo Storm Gen 2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StormIntel {
    pub known_signatures: std::collections::BTreeMap<String, std::collections::BTreeSet<u64>>,
}

impl StormIntel {
    pub fn learn(&mut self, faction: &str, signature_id: u64) {
        self.known_signatures
            .entry(faction.to_string())
            .or_default()
            .insert(signature_id);
    }

    pub fn knows(&self, faction: &str, signature_id: u64) -> bool {
        self.known_signatures
            .get(faction)
            .is_some_and(|s| s.contains(&signature_id))
    }

    /// Choose the right countermeasure if `faction` knows this storm's signature.
    pub fn prep_for(&self, faction: &str, storm: &GeneratedStorm) -> StormPrep {
        if !self.knows(faction, storm.signature_id) {
            return StormPrep::Unprepared;
        }
        match storm.penetration {
            StormPenetration::OpenDoorSeepage | StormPenetration::ThermalSeep => {
                StormPrep::SealDoors
            }
            StormPenetration::EmpPulse => StormPrep::DisconnectPower,
            StormPenetration::VerticalBolt { .. } => StormPrep::RetreatDeep,
            StormPenetration::RealityShift => StormPrep::BraceForWipe,
            StormPenetration::SurfaceOnly if storm.target == StormTarget::LivestockOnly => {
                StormPrep::ShelterLivestock
            }
            StormPenetration::SurfaceOnly => StormPrep::SealDoors,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEF: StormDef = StormDef {
        warning_secs: 10.0,
        storm_secs: 5.0,
    };

    #[test]
    fn calm_then_warning_then_storm_then_calm_again() {
        assert_eq!(DEF.phase(0.0, 100.0), StormPhase::Calm);
        assert_eq!(DEF.phase(89.0, 100.0), StormPhase::Calm);
        assert_eq!(DEF.phase(91.0, 100.0), StormPhase::Warning);
        assert_eq!(DEF.phase(101.0, 100.0), StormPhase::Storm);
        assert_eq!(DEF.phase(106.0, 100.0), StormPhase::Calm);
        assert!(!DEF.passed(104.0, 100.0), "still storming");
        assert!(DEF.passed(105.0, 100.0), "passed");
    }

    #[test]
    fn a_storm_brought_now_warns_now() {
        for secs in [0.0, 50.0, 89.0] {
            assert_eq!(
                DEF.phase(secs, DEF.now(secs)),
                StormPhase::Warning,
                "at {secs}"
            );
            assert!(!DEF.passed(secs, DEF.now(secs)));
        }
    }

    /// Two game days after the start, a day 1200 s: at 2400 s; a range
    /// rolls inside it, the same for the same seed.
    #[test]
    fn the_storm_comes_when_the_episode_says() {
        assert_eq!(storm_at(0.0, (2.0, 2.0), 1200.0, 7), 2400.0);
        assert_eq!(
            storm_at(100.0, (2.0, 2.0), 1200.0, 7),
            2500.0,
            "from when the episode started"
        );
        let rolled: Vec<f32> = (0..50)
            .map(|seed| storm_at(0.0, (1.0, 3.0), 1200.0, seed))
            .collect();
        assert!(
            rolled.iter().all(|at| (1200.0..=3600.0).contains(at)),
            "{rolled:?}"
        );
        assert!(
            rolled.iter().any(|at| *at != rolled[0]),
            "the range is rolled, not one point"
        );
        assert_eq!(
            storm_at(0.0, (1.0, 3.0), 1200.0, 9),
            storm_at(0.0, (1.0, 3.0), 1200.0, 9)
        );
    }

    #[test]
    fn generated_storms_vary_and_stay_unknown_until_researched() {
        let storms: Vec<GeneratedStorm> = (0..12).map(|i| GeneratedStorm::roll(1337, i)).collect();
        assert!(
            storms.iter().any(|s| s.target != storms[0].target),
            "targets must vary"
        );
        assert!(
            storms
                .iter()
                .any(|s| s.penetration != storms[0].penetration),
            "penetrations must vary"
        );

        let mut bolt = GeneratedStorm::roll(1337, 0);
        bolt.signature_id = 77;
        bolt.target = StormTarget::Everything;
        bolt.penetration = StormPenetration::VerticalBolt { depth_levels: 5 };
        bolt.hazards = vec![StormHazard::LightningColumn, StormHazard::PowerKnockout];
        assert!(
            bolt.hits(4, true, false, false),
            "vertical bolt punches 4+ levels underground"
        );
        assert!(
            !bolt.hits(6, true, false, false),
            "deep level 6 is below bolt reach"
        );
        assert!(bolt.knocks_out_power(2));
        assert!(
            bolt.harvestable_kw(2) >= 25.0,
            "lightning rods harvest electrical storms"
        );

        let mut seep = GeneratedStorm::roll(1337, 1);
        seep.signature_id = 88;
        seep.target = StormTarget::OpenDoorsOnly;
        seep.penetration = StormPenetration::OpenDoorSeepage;
        seep.hazards = vec![StormHazard::FireSeep];
        assert!(
            seep.hits(1, false, false, false),
            "open door lets fire seep into bunker"
        );
        assert!(
            !seep.hits(1, true, false, false),
            "closed door seals out seepage"
        );

        let mut intel = StormIntel::default();
        assert!(
            seep.describe(intel.knows("player", seep.signature_id))
                .starts_with("Unknown storm:")
        );
        intel.learn("player", seep.signature_id);
        assert!(
            seep.describe(intel.knows("player", seep.signature_id))
                .contains("FireSeep")
        );
    }
}

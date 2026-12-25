//! Unified organic wildlife, domesticated animal, and predator simulation.
//!
//! Every non-human creature (wild songbirds, river gulls, domesticated town
//! cats and dogs, and hostile wolves/predators) shares ONE state machine with
//! real hunger, rest, fear, affection, roosting/napping, foraging, threat
//! fleeing, and storm sheltering. Zero fake decorative sine-wave props.

use serde::{Deserialize, Serialize};

use crate::gen_world::EcoNiche;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreatureKind {
    Songbird,
    RiverGull,
    TownCat,
    TownDog,
    Wolf,
    StormHunter,
    DairyCow,
    LayingHen,
}

impl CreatureKind {
    pub const fn body_radius(self) -> f32 {
        match self {
            Self::DairyCow => 1.05,
            Self::Wolf | Self::StormHunter => 0.55,
            Self::TownDog => 0.42,
            Self::TownCat => 0.32,
            Self::LayingHen => 0.28,
            Self::Songbird | Self::RiverGull => 0.22,
        }
    }

    pub const fn body_height(self) -> f32 {
        match self {
            Self::DairyCow => 1.55,
            Self::Wolf | Self::StormHunter => 0.95,
            Self::TownDog => 0.65,
            Self::TownCat => 0.45,
            Self::LayingHen => 0.45,
            Self::Songbird | Self::RiverGull => 0.30,
        }
    }

    pub const fn separation_radius(self) -> f32 {
        match self {
            Self::DairyCow => 2.8,
            Self::TownDog => 1.1,
            Self::TownCat => 0.85,
            Self::LayingHen => 0.75,
            Self::Wolf | Self::StormHunter => 1.4,
            Self::Songbird | Self::RiverGull => 1.2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Temperament {
    WildSkittish,
    Domesticated,
    HostilePredator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Locomotion {
    Avian,
    Ground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreatureIntent {
    Forage,
    Soar,
    PerchRest,
    SunNap,
    FollowFriendly,
    FleeThreat,
    SeekShelter,
    HuntPrey,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CreatureState {
    pub id: u64,
    pub kind: CreatureKind,
    pub temperament: Temperament,
    pub locomotion: Locomotion,
    pub niche: EcoNiche,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub home: [f32; 3],
    /// 1.0 = full, 0.0 = starving.
    pub hunger: f32,
    #[serde(default)]
    pub hydration: f32,
    /// 1.0 = rested, 0.0 = exhausted.
    pub rest: f32,
    /// 0.0 = calm, 1.0 = panicked.
    pub fear: f32,
    /// 0.0 = wary, 1.0 = bonded/friendly.
    pub affection: f32,
    pub health: f32,
    pub intent: CreatureIntent,
    pub target: [f32; 3],
    pub decision_timer: f32,
    /// Optional pasture/paddock XZ bounds `[min_x, min_z, max_x, max_z]`.
    #[serde(default)]
    pub pasture: Option<[f32; 4]>,
}

impl CreatureState {
    pub fn spawn(id: u64, kind: CreatureKind, home: [f32; 3]) -> Self {
        let (temperament, locomotion, niche, health, affection) = match kind {
            CreatureKind::Songbird => (
                Temperament::WildSkittish,
                Locomotion::Avian,
                EcoNiche::Grazer,
                12.0,
                0.15,
            ),
            CreatureKind::RiverGull => (
                Temperament::WildSkittish,
                Locomotion::Avian,
                EcoNiche::Scavenger,
                18.0,
                0.10,
            ),
            CreatureKind::TownCat => (
                Temperament::Domesticated,
                Locomotion::Ground,
                EcoNiche::Scavenger,
                35.0,
                0.70,
            ),
            CreatureKind::TownDog => (
                Temperament::Domesticated,
                Locomotion::Ground,
                EcoNiche::Scavenger,
                45.0,
                0.85,
            ),
            CreatureKind::DairyCow | CreatureKind::LayingHen => (
                Temperament::Domesticated,
                Locomotion::Ground,
                EcoNiche::Grazer,
                45.0,
                0.0,
            ),
            CreatureKind::Wolf => (
                Temperament::HostilePredator,
                Locomotion::Ground,
                EcoNiche::PackPredator,
                50.0,
                0.0,
            ),
            CreatureKind::StormHunter => (
                Temperament::HostilePredator,
                Locomotion::Ground,
                EcoNiche::PackPredator,
                400.0,
                0.0,
            ),
        };
        let initial_intent = match locomotion {
            Locomotion::Avian => CreatureIntent::Soar,
            Locomotion::Ground if temperament == Temperament::Domesticated => {
                CreatureIntent::SunNap
            }
            Locomotion::Ground => CreatureIntent::Forage,
        };
        Self {
            id,
            kind,
            temperament,
            locomotion,
            niche,
            pos: home,
            vel: [0.0, 0.0, 0.0],
            home,
            hunger: 0.72,
            hydration: 0.65 + (id % 11) as f32 * 0.03,
            rest: 0.76,
            fear: 0.0,
            affection,
            health,
            intent: initial_intent,
            target: home,
            decision_timer: 0.0,
            pasture: None,
        }
    }

    pub fn speed_sq(&self) -> f32 {
        self.vel[0] * self.vel[0] + self.vel[1] * self.vel[1] + self.vel[2] * self.vel[2]
    }
}

/// Real world sensory snapshot fed into `step_creature` each frame/tick.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct WildlifeSense {
    /// Nearest threatening actor position and distance (sprinting player, predator, gunshot).
    pub nearest_threat: Option<([f32; 3], f32)>,
    /// Nearest calm friendly citizen or player position and distance.
    pub nearest_friendly: Option<([f32; 3], f32)>,
    /// Nearest food/forage/water spot (Plaza fountain, garden, pier, prey).
    pub nearest_food: Option<[f32; 3]>,
    /// Nearest sheltered perch/roost/porch spot.
    pub nearest_roost: Option<[f32; 3]>,
    /// Average position of nearby same-species flock/pack mates.
    pub flock_center: Option<[f32; 3]>,
    pub is_night: bool,
    pub storm_danger: bool,
    /// Horizontal XZ repulsion vector from nearby overlapping creatures.
    #[serde(default)]
    pub separation: [f32; 2],
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn hash_unit(seed: u64, salt: u64) -> f32 {
    let mut x = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    ((x >> 40) as f32) / ((1u32 << 24) as f32)
}

fn clamp_in_pasture(x: f32, z: f32, pasture: [f32; 4], pad: f32) -> (f32, f32) {
    let [min_x, min_z, max_x, max_z] = pasture;
    let cx = if min_x + pad <= max_x - pad {
        x.clamp(min_x + pad, max_x - pad)
    } else {
        (min_x + max_x) * 0.5
    };
    let cz = if min_z + pad <= max_z - pad {
        z.clamp(min_z + pad, max_z - pad)
    } else {
        (min_z + max_z) * 0.5
    };
    (cx, cz)
}

pub fn accepts_attention(c: &CreatureState) -> bool {
    matches!(c.kind, CreatureKind::TownDog | CreatureKind::TownCat)
        && c.fear <= 0.6
        && c.health > 0.0
}

/// Pet or gently interact with a domesticated animal; returns true if accepted.
pub fn pet_creature(c: &mut CreatureState) -> bool {
    if !accepts_attention(c) {
        return false;
    }
    c.affection = (c.affection + 0.14).min(1.0);
    c.fear = (c.fear - 0.25).max(0.0);
    c.rest = (c.rest + 0.05).min(1.0);
    true
}

/// Advance one creature organically based on its internal drives and world senses.
pub fn step_creature(c: &mut CreatureState, sense: &WildlifeSense, dt: f32, seed: u64) {
    step_with_supplies(c, sense, dt, seed, None, |_| 1.0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Food,
    Water,
}

/// Debit at arrival only. Return the fraction of a serving actually obtained.
pub fn step_with_supplies(
    c: &mut CreatureState,
    sense: &WildlifeSense,
    dt: f32,
    seed: u64,
    water: Option<[f32; 3]>,
    take: impl FnOnce(Need) -> f32,
) {
    let dt = dt.clamp(0.0, 0.25);
    if dt <= 0.0 || c.health <= 0.0 {
        return;
    }

    // Real survival metabolism
    c.hunger = (c.hunger - dt * 0.0045).clamp(0.0, 1.0);
    c.hydration = (c.hydration - dt * 0.005).max(0.0);
    let meal = sense
        .nearest_food
        .filter(|_| c.hunger < 0.48)
        .map(|p| (Need::Food, p));
    let drink = water
        .filter(|_| c.hydration < 0.48)
        .map(|p| (Need::Water, p));
    let supply = if c.hydration < c.hunger {
        drink.or(meal)
    } else {
        meal.or(drink)
    };
    let resting = dist3(c.pos, c.target) <= 0.85
        && matches!(
            c.intent,
            CreatureIntent::PerchRest | CreatureIntent::SunNap | CreatureIntent::SeekShelter
        );
    if resting {
        c.rest = (c.rest + dt * 0.025).clamp(0.0, 1.0);
    } else {
        c.rest = (c.rest - dt * 0.006).clamp(0.0, 1.0);
    }
    c.fear = (c.fear - dt * 0.12).clamp(0.0, 1.0);
    c.decision_timer -= dt;

    // 1. Storm danger overrides routine for all non-storm-born creatures.
    let danger = sense.storm_danger && c.kind != CreatureKind::StormHunter;
    if danger {
        c.intent = CreatureIntent::SeekShelter;
        c.target = sense.nearest_roost.unwrap_or(c.home);
        c.decision_timer = 0.0;
        if sense.nearest_roost.is_none() || dist3(c.pos, c.target) > 0.85 {
            c.fear = (c.fear + dt * 0.35).min(1.0);
        }
    } else if let Some((tpos, tdist)) = sense.nearest_threat {
        let startle_r = match c.temperament {
            Temperament::WildSkittish => 9.5,
            Temperament::Domesticated => 5.0,
            Temperament::HostilePredator => 0.0,
        };
        if startle_r > 0.0 && tdist < startle_r {
            c.intent = CreatureIntent::FleeThreat;
            c.fear = 1.0;
            let dx = c.pos[0] - tpos[0];
            let dz = c.pos[2] - tpos[2];
            let len = (dx * dx + dz * dz).sqrt().max(0.01);
            let escape_y = if c.locomotion == Locomotion::Avian {
                18.0
            } else {
                c.home[1]
            };
            c.target = [
                c.pos[0] + (dx / len) * 26.0,
                escape_y,
                c.pos[2] + (dz / len) * 26.0,
            ];
            c.decision_timer = 2.6;
        }
    }

    // 2. Organic drive-based intent selection when decision timer expires.
    if !danger
        && c.temperament != Temperament::HostilePredator
        && (c.intent != CreatureIntent::FleeThreat || c.decision_timer <= 0.0)
        && let Some((_, target)) = supply
    {
        c.intent = CreatureIntent::Forage;
        c.target = target;
        c.decision_timer = 0.0;
    } else if !danger && c.decision_timer <= 0.0 {
        c.decision_timer = 3.5 + hash_unit(seed, c.id.wrapping_add(17)) * 4.5;
        match c.temperament {
            Temperament::WildSkittish => {
                if sense.is_night || c.rest < 0.34 {
                    c.intent = CreatureIntent::PerchRest;
                    c.target = sense.nearest_roost.unwrap_or(c.home);
                } else if hash_unit(seed, c.id.wrapping_add((c.pos[0] as i32) as u64)) < 0.38 {
                    c.intent = CreatureIntent::Forage;
                    let base = sense.nearest_food.unwrap_or(c.home);
                    let ang = hash_unit(seed, c.id.wrapping_mul(31)) * std::f32::consts::TAU;
                    c.target = [
                        base[0] + ang.cos() * 4.0,
                        base[1].max(0.25),
                        base[2] + ang.sin() * 4.0,
                    ];
                } else {
                    c.intent = CreatureIntent::Soar;
                    let center = sense.flock_center.unwrap_or(c.home);
                    let ang = hash_unit(seed.wrapping_add(c.id), (c.hunger * 1000.0) as u64)
                        * std::f32::consts::TAU;
                    let rad = 14.0 + hash_unit(seed, c.id.wrapping_add(99)) * 22.0;
                    let alt = 11.0 + hash_unit(seed, c.id.wrapping_add(53)) * 13.0;
                    c.target = [
                        center[0] + ang.cos() * rad,
                        alt,
                        center[2] + ang.sin() * rad,
                    ];
                }
            }
            Temperament::Domesticated => {
                if sense.is_night || c.rest < 0.42 {
                    c.intent = CreatureIntent::SunNap;
                    c.target = sense.nearest_roost.unwrap_or(c.home);
                } else if matches!(c.kind, CreatureKind::DairyCow | CreatureKind::LayingHen)
                    && let Some([min_x, min_z, max_x, max_z]) = c.pasture
                {
                    let pad = c.kind.body_radius() + 0.35;
                    let mid_x = (min_x + max_x) * 0.5;
                    let mid_z = (min_z + max_z) * 0.5;
                    let lo_x = (min_x + pad).min(mid_x);
                    let hi_x = (max_x - pad).max(mid_x);
                    let lo_z = (min_z + pad).min(mid_z);
                    let hi_z = (max_z - pad).max(mid_z);
                    let graze_seed = seed ^ c.id;
                    let ux = hash_unit(
                        graze_seed,
                        101u64.wrapping_add((c.pos[0] * 10.0) as i32 as u64),
                    );
                    let uz = hash_unit(
                        graze_seed,
                        211u64.wrapping_add((c.pos[2] * 10.0) as i32 as u64),
                    );
                    c.intent = CreatureIntent::Forage;
                    c.target = [
                        lo_x + ux * (hi_x - lo_x),
                        c.home[1],
                        lo_z + uz * (hi_z - lo_z),
                    ];
                } else if let Some((fpos, fdist)) = sense.nearest_friendly
                    && fdist < 16.0
                    && c.affection >= 0.5
                {
                    c.intent = CreatureIntent::FollowFriendly;
                    c.target = [fpos[0] + 1.4, c.home[1], fpos[2] + 1.4];
                } else {
                    c.intent = CreatureIntent::SunNap;
                    c.target = c.home;
                }
            }
            Temperament::HostilePredator => {
                if c.hunger < 0.55
                    && let Some(prey) = sense.nearest_food
                {
                    c.intent = CreatureIntent::HuntPrey;
                    c.target = prey;
                } else if c.rest < 0.30 {
                    c.intent = CreatureIntent::PerchRest;
                    c.target = c.home;
                } else {
                    c.intent = CreatureIntent::Forage;
                    let ang = hash_unit(seed, c.id.wrapping_add(23)) * std::f32::consts::TAU;
                    c.target = [
                        c.home[0] + ang.cos() * 18.0,
                        c.home[1],
                        c.home[2] + ang.sin() * 18.0,
                    ];
                }
            }
        }
    }

    // Keep pasture-bound livestock targets inside their fenced paddock.
    if let Some(pasture) = c.pasture {
        let pad = c.kind.body_radius() + 0.35;
        let (tx, tz) = clamp_in_pasture(c.target[0], c.target[2], pasture, pad);
        c.target[0] = tx;
        c.target[2] = tz;
    }

    // 3. Steering & arrival consumption/resting.
    let to_target = [
        c.target[0] - c.pos[0],
        c.target[1] - c.pos[1],
        c.target[2] - c.pos[2],
    ];
    let d = dist3(c.pos, c.target);
    let max_speed = match (c.locomotion, c.intent) {
        (Locomotion::Avian, CreatureIntent::FleeThreat) => 11.5,
        (Locomotion::Avian, CreatureIntent::Soar) => 7.2,
        (Locomotion::Avian, _) => 6.0,
        (Locomotion::Ground, CreatureIntent::FleeThreat | CreatureIntent::HuntPrey) => 5.4,
        (Locomotion::Ground, CreatureIntent::FollowFriendly | CreatureIntent::Forage) => 2.2,
        (Locomotion::Ground, _) => 1.6,
    };

    let sep_sq = if c.locomotion == Locomotion::Ground {
        sense.separation[0] * sense.separation[0] + sense.separation[1] * sense.separation[1]
    } else {
        0.0
    };
    let has_separation = sep_sq > 1e-4;

    if d <= 0.85 {
        if c.intent == CreatureIntent::Forage
            && let Some((need, site)) = supply
            && c.target == site
        {
            let level = match need {
                Need::Food => &mut c.hunger,
                Need::Water => &mut c.hydration,
            };
            *level = (*level + 0.45 * take(need).clamp(0.0, 1.0)).min(1.0);
        }
        if !has_separation {
            c.vel = [0.0, 0.0, 0.0];
            if let Some(pasture) = c.pasture {
                let pad = c.kind.body_radius() + 0.35;
                let (px, pz) = clamp_in_pasture(c.pos[0], c.pos[2], pasture, pad);
                c.pos[0] = px;
                c.pos[2] = pz;
            }
            return;
        }
    }

    let mut desired = if d > 0.85 {
        [
            (to_target[0] / d) * max_speed,
            if c.locomotion == Locomotion::Avian {
                (to_target[1] / d) * (max_speed * 0.65)
            } else {
                0.0
            },
            (to_target[2] / d) * max_speed,
        ]
    } else {
        [0.0, 0.0, 0.0]
    };

    // Blend horizontal separation for ground creatures so nearby animals never overlap.
    if has_separation {
        desired[0] += sense.separation[0];
        desired[2] += sense.separation[1];
        let horiz_sq = desired[0] * desired[0] + desired[2] * desired[2];
        if horiz_sq > max_speed * max_speed {
            let scale = max_speed / horiz_sq.sqrt();
            desired[0] *= scale;
            desired[2] *= scale;
        }
    }

    // Gentle flock cohesion while soaring so birds wheel organically together without rigid orbits.
    if c.locomotion == Locomotion::Avian
        && c.intent == CreatureIntent::Soar
        && let Some(fc) = sense.flock_center
    {
        let fdx = fc[0] - c.pos[0];
        let fdz = fc[2] - c.pos[2];
        let fd = (fdx * fdx + fdz * fdz).sqrt();
        if fd > 10.0 {
            desired[0] += (fdx / fd) * 1.4;
            desired[2] += (fdz / fd) * 1.4;
        }
    }

    let steer = (dt * 3.2).min(1.0);
    c.vel[0] += (desired[0] - c.vel[0]) * steer;
    c.vel[1] += (desired[1] - c.vel[1]) * steer;
    c.vel[2] += (desired[2] - c.vel[2]) * steer;

    c.pos[0] += c.vel[0] * dt;
    c.pos[1] = if c.locomotion == Locomotion::Avian {
        (c.pos[1] + c.vel[1] * dt).max(0.22)
    } else {
        c.home[1]
    };
    c.pos[2] += c.vel[2] * dt;

    if let Some(pasture) = c.pasture {
        let pad = c.kind.body_radius() + 0.35;
        let (px, pz) = clamp_in_pasture(c.pos[0], c.pos[2], pasture, pad);
        c.pos[0] = px;
        c.pos[2] = pz;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songbird_flushes_on_threat_and_shelters_in_storms() {
        let mut bird = CreatureState::spawn(1, CreatureKind::Songbird, [0.0, 2.0, 0.0]);
        let threat_sense = WildlifeSense {
            nearest_threat: Some(([1.0, 1.0, 0.0], 2.0)),
            ..Default::default()
        };
        step_creature(&mut bird, &threat_sense, 0.1, 42);
        assert_eq!(bird.intent, CreatureIntent::FleeThreat);
        assert!(bird.speed_sq() > 0.1);

        let storm_sense = WildlifeSense {
            storm_danger: true,
            nearest_roost: Some([10.0, 6.0, 10.0]),
            ..Default::default()
        };
        step_creature(&mut bird, &storm_sense, 0.1, 42);
        assert_eq!(bird.intent, CreatureIntent::SeekShelter);
        assert_eq!(bird.target, [10.0, 6.0, 10.0]);
    }

    #[test]
    fn domesticated_pet_naps_forages_and_accepts_petting() {
        let mut cat = CreatureState::spawn(2, CreatureKind::TownCat, [4.0, 0.0, 4.0]);
        let before = cat.affection;
        assert!(pet_creature(&mut cat));
        assert!(cat.affection > before);

        cat.hunger = 0.20;
        cat.decision_timer = 0.0;
        let sense = WildlifeSense {
            nearest_food: Some([8.0, 0.0, 4.0]),
            ..Default::default()
        };
        step_creature(&mut cat, &sense, 0.1, 7);
        assert_eq!(cat.intent, CreatureIntent::Forage);
    }

    #[test]
    fn hostile_wolf_hunts_when_hungry() {
        let mut wolf = CreatureState::spawn(3, CreatureKind::Wolf, [0.0, 0.0, 0.0]);
        wolf.hunger = 0.30;
        wolf.decision_timer = 0.0;
        let sense = WildlifeSense {
            nearest_food: Some([12.0, 0.0, 0.0]),
            ..Default::default()
        };
        step_creature(&mut wolf, &sense, 0.1, 9);
        assert_eq!(wolf.intent, CreatureIntent::HuntPrey);
        assert!(!pet_creature(&mut wolf));
    }

    #[test]
    fn nearby_cows_push_apart_via_separation() {
        let mut cow_a = CreatureState::spawn(10, CreatureKind::DairyCow, [0.0, 0.0, 0.0]);
        let mut cow_b = CreatureState::spawn(11, CreatureKind::DairyCow, [0.2, 0.0, 0.0]);
        cow_a.decision_timer = 10.0;
        cow_b.decision_timer = 10.0;

        let sep_r = CreatureKind::DairyCow.separation_radius();
        for _ in 0..20 {
            let dx = cow_b.pos[0] - cow_a.pos[0];
            let dz = cow_b.pos[2] - cow_a.pos[2];
            let dist = (dx * dx + dz * dz).sqrt().max(0.01);
            let push = if dist < sep_r {
                (sep_r - dist) / sep_r * 1.8
            } else {
                0.0
            };
            let nx = dx / dist;
            let nz = dz / dist;
            let sense_a = WildlifeSense {
                separation: [-nx * push, -nz * push],
                ..Default::default()
            };
            let sense_b = WildlifeSense {
                separation: [nx * push, nz * push],
                ..Default::default()
            };
            step_creature(&mut cow_a, &sense_a, 0.1, 1);
            step_creature(&mut cow_b, &sense_b, 0.1, 2);
        }

        let final_dist = dist3(cow_a.pos, cow_b.pos);
        assert!(
            final_dist > 1.0,
            "two cows starting 0.2m apart must separate cleanly, got {final_dist}"
        );
    }

    #[test]
    fn pasture_bound_cow_never_exits_paddock_even_when_targeting_outside() {
        let pasture = [0.0_f32, 0.0, 20.0, 20.0];
        let pad = CreatureKind::DairyCow.body_radius() + 0.35;
        let mut cow = CreatureState::spawn(20, CreatureKind::DairyCow, [18.0, 0.0, 18.0]);
        cow.pasture = Some(pasture);
        cow.target = [120.0, 0.0, -80.0];
        cow.decision_timer = 10.0;

        let sense = WildlifeSense {
            separation: [4.0, -4.0],
            ..Default::default()
        };
        for tick in 0..40u64 {
            step_creature(&mut cow, &sense, 0.1, tick);
            assert!(
                cow.pos[0] >= pasture[0] + pad - 1e-4 && cow.pos[0] <= pasture[2] - pad + 1e-4,
                "tick {tick}: cow x={} escaped pasture {:?}",
                cow.pos[0],
                pasture
            );
            assert!(
                cow.pos[2] >= pasture[1] + pad - 1e-4 && cow.pos[2] <= pasture[3] - pad + 1e-4,
                "tick {tick}: cow z={} escaped pasture {:?}",
                cow.pos[2],
                pasture
            );
        }
    }
}

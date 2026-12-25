//! Emergence 1: universal physical properties & chemistry matrix (topside-goal).
//!
//! Instead of separate hardcoded systems for fire, EMP, oxygen, wetness, toxins,
//! and camera jamming, EVERY room, item, building, creature, and storm carries
//! `MatterProps` and reacts through ONE universal `apply_stimulus` / `tick` law.

use serde::{Deserialize, Serialize};

/// Universal physical properties shared by rooms, items, buildings, and actors.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatterProps {
    /// Ambient / surface temperature in degrees Celsius.
    pub temperature_c: f32,
    /// Electrical conductivity, 0.0 (insulator) to 1.0 (metal/copper).
    pub conductivity: f32,
    /// Flammability, 0.0 (stone/concrete) to 1.0 (dry wood/oil/cloth).
    pub flammability: f32,
    /// Ambient toxicity / radiation concentration, 0.0..=1.0.
    pub toxicity: f32,
    /// Breathable oxygen fraction, 0.0..=1.0 (normal air = 1.0).
    pub oxygen: f32,
    /// Active radio/camera/telemetry signal strength, 0.0..=1.0.
    pub signal_emission: f32,
    /// Surface wetness, 0.0 (dry) to 1.0 (soaked).
    pub wetness: f32,
    /// Whether this entity/room is currently on fire.
    pub burning: bool,
}

impl Default for MatterProps {
    fn default() -> Self {
        Self {
            temperature_c: 20.0,
            conductivity: 0.1,
            flammability: 0.2,
            toxicity: 0.0,
            oxygen: 1.0,
            signal_emission: 0.0,
            wetness: 0.0,
            burning: false,
        }
    }
}

/// Any physical stimulus applied by a storm, weapon, furnace, creature, or rule.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stimulus {
    Heat(f32),
    Cold(f32),
    Electricity(f32),
    Water(f32),
    Toxin(f32),
    Jammer(f32),
    Ventilate(f32),
}

/// Concrete physical reactions produced by the chemistry engine.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reaction {
    Ignited,
    Extinguished,
    ArcSurge { intensity: f32 },
    OxygenDepleted { oxygen: f32 },
    SignalBlinded,
    ThermalDamage { dmg: f32 },
    ToxicDamage { dmg: f32 },
}

/// Physical state of matter derived from temperature & properties (Block C).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatterState {
    Solid,
    Liquid,
    Gas,
    Plasma,
}

impl MatterProps {
    pub fn state(&self) -> MatterState {
        if self.temperature_c >= 900.0 {
            MatterState::Plasma
        } else if self.temperature_c >= 100.0 && self.wetness > 0.2 {
            MatterState::Gas
        } else if self.wetness >= 0.6 {
            MatterState::Liquid
        } else {
            MatterState::Solid
        }
    }

    /// Conduct heat, toxicity, and oxygen between two adjacent rooms/entities
    /// (universal DRY physics: a fire or gas leak in Room A spreads to Room B).
    pub fn conduct_between(a: &mut Self, b: &mut Self, rate: f32) {
        let k = rate.clamp(0.0, 0.5);
        let dt = (a.temperature_c - b.temperature_c)
            * k
            * (0.2 + (a.conductivity + b.conductivity) * 0.4);
        a.temperature_c -= dt;
        b.temperature_c += dt;
        let dtox = (a.toxicity - b.toxicity) * k;
        a.toxicity = (a.toxicity - dtox).clamp(0.0, 1.0);
        b.toxicity = (b.toxicity + dtox).clamp(0.0, 1.0);
        let do2 = (a.oxygen - b.oxygen) * k;
        a.oxygen = (a.oxygen - do2).clamp(0.0, 1.0);
        b.oxygen = (b.oxygen + do2).clamp(0.0, 1.0);
    }

    pub fn flesh() -> Self {
        Self {
            conductivity: 0.35,
            flammability: 0.35,
            ..Self::default()
        }
    }
    pub fn electronics() -> Self {
        Self {
            conductivity: 0.9,
            flammability: 0.25,
            signal_emission: 0.9,
            ..Self::default()
        }
    }
    pub fn crystal() -> Self {
        Self {
            conductivity: 0.85,
            flammability: 0.0,
            signal_emission: 0.5,
            ..Self::default()
        }
    }
    pub fn fuel() -> Self {
        Self {
            conductivity: 0.05,
            flammability: 0.95,
            ..Self::default()
        }
    }
    pub fn water() -> Self {
        Self {
            conductivity: 0.75,
            flammability: 0.0,
            wetness: 1.0,
            ..Self::default()
        }
    }
    pub fn metal() -> Self {
        Self {
            conductivity: 1.0,
            flammability: 0.0,
            ..Self::default()
        }
    }

    /// Apply one physical stimulus through the universal chemistry rules.
    pub fn apply(&mut self, stim: Stimulus, sealed_room: bool) -> Vec<Reaction> {
        let mut out = Vec::new();
        match stim {
            Stimulus::Heat(delta) => {
                let d = delta.max(0.0);
                // Wetness absorbs heat as steam before temperature climbs freely.
                let boiled = (d * 0.005).min(self.wetness);
                self.wetness = (self.wetness - boiled).clamp(0.0, 1.0);
                let eff = d * (1.0 - self.wetness * 0.6);
                self.temperature_c += eff;
                if !self.burning
                    && self.temperature_c >= 220.0
                    && self.flammability >= 0.2
                    && self.oxygen > 0.15
                {
                    self.burning = true;
                    out.push(Reaction::Ignited);
                }
                if self.temperature_c > 80.0 {
                    out.push(Reaction::ThermalDamage {
                        dmg: (self.temperature_c - 80.0) * 0.08,
                    });
                }
            }
            Stimulus::Cold(delta) => {
                self.temperature_c -= delta.max(0.0);
                if self.burning && self.temperature_c < 80.0 {
                    self.burning = false;
                    out.push(Reaction::Extinguished);
                }
            }
            Stimulus::Electricity(volts) => {
                let cond = (self.conductivity + self.wetness * 0.7).clamp(0.0, 1.5);
                let arc = volts.max(0.0) * cond;
                if arc >= 10.0 {
                    out.push(Reaction::ArcSurge { intensity: arc });
                    // Arcs also generate heat and jam electronics!
                    self.temperature_c += arc * 0.8;
                    if self.signal_emission > 0.0 {
                        self.signal_emission = 0.0;
                        out.push(Reaction::SignalBlinded);
                    }
                    if !self.burning
                        && self.temperature_c >= 220.0
                        && self.flammability >= 0.3
                        && self.oxygen > 0.15
                    {
                        self.burning = true;
                        out.push(Reaction::Ignited);
                    }
                }
            }
            Stimulus::Water(amount) => {
                self.wetness = (self.wetness + amount.max(0.0)).clamp(0.0, 1.0);
                self.temperature_c = (self.temperature_c - amount * 60.0).max(5.0);
                if self.burning && self.wetness >= 0.3 {
                    self.burning = false;
                    out.push(Reaction::Extinguished);
                }
            }
            Stimulus::Toxin(amount) => {
                self.toxicity = (self.toxicity + amount.max(0.0)).clamp(0.0, 1.0);
                if self.toxicity >= 0.2 {
                    out.push(Reaction::ToxicDamage {
                        dmg: self.toxicity * 12.0,
                    });
                }
            }
            Stimulus::Jammer(power) => {
                if power > 0.0 {
                    self.signal_emission = (self.signal_emission - power).clamp(0.0, 1.0);
                    if self.signal_emission <= 0.05 {
                        out.push(Reaction::SignalBlinded);
                    }
                }
            }
            Stimulus::Ventilate(amount) => {
                let a = amount.max(0.0);
                self.oxygen = (self.oxygen + a).clamp(0.0, 1.0);
                self.toxicity = (self.toxicity - a * 0.8).clamp(0.0, 1.0);
            }
        }
        if sealed_room && self.burning && self.oxygen <= 0.12 {
            self.burning = false;
            out.push(Reaction::Extinguished);
            out.push(Reaction::OxygenDepleted {
                oxygen: self.oxygen,
            });
        }
        out
    }

    /// Advance ongoing reactions by `dt_secs` (fire burning O2 in a sealed room,
    /// passive cooling, and toxin decay when unsealed).
    pub fn tick(&mut self, dt_secs: f32, sealed_room: bool) -> Vec<Reaction> {
        let mut out = Vec::new();
        if dt_secs <= 0.0 {
            return out;
        }
        if self.burning {
            self.temperature_c = (self.temperature_c + 25.0 * dt_secs).min(900.0);
            out.push(Reaction::ThermalDamage { dmg: 6.0 * dt_secs });
            if sealed_room {
                self.oxygen = (self.oxygen - 0.12 * dt_secs).clamp(0.0, 1.0);
                if self.oxygen <= 0.12 {
                    self.burning = false;
                    out.push(Reaction::Extinguished);
                    out.push(Reaction::OxygenDepleted {
                        oxygen: self.oxygen,
                    });
                }
            }
        } else {
            // Passive equilibration toward 20C
            self.temperature_c += (20.0 - self.temperature_c) * (0.05 * dt_secs).min(1.0);
            if !sealed_room {
                self.oxygen = (self.oxygen + 0.1 * dt_secs).clamp(0.0, 1.0);
                self.toxicity = (self.toxicity - 0.05 * dt_secs).clamp(0.0, 1.0);
            }
        }
        out
    }
}

/// Real room-to-room physical medium exchange (`Phys-N`): couples open/shattered windows
/// and open doors with interior heat, smoke, oxygen, rain wetness, and electrical shorts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomAirflowResult {
    pub room_temp_c: f32,
    pub room_oxygen: f32,
    pub room_smoke: f32,
    pub room_wetness: f32,
    pub breaker_shorted: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn step_room_airflow(
    room_temp_c: f32,
    room_oxygen: f32,
    room_smoke: f32,
    room_wetness: f32,
    ambient_temp_c: f32,
    rain_intensity: f32,
    active_fire_heat: f32,
    open_apertures: u32,
    powered: bool,
    dt_secs: f32,
) -> RoomAirflowResult {
    let dt = dt_secs.clamp(0.0, 2.0);
    let vent = (open_apertures as f32 * 0.35).clamp(0.0, 1.5);
    let mut temp = room_temp_c;
    let mut o2 = room_oxygen;
    let mut smoke = room_smoke;
    let mut wet = room_wetness;

    if active_fire_heat > 0.05 {
        temp = (temp + active_fire_heat * 14.0 * dt).min(600.0);
        smoke = (smoke + active_fire_heat * 0.22 * dt).clamp(0.0, 1.0);
        let o2_burn = active_fire_heat * 0.14 * dt;
        o2 = (o2 - o2_burn).clamp(0.05, 1.0);
    }

    let exchange = (0.04 + vent * 0.30) * dt;
    temp += (ambient_temp_c - temp) * exchange.min(1.0);
    if open_apertures > 0 {
        smoke = (smoke - (0.28 * vent) * dt).clamp(0.0, 1.0);
        o2 = (o2 + (0.25 * vent) * dt).clamp(0.05, 1.0);
    } else {
        smoke = (smoke - 0.015 * dt).clamp(0.0, 1.0);
    }

    if rain_intensity > 0.1 && open_apertures > 0 {
        wet = (wet + rain_intensity * (0.14 * open_apertures as f32).min(0.6) * dt).clamp(0.0, 1.0);
    } else {
        wet = (wet - 0.03 * dt).clamp(0.0, 1.0);
    }

    let mut room_wiring = MatterProps {
        conductivity: 0.75,
        wetness: wet,
        ..Default::default()
    };
    let breaker_shorted = if powered && wet >= 0.45 {
        room_wiring
            .apply(Stimulus::Electricity(45.0), false)
            .iter()
            .any(|r| matches!(r, Reaction::ArcSurge { intensity } if *intensity >= 30.0))
    } else {
        false
    };

    RoomAirflowResult {
        room_temp_c: temp,
        room_oxygen: o2,
        room_smoke: smoke,
        room_wetness: wet,
        breaker_shorted,
    }
}

/// Shared spatial acoustic occlusion model (`Audio-N`) used identically by player sound
/// attenuation and NPC hearing radius checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcousticBarrier {
    OpenAir,
    OpenOrBrokenWindow,
    ClosedGlassWindow,
    ClosedDoor,
    BoardedWindow,
    SolidWall,
}

impl AcousticBarrier {
    /// Linear transmission factor (`1.0` = unobstructed, `0.28` = muffled through solid wall).
    pub fn transmission(self) -> f32 {
        match self {
            Self::OpenAir => 1.0,
            Self::OpenOrBrokenWindow => 0.92,
            Self::ClosedGlassWindow => 0.58,
            Self::ClosedDoor => 0.50,
            Self::BoardedWindow => 0.40,
            Self::SolidWall => 0.28,
        }
    }
}

/// Compute effective audible radius and perceived volume through ordered barriers.
pub fn attenuate_sound(base_radius_m: f32, barriers: &[AcousticBarrier]) -> (f32, f32) {
    let mut gain = 1.0_f32;
    for b in barriers {
        gain *= b.transmission();
    }
    let gain = gain.clamp(0.05, 1.0);
    (base_radius_m * gain, gain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_in_sealed_room_burns_oxygen_and_self_extinguishes() {
        let mut room = MatterProps {
            flammability: 0.8,
            ..Default::default()
        };
        let r = room.apply(Stimulus::Heat(250.0), true);
        assert!(r.contains(&Reaction::Ignited));
        assert!(room.burning);

        let mut depleted = false;
        for _ in 0..10 {
            let evs = room.tick(1.0, true);
            if evs
                .iter()
                .any(|e| matches!(e, Reaction::OxygenDepleted { .. }))
            {
                depleted = true;
            }
        }
        assert!(depleted, "sealed fire consumes O2");
        assert!(!room.burning, "fire suffocates once O2 runs out");
    }

    #[test]
    fn wet_conductive_target_arcs_and_blinds_signals() {
        let mut target = MatterProps {
            conductivity: 0.6,
            wetness: 0.5,
            signal_emission: 0.9,
            ..Default::default()
        };
        let evs = target.apply(Stimulus::Electricity(40.0), false);
        assert!(
            evs.iter()
                .any(|e| matches!(e, Reaction::ArcSurge { intensity } if *intensity > 30.0))
        );
        assert!(evs.contains(&Reaction::SignalBlinded));
    }

    #[test]
    fn room_airflow_vents_smoke_through_open_window_and_admits_rain() {
        let sealed = step_room_airflow(22.0, 0.9, 0.2, 0.0, 18.0, 0.0, 1.0, 0, true, 1.0);
        assert!(sealed.room_smoke > 0.35);
        assert!(sealed.room_oxygen < 0.8);

        let vented = step_room_airflow(
            sealed.room_temp_c,
            sealed.room_oxygen,
            sealed.room_smoke,
            0.0,
            18.0,
            0.0,
            0.0,
            2,
            true,
            1.5,
        );
        assert!(vented.room_smoke < sealed.room_smoke);
        assert!(vented.room_oxygen > sealed.room_oxygen);

        let mut wet = 0.0;
        let mut shorted = false;
        for _ in 0..8 {
            let r = step_room_airflow(20.0, 1.0, 0.0, wet, 15.0, 0.9, 0.0, 2, true, 1.0);
            wet = r.room_wetness;
            if r.breaker_shorted {
                shorted = true;
            }
        }
        assert!(wet > 0.45);
        assert!(
            shorted,
            "rain through open window should trigger real MatterProps arc-short"
        );
    }

    #[test]
    fn acoustic_medium_occludes_closed_walls_and_opens_through_shattered_windows() {
        let (r_wall, g_wall) = attenuate_sound(30.0, &[AcousticBarrier::SolidWall]);
        let (r_glass, g_glass) = attenuate_sound(30.0, &[AcousticBarrier::ClosedGlassWindow]);
        let (r_broken, g_broken) = attenuate_sound(30.0, &[AcousticBarrier::OpenOrBrokenWindow]);
        assert!(r_broken > r_glass && r_glass > r_wall);
        assert!(g_broken > g_glass && g_glass > g_wall);
    }
}

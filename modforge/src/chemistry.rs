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
        let dt = (a.temperature_c - b.temperature_c) * k * (0.2 + (a.conductivity + b.conductivity) * 0.4);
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
        Self { conductivity: 0.35, flammability: 0.35, ..Self::default() }
    }
    pub fn electronics() -> Self {
        Self { conductivity: 0.9, flammability: 0.25, signal_emission: 0.9, ..Self::default() }
    }
    pub fn crystal() -> Self {
        Self { conductivity: 0.85, flammability: 0.0, signal_emission: 0.5, ..Self::default() }
    }
    pub fn fuel() -> Self {
        Self { conductivity: 0.05, flammability: 0.95, ..Self::default() }
    }
    pub fn water() -> Self {
        Self { conductivity: 0.75, flammability: 0.0, wetness: 1.0, ..Self::default() }
    }
    pub fn metal() -> Self {
        Self { conductivity: 1.0, flammability: 0.0, ..Self::default() }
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
                if !self.burning && self.temperature_c >= 220.0 && self.flammability >= 0.2 && self.oxygen > 0.15 {
                    self.burning = true;
                    out.push(Reaction::Ignited);
                }
                if self.temperature_c > 80.0 {
                    out.push(Reaction::ThermalDamage { dmg: (self.temperature_c - 80.0) * 0.08 });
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
                    if !self.burning && self.temperature_c >= 220.0 && self.flammability >= 0.3 && self.oxygen > 0.15 {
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
                    out.push(Reaction::ToxicDamage { dmg: self.toxicity * 12.0 });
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
            out.push(Reaction::OxygenDepleted { oxygen: self.oxygen });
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
                    out.push(Reaction::OxygenDepleted { oxygen: self.oxygen });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_in_sealed_room_burns_oxygen_and_self_extinguishes() {
        let mut room = MatterProps { flammability: 0.8, ..Default::default() };
        let r = room.apply(Stimulus::Heat(250.0), true);
        assert!(r.contains(&Reaction::Ignited));
        assert!(room.burning);

        let mut depleted = false;
        for _ in 0..10 {
            let evs = room.tick(1.0, true);
            if evs.iter().any(|e| matches!(e, Reaction::OxygenDepleted { .. })) {
                depleted = true;
            }
        }
        assert!(depleted, "sealed fire consumes O2");
        assert!(!room.burning, "fire suffocates once O2 runs out");
    }

    #[test]
    fn wet_conductive_target_arcs_and_blinds_signals() {
        let mut target = MatterProps { conductivity: 0.6, wetness: 0.5, signal_emission: 0.9, ..Default::default() };
        let evs = target.apply(Stimulus::Electricity(40.0), false);
        assert!(evs.iter().any(|e| matches!(e, Reaction::ArcSurge { intensity } if *intensity > 30.0)));
        assert!(evs.contains(&Reaction::SignalBlinded));
    }
}

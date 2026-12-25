//! The Other: truly generative Chaos (topside-goal North Star; todo The Other 1).
//!
//! Zero fixed monster archetypes: every Chaos phenomenon is synthesized
//! compositionally from 5 independent orthogonal simulation axes
//! (`substrate x origin x drive x vector x weakness` -> 18,432+ unique
//! phenomena), each wired to real world rules (power grids, dark-mode,
//! airlocks, burrows, cameras, mutations, loot) so neither humans nor alien
//! elites ever know what is waking up until they face or research it.

use serde::{Deserialize, Serialize};

use crate::chemistry::MatterProps;
use crate::faction::FactionWorld;
use crate::roll::salted_index;
use crate::rules::RuleGraph;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Substrate {
    Flesh,
    CorruptedCode,
    Crystal,
    StaticField,
    SporeHive,
    MemoryEcho,
    ThermalAsh,
    ReclaimedSalvage,
}

impl Substrate {
    pub const ALL: [Substrate; 8] = [
        Substrate::Flesh,
        Substrate::CorruptedCode,
        Substrate::Crystal,
        Substrate::StaticField,
        Substrate::SporeHive,
        Substrate::MemoryEcho,
        Substrate::ThermalAsh,
        Substrate::ReclaimedSalvage,
    ];
    pub fn word(self) -> &'static str {
        match self {
            Substrate::Flesh => "Biomorphic",
            Substrate::CorruptedCode => "Rogue-Code",
            Substrate::Crystal => "Crystalline",
            Substrate::StaticField => "Static",
            Substrate::SporeHive => "Spore-Born",
            Substrate::MemoryEcho => "Echo",
            Substrate::ThermalAsh => "Cinder",
            Substrate::ReclaimedSalvage => "Salvage",
        }
    }

    /// Physical material properties of this Chaos substrate (Emergence 1).
    pub fn matter(self) -> MatterProps {
        match self {
            Substrate::Flesh | Substrate::SporeHive => MatterProps::flesh(),
            Substrate::CorruptedCode | Substrate::StaticField => MatterProps::electronics(),
            Substrate::Crystal => MatterProps::crystal(),
            Substrate::ThermalAsh => MatterProps::fuel(),
            Substrate::MemoryEcho => MatterProps::water(),
            Substrate::ReclaimedSalvage => MatterProps::metal(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChaosOrigin {
    DeepStrata,
    StormTear,
    CancelledSeasonVault,
    AlienPowerConduit,
    FallenFactionGraves,
    PerimeterWallSeam,
}

impl ChaosOrigin {
    pub const ALL: [ChaosOrigin; 6] = [
        ChaosOrigin::DeepStrata,
        ChaosOrigin::StormTear,
        ChaosOrigin::CancelledSeasonVault,
        ChaosOrigin::AlienPowerConduit,
        ChaosOrigin::FallenFactionGraves,
        ChaosOrigin::PerimeterWallSeam,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChaosDrive {
    ConsumeBroadcastEnergy,
    ReclaimSubstrata,
    ReverseEntropy,
    AssimilateMachinery,
    SilenceAllSignals,
    BreedInDarkness,
    HoardRareMetals,
    MirrorPlayerHabits,
}

impl ChaosDrive {
    pub const ALL: [ChaosDrive; 8] = [
        ChaosDrive::ConsumeBroadcastEnergy,
        ChaosDrive::ReclaimSubstrata,
        ChaosDrive::ReverseEntropy,
        ChaosDrive::AssimilateMachinery,
        ChaosDrive::SilenceAllSignals,
        ChaosDrive::BreedInDarkness,
        ChaosDrive::HoardRareMetals,
        ChaosDrive::MirrorPlayerHabits,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChaosVector {
    BurrowTunnels,
    HijackPowerGrids,
    InfectCreatures,
    SpawnSwarms,
    JamCamerasAndDoors,
    MutateTerrainAndLoot,
    StalkLoneActors,
    DrainLifeSupport,
}

impl ChaosVector {
    pub const ALL: [ChaosVector; 8] = [
        ChaosVector::BurrowTunnels,
        ChaosVector::HijackPowerGrids,
        ChaosVector::InfectCreatures,
        ChaosVector::SpawnSwarms,
        ChaosVector::JamCamerasAndDoors,
        ChaosVector::MutateTerrainAndLoot,
        ChaosVector::StalkLoneActors,
        ChaosVector::DrainLifeSupport,
    ];
    pub fn noun(self) -> &'static str {
        match self {
            ChaosVector::BurrowTunnels => "Burrower",
            ChaosVector::HijackPowerGrids => "Grid-Leech",
            ChaosVector::InfectCreatures => "Parasite",
            ChaosVector::SpawnSwarms => "Swarm",
            ChaosVector::JamCamerasAndDoors => "Jammer",
            ChaosVector::MutateTerrainAndLoot => "Mutagen",
            ChaosVector::StalkLoneActors => "Stalker",
            ChaosVector::DrainLifeSupport => "Siphon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChaosWeakness {
    DarkModeStealth,
    FireAndHeat,
    EmpDisruption,
    SealedAirlocks,
    BrightLighting,
    RareResourceOffering,
}

impl ChaosWeakness {
    pub const ALL: [ChaosWeakness; 6] = [
        ChaosWeakness::DarkModeStealth,
        ChaosWeakness::FireAndHeat,
        ChaosWeakness::EmpDisruption,
        ChaosWeakness::SealedAirlocks,
        ChaosWeakness::BrightLighting,
        ChaosWeakness::RareResourceOffering,
    ];
}

/// One compositionally synthesized Chaos phenomenon (never hardcoded).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChaosPhenomenon {
    pub id: u64,
    pub name: String,
    pub substrate: Substrate,
    pub origin: ChaosOrigin,
    pub drive: ChaosDrive,
    pub vector: ChaosVector,
    pub weakness: ChaosWeakness,
    /// Physical chemistry properties derived from `substrate` (Emergence 1).
    #[serde(default)]
    pub matter: MatterProps,
    /// Composable `Trigger -> Scope -> Effect` rule graph (Emergence 2).
    #[serde(default)]
    pub rules: RuleGraph,
}

impl ChaosPhenomenon {
    /// Synthesize a unique phenomenon from `seed` and `index`.
    pub fn synthesize(seed: u64, index: u64) -> Self {
        let s = seed ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let substrate = Substrate::ALL[salted_index(s, 1, Substrate::ALL.len() as u64) as usize];
        let origin = ChaosOrigin::ALL[salted_index(s, 2, ChaosOrigin::ALL.len() as u64) as usize];
        let drive = ChaosDrive::ALL[salted_index(s, 3, ChaosDrive::ALL.len() as u64) as usize];
        let vector = ChaosVector::ALL[salted_index(s, 4, ChaosVector::ALL.len() as u64) as usize];
        let weakness =
            ChaosWeakness::ALL[salted_index(s, 5, ChaosWeakness::ALL.len() as u64) as usize];
        let id = salted_index(s, 99, 1_000_000) + 1;
        Self {
            id,
            name: format!("{} {}", substrate.word(), vector.noun()),
            substrate,
            origin,
            drive,
            vector,
            weakness,
            matter: substrate.matter(),
            rules: RuleGraph::generate(s ^ 0xCAFE, 2),
        }
    }

    /// True if a bunker's current state counters this phenomenon's weakness.
    pub fn countered_by(&self, dark_mode: bool, airlock_sealed: bool, emp_shielded: bool) -> bool {
        match self.weakness {
            ChaosWeakness::DarkModeStealth => dark_mode,
            ChaosWeakness::SealedAirlocks => airlock_sealed,
            ChaosWeakness::EmpDisruption => emp_shielded,
            _ => false,
        }
    }

    /// Adapt to repeated counterplay: shifts weakness and mutates a new `RuleGraph` rule.
    pub fn adapt_to_weakness(&mut self, seed: u64) {
        let next = ChaosWeakness::ALL
            [salted_index(seed ^ self.id, 77, ChaosWeakness::ALL.len() as u64) as usize];
        self.weakness = next;
        self.rules.mutate(seed ^ self.id);
    }
}

/// Concrete event emitted by generative Chaos affecting humans and aliens alike.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ChaosEvent {
    Awakened {
        phenomenon: ChaosPhenomenon,
    },
    Incursion {
        phenomenon_name: String,
        target_faction: String,
        target_is_alien: bool,
        strength: f32,
        target_damaged: bool,
    },
}

/// Generative third-side Chaos simulation state (unbounded combinatorial phenomena).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChaosWorld {
    pub pressure: f32,
    pub phenomena: Vec<ChaosPhenomenon>,
    pub total_incursions: u32,
}

impl ChaosWorld {
    /// Feed world activity into Chaos pressure, synthesizing brand-new compositional
    /// phenomena and launching symmetric incursions against humans and aliens alike.
    pub fn step_day(
        &mut self,
        seed: u64,
        max_bunker_depth: u32,
        storm_shifts: u32,
        factions: &mut FactionWorld,
    ) -> Vec<ChaosEvent> {
        let mut events = Vec::new();
        let depth_push = if max_bunker_depth >= 3 {
            (max_bunker_depth - 2) as f32 * 0.08
        } else {
            0.01
        };
        let storm_push = (storm_shifts as f32) * 0.02;
        self.pressure = (self.pressure + depth_push + storm_push + 0.03).min(3.0);

        let desired = ((self.pressure / 0.35).floor() as usize).min(12);
        while self.phenomena.len() < desired {
            let idx = self.phenomena.len() as u64 + 1;
            let phenomenon = ChaosPhenomenon::synthesize(seed, idx);
            self.phenomena.push(phenomenon.clone());
            events.push(ChaosEvent::Awakened { phenomenon });
        }

        if !self.phenomena.is_empty() && salted_index(seed, factions.day as u64 ^ 0xBAD, 2) == 0 {
            let living: Vec<(String, bool)> = factions
                .factions
                .values()
                .filter(|f| f.alive)
                .map(|f| (f.name.clone(), f.is_alien))
                .collect();
            if !living.is_empty() {
                let pick =
                    salted_index(seed, factions.day as u64 ^ 0x7A46, living.len() as u64) as usize;
                let (target_name, target_is_alien) = living[pick].clone();
                let p_idx = salted_index(
                    seed,
                    factions.day as u64 ^ 0x111,
                    self.phenomena.len() as u64,
                ) as usize;
                let phenomenon_name = self.phenomena[p_idx].name.clone();
                let strength = 25.0 + self.pressure * 90.0;
                let mut damaged = false;
                if let Some(f) = factions.factions.get_mut(&target_name)
                    && strength > f.strength * 0.4
                {
                    f.strength = (f.strength - strength * 0.25).max(5.0);
                    damaged = true;
                }
                self.total_incursions += 1;
                events.push(ChaosEvent::Incursion {
                    phenomenon_name,
                    target_faction: target_name,
                    target_is_alien,
                    strength,
                    target_damaged: damaged,
                });
            }
        }

        events
    }

    /// Deliberately lure a synthesized Chaos phenomenon toward `target_faction`
    /// (e.g. a rival bunker or alien studio facility) using a broadcast/power bait.
    pub fn lure_toward(
        &mut self,
        phenomenon_id: u64,
        target_faction: &str,
        factions: &mut FactionWorld,
    ) -> Option<ChaosEvent> {
        let phen = self
            .phenomena
            .iter()
            .find(|p| p.id == phenomenon_id)?
            .clone();
        let f = factions.factions.get_mut(target_faction)?;
        if !f.alive {
            return None;
        }
        let strength = 35.0 + self.pressure * 80.0;
        f.strength = (f.strength - strength * 0.3).max(5.0);
        let is_alien = f.is_alien;
        self.total_incursions += 1;
        Some(ChaosEvent::Incursion {
            phenomenon_name: phen.name,
            target_faction: target_faction.to_string(),
            target_is_alien: is_alien,
            strength,
            target_damaged: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::faction::FactionState;

    #[test]
    fn chaos_synthesizes_diverse_combinatorial_phenomena_and_strikes_both_sides() {
        let p1 = ChaosPhenomenon::synthesize(101, 1);
        let p2 = ChaosPhenomenon::synthesize(101, 2);
        let p3 = ChaosPhenomenon::synthesize(999, 1);
        assert_ne!(p1.id, p2.id);
        assert_ne!(p1.id, p3.id);
        assert_eq!(
            p1.rules.rules.len(),
            2,
            "phenomena carry generated RuleGraph rules"
        );
        assert!(
            p1.matter.oxygen > 0.0,
            "phenomena carry substrate MatterProps"
        );

        let mut chaos = ChaosWorld::default();
        let mut fw = FactionWorld::default();
        fw.add_faction(FactionState::new("player", true, false));
        fw.add_faction(FactionState::new("bunker_east", false, false));
        fw.add_faction(FactionState::new("alien_network", false, true));

        let mut hit_human = false;
        let mut hit_alien = false;
        for day in 1..=25u32 {
            fw.day = day;
            for ev in chaos.step_day(4242, 4, 2, &mut fw) {
                if let ChaosEvent::Incursion {
                    target_is_alien, ..
                } = ev
                {
                    if target_is_alien {
                        hit_alien = true;
                    } else {
                        hit_human = true;
                    }
                }
            }
        }
        assert!(
            chaos.phenomena.len() >= 3,
            "synthesizes multiple distinct phenomena"
        );
        assert!(
            hit_human && hit_alien,
            "Chaos strikes both humans and aliens symmetrically"
        );
    }
}

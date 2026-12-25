//! Subterranean Sewers, Utility Tunnels & Hidden Passages (`sewer_network.rs`).
//!
//! Pure engine-agnostic underground graph connecting town manholes, bank
//! vaults, bunker annexes, and perimeter wall drains so actors can bypass
//! surface storms, police roadblocks, and CCTV cameras.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

/// One subterranean junction or access hatch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TunnelNode {
    pub id: String,
    pub district: String,
    pub flooded: bool,
    pub sealed: bool,
    pub neighbors: BTreeSet<String>,
}

/// Complete subterranean tunnel network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TunnelNetwork {
    pub nodes: BTreeMap<String, TunnelNode>,
}

impl TunnelNetwork {
    pub fn add_node(&mut self, id: impl Into<String>, district: impl Into<String>) {
        let id_s = id.into();
        self.nodes
            .entry(id_s.clone())
            .or_insert_with(|| TunnelNode {
                id: id_s,
                district: district.into(),
                flooded: false,
                sealed: false,
                neighbors: BTreeSet::new(),
            });
    }

    pub fn connect(&mut self, a: &str, b: &str) -> bool {
        if !self.nodes.contains_key(a) || !self.nodes.contains_key(b) {
            return false;
        }
        if let Some(na) = self.nodes.get_mut(a) {
            na.neighbors.insert(b.to_string());
        }
        if let Some(nb) = self.nodes.get_mut(b) {
            nb.neighbors.insert(a.to_string());
        }
        true
    }

    pub fn set_sealed(&mut self, id: &str, sealed: bool) {
        if let Some(n) = self.nodes.get_mut(id) {
            n.sealed = sealed;
        }
    }

    pub fn set_flooded(&mut self, id: &str, flooded: bool) {
        if let Some(n) = self.nodes.get_mut(id) {
            n.flooded = flooded;
        }
    }

    /// Check if an actor can travel underground from `start` to `goal` without
    /// crossing sealed nodes (or flooded nodes unless `can_swim` is true).
    pub fn can_reach(&self, start: &str, goal: &str, can_swim: bool) -> bool {
        if !self.nodes.contains_key(start) || !self.nodes.contains_key(goal) {
            return false;
        }
        let mut visited = BTreeSet::new();
        let mut q = VecDeque::new();
        q.push_back(start.to_string());
        visited.insert(start.to_string());

        while let Some(cur) = q.pop_front() {
            if cur == goal {
                return true;
            }
            let Some(node) = self.nodes.get(&cur) else {
                continue;
            };
            if node.sealed || (node.flooded && !can_swim) {
                continue;
            }
            for nxt in &node.neighbors {
                if !visited.contains(nxt) {
                    visited.insert(nxt.clone());
                    q.push_back(nxt.clone());
                }
            }
        }
        false
    }
}

/// Archetype of a procedurally generated endless underground chamber.
/// Deeper strata escalate from town sewers -> bunker ruins -> alien/chaos/void rifts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChamberKind {
    SewerJunction,
    UtilityConduit,
    SmugglerCache,
    FloodedDrain,
    BunkerRuin,
    CrystalVein,
    MutantDen,
    AlienVault,
    ChaosRift,
    SubterraneanLab,
    FloodedSubway,
    AncientReactor,
    VoidSanctum,
}

/// Active environmental hazard inside an underground chamber.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChamberHazard {
    #[default]
    None,
    ToxicGas,
    Radiation,
    LowOxygen,
    VoidStatic,
    TurretGrid,
}

impl ChamberKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::SewerJunction => "Concrete Sewer Junction",
            Self::UtilityConduit => "Municipal Utility Conduit",
            Self::SmugglerCache => "Hidden Smuggler Cache",
            Self::FloodedDrain => "Flooded Storm Drain",
            Self::BunkerRuin => "Collapsed Bunker Ruin",
            Self::CrystalVein => "Deep Fulgurite Crystal Vein",
            Self::MutantDen => "Subterranean Mutant Den",
            Self::AlienVault => "Ancient Alien Vault",
            Self::ChaosRift => "Unstable Chaos Rift",
            Self::SubterraneanLab => "Abandoned Subterranean Lab",
            Self::FloodedSubway => "Flooded Subway Tunnel",
            Self::AncientReactor => "Ancient Geothermal Reactor",
            Self::VoidSanctum => "Deep Void Sanctum",
        }
    }

    pub fn accent_rgb(self) -> [f32; 3] {
        match self {
            Self::SewerJunction | Self::UtilityConduit => [0.85, 0.68, 0.35],
            Self::SmugglerCache => [0.95, 0.78, 0.20],
            Self::FloodedDrain | Self::FloodedSubway => [0.25, 0.65, 0.85],
            Self::BunkerRuin => [0.65, 0.62, 0.55],
            Self::CrystalVein => [0.30, 0.90, 0.95],
            Self::MutantDen => [0.65, 0.90, 0.25],
            Self::SubterraneanLab => [0.40, 0.82, 0.96],
            Self::AncientReactor => [0.98, 0.52, 0.14],
            Self::AlienVault => [0.62, 0.28, 0.98],
            Self::ChaosRift => [0.98, 0.18, 0.45],
            Self::VoidSanctum => [0.35, 0.08, 0.72],
        }
    }

    pub fn map_glyph(self) -> char {
        match self {
            Self::SewerJunction | Self::UtilityConduit => '+',
            Self::SmugglerCache => '$',
            Self::FloodedDrain | Self::FloodedSubway => '~',
            Self::BunkerRuin => '#',
            Self::CrystalVein => '*',
            Self::MutantDen => 'M',
            Self::SubterraneanLab => 'L',
            Self::AncientReactor => 'R',
            Self::AlienVault => 'A',
            Self::ChaosRift => '!',
            Self::VoidSanctum => 'V',
        }
    }
}

/// One discovered persistent underground chamber at `(gx, gz, depth)`.
/// Stays in the world permanently once explored. Unless a Chaos/Storm shift
/// mutates it, recording `mutated_from` so the player sees how the world changed!
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndergroundChamber {
    pub gx: i32,
    pub gz: i32,
    pub depth: u32,
    pub kind: ChamberKind,
    pub discovered_tick: u64,
    pub has_shaft_down: bool,
    pub loot_remaining: u32,
    pub alien_threat: bool,
    #[serde(default)]
    pub hazard: ChamberHazard,
    /// If Chaos/Storm mutated this already-discovered chamber, records what it used to be.
    pub mutated_from: Option<ChamberKind>,
}

/// Factorio-style endless fog-of-war underground generator & persistent world map.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndergroundFrontier {
    pub chambers: BTreeMap<(i32, i32, u32), UndergroundChamber>,
    pub deepest_reached: u32,
}

impl UndergroundFrontier {
    fn roll_hash(seed: u64, gx: i32, gz: i32, depth: u32) -> u64 {
        let mut h = seed
            ^ (gx as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (gz as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (depth as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
        h
    }

    /// Discover (or retrieve existing persistent) underground chamber at `(gx, gz, depth)`.
    /// Returns `(chamber_ref, was_newly_discovered)`.
    pub fn explore(
        &mut self,
        seed: u64,
        gx: i32,
        gz: i32,
        depth: u32,
        tick: u64,
    ) -> (&UndergroundChamber, bool) {
        let d = depth.max(1);
        let key = (gx, gz, d);
        if self.chambers.contains_key(&key) {
            return (&self.chambers[&key], false);
        }
        let h = Self::roll_hash(seed, gx, gz, d);
        let kind = match d {
            1 => match h % 7 {
                0 | 1 => ChamberKind::SewerJunction,
                2 | 3 => ChamberKind::UtilityConduit,
                4 => ChamberKind::SmugglerCache,
                5 => ChamberKind::FloodedDrain,
                _ => ChamberKind::FloodedSubway,
            },
            2 => match h % 7 {
                0 => ChamberKind::BunkerRuin,
                1 => ChamberKind::CrystalVein,
                2 => ChamberKind::MutantDen,
                3 => ChamberKind::SmugglerCache,
                4 => ChamberKind::SubterraneanLab,
                5 => ChamberKind::AncientReactor,
                _ => ChamberKind::AlienVault,
            },
            _ => match h % 7 {
                0 | 1 => ChamberKind::AlienVault,
                2 => ChamberKind::ChaosRift,
                3 => ChamberKind::VoidSanctum,
                4 => ChamberKind::AncientReactor,
                5 => ChamberKind::SubterraneanLab,
                _ => ChamberKind::CrystalVein,
            },
        };
        let hazard = match kind {
            ChamberKind::FloodedDrain | ChamberKind::FloodedSubway => ChamberHazard::LowOxygen,
            ChamberKind::AncientReactor => ChamberHazard::Radiation,
            ChamberKind::MutantDen => ChamberHazard::ToxicGas,
            ChamberKind::ChaosRift | ChamberKind::VoidSanctum => ChamberHazard::VoidStatic,
            ChamberKind::AlienVault | ChamberKind::SubterraneanLab
                if (h >> 5).is_multiple_of(2) =>
            {
                ChamberHazard::TurretGrid
            }
            _ => ChamberHazard::None,
        };
        let has_shaft_down = (h >> 8).is_multiple_of(3) || (gx == 0 && gz == 0);
        let loot_remaining = match kind {
            ChamberKind::VoidSanctum | ChamberKind::AlienVault => 4,
            ChamberKind::SmugglerCache
            | ChamberKind::CrystalVein
            | ChamberKind::SubterraneanLab
            | ChamberKind::AncientReactor => 3,
            ChamberKind::BunkerRuin | ChamberKind::ChaosRift => 2,
            _ => 1,
        };
        let alien_threat = matches!(
            kind,
            ChamberKind::AlienVault
                | ChamberKind::ChaosRift
                | ChamberKind::MutantDen
                | ChamberKind::VoidSanctum
        );
        self.deepest_reached = self.deepest_reached.max(d);
        self.chambers.insert(
            key,
            UndergroundChamber {
                gx,
                gz,
                depth: d,
                kind,
                discovered_tick: tick,
                has_shaft_down,
                loot_remaining,
                alien_threat,
                hazard,
                mutated_from: None,
            },
        );
        (&self.chambers[&key], true)
    }

    /// Clear an active environmental hazard in a chamber (e.g. disabling turret grid / venting gas).
    pub fn clear_hazard(&mut self, gx: i32, gz: i32, depth: u32) -> bool {
        if let Some(ch) = self.chambers.get_mut(&(gx, gz, depth))
            && ch.hazard != ChamberHazard::None
        {
            ch.hazard = ChamberHazard::None;
            return true;
        }
        false
    }

    /// Count how many discovered chambers have been mutated by Chaos/Storms.
    pub fn mutated_count(&self) -> usize {
        self.chambers
            .values()
            .filter(|c| c.mutated_from.is_some())
            .count()
    }

    /// Render a compact Factorio-style fog-of-war ASCII map around `(cx, cz)` at `depth`.
    pub fn ascii_minimap(&self, cx: i32, cz: i32, depth: u32, radius: i32) -> String {
        let mut out = String::new();
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let gx = cx + dx;
                let gz = cz + dz;
                if dx == 0 && dz == 0 {
                    out.push('@');
                } else if let Some(ch) = self.chambers.get(&(gx, gz, depth)) {
                    out.push(ch.kind.map_glyph());
                } else {
                    out.push('.');
                }
            }
            if dz < radius {
                out.push('/');
            }
        }
        out
    }

    /// Chaos / Storm mutation pass: most discovered chambers remain unchanged,
    /// while a subset of unstable/deep chambers transform into AlienVault / ChaosRift / FloodedDrain
    /// so the player visibly sees how Chaos reshaped places they already explored!
    pub fn mutate_on_chaos(
        &mut self,
        seed: u64,
        storm_tier: u32,
    ) -> Vec<(i32, i32, u32, ChamberKind, ChamberKind)> {
        let mut changed = Vec::new();
        for (&(gx, gz, depth), ch) in &mut self.chambers {
            let h = Self::roll_hash(
                seed ^ (storm_tier as u64).wrapping_mul(0x517C_C1B7),
                gx,
                gz,
                depth,
            );
            // ~20% chance on depth 1, higher on deeper strata
            let threshold = (20 + depth * 12 + storm_tier * 8).min(65) as u64;
            if (h % 100) < threshold {
                let old = ch.kind;
                let next = match (h >> 12) % 3 {
                    0 => ChamberKind::ChaosRift,
                    1 => ChamberKind::AlienVault,
                    _ => ChamberKind::FloodedDrain,
                };
                if next != old {
                    ch.mutated_from = Some(old);
                    ch.kind = next;
                    ch.alien_threat =
                        matches!(next, ChamberKind::AlienVault | ChamberKind::ChaosRift);
                    ch.loot_remaining = ch.loot_remaining.saturating_add(2);
                    changed.push((gx, gz, depth, old, next));
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod frontier_tests {
    use super::*;

    #[test]
    fn endless_underground_persists_discoveries_and_mutates_on_chaos() {
        let mut f = UndergroundFrontier::default();
        let (c1, is_new) = f.explore(42, 0, 0, 1, 100);
        assert!(is_new);
        let k1 = c1.kind;
        let (c1_again, is_new2) = f.explore(42, 0, 0, 1, 200);
        assert!(!is_new2);
        assert_eq!(c1_again.kind, k1);

        // Explore deeper strata (depth 3 -> alien/chaos)
        let (deep, _) = f.explore(42, 1, -2, 3, 300);
        assert_eq!(deep.depth, 3);
        assert_eq!(f.deepest_reached, 3);

        // Chaos shift mutates at least one chamber across a small frontier
        for x in -2..=2 {
            f.explore(42, x, 0, 2, 400);
        }
        let mutated = f.mutate_on_chaos(999, 2);
        assert!(!mutated.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subterranean_tunnels_connect_bunker_to_bank_unless_sealed_or_flooded() {
        let mut net = TunnelNetwork::default();
        net.add_node("player_bunker", "suburb");
        net.add_node("storm_drain", "town");
        net.add_node("bank_vault", "town");
        assert!(net.connect("player_bunker", "storm_drain"));
        assert!(net.connect("storm_drain", "bank_vault"));

        assert!(net.can_reach("player_bunker", "bank_vault", false));
        net.set_flooded("storm_drain", true);
        assert!(!net.can_reach("player_bunker", "bank_vault", false));
        assert!(net.can_reach("player_bunker", "bank_vault", true));

        net.set_sealed("storm_drain", true);
        assert!(!net.can_reach("player_bunker", "bank_vault", true));
    }
}

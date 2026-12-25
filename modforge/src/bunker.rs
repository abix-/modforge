//! Subterranean bunker expansion (topside-goal North Star; todo Bunker 1a..1c):
//!
//! 1. **Horizontal wings (`Bunker 1a`)**: cheaper to excavate, fast access to
//!    surface exits and trade bays, wide industrial floorplans, but higher
//!    exposure to surface storms, raids, and alien scans.
//! 2. **Vertical floors (`Bunker 1b`)**: costlier to dig, power, and ventilate,
//!    connected by vertical stair/lift shafts, unlocking deeper strata and
//!    stronger protection.
//! 3. **Depth shielding & topside wipe boundary (`Bunker 1c`)**: wiping episodes
//!    clear or reshape topside (`y >= 0`), while subterranean bunker floors
//!    persist across episodes with storm and alien-scan shielding scaling by depth.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Vertical height of one subterranean bunker floor, metres.
pub const FLOOR_DEPTH_M: f32 = 3.0;
/// Horizontal footprint of one bunker wing cell, metres.
pub const WING_SIZE_M: f32 = 8.0;

/// Purpose of a subterranean bunker room/wing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WingKind {
    Entry,
    Living,
    Storage,
    Workshop,
    Factory,
    TradeBay,
    Command,
    Vault,
}

/// Geological stratum unlocked as a bunker digs deeper vertically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stratum {
    Topsoil,
    Subsoil,
    Bedrock,
    DeepMineral,
    Geothermal,
    AlienSubstratum,
}

impl Stratum {
    pub fn at_depth(depth: u32) -> Self {
        match depth {
            0 => Stratum::Topsoil,
            1 => Stratum::Subsoil,
            2 => Stratum::Bedrock,
            3 => Stratum::DeepMineral,
            4 => Stratum::Geothermal,
            _ => Stratum::AlienSubstratum,
        }
    }

    pub fn bonus_resource(self) -> Option<&'static str> {
        match self {
            Stratum::Topsoil | Stratum::Subsoil => None,
            Stratum::Bedrock => Some("stone"),
            Stratum::DeepMineral => Some("sulfur ore"),
            Stratum::Geothermal => Some("high quality metal"),
            Stratum::AlienSubstratum => Some("broadcast crystal"),
        }
    }
}

/// Grid coordinate of one bunker room: `(x, z, depth)` where `depth >= 1` is underground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RoomCoord {
    pub x: i32,
    pub z: i32,
    /// 1 = first subterranean floor (-3 m), 2 = -6 m, 3 = -9 m, etc.
    pub depth: u32,
}

impl RoomCoord {
    pub fn world_centre(self, origin: [f32; 2]) -> [f32; 3] {
        [
            origin[0] + self.x as f32 * WING_SIZE_M,
            -(self.depth as f32) * FLOOR_DEPTH_M,
            origin[1] + self.z as f32 * WING_SIZE_M,
        ]
    }
}

/// Fortification or subsystem installed in a bunker room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fortification {
    BlastDoor,
    Turret,
    EmpShield,
    Airlock,
    SensorGrid,
    GeothermalTap,
    LightningRod,
    CapacitorBank,
}

impl Fortification {
    pub fn defense_bonus(self) -> f32 {
        match self {
            Fortification::BlastDoor => 18.0,
            Fortification::Turret => 28.0,
            Fortification::Airlock => 8.0,
            Fortification::SensorGrid => 10.0,
            Fortification::EmpShield => 4.0,
            Fortification::GeothermalTap
            | Fortification::LightningRod
            | Fortification::CapacitorBank => 0.0,
        }
    }

    pub fn power_delta_kw(self) -> f32 {
        match self {
            Fortification::GeothermalTap => -15.0, // generates 15 kW on deep floors
            Fortification::Turret => 4.0,
            Fortification::EmpShield => 6.0,
            Fortification::SensorGrid => 2.5,
            Fortification::BlastDoor | Fortification::Airlock => 0.5,
            Fortification::LightningRod | Fortification::CapacitorBank => 0.0,
        }
    }
}

/// One excavated room inside a bunker complex.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BunkerRoom {
    pub coord: RoomCoord,
    pub kind: WingKind,
    pub has_shaft_up: bool,
    pub has_shaft_down: bool,
    #[serde(default)]
    pub fortifications: Vec<Fortification>,
}

/// Life-support health snapshot for a subterranean bunker complex.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LifeSupportStatus {
    pub power_net_kw: f32,
    pub ventilation_load: f32,
    pub oxygen_pct: f32,
    pub emp_shielded: bool,
    pub airlock_sealed: bool,
    pub early_warning: bool,
}

/// Costs and tradeoffs for excavating a new room.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DigCost {
    pub material_units: u32,
    pub power_draw_kw: f32,
    pub ventilation_draw: f32,
    pub stratum: Stratum,
}

/// A secret subterranean tunnel dug from a bunker room toward a target
/// (another bunker, a resource node, or straight under the perimeter wall).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tunnel {
    pub from: RoomCoord,
    pub to: [f32; 2],
    pub label: String,
    pub length_m: f32,
}

/// A growing multi-level subterranean bunker complex.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BunkerComplex {
    pub owner: String,
    pub origin: [f32; 2],
    pub rooms: BTreeMap<RoomCoord, BunkerRoom>,
    #[serde(default)]
    pub tunnels: Vec<Tunnel>,
    /// True = bunker dark-mode (cuts power/radio signature to evade scans and power-attracted storms).
    #[serde(default)]
    pub dark_mode: bool,
    /// Energy harvested from electrical/EMP storms stored in CapacitorBanks (kWh).
    #[serde(default)]
    pub stored_energy_kwh: f32,
    /// Per-room live chemistry (`MatterProps`) for subterranean fire/oxygen/smoke conduction (Block D).
    #[serde(default)]
    pub room_matter: BTreeMap<RoomCoord, crate::chemistry::MatterProps>,
    /// Secret smuggling tunnel destinations bypassing surface storms & embargoes (Block D).
    #[serde(default)]
    pub smuggling_links: Vec<String>,
}

impl Default for BunkerComplex {
    fn default() -> Self {
        Self::new("player", [0.0, 0.0])
    }
}

impl BunkerComplex {
    /// Start a bunker with its entry room on subterranean floor 1 (`depth = 1`).
    pub fn new(owner: impl Into<String>, origin: [f32; 2]) -> Self {
        let entry = RoomCoord {
            x: 0,
            z: 0,
            depth: 1,
        };
        let mut rooms = BTreeMap::new();
        rooms.insert(
            entry,
            BunkerRoom {
                coord: entry,
                kind: WingKind::Entry,
                has_shaft_up: true,
                has_shaft_down: false,
                fortifications: Vec::new(),
            },
        );
        Self {
            owner: owner.into(),
            origin,
            rooms,
            tunnels: Vec::new(),
            dark_mode: false,
            stored_energy_kwh: 0.0,
            room_matter: BTreeMap::new(),
            smuggling_links: Vec::new(),
        }
    }

    /// Cost of excavating horizontally vs. vertically at `depth`.
    pub fn dig_cost(depth: u32, vertical: bool) -> DigCost {
        let d = depth.max(1);
        let material_units = if vertical { 40 * d * d } else { 20 * d };
        let power_draw_kw = 2.0 + (d as f32) * 1.5;
        let ventilation_draw = (d as f32).powf(1.3);
        DigCost {
            material_units,
            power_draw_kw,
            ventilation_draw,
            stratum: Stratum::at_depth(d),
        }
    }

    /// Excavate a horizontal wing adjacent to `from` on the same floor (Bunker 1a).
    pub fn dig_horizontal(
        &mut self,
        from: RoomCoord,
        dx: i32,
        dz: i32,
        kind: WingKind,
    ) -> Result<DigCost, String> {
        if dx.abs() + dz.abs() != 1 {
            return Err("horizontal expansion must step by 1 orthogonal cell".to_string());
        }
        if !self.rooms.contains_key(&from) {
            return Err("source bunker room does not exist".to_string());
        }
        let target = RoomCoord {
            x: from.x + dx,
            z: from.z + dz,
            depth: from.depth,
        };
        if self.rooms.contains_key(&target) {
            return Err("target room is already excavated".to_string());
        }
        let cost = Self::dig_cost(target.depth, false);
        self.rooms.insert(
            target,
            BunkerRoom {
                coord: target,
                kind,
                has_shaft_up: false,
                has_shaft_down: false,
                fortifications: Vec::new(),
            },
        );
        Ok(cost)
    }

    /// Excavate one level straight down beneath `from`, connecting a vertical shaft (Bunker 1b).
    pub fn dig_down(&mut self, from: RoomCoord, kind: WingKind) -> Result<DigCost, String> {
        if !self.rooms.contains_key(&from) {
            return Err("source bunker room does not exist".to_string());
        }
        let target = RoomCoord {
            x: from.x,
            z: from.z,
            depth: from.depth + 1,
        };
        if self.rooms.contains_key(&target) {
            return Err("room directly below is already excavated".to_string());
        }
        let cost = Self::dig_cost(target.depth, true);
        if let Some(above) = self.rooms.get_mut(&from) {
            above.has_shaft_down = true;
        }
        self.rooms.insert(
            target,
            BunkerRoom {
                coord: target,
                kind,
                has_shaft_up: true,
                has_shaft_down: false,
                fortifications: Vec::new(),
            },
        );
        Ok(cost)
    }

    /// Total power draw (kW) across all excavated rooms.
    pub fn total_power_kw(&self) -> f32 {
        self.rooms
            .keys()
            .map(|c| Self::dig_cost(c.depth, false).power_draw_kw)
            .sum()
    }

    /// Total ventilation load across all excavated rooms.
    pub fn total_ventilation(&self) -> f32 {
        self.rooms
            .keys()
            .map(|c| Self::dig_cost(c.depth, false).ventilation_draw)
            .sum()
    }

    /// Deepest excavated floor (`1` = shallow entry only).
    pub fn max_depth(&self) -> u32 {
        self.rooms.keys().map(|c| c.depth).max().unwrap_or(1)
    }

    /// Surface logistics speed multiplier (shallow horizontal bunkers move goods faster).
    pub fn surface_access_speed(&self) -> f32 {
        let shallow = self.rooms.keys().filter(|c| c.depth == 1).count() as f32;
        let total = self.rooms.len().max(1) as f32;
        0.5 + 0.5 * (shallow / total)
    }

    /// Alien orbital scan visibility (0.0 = hidden deep underground, 1.0 = obvious shallow sprawl).
    pub fn scan_visibility(&self) -> f32 {
        let shallow = self.rooms.keys().filter(|c| c.depth == 1).count() as f32;
        let deep = self.rooms.keys().filter(|c| c.depth >= 3).count() as f32;
        let base = ((shallow * 0.12) - (deep * 0.04)).clamp(0.05, 1.0);
        if self.dark_mode {
            (base * 0.3).clamp(0.02, 1.0)
        } else {
            base
        }
    }

    /// Count installed LightningRods (for storm energy harvesting).
    pub fn lightning_rod_count(&self) -> usize {
        self.rooms
            .values()
            .filter(|r| r.fortifications.contains(&Fortification::LightningRod))
            .count()
    }

    /// Maximum stored storm energy (kWh) from installed CapacitorBanks.
    pub fn capacitor_capacity_kwh(&self) -> f32 {
        let banks = self
            .rooms
            .values()
            .filter(|r| r.fortifications.contains(&Fortification::CapacitorBank))
            .count();
        (banks as f32) * 120.0
    }

    /// Harvest `kw` of storm power for `dt_secs` into CapacitorBanks; returns kWh stored.
    pub fn harvest_storm(&mut self, kw: f32, dt_secs: f32) -> f32 {
        let cap = self.capacitor_capacity_kwh();
        if cap <= 0.0 || kw <= 0.0 || dt_secs <= 0.0 {
            return 0.0;
        }
        let added = (kw * dt_secs) / 3600.0;
        let before = self.stored_energy_kwh;
        self.stored_energy_kwh = (self.stored_energy_kwh + added).min(cap);
        self.stored_energy_kwh - before
    }

    /// Install a fortification or subsystem in an existing bunker room.
    pub fn install(&mut self, coord: RoomCoord, fort: Fortification) -> Result<(), String> {
        let Some(room) = self.rooms.get_mut(&coord) else {
            return Err("room does not exist".to_string());
        };
        if fort == Fortification::GeothermalTap && coord.depth < 4 {
            return Err("geothermal tap requires depth 4 or deeper".to_string());
        }
        if !room.fortifications.contains(&fort) {
            room.fortifications.push(fort);
        }
        Ok(())
    }

    /// Evaluate power, ventilation, EMP shielding, airlock seal, and sensor warning.
    pub fn life_support(&self, generator_kw: f32) -> LifeSupportStatus {
        let room_draw = self.total_power_kw();
        let fort_draw: f32 = self
            .rooms
            .values()
            .flat_map(|r| r.fortifications.iter())
            .map(|f| f.power_delta_kw())
            .sum();
        let power_net_kw = generator_kw - (room_draw + fort_draw);
        let ventilation_load = self.total_ventilation();
        let oxygen_pct = if power_net_kw >= 0.0 {
            100.0
        } else {
            (100.0 + power_net_kw * 3.0).clamp(15.0, 100.0)
        };
        let has = |f: Fortification| self.rooms.values().any(|r| r.fortifications.contains(&f));
        LifeSupportStatus {
            power_net_kw,
            ventilation_load,
            oxygen_pct,
            emp_shielded: has(Fortification::EmpShield) || self.max_depth() >= 3,
            airlock_sealed: has(Fortification::Airlock),
            early_warning: has(Fortification::SensorGrid),
        }
    }

    /// Dig a secret subterranean tunnel from `from` toward world XZ `to` (e.g.,
    /// under the perimeter wall or into a rival bunker's perimeter).
    pub fn dig_tunnel(
        &mut self,
        from: RoomCoord,
        to: [f32; 2],
        label: impl Into<String>,
    ) -> Result<u32, String> {
        if !self.rooms.contains_key(&from) {
            return Err("source room does not exist".to_string());
        }
        let start = from.world_centre(self.origin);
        let dx = to[0] - start[0];
        let dz = to[1] - start[2];
        let length_m = (dx * dx + dz * dz).sqrt().max(1.0);
        let cost = (length_m * 0.5).ceil() as u32;
        self.tunnels.push(Tunnel {
            from,
            to,
            label: label.into(),
            length_m,
        });
        Ok(cost)
    }

    /// Daily passive mineral yield from excavated deep strata (depth >= 2).
    pub fn strata_yield(&self) -> BTreeMap<String, u32> {
        let mut out = BTreeMap::new();
        for c in self.rooms.keys() {
            if let Some(res) = Stratum::at_depth(c.depth).bonus_resource() {
                *out.entry(res.to_string()).or_default() += c.depth;
            }
        }
        out
    }

    /// Structural defense rating for bunker assaults (Bunker 2): deeper floors,
    /// vertical shaft bottlenecks, vaults, and fortifications multiply defender strength.
    pub fn defense_rating(&self, garrison_strength: f32) -> f32 {
        let vaults = self
            .rooms
            .values()
            .filter(|r| r.kind == WingKind::Vault)
            .count() as f32;
        let shafts = self.rooms.values().filter(|r| r.has_shaft_down).count() as f32;
        let forts: f32 = self
            .rooms
            .values()
            .flat_map(|r| r.fortifications.iter())
            .map(|f| f.defense_bonus())
            .sum();
        let depth_bonus = 1.0 + (self.max_depth().saturating_sub(1) as f32) * 0.25;
        let layout_bonus = vaults * 12.0 + shafts * 8.0 + (self.rooms.len() as f32) * 2.0 + forts;
        garrison_strength * depth_bonus + layout_bonus
    }

    /// Resolve a bunker assault by `attacker` with `attack_strength` against
    /// this bunker's garrison (Bunker 2: symmetric for player, rivals, and aliens).
    pub fn resolve_assault(
        &mut self,
        attacker: &str,
        attack_strength: f32,
        garrison_strength: f32,
    ) -> AssaultOutcome {
        let defense = self.defense_rating(garrison_strength);
        if attack_strength > defense {
            let previous_owner = std::mem::replace(&mut self.owner, attacker.to_string());
            AssaultOutcome {
                attacker: attacker.to_string(),
                defender: previous_owner,
                breached: true,
                attacker_strength: attack_strength,
                defense_rating: defense,
                loot_share: ((attack_strength - defense) / attack_strength.max(1.0))
                    .clamp(0.25, 1.0),
            }
        } else {
            AssaultOutcome {
                attacker: attacker.to_string(),
                defender: self.owner.clone(),
                breached: false,
                attacker_strength: attack_strength,
                defense_rating: defense,
                loot_share: 0.0,
            }
        }
    }

    /// Connect a secret subterranean smuggling tunnel to `target_society`
    /// (bypasses trade embargoes and surface storms).
    pub fn connect_smuggling_tunnel(&mut self, target_society: impl Into<String>) {
        let s = target_society.into();
        if !self.smuggling_links.contains(&s) {
            self.smuggling_links.push(s);
        }
    }

    /// Step universal `MatterProps` chemistry across all subterranean rooms,
    /// conducting heat, smoke/toxicity, and oxygen between adjacent rooms.
    pub fn step_room_chemistry(&mut self, dt: f32) {
        let coords: Vec<RoomCoord> = self.rooms.keys().copied().collect();
        let sealed = self.life_support(30.0).airlock_sealed;
        for &c in &coords {
            let m = self.room_matter.entry(c).or_default();
            let _ = m.tick(dt, sealed);
        }
        for i in 0..coords.len() {
            for j in (i + 1)..coords.len() {
                let a = coords[i];
                let b = coords[j];
                let adj = (a.depth == b.depth && (a.x - b.x).abs() + (a.z - b.z).abs() == 1)
                    || (a.x == b.x && a.z == b.z && a.depth.abs_diff(b.depth) == 1);
                if adj {
                    let mut ma = self.room_matter.get(&a).copied().unwrap_or_default();
                    let mut mb = self.room_matter.get(&b).copied().unwrap_or_default();
                    crate::chemistry::MatterProps::conduct_between(&mut ma, &mut mb, 0.2);
                    self.room_matter.insert(a, ma);
                    self.room_matter.insert(b, mb);
                }
            }
        }
    }
}

/// Result of a faction assaulting a subterranean bunker (Bunker 2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssaultOutcome {
    pub attacker: String,
    pub defender: String,
    pub breached: bool,
    pub attacker_strength: f32,
    pub defense_rating: f32,
    /// Fraction of defender stockpile looted on breach (0.0 if repelled).
    pub loot_share: f32,
}

/// Storm and scan shielding factor at a given bunker floor depth (Bunker 1c).
/// 0.0 = exposed topside; 1.0 = completely shielded from even deep storms and scans.
pub fn storm_shielding(depth: u32) -> f32 {
    match depth {
        0 => 0.0,
        1 => 0.65,
        2 => 0.90,
        _ => 1.0,
    }
}

/// Convert a world Y coordinate (metres) to subterranean floor depth (0 = topside).
pub fn depth_of_y(y: f32) -> u32 {
    if y >= -0.5 {
        0
    } else {
        ((-y) / FLOOR_DEPTH_M).ceil().max(1.0) as u32
    }
}

/// Whether an entity at world Y survives a wiping episode boundary (Bunker 1c).
/// Topside (`y >= -0.5`) is wiped or reshaped; subterranean bunker floors endure.
pub fn survives_topside_wipe(y: f32) -> bool {
    depth_of_y(y) >= 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_and_vertical_expansion_have_distinct_tradeoffs() {
        let mut b = BunkerComplex::new("player", [0.0, 0.0]);
        let entry = RoomCoord {
            x: 0,
            z: 0,
            depth: 1,
        };
        let h_cost = b.dig_horizontal(entry, 1, 0, WingKind::Factory).unwrap();
        let v_cost = b.dig_down(entry, WingKind::Vault).unwrap();
        assert!(
            v_cost.material_units > h_cost.material_units,
            "digging deeper costs more"
        );
        assert!(
            v_cost.ventilation_draw > h_cost.ventilation_draw,
            "deeper floors need more ventilation"
        );
        assert_eq!(b.max_depth(), 2);
        assert!(b.rooms[&entry].has_shaft_down);
        let d2 = RoomCoord {
            x: 0,
            z: 0,
            depth: 2,
        };
        assert!(b.rooms[&d2].has_shaft_up);
        let v3 = b.dig_down(d2, WingKind::Command).unwrap();
        assert_eq!(v3.stratum, Stratum::DeepMineral);
        assert_eq!(storm_shielding(0), 0.0);
        assert!(storm_shielding(3) > storm_shielding(1));
        assert!(!survives_topside_wipe(0.0));
        assert!(survives_topside_wipe(-3.0));

        // Bunker 2: deeper vaults & shafts defend against assaults
        let repelled = b.resolve_assault("bunker_north", 40.0, 25.0);
        assert!(!repelled.breached);
        assert_eq!(b.owner, "player");
        let breached = b.resolve_assault("bunker_north", 200.0, 25.0);
        assert!(breached.breached);
        assert_eq!(b.owner, "bunker_north");
        assert!(breached.loot_share >= 0.25);

        // Fortifications, life support, strata yield, and secret tunnels
        b.install(entry, Fortification::EmpShield).unwrap();
        b.install(entry, Fortification::Airlock).unwrap();
        let ls = b.life_support(40.0);
        assert!(ls.emp_shielded && ls.airlock_sealed && ls.oxygen_pct >= 99.0);
        assert!(!b.strata_yield().is_empty());
        assert!(b.dig_tunnel(d2, [950.0, 0.0], "Under the Wall").is_ok());
        assert_eq!(b.tunnels.len(), 1);
    }
}

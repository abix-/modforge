//! Beyond the set wall (topside-goal North Star; todo Wall Break 1..3):
//!
//! 1. **Wall Break 1 (`StudioLayout`)**: The alien TV studio, broadcast relays,
//!    and viewer gallery are real coordinates in the same simulation. simulated
//!    off-screen until any actor approaches or breaches the set wall.
//! 2. **Wall Break 2 (`WarFront`)**: Capturable alien TV facilities, supply
//!    lines, and industrial war effort so the player (or any faction) can shut
//!    down the show, seize the network, or play on. zero forced win condition.
//! 3. **Wall Break 3 (`AlienCivilization`)**: Generative alien species,
//!    corporate/societal purpose, research priorities, architecture palette,
//!    and reachable home world rolled from a seed. never hardcoded.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::roll::salted_index;

/// Why the alien TV company exists inside its own civilization (never one hardcoded trope).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlienPurpose {
    EntertainmentCartel,
    BehavioralScienceDirectorate,
    GamblingSyndicate,
    ImperialPropagandaNetwork,
    CulturalPreservationArchive,
    CorporateRivalArena,
}

impl AlienPurpose {
    pub const ALL: [AlienPurpose; 6] = [
        AlienPurpose::EntertainmentCartel,
        AlienPurpose::BehavioralScienceDirectorate,
        AlienPurpose::GamblingSyndicate,
        AlienPurpose::ImperialPropagandaNetwork,
        AlienPurpose::CulturalPreservationArchive,
        AlienPurpose::CorporateRivalArena,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AlienPurpose::EntertainmentCartel => "Entertainment Cartel",
            AlienPurpose::BehavioralScienceDirectorate => "Behavioral Science Directorate",
            AlienPurpose::GamblingSyndicate => "Gambling Syndicate",
            AlienPurpose::ImperialPropagandaNetwork => "Imperial Propaganda Network",
            AlienPurpose::CulturalPreservationArchive => "Cultural Preservation Archive",
            AlienPurpose::CorporateRivalArena => "Corporate Rival Arena",
        }
    }
}

/// Generated cultural & strategic traits of the alien civilization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlienTrait {
    ObsessiveRaters,
    RiskAverse,
    RuthlessSecurity,
    FactionSplintered,
    TechHoarders,
    SponsorDriven,
}

impl AlienTrait {
    pub const ALL: [AlienTrait; 6] = [
        AlienTrait::ObsessiveRaters,
        AlienTrait::RiskAverse,
        AlienTrait::RuthlessSecurity,
        AlienTrait::FactionSplintered,
        AlienTrait::TechHoarders,
        AlienTrait::SponsorDriven,
    ];
}

/// A generated biome in the reachable alien home world beyond the studio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlienBiome {
    pub name: String,
    pub tint_rgb: [f32; 3],
    pub rare_resource: String,
    pub hazard_level: u32,
}

/// A generated settlement or industrial hub in the alien home world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlienSettlement {
    pub id: u64,
    pub name: String,
    pub at: [f32; 3],
    pub population: u32,
    pub faction: String,
    pub industry_tier: u32,
}

/// Kind of capturable facility across the studio and alien territory (Wall Break 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FacilityKind {
    WallBreachGate,
    BroadcastRelay,
    PowerCore,
    SponsorDepot,
    SecurityGarrison,
    StudioHq,
}

/// One real facility in world space that any faction can attack, sabotage, or seize.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Facility {
    pub id: u64,
    pub name: String,
    pub kind: FacilityKind,
    pub at: [f32; 3],
    pub owner: String,
    pub garrison_strength: f32,
    pub online: bool,
    /// True once an actor has entered render range and materialized its 3D scene.
    pub materialized: bool,
}

/// Physical layout of the set perimeter wall and the studio beyond it (Wall Break 1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StudioLayout {
    /// Radius of the Truman-Show set wall from world origin, metres.
    pub wall_radius: f32,
    /// World coordinates where the perimeter wall can be physically breached.
    pub breach_points: Vec<[f32; 3]>,
    /// Coordinates of the studio control room just beyond the wall.
    pub studio_origin: [f32; 3],
    /// Coordinates where the alien home world portal/region begins.
    pub home_world_origin: [f32; 3],
}

/// Open-ended strategic state of the conflict with the alien TV company (no forced win).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarStatus {
    Hidden,
    Skirmish,
    StrategicWar,
    ShowShutDown,
    NetworkSeized,
}

/// Strategic war tracker over all studio & alien facilities (Wall Break 2).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WarFront {
    pub facilities: Vec<Facility>,
    pub industrial_output: BTreeMap<String, f32>,
    pub status: Option<WarStatus>,
}

impl WarFront {
    /// Materialize any facilities within `radius` metres of an actor at `pos`
    /// (off-screen simulated until someone goes there).
    pub fn materialize_near(&mut self, pos: [f32; 3], radius: f32) -> Vec<u64> {
        let r2 = radius * radius;
        let mut newly = Vec::new();
        for f in &mut self.facilities {
            if f.materialized {
                continue;
            }
            let dx = f.at[0] - pos[0];
            let dz = f.at[2] - pos[2];
            if dx * dx + dz * dz <= r2 {
                f.materialized = true;
                newly.push(f.id);
            }
        }
        newly
    }

    /// Resolve an assault by `attacker` (with `attack_strength`) on facility `facility_id`.
    /// Returns true if the facility was captured; updates garrison and war status.
    pub fn assault(&mut self, facility_id: u64, attacker: &str, attack_strength: f32) -> bool {
        let Some(f) = self.facilities.iter_mut().find(|f| f.id == facility_id) else {
            return false;
        };
        if attack_strength > f.garrison_strength {
            f.owner = attacker.to_string();
            f.garrison_strength = (attack_strength - f.garrison_strength) * 0.5;
            self.recompute_status();
            true
        } else {
            f.garrison_strength = (f.garrison_strength - attack_strength * 0.5).max(1.0);
            self.status = Some(WarStatus::StrategicWar);
            false
        }
    }

    /// Shut down a captured facility (e.g., power core or studio HQ).
    pub fn shut_down(&mut self, facility_id: u64, actor_faction: &str) -> bool {
        let Some(f) = self.facilities.iter_mut().find(|f| f.id == facility_id) else {
            return false;
        };
        if f.owner != actor_faction {
            return false;
        }
        f.online = false;
        self.recompute_status();
        true
    }

    pub fn recompute_status(&mut self) {
        let hq = self
            .facilities
            .iter()
            .find(|f| f.kind == FacilityKind::StudioHq);
        let relays_online = self
            .facilities
            .iter()
            .filter(|f| f.kind == FacilityKind::BroadcastRelay && f.online)
            .count();
        self.status = Some(match hq {
            Some(h) if !h.online || relays_online == 0 => WarStatus::ShowShutDown,
            Some(h) if h.owner == "player" => WarStatus::NetworkSeized,
            _ if self.facilities.iter().any(|f| f.owner != "alien_network") => {
                WarStatus::StrategicWar
            }
            _ => WarStatus::Hidden,
        });
    }
}

/// A rival alien TV network inside the alien civilization (Wall Break 3:
/// the alien society is not a monolith; players can even cut deals with rivals).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RivalAlienNetwork {
    pub name: String,
    pub market_share: f32,
    pub willing_to_sabotage_main: bool,
}

/// A member of the ruling alien Board of Directors (soft-bodied 1% elite
/// shielded by automated defense drones; todo Alien Power 2 & 3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardMember {
    pub id: u64,
    pub name: String,
    pub title: String,
    pub alive: bool,
    pub defense_drones: u32,
    pub drone_strength: f32,
    pub soft_body_hp: f32,
}

/// Escalation level caused by harming automated defenses vs. actual alien life (Alien Power 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlienOutrage {
    Calm,
    PropertyAlert,
    SecurityLockdown,
    ExistentialTaboo,
}

/// Political control state of the alien civilization (Alien Power 2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlienPolitics {
    pub president: String,
    pub player_approval: f32,
    pub board: Vec<BoardMember>,
    pub robots_destroyed: u32,
    pub aliens_killed: u32,
    pub outrage: AlienOutrage,
}

impl AlienPolitics {
    pub fn new(seed: u64, species: &str) -> Self {
        const TITLES: [&str; 4] = [
            "Chair of Ratings",
            "Director of Sponsors",
            "Chief Security Oligarch",
            "Minister of Broadcast",
        ];
        let board = (0..4u64)
            .map(|i| BoardMember {
                id: i + 1,
                name: format!("{species} Elder #{}", i + 1),
                title: TITLES[i as usize].to_string(),
                alive: true,
                defense_drones: 6 + (salted_index(seed, 200 + i, 8) as u32),
                drone_strength: 25.0,
                soft_body_hp: 30.0,
            })
            .collect();
        Self {
            president: format!("{species} Prime Oligarch"),
            player_approval: 0.05,
            board,
            robots_destroyed: 0,
            aliens_killed: 0,
            outrage: AlienOutrage::Calm,
        }
    }

    /// Campaign for alien President using viewer popularity & alien worker unrest.
    pub fn campaign(&mut self, popularity: f32, alien_unrest: f32) -> bool {
        let gain = 0.08 + popularity.max(0.0) * 0.25 + alien_unrest * 0.30;
        self.player_approval = (self.player_approval + gain).clamp(0.0, 1.0);
        if self.player_approval >= 0.51 && self.outrage != AlienOutrage::ExistentialTaboo {
            self.president = "player".to_string();
            return true;
        }
        false
    }

    /// Destroying an automated defense robot is bad (security alert), NOT the ultimate taboo.
    pub fn record_robot_destroyed(&mut self, count: u32) {
        self.robots_destroyed += count;
        if self.outrage == AlienOutrage::Calm {
            self.outrage = AlienOutrage::PropertyAlert;
        } else if self.robots_destroyed >= 10 && self.outrage == AlienOutrage::PropertyAlert {
            self.outrage = AlienOutrage::SecurityLockdown;
        }
    }

    /// Killing an actual alien is the WORST thing possible from the alien perspective!
    pub fn record_alien_killed(&mut self, board_member_id: Option<u64>) {
        self.aliens_killed += 1;
        self.outrage = AlienOutrage::ExistentialTaboo;
        self.player_approval = (self.player_approval - 0.5).max(0.0);
        if let Some(bid) = board_member_id
            && let Some(m) = self.board.iter_mut().find(|m| m.id == bid)
        {
            m.alive = false;
        }
    }
}

/// Symmetric cast of the Truman Show (Wall Break 5): who runs the broadcast
/// vs. who is trapped inside the set playing for the audience's enjoyment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowCast {
    pub showrunner_faction: String,
    pub audience_faction: String,
    pub contestants: Vec<String>,
    pub reversed: bool,
}

impl Default for ShowCast {
    fn default() -> Self {
        Self {
            showrunner_faction: "alien_network".to_string(),
            audience_faction: "alien_citizens".to_string(),
            contestants: vec![
                "player".to_string(),
                "bunker_east".to_string(),
                "bunker_north".to_string(),
            ],
            reversed: false,
        }
    }
}

/// The complete generated alien civilization, studio, and reachable home world (Wall Break 3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlienCivilization {
    pub seed: u64,
    pub species_name: String,
    pub company_name: String,
    pub purpose: AlienPurpose,
    pub traits: Vec<AlienTrait>,
    pub research_focus: Vec<String>,
    #[serde(default)]
    pub research_level: u32,
    #[serde(default)]
    pub rival_networks: Vec<RivalAlienNetwork>,
    #[serde(default)]
    pub politics: Option<AlienPolitics>,
    #[serde(default)]
    pub show_cast: ShowCast,
    pub studio: StudioLayout,
    pub biomes: Vec<AlienBiome>,
    pub settlements: Vec<AlienSettlement>,
    pub war: WarFront,
}

impl AlienCivilization {
    /// Deterministically generate an entire alien civilization, TV company,
    /// reachable studio layout, and home world from `seed` (zero hardcoding).
    pub fn generate(seed: u64) -> Self {
        const SYLLABLES: [&str; 12] = [
            "vor", "kex", "tha", "zul", "mir", "qen", "sol", "dra", "nyx", "pel", "ori", "vak",
        ];
        const CORPS: [&str; 6] = [
            "PrimeCast",
            "OmniLens",
            "Panopticon",
            "StarFeed",
            "AetherVision",
            "VoxSyndicate",
        ];
        const RESEARCH: [&str; 8] = [
            "neural ratings telemetry",
            "weather-dome harmonics",
            "autonomous viewer drones",
            "subspace sponsor drops",
            "memory-echo projectors",
            "perimeter force-walls",
            "predictive drama engines",
            "orbital security lances",
        ];
        const RESOURCES: [&str; 4] = [
            "broadcast crystal",
            "alien alloy",
            "quantum capacitor",
            "void fuel",
        ];
        const BIOME_ADJ: [&str; 6] = [
            "Crystalline",
            "Shattered",
            "Luminous",
            "Obsidian",
            "Spore-Mist",
            "Glass",
        ];
        const BIOME_NOUN: [&str; 6] = [
            "Spirelands",
            "Basin",
            "Archipelago",
            "Tundra",
            "Canopy",
            "Expanse",
        ];

        let s1 = SYLLABLES[salted_index(seed, 1, SYLLABLES.len() as u64) as usize];
        let s2 = SYLLABLES[salted_index(seed, 2, SYLLABLES.len() as u64) as usize];
        let species_name = format!("{}{}", capitalize(s1), s2);
        let corp = CORPS[salted_index(seed, 3, CORPS.len() as u64) as usize];
        let company_name = format!("{species_name} {corp}");
        let purpose =
            AlienPurpose::ALL[salted_index(seed, 4, AlienPurpose::ALL.len() as u64) as usize];

        let t1 = AlienTrait::ALL[salted_index(seed, 5, AlienTrait::ALL.len() as u64) as usize];
        let t2 = AlienTrait::ALL[salted_index(seed, 6, AlienTrait::ALL.len() as u64) as usize];
        let traits = if t1 == t2 { vec![t1] } else { vec![t1, t2] };

        let mut research_focus = Vec::new();
        for i in 0..3 {
            let r =
                RESEARCH[salted_index(seed, 10 + i, RESEARCH.len() as u64) as usize].to_string();
            if !research_focus.contains(&r) {
                research_focus.push(r);
            }
        }

        let wall_radius = 900.0 + (salted_index(seed, 20, 400) as f32);
        let studio_origin = [wall_radius + 80.0, 0.0, 0.0];
        let home_world_origin = [wall_radius + 450.0, 0.0, 0.0];
        let studio = StudioLayout {
            wall_radius,
            breach_points: vec![
                [wall_radius, 0.0, 0.0],
                [-wall_radius, 0.0, 0.0],
                [0.0, 0.0, wall_radius],
                [0.0, 0.0, -wall_radius],
            ],
            studio_origin,
            home_world_origin,
        };

        let mut biomes = Vec::new();
        for i in 0..3u64 {
            let adj = BIOME_ADJ[salted_index(seed, 30 + i, BIOME_ADJ.len() as u64) as usize];
            let noun = BIOME_NOUN[salted_index(seed, 40 + i, BIOME_NOUN.len() as u64) as usize];
            let res = RESOURCES[salted_index(seed, 50 + i, RESOURCES.len() as u64) as usize];
            let tint_rgb = [
                0.25 + (salted_index(seed, 60 + i, 70) as f32) / 100.0,
                0.25 + (salted_index(seed, 70 + i, 70) as f32) / 100.0,
                0.25 + (salted_index(seed, 80 + i, 70) as f32) / 100.0,
            ];
            biomes.push(AlienBiome {
                name: format!("{adj} {noun}"),
                tint_rgb,
                rare_resource: res.to_string(),
                hazard_level: 3 + (i as u32),
            });
        }

        let mut settlements = Vec::new();
        for i in 0..3u64 {
            let a = SYLLABLES[salted_index(seed, 90 + i, SYLLABLES.len() as u64) as usize];
            let b = SYLLABLES[salted_index(seed, 100 + i, SYLLABLES.len() as u64) as usize];
            settlements.push(AlienSettlement {
                id: i + 1,
                name: format!("{}{} Hub", capitalize(a), b),
                at: [
                    home_world_origin[0] + (i as f32) * 180.0,
                    0.0,
                    ((i as f32) - 1.0) * 140.0,
                ],
                population: 40 + (salted_index(seed, 110 + i, 120) as u32),
                faction: "alien_network".to_string(),
                industry_tier: 5 + (i as u32),
            });
        }

        let facilities = vec![
            Facility {
                id: 1,
                name: "Perimeter Breach Gate".into(),
                kind: FacilityKind::WallBreachGate,
                at: studio.breach_points[0],
                owner: "alien_network".into(),
                garrison_strength: 60.0,
                online: true,
                materialized: false,
            },
            Facility {
                id: 2,
                name: "Primary Broadcast Relay".into(),
                kind: FacilityKind::BroadcastRelay,
                at: [studio_origin[0] + 40.0, 0.0, 30.0],
                owner: "alien_network".into(),
                garrison_strength: 85.0,
                online: true,
                materialized: false,
            },
            Facility {
                id: 3,
                name: "Studio Power Core".into(),
                kind: FacilityKind::PowerCore,
                at: [studio_origin[0] + 50.0, 0.0, -40.0],
                owner: "alien_network".into(),
                garrison_strength: 95.0,
                online: true,
                materialized: false,
            },
            Facility {
                id: 4,
                name: "Sponsor Supply Depot".into(),
                kind: FacilityKind::SponsorDepot,
                at: [studio_origin[0] + 90.0, 0.0, 10.0],
                owner: "alien_network".into(),
                garrison_strength: 70.0,
                online: true,
                materialized: false,
            },
            Facility {
                id: 5,
                name: format!("{company_name} HQ"),
                kind: FacilityKind::StudioHq,
                at: [studio_origin[0] + 140.0, 0.0, 0.0],
                owner: "alien_network".into(),
                garrison_strength: 160.0,
                online: true,
                materialized: false,
            },
        ];

        let rival_networks = vec![
            RivalAlienNetwork {
                name: format!("{species_name} FringeFeed"),
                market_share: 0.22,
                willing_to_sabotage_main: true,
            },
            RivalAlienNetwork {
                name: format!("{species_name} Underground"),
                market_share: 0.11,
                willing_to_sabotage_main: true,
            },
        ];

        let politics = Some(AlienPolitics::new(seed, &species_name));

        Self {
            seed,
            species_name,
            company_name,
            purpose,
            traits,
            research_focus,
            research_level: 1,
            rival_networks,
            politics,
            show_cast: ShowCast::default(),
            studio,
            biomes,
            settlements,
            war: WarFront {
                facilities,
                industrial_output: BTreeMap::new(),
                status: Some(WarStatus::Hidden),
            },
        }
    }

    /// True once an actor has physically crossed outside the Truman-Show set wall.
    pub fn is_beyond_wall(&self, pos: [f32; 3]) -> bool {
        let r2 = pos[0] * pos[0] + pos[2] * pos[2];
        r2 > self.studio.wall_radius * self.studio.wall_radius
    }

    /// Alien TV company advances its own research and fortifies garrisons over time.
    pub fn step_alien_research(&mut self) {
        self.research_level += 1;
        for f in &mut self.war.facilities {
            if f.owner == "alien_network" && f.online {
                f.garrison_strength += 3.5;
            }
        }
    }

    /// Cut a deal with a rival alien TV network to sabotage a main-studio facility
    /// (reduces its garrison by 40% and shifts alien market share).
    pub fn cut_rival_deal(
        &mut self,
        network_idx: usize,
        facility_id: u64,
    ) -> Result<String, String> {
        let Some(net) = self.rival_networks.get_mut(network_idx) else {
            return Err("rival alien network not found".to_string());
        };
        if !net.willing_to_sabotage_main {
            return Err("network refuses sabotage".to_string());
        }
        let Some(fac) = self.war.facilities.iter_mut().find(|f| f.id == facility_id) else {
            return Err("target facility not found".to_string());
        };
        fac.garrison_strength = (fac.garrison_strength * 0.6).max(5.0);
        net.market_share = (net.market_share + 0.08).min(0.65);
        Ok(format!(
            "{} sabotaged {} (garrison now {:.0})",
            net.name, fac.name, fac.garrison_strength
        ))
    }

    /// Reverse the Truman Show (Wall Break 5): once the player controls the
    /// network (by war, stock takeover, or election), cast the alien elites as
    /// contestants inside the set while human bunker people watch and vote!
    pub fn reverse_the_show(&mut self, new_showrunner: &str) -> Vec<String> {
        let elites: Vec<String> = self
            .politics
            .as_ref()
            .map(|p| {
                p.board
                    .iter()
                    .filter(|b| b.alive)
                    .map(|b| b.name.clone())
                    .collect()
            })
            .unwrap_or_else(|| vec![format!("{} Oligarch", self.species_name)]);
        self.show_cast = ShowCast {
            showrunner_faction: new_showrunner.to_string(),
            audience_faction: format!("{new_showrunner}_bunkers"),
            contestants: elites.clone(),
            reversed: true,
        };
        elites
    }

    /// Coordinates and salvage yield of a downed alien sensor drone knocked out
    /// by an EMP storm (todo Risk 1: storm-born rare opportunity).
    pub fn downed_drone_drop(&self, storm_num: u32) -> ([f32; 2], u32) {
        let s = self.seed ^ u64::from(storm_num).wrapping_mul(0xD404_E001);
        let angle = (salted_index(s, 1, 360) as f32).to_radians();
        let dist = 90.0 + (salted_index(s, 2, 220) as f32);
        let alloy_qty = 2 + (salted_index(s, 3, 5) as u32);
        ([angle.cos() * dist, angle.sin() * dist], alloy_qty)
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_generate_distinct_deterministic_alien_civilizations() {
        let a1 = AlienCivilization::generate(12345);
        let a2 = AlienCivilization::generate(12345);
        let b = AlienCivilization::generate(99999);
        assert_eq!(a1, a2, "same seed must be deterministic");
        assert_ne!(
            a1.company_name, b.company_name,
            "different seeds generate distinct worlds"
        );
        assert_eq!(a1.biomes.len(), 3);
        assert_eq!(a1.settlements.len(), 3);
        assert_eq!(a1.war.facilities.len(), 5);
    }

    #[test]
    fn wall_break_materializes_and_allows_seizing_or_shutting_down_show() {
        let mut civ = AlienCivilization::generate(777);
        let gate_pos = civ.studio.breach_points[0];
        let newly = civ.war.materialize_near(gate_pos, 100.0);
        assert!(
            newly.contains(&1),
            "approaching the breach gate materializes it"
        );
        // Underpowered assault fails
        assert!(!civ.war.assault(5, "player", 50.0));
        assert_eq!(civ.war.status, Some(WarStatus::StrategicWar));
        // Overwhelming industrial assault seizes HQ
        assert!(civ.war.assault(5, "player", 250.0));
        assert_eq!(civ.war.status, Some(WarStatus::NetworkSeized));
        // Player can also choose to shut down the show entirely
        assert!(civ.war.shut_down(5, "player"));
        assert_eq!(civ.war.status, Some(WarStatus::ShowShutDown));
        // Rival alien network sabotage weakens facilities
        let before = civ.war.facilities[0].garrison_strength;
        assert!(civ.cut_rival_deal(0, 1).is_ok());
        assert!(civ.war.facilities[0].garrison_strength < before);
        assert!(civ.is_beyond_wall([civ.studio.wall_radius + 50.0, 0.0, 0.0]));

        // Reverse the Truman Show: cast the alien Board as contestants!
        let cast = civ.reverse_the_show("player");
        assert!(civ.show_cast.reversed);
        assert_eq!(civ.show_cast.showrunner_faction, "player");
        assert!(!cast.is_empty());
    }
}

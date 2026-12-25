//! Living World Social, Media, Espionage, Syndicate, Plague & Chronicle Engine
//! (Mega-Batch #2, topside-goal North Star).
//!
//! 100% DRY across human towns, rival bunkers, and alien civilizations:
//! - `MediaNetwork`: newspapers, radio, and alien TV channels publishing real
//!   news, smear campaigns, propaganda, and leaked evidence.
//! - `Syndicate`: protection rackets, smuggling rings, hit contracts, and
//!   prison breaks usable by players, rival bunkers, and criminal NPCs alike.
//! - `EspionageNetwork`: sleeper agents planted in rival societies feeding
//!   `KnowledgeLedger` intel, stealing blueprints, or opening doors in raids.
//! - `PlagueEngine`: procedural diseases/spores/nano-glitches synthesized from
//!   `MatterProps` that spread across living actors and drive medicine markets.
//! - `Ideology`: emergent faction belief systems shaping laws & Chaos response.
//! - `WorldChronicle`: Dwarf-Fortress-style living history book recording real
//!   emergent events so NPCs, monuments, and broadcasts quote actual history.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::chemistry::MatterProps;
use crate::faction::{Government, LawKind};
use crate::gen_world::KnowledgeLedger;
use crate::roll::salted_index;

// ---------------------------------------------------------------------------
// 1. Living Media, Propaganda & Smear Campaigns
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BroadcastKind {
    NewsReport,
    SmearCampaign,
    Propaganda,
    LeakedEvidence,
    EmergencyAlert,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BroadcastStory {
    pub id: u64,
    pub outlet: String,
    pub owner_faction: String,
    pub kind: BroadcastKind,
    pub target: String,
    pub reach: f32,
    pub day: u32,
    pub headline: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaNetwork {
    pub next_id: u64,
    pub stories: Vec<BroadcastStory>,
}

/// Story submission parameters for [`MediaNetwork::publish`].
#[derive(Clone, Debug)]
pub struct BroadcastPost<'a> {
    pub outlet: &'a str,
    pub owner: &'a str,
    pub kind: BroadcastKind,
    pub target: &'a str,
    pub reach: f32,
    pub day: u32,
    pub headline: String,
}

impl MediaNetwork {
    /// Publish a story; smear campaigns erode target government legitimacy,
    /// while leaked evidence files real dirt directly onto the trial docket.
    pub fn publish(&mut self, post: BroadcastPost<'_>, gov: Option<&mut Government>) -> u64 {
        let BroadcastPost {
            outlet,
            owner,
            kind,
            target,
            reach,
            day,
            headline,
        } = post;
        self.next_id += 1;
        let id = self.next_id;
        let r = reach.clamp(0.1, 1.0);
        if let Some(g) = gov {
            match kind {
                BroadcastKind::SmearCampaign => {
                    g.legitimacy = (g.legitimacy - 0.12 * r).max(0.05);
                }
                BroadcastKind::Propaganda if g.ruler == owner => {
                    g.legitimacy = (g.legitimacy + 0.10 * r).min(1.0);
                }
                BroadcastKind::LeakedEvidence => {
                    g.file_evidence(owner, target, LawKind::NoTheft, 0.8 + r * 0.6, false);
                    g.legitimacy = (g.legitimacy - 0.08 * r).max(0.05);
                }
                _ => {}
            }
        }
        self.stories.push(BroadcastStory {
            id,
            outlet: outlet.to_string(),
            owner_faction: owner.to_string(),
            kind,
            target: target.to_string(),
            reach: r,
            day,
            headline: headline.into(),
        });
        id
    }
}

// ---------------------------------------------------------------------------
// 2. Criminal Syndicates, Protection Rackets & Hit Contracts
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProtectionRacket {
    pub enterprise_id: u64,
    pub syndicate: String,
    pub daily_cut: u32,
    pub compliant: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HitContract {
    pub id: u64,
    pub client: String,
    pub target_name: String,
    pub reward: u32,
    pub completed_by: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UndergroundWorld {
    pub rackets: Vec<ProtectionRacket>,
    pub hits: Vec<HitContract>,
    pub next_hit_id: u64,
}

impl UndergroundWorld {
    pub fn extort_enterprise(&mut self, enterprise_id: u64, syndicate: &str, daily_cut: u32) {
        self.rackets.retain(|r| r.enterprise_id != enterprise_id);
        self.rackets.push(ProtectionRacket {
            enterprise_id,
            syndicate: syndicate.to_string(),
            daily_cut,
            compliant: true,
        });
    }

    /// Collect daily racket cuts from compliant enterprises; returns `(syndicate, credits)`.
    pub fn collect_rackets(&self) -> BTreeMap<String, u32> {
        let mut payout = BTreeMap::new();
        for r in &self.rackets {
            if r.compliant {
                *payout.entry(r.syndicate.clone()).or_default() += r.daily_cut;
            }
        }
        payout
    }

    pub fn post_hit(&mut self, client: &str, target_name: &str, reward: u32) -> u64 {
        self.next_hit_id += 1;
        let id = self.next_hit_id;
        self.hits.push(HitContract {
            id,
            client: client.to_string(),
            target_name: target_name.to_string(),
            reward,
            completed_by: None,
        });
        id
    }

    pub fn claim_hit(&mut self, hit_id: u64, assassin: &str) -> Option<u32> {
        let h = self
            .hits
            .iter_mut()
            .find(|h| h.id == hit_id && h.completed_by.is_none())?;
        h.completed_by = Some(assassin.to_string());
        Some(h.reward)
    }
}

// ---------------------------------------------------------------------------
// 3. Espionage, Sleeper Agents & Counter-Intelligence
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SleeperAgent {
    pub id: u64,
    pub handler_faction: String,
    pub infiltrated_society: String,
    pub cover_name: String,
    /// 0.0 (blown) to 1.0 (deep cover).
    pub cover: f32,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EspionageNetwork {
    pub next_id: u64,
    pub agents: Vec<SleeperAgent>,
}

impl EspionageNetwork {
    pub fn plant_sleeper(&mut self, handler: &str, society: &str, cover_name: &str) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.agents.push(SleeperAgent {
            id,
            handler_faction: handler.to_string(),
            infiltrated_society: society.to_string(),
            cover_name: cover_name.to_string(),
            cover: 0.85,
            active: true,
        });
        id
    }

    /// Active sleeper agents leak society intel into `KnowledgeLedger` each day
    /// while risking exposure during counter-intelligence sweeps.
    pub fn step_day(
        &mut self,
        seed: u64,
        day: u32,
        knowledge: &mut KnowledgeLedger,
        govs: &mut BTreeMap<String, Government>,
    ) -> Vec<String> {
        let mut caught = Vec::new();
        for a in &mut self.agents {
            if !a.active {
                continue;
            }
            knowledge.discover_society(&a.handler_faction, &a.infiltrated_society);
            if a.infiltrated_society.contains("alien") {
                knowledge.discover_alien_show(&a.handler_faction);
            }
            let sweep = salted_index(seed ^ a.id, u64::from(day), 100) as f32 / 100.0;
            a.cover = (a.cover - 0.05).max(0.0);
            if sweep > a.cover {
                a.active = false;
                caught.push(a.cover_name.clone());
                if let Some(g) = govs.get_mut(&a.infiltrated_society) {
                    g.file_evidence(
                        &a.infiltrated_society,
                        &a.handler_faction,
                        LawKind::NoContraband,
                        1.5,
                        false,
                    );
                }
            }
        }
        caught
    }
}

// ---------------------------------------------------------------------------
// 4. Procedural Diseases, Spores & Nano-Glitches (MatterProps-Driven)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VectorKind {
    Airborne,
    Waterborne,
    Contact,
    Signal,
}

impl VectorKind {
    pub const ALL: [VectorKind; 4] = [
        VectorKind::Airborne,
        VectorKind::Waterborne,
        VectorKind::Contact,
        VectorKind::Signal,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pathogen {
    pub id: u64,
    pub name: String,
    pub vector: VectorKind,
    pub infectivity: f32,
    pub severity: f32,
    pub affects_species: Option<String>,
    pub cured: bool,
}

impl Pathogen {
    /// Synthesize a procedural illness/spore/signal-bug from `seed` and ambient `MatterProps`.
    pub fn synthesize(seed: u64, ambient: MatterProps, species: Option<&str>) -> Self {
        const PREFIXES: [&str; 6] = ["Ash", "Static", "Rust", "Spore", "Hollow", "Vein"];
        const SUFFIXES: [&str; 6] = ["Fever", "Blight", "Rot", "Drift", "Cough", "Glitch"];
        let pre = PREFIXES[salted_index(seed, 1, PREFIXES.len() as u64) as usize];
        let suf = SUFFIXES[salted_index(seed, 2, SUFFIXES.len() as u64) as usize];
        let vector = if ambient.signal_emission > 0.5 {
            VectorKind::Signal
        } else if ambient.wetness > 0.5 {
            VectorKind::Waterborne
        } else {
            VectorKind::ALL[salted_index(seed, 3, VectorKind::ALL.len() as u64) as usize]
        };
        Self {
            id: salted_index(seed, 9, 1_000_000) + 1,
            name: format!("{pre} {suf}"),
            vector,
            infectivity: (0.2 + ambient.toxicity * 0.5 + ambient.wetness * 0.2).clamp(0.1, 0.95),
            severity: (0.15 + ambient.toxicity * 0.6).clamp(0.1, 0.95),
            affects_species: species.map(str::to_string),
            cured: false,
        }
    }

    pub fn can_infect(&self, target_species: &str) -> bool {
        !self.cured
            && self
                .affects_species
                .as_deref()
                .is_none_or(|s| s.eq_ignore_ascii_case(target_species))
    }
}

// ---------------------------------------------------------------------------
// 5. Procedural Ideology & Living World Chronicle
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ethos {
    Mercantile,
    Survivalist,
    Egalitarian,
    Supremacist,
    Technocrat,
    ChaosReverent,
}

impl Ethos {
    pub const ALL: [Ethos; 6] = [
        Ethos::Mercantile,
        Ethos::Survivalist,
        Ethos::Egalitarian,
        Ethos::Supremacist,
        Ethos::Technocrat,
        Ethos::ChaosReverent,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ideology {
    pub name: String,
    pub primary: Ethos,
    pub secondary: Ethos,
    pub welcomes_outsiders: bool,
    pub fears_chaos: bool,
}

impl Ideology {
    pub fn generate(seed: u64, founder: &str) -> Self {
        let p = Ethos::ALL[salted_index(seed, 1, Ethos::ALL.len() as u64) as usize];
        let s = Ethos::ALL[salted_index(seed, 2, Ethos::ALL.len() as u64) as usize];
        Self {
            name: format!("{founder} {p:?} Creed"),
            primary: p,
            secondary: s,
            welcomes_outsiders: matches!(p, Ethos::Egalitarian | Ethos::Mercantile),
            fears_chaos: p != Ethos::ChaosReverent,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChronicleEntry {
    pub day: u32,
    pub kind: String,
    pub actors: Vec<String>,
    pub summary: String,
}

/// Living Dwarf-Fortress-style history book recording real emergent events.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldChronicle {
    pub entries: Vec<ChronicleEntry>,
}

impl WorldChronicle {
    pub fn record(&mut self, day: u32, kind: &str, actors: &[&str], summary: impl Into<String>) {
        self.entries.push(ChronicleEntry {
            day,
            kind: kind.to_string(),
            actors: actors.iter().map(|s| (*s).to_string()).collect(),
            summary: summary.into(),
        });
    }

    pub fn involving(&self, actor: &str) -> Vec<&ChronicleEntry> {
        self.entries
            .iter()
            .filter(|e| e.actors.iter().any(|a| a == actor))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn society_media_syndicates_espionage_plague_ideology_and_chronicle_work_dry() {
        let mut govs = BTreeMap::new();
        govs.insert(
            "alien_network".into(),
            Government::alien_default("alien_network", "alien_network"),
        );

        // 1. Media smear & leaked evidence
        let mut media = MediaNetwork::default();
        let before_leg = govs["alien_network"].legitimacy;
        media.publish(
            BroadcastPost {
                outlet: "Underground Wire",
                owner: "player",
                kind: BroadcastKind::SmearCampaign,
                target: "alien_network",
                reach: 0.9,
                day: 1,
                headline: "Board Scandal!".into(),
            },
            govs.get_mut("alien_network"),
        );
        assert!(govs["alien_network"].legitimacy < before_leg);
        media.publish(
            BroadcastPost {
                outlet: "Underground Wire",
                owner: "player",
                kind: BroadcastKind::LeakedEvidence,
                target: "alien_network",
                reach: 0.8,
                day: 2,
                headline: "Leaked Ledger!".into(),
            },
            govs.get_mut("alien_network"),
        );
        assert!(!govs["alien_network"].docket.is_empty());

        // 2. Syndicates & hit contracts
        let mut ug = UndergroundWorld::default();
        ug.extort_enterprise(1, "player", 75);
        assert_eq!(ug.collect_rackets()["player"], 75);
        let hid = ug.post_hit("bunker_east", "Judge Vance", 600);
        assert_eq!(ug.claim_hit(hid, "player"), Some(600));

        // 3. Sleeper agents feeding KnowledgeLedger
        let mut esp = EspionageNetwork::default();
        let mut ledger = KnowledgeLedger::default();
        esp.plant_sleeper("player", "alien_network", "Mole #1");
        esp.step_day(42, 1, &mut ledger, &mut govs);
        assert!(ledger.knows_alien_show("player"));
        assert!(ledger.knows_society("player", "alien_network"));

        // 4. Procedural pathogen
        let bug = Pathogen::synthesize(
            77,
            MatterProps {
                toxicity: 0.7,
                wetness: 0.8,
                ..Default::default()
            },
            Some("human"),
        );
        assert!(bug.can_infect("human") && !bug.can_infect("alien"));

        // 5. Ideology & WorldChronicle
        let ideo = Ideology::generate(99, "Bunker East");
        assert!(ideo.name.contains("Bunker East"));
        let mut chron = WorldChronicle::default();
        chron.record(
            5,
            "takeover",
            &["player", "alien_network"],
            "Player seized the alien broadcast studio",
        );
        assert_eq!(chron.involving("player").len(), 1);
    }
}

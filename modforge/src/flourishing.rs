//! Human flourishing drives, cozy idle verbs, citizen hobbies, daily Noticeboard
//! favors, and personal memory callbacks (`Utopia Systems 1`).
//!
//! 100% DRY full player/NPC parity: Actor #1 (player) and every townsperson
//! read and write the exact same `FlourishingBoard`.

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

/// Four positive thriving drives complementary to survival needs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlourishingDrives {
    /// Mental ease and physical recovery (sitting, strolling, napping).
    pub rest: f32,
    /// Belonging and neighborly warmth (greetings, cafe chat, shared favors).
    pub community: f32,
    /// Everyday delight (coffee, music, fishing, petting animals).
    pub pleasure: f32,
    /// Meaningful contribution (hobbies, craft, completing Noticeboard favors).
    pub purpose: f32,
}

impl Default for FlourishingDrives {
    fn default() -> Self {
        Self {
            rest: 0.68,
            community: 0.62,
            pleasure: 0.64,
            purpose: 0.60,
        }
    }
}

impl FlourishingDrives {
    pub fn clamp(&mut self) {
        self.rest = self.rest.clamp(0.0, 1.0);
        self.community = self.community.clamp(0.0, 1.0);
        self.pleasure = self.pleasure.clamp(0.0, 1.0);
        self.purpose = self.purpose.clamp(0.0, 1.0);
    }

    pub fn wellbeing(&self) -> f32 {
        (self.rest + self.community + self.pleasure + self.purpose) * 0.25
    }
}

/// Shared cozy verbs available identically to the player and every NPC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CozyVerb {
    Sit,
    Coffee,
    Fish,
    Greet,
    Gift,
    PetAnimal,
    CompletedFavor,
    ReceivedHelp,
    AskedFavor(u64),
    DeclinedFavor(u64),
    ShelterTrade,
    PlayedTogether,
}

/// Deterministic everyday hobbies that give citizens organic personal routines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CitizenHobby {
    Sketching,
    Gardening,
    Chess,
    AcousticGuitar,
    Baking,
    Birdwatching,
}

impl CitizenHobby {
    pub const ALL: [CitizenHobby; 6] = [
        Self::Sketching,
        Self::Gardening,
        Self::Chess,
        Self::AcousticGuitar,
        Self::Baking,
        Self::Birdwatching,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sketching => "sketching the Plaza",
            Self::Gardening => "tending heirloom tomatoes",
            Self::Chess => "playing fountain-side chess",
            Self::AcousticGuitar => "practicing acoustic guitar",
            Self::Baking => "baking sourdough loaves",
            Self::Birdwatching => "watching songbirds by the river",
        }
    }
}

/// Deterministic hobby assignment from world seed and actor ID.
pub fn hobby_of(seed: u64, actor_id: u64) -> CitizenHobby {
    let h = (seed ^ actor_id.wrapping_mul(0x9E37_79B9_7F4A_7C15)).rotate_left(13);
    CitizenHobby::ALL[(h as usize) % CitizenHobby::ALL.len()]
}

/// A remembered positive shared moment between two actors for dialogue callbacks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersonalMemory {
    pub with_actor: u64,
    pub verb: CozyVerb,
    pub note: String,
    pub tick: u64,
}

/// Daily community favor posted on the central Plaza Noticeboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FavorKind {
    BringCoffee,
    DeliverParcel,
    WaterGarden,
    ShareRumor,
    TuneRadio,
}

impl FavorKind {
    fn topic(self) -> Option<&'static str> {
        match self {
            Self::WaterGarden => Some("watering the carrots and potatoes"),
            Self::DeliverParcel => Some("the Town Hall delivery"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoticeboardFavor {
    pub id: u64,
    pub requester_id: u64,
    pub requester_name: String,
    pub kind: FavorKind,
    pub title: String,
    pub reward_cash: i64,
    pub completed_by: Option<u64>,
}

/// Cozy home/porch decor item placeable by player or NPCs (`Utopia Life 3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HomeDecorKind {
    PottedOlive,
    ReadingLamp,
    WovenRug,
    PorchPlanter,
    CafeBistroTable,
}

impl HomeDecorKind {
    pub const ALL: [HomeDecorKind; 5] = [
        Self::PottedOlive,
        Self::ReadingLamp,
        Self::WovenRug,
        Self::PorchPlanter,
        Self::CafeBistroTable,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::PottedOlive => "Potted Olive Tree",
            Self::ReadingLamp => "Warm Porch Lantern",
            Self::WovenRug => "Mediterranean Porch Bench",
            Self::PorchPlanter => "Terracotta Olive Planter",
            Self::CafeBistroTable => "Porch Bistro Table",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlacedDecor {
    pub id: u32,
    pub kind: HomeDecorKind,
    pub pos: [f32; 3],
    pub owner_id: u64,
}

/// Community Plaza amenity upgrades funded with real materials (`Utopia Life 3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlazaAmenityKind {
    Benches,
    Lanterns,
    Planters,
    FountainMosaic,
}

impl PlazaAmenityKind {
    pub const ALL: [PlazaAmenityKind; 4] = [
        Self::Benches,
        Self::Lanterns,
        Self::Planters,
        Self::FountainMosaic,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Benches => "Plaza Limestone Benches",
            Self::Lanterns => "Warm Plaza Lanterns",
            Self::Planters => "Terracotta Olive Planters",
            Self::FountainMosaic => "Plaza Bistro Tables",
        }
    }
}

/// Extended companion pet tricks & sunlit napping (`Utopia Life 3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PetTrick {
    Sit,
    Spin,
    Fetch,
    SunNap,
}

impl PetTrick {
    pub const ALL: [PetTrick; 4] = [Self::Sit, Self::Spin, Self::Fetch, Self::SunNap];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sit => "Sit",
            Self::Spin => "Spin",
            Self::Fetch => "Fetch",
            Self::SunNap => "Sunlit Nap",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdoptedPet {
    pub name: String,
    pub owner_id: u64,
    pub bond: f32,
    pub tricks_learned: Vec<PetTrick>,
}

/// Reciprocal standing tier earned through repeated committed deeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandingTier {
    Neutral,
    Friendly,
    Trusted,
}

/// Single source of truth for flourishing drives, personal memories, favors, decor & pets.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlourishingBoard {
    pub drives: BTreeMap<u64, FlourishingDrives>,
    pub memories: BTreeMap<u64, VecDeque<PersonalMemory>>,
    pub favors: Vec<NoticeboardFavor>,
    pub last_favor_day: u32,
    pub home_decor: Vec<PlacedDecor>,
    pub plaza_amenities: BTreeMap<PlazaAmenityKind, u32>,
    pub adopted_pets: BTreeMap<String, AdoptedPet>,
    #[serde(default)]
    pub standing_deeds: BTreeMap<(u64, u64), u32>,
}

impl FlourishingBoard {
    /// A station's most recent customer says nothing about who played
    /// with the current citizen. Keep one shared result per actual pair.
    pub fn played_with(&self, citizen: u64, other: u64) -> Option<&PersonalMemory> {
        self.memories
            .get(&citizen)?
            .iter()
            .rev()
            .find(|m| m.with_actor == other && m.verb == CozyVerb::PlayedTogether)
    }

    pub fn last_greeting(&self, first: u64, second: u64) -> Option<u64> {
        [(first, second), (second, first)]
            .into_iter()
            .filter_map(|(who, other)| {
                self.memories
                    .get(&who)?
                    .iter()
                    .rev()
                    .find(|m| m.with_actor == other && matches!(m.verb, CozyVerb::Greet))
                    .map(|m| m.tick)
            })
            .max()
    }

    pub fn greet(&mut self, first: u64, second: u64, tick: u64) {
        if first == second {
            return;
        }
        // The first call writes both memories. Apply only the second person's drives next.
        self.apply_cozy_verb(first, CozyVerb::Greet, Some(second), tick);
        self.apply_cozy_verb(second, CozyVerb::Greet, None, tick);
    }

    pub fn shelter_trade(&self, recipient: u64, supplier: u64) -> Option<&PersonalMemory> {
        self.memories
            .get(&recipient)?
            .iter()
            .rev()
            .find(|m| m.with_actor == supplier && m.verb == CozyVerb::ShelterTrade)
    }

    pub fn remembers_help(&self, requester: u64, helper: u64) -> bool {
        requester != helper
            && self.memories.get(&requester).is_some_and(|events| {
                events
                    .iter()
                    .any(|m| m.with_actor == helper && matches!(m.verb, CozyVerb::ReceivedHelp))
            })
    }

    pub fn standing_deed_count(&self, recipient: u64, helper: u64) -> u32 {
        if recipient == helper {
            return 0;
        }
        let recorded = self
            .standing_deeds
            .get(&(recipient, helper))
            .copied()
            .unwrap_or(0);
        if recorded > 0 {
            recorded
        } else {
            u32::from(
                self.remembers_help(recipient, helper)
                    || self.shelter_trade(recipient, helper).is_some(),
            )
        }
    }

    pub fn standing_tier(&self, recipient: u64, helper: u64) -> StandingTier {
        if recipient == helper {
            return StandingTier::Neutral;
        }
        match self.standing_deed_count(recipient, helper) {
            0 => StandingTier::Neutral,
            1 => StandingTier::Friendly,
            _ => StandingTier::Trusted,
        }
    }

    pub fn clear_standing(&mut self, recipient: u64, offender: u64) {
        self.standing_deeds.remove(&(recipient, offender));
        if let Some(events) = self.memories.get_mut(&recipient) {
            events.retain(|m| {
                !(m.with_actor == offender
                    && matches!(
                        m.verb,
                        CozyVerb::ReceivedHelp | CozyVerb::ShelterTrade | CozyVerb::CompletedFavor
                    ))
            });
        }
    }

    pub fn relocate_standing(&mut self, from: u64, to: u64) {
        let affected: Vec<((u64, u64), u32)> = self
            .standing_deeds
            .iter()
            .filter(|&(&(a, b), _)| a == from || b == from)
            .map(|(&k, &v)| (k, v))
            .collect();
        for (old_key, count) in affected {
            self.standing_deeds.remove(&old_key);
            let new_key = (
                if old_key.0 == from { to } else { old_key.0 },
                if old_key.1 == from { to } else { old_key.1 },
            );
            if new_key.0 != new_key.1 {
                let entry = self.standing_deeds.entry(new_key).or_default();
                *entry = entry.saturating_add(count);
            }
        }
    }

    pub fn drives_mut(&mut self, actor_id: u64) -> &mut FlourishingDrives {
        self.drives.entry(actor_id).or_default()
    }

    pub fn drives_of(&self, actor_id: u64) -> FlourishingDrives {
        self.drives.get(&actor_id).copied().unwrap_or_default()
    }

    /// Apply a cozy verb identically for player or NPC and optionally record a shared memory.
    pub fn apply_cozy_verb(
        &mut self,
        actor_id: u64,
        verb: CozyVerb,
        partner_id: Option<u64>,
        tick: u64,
    ) -> FlourishingDrives {
        let d = self.drives_mut(actor_id);
        let note = match verb {
            CozyVerb::CompletedFavor
            | CozyVerb::ReceivedHelp
            | CozyVerb::ShelterTrade
            | CozyVerb::AskedFavor(_)
            | CozyVerb::DeclinedFavor(_)
            | CozyVerb::PlayedTogether => {
                // Only a real request, reply or settlement can create these memories.
                return *d;
            }
            CozyVerb::Sit => {
                d.rest += 0.18;
                d.pleasure += 0.08;
                "sat together by the Plaza fountain"
            }
            CozyVerb::Coffee => {
                d.rest += 0.12;
                d.pleasure += 0.16;
                d.community += 0.10;
                "shared an espresso at the cafe patio"
            }
            CozyVerb::Fish => {
                d.rest += 0.10;
                d.pleasure += 0.15;
                d.purpose += 0.12;
                "fished together down by the river pier"
            }
            CozyVerb::Greet => {
                d.community += 0.14;
                d.pleasure += 0.06;
                "stopped for a warm chat"
            }
            CozyVerb::Gift => {
                d.community += 0.22;
                d.pleasure += 0.12;
                d.purpose += 0.10;
                "exchanged a thoughtful gift in the Plaza"
            }
            CozyVerb::PetAnimal => {
                d.pleasure += 0.18;
                d.rest += 0.08;
                d.community += 0.06;
                "admired the town animals together"
            }
        };
        d.clamp();
        let snapshot = *d;

        if let Some(other) = partner_id
            && other != actor_id
        {
            self.record_memory(other, actor_id, verb, note, tick);
            self.record_memory(actor_id, other, verb, note, tick);
        }
        snapshot
    }

    pub fn record_memory(
        &mut self,
        speaker_id: u64,
        with_actor: u64,
        verb: CozyVerb,
        note: &str,
        tick: u64,
    ) {
        let list = self.memories.entry(speaker_id).or_default();
        // Keep one lasting meeting and favor outcome per pair. Repeated
        // chats cannot erase another person's help or repay meeting XP.
        // Active postings retain their answer until the board changes.
        let lasting = |v| {
            matches!(
                v,
                CozyVerb::Greet
                    | CozyVerb::ReceivedHelp
                    | CozyVerb::CompletedFavor
                    | CozyVerb::ShelterTrade
                    | CozyVerb::PlayedTogether
            )
        };
        let posting = |v| match v {
            CozyVerb::AskedFavor(id) | CozyVerb::DeclinedFavor(id) => Some(id),
            _ => None,
        };
        let active = |v| {
            posting(v).filter(|&id| {
                self.favors
                    .iter()
                    .any(|f| f.id == id && f.completed_by.is_none())
            })
        };
        let recent = |v| !lasting(v) && active(v).is_none();
        let mut excess = (list.iter().filter(|m| recent(m.verb)).count()
            + usize::from(recent(verb)))
        .saturating_sub(16);
        list.retain(|old| {
            if lasting(old.verb) {
                return old.with_actor != with_actor || old.verb != verb;
            }
            if let Some(id) = active(old.verb) {
                return old.with_actor != with_actor || posting(verb) != Some(id);
            }
            if excess == 0 {
                return true;
            }
            excess -= 1;
            false
        });
        list.push_back(PersonalMemory {
            with_actor,
            verb,
            note: note.to_string(),
            tick,
        });
        if speaker_id != with_actor
            && matches!(
                verb,
                CozyVerb::ReceivedHelp | CozyVerb::ShelterTrade | CozyVerb::CompletedFavor
            )
        {
            let count = self
                .standing_deeds
                .entry((speaker_id, with_actor))
                .or_default();
            *count = count.saturating_add(1);
        }
    }

    pub fn recent_memories_with(&self, speaker_id: u64, other_actor: u64) -> Vec<PersonalMemory> {
        self.memories
            .get(&speaker_id)
            .map(|list| {
                list.iter()
                    .rev()
                    .filter(|m| m.with_actor == other_actor)
                    .take(3)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Seed 3 daily Noticeboard favors from real town citizens if `day` has advanced or board is empty.
    pub fn seed_daily_favors(&mut self, seed: u64, day: u32, citizens: &[(u64, String)]) {
        if !self.favors.is_empty() && self.last_favor_day == day {
            return;
        }
        self.last_favor_day = day;
        self.favors.clear();
        const TEMPLATES: [(FavorKind, &str, i64); 5] = [
            (
                FavorKind::BringCoffee,
                "Bring a warm espresso to the Plaza bench",
                28,
            ),
            (
                FavorKind::WaterGarden,
                "Water the Community Garden carrots and potatoes",
                32,
            ),
            (
                FavorKind::DeliverParcel,
                "Drop off fresh bakery bread at Town Hall",
                35,
            ),
            (
                FavorKind::TuneRadio,
                "Tune the Plaza Radio for Golden Hour",
                24,
            ),
            (
                FavorKind::ShareRumor,
                "Check in on a neighbor along Riverfront Promenade",
                30,
            ),
        ];
        for slot in 0..3usize {
            let h = seed
                .wrapping_add((day as u64).wrapping_mul(31))
                .wrapping_add((slot as u64).wrapping_mul(0x517C_C1B7));
            // Keep the seeded mix unless the last slot would leave the
            // whole board without a request a neighbor can discuss.
            let start = (h as usize) % TEMPLATES.len();
            let need_request = slot == 2 && self.favors.iter().all(|f| f.kind.topic().is_none());
            let (kind, desc, reward) = if need_request && TEMPLATES[start].0.topic().is_none() {
                TEMPLATES
                    .iter()
                    .copied()
                    .cycle()
                    .skip((h >> 16) as usize % TEMPLATES.len())
                    .take(TEMPLATES.len())
                    .find(|(kind, ..)| kind.topic().is_some())
                    .unwrap_or(TEMPLATES[start])
            } else {
                TEMPLATES[start]
            };
            let (req_id, req_name) = if citizens.is_empty() {
                (2 + slot as u64, format!("Neighbor #{}", slot + 1))
            } else {
                let idx = ((h >> 8) as usize) % citizens.len();
                citizens[idx].clone()
            };
            self.favors.push(NoticeboardFavor {
                id: ((day as u64) << 8) | (slot as u64 + 1),
                requester_id: req_id,
                requester_name: req_name.clone(),
                kind,
                title: format!("{req_name}: {desc}"),
                reward_cash: reward,
                completed_by: None,
            });
        }
    }

    /// Only the two participants and this posting share an answer. Silence
    /// leaves the request unanswered, even when someone else does the work.
    pub fn favor_answer(&self, requester: u64, helper: u64, id: u64) -> Option<CozyVerb> {
        self.memories.get(&requester)?.iter().rev().find_map(|m| {
            (m.with_actor == helper
                && matches!(m.verb,
                CozyVerb::AskedFavor(n) | CozyVerb::DeclinedFavor(n) if n == id))
            .then_some(m.verb)
        })
    }

    pub fn discuss_favor(
        &mut self,
        requester: u64,
        helper: u64,
        id: u64,
        decline: bool,
        tick: u64,
    ) -> bool {
        if requester == helper {
            return false;
        }
        let Some(favor) = self
            .favors
            .iter()
            .find(|f| f.id == id && f.requester_id == requester && f.completed_by.is_none())
        else {
            return false;
        };
        let Some(topic) = favor.kind.topic() else {
            return false;
        };
        let (verb, note) = match (self.favor_answer(requester, helper, id), decline) {
            (None, false) => (CozyVerb::AskedFavor(id), format!("talked about {topic}")),
            (Some(CozyVerb::AskedFavor(_)), true) => (
                CozyVerb::DeclinedFavor(id),
                format!("agreed to leave {topic} to someone else"),
            ),
            _ => return false,
        };
        self.record_memory(requester, helper, verb, &note, tick);
        self.record_memory(helper, requester, verb, &note, tick);
        true
    }

    /// Complete the first matching open favor for `helper_id` (player or NPC).
    pub fn complete_favor(
        &mut self,
        favor_id: u64,
        helper_id: u64,
        tick: u64,
    ) -> Option<(i64, String)> {
        let pos = self.favors.iter().position(|f| {
            f.id == favor_id && f.requester_id != helper_id && f.completed_by.is_none()
        })?;
        self.favors[pos].completed_by = Some(helper_id);
        let reward = self.favors[pos].reward_cash;
        let req_id = self.favors[pos].requester_id;
        let title = self.favors[pos].title.clone();
        self.record_favor(req_id, helper_id, self.favors[pos].kind, tick);
        Some((reward, title))
    }

    /// Called only for a newly settled delivery. A request from an older
    /// board still belongs to its original neighbor, never today's poster.
    pub fn delivered_favor(&mut self, favor_id: u64, requester_id: u64, helper_id: u64, tick: u64) {
        if requester_id == helper_id {
            return;
        }
        if self
            .favors
            .iter()
            .any(|f| f.id == favor_id && f.requester_id == requester_id)
        {
            let _ = self.complete_favor(favor_id, helper_id, tick);
        } else {
            self.record_favor(requester_id, helper_id, FavorKind::DeliverParcel, tick);
        }
    }

    fn record_favor(&mut self, req_id: u64, helper_id: u64, kind: FavorKind, tick: u64) {
        let d = self.drives_mut(helper_id);
        d.purpose += 0.22;
        d.community += 0.18;
        d.pleasure += 0.10;
        d.clamp();
        let note = format!(
            "sorted out {}",
            kind.topic().unwrap_or("a Plaza Noticeboard favor")
        );
        self.record_memory(req_id, helper_id, CozyVerb::ReceivedHelp, &note, tick);
        self.record_memory(helper_id, req_id, CozyVerb::CompletedFavor, &note, tick);
    }

    pub fn requests_for(
        &self,
        helper: u64,
        kind: FavorKind,
    ) -> impl Iterator<Item = &NoticeboardFavor> {
        self.open_favors(kind)
            .filter(move |f| f.requester_id != helper)
    }

    pub fn open_favors(&self, kind: FavorKind) -> impl Iterator<Item = &NoticeboardFavor> {
        self.favors
            .iter()
            .filter(move |f| f.completed_by.is_none() && f.kind == kind)
    }

    pub fn next_open_favor(&self) -> Option<&NoticeboardFavor> {
        self.favors.iter().find(|f| f.completed_by.is_none())
    }

    pub fn place_home_decor(
        &mut self,
        owner_id: u64,
        kind: HomeDecorKind,
        pos: [f32; 3],
    ) -> PlacedDecor {
        let id = (self.home_decor.len() as u32) + 1;
        let item = PlacedDecor {
            id,
            kind,
            pos,
            owner_id,
        };
        self.home_decor.push(item.clone());
        let d = self.drives_mut(owner_id);
        d.rest += 0.08;
        d.pleasure += 0.10;
        d.purpose += 0.06;
        d.clamp();
        item
    }

    pub fn contribute_plaza_upgrade(&mut self, actor_id: u64, kind: PlazaAmenityKind) -> u32 {
        let tier = self.plaza_amenities.entry(kind).or_insert(0);
        *tier = tier.saturating_add(1).min(5);
        let new_tier = *tier;
        let d = self.drives_mut(actor_id);
        d.community += 0.16;
        d.purpose += 0.14;
        d.pleasure += 0.08;
        d.clamp();
        new_tier
    }

    pub fn perform_pet_trick(
        &mut self,
        actor_id: u64,
        pet_name: &str,
        trick: PetTrick,
    ) -> (f32, usize) {
        let pet = self
            .adopted_pets
            .entry(pet_name.to_string())
            .or_insert_with(|| AdoptedPet {
                name: pet_name.to_string(),
                owner_id: actor_id,
                bond: 0.25,
                tricks_learned: Vec::new(),
            });
        pet.bond = (pet.bond + 0.15).min(1.0);
        if !pet.tricks_learned.contains(&trick) {
            pet.tricks_learned.push(trick);
        }
        let bond = pet.bond;
        let learned = pet.tricks_learned.len();
        let d = self.drives_mut(actor_id);
        d.pleasure += 0.14;
        d.community += 0.08;
        if trick == PetTrick::SunNap {
            d.rest += 0.10;
        }
        d.clamp();
        (bond, learned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cozy_verbs_and_favors_work_identically_for_player_and_npcs() {
        let mut board = FlourishingBoard::default();
        let p_before = board.drives_of(1);
        let p_after = board.apply_cozy_verb(1, CozyVerb::Coffee, Some(7), 120);
        assert!(p_after.pleasure > p_before.pleasure);
        assert!(p_after.community > p_before.community);

        let npc_after = board.apply_cozy_verb(7, CozyVerb::Sit, None, 130);
        assert!(npc_after.rest > FlourishingDrives::default().rest);

        let mems = board.recent_memories_with(7, 1);
        assert_eq!(mems.len(), 1);
        assert!(mems[0].note.contains("espresso"));

        let citizens = vec![(7, "Elena".to_string()), (9, "Marco".to_string())];
        board.seed_daily_favors(42, 1, &citizens);
        assert_eq!(board.favors.len(), 3);
        let fid = board.next_open_favor().unwrap().id;
        let (reward, title) = board.complete_favor(fid, 1, 200).unwrap();
        assert!(reward >= 24);
        assert!(!title.is_empty());
        assert!(board.drives_of(1).purpose > p_after.purpose);
    }

    #[test]
    fn hobby_assignment_is_deterministic() {
        let h1 = hobby_of(777, 12);
        let h2 = hobby_of(777, 12);
        assert_eq!(h1, h2);
        assert!(!h1.label().is_empty());
    }

    #[test]
    fn utopia_life_3_decor_plaza_upgrades_and_pet_tricks_work() {
        let mut board = FlourishingBoard::default();
        let placed = board.place_home_decor(1, HomeDecorKind::PottedOlive, [1.0, 0.0, 2.0]);
        assert_eq!(placed.id, 1);
        assert_eq!(board.home_decor.len(), 1);

        let tier = board.contribute_plaza_upgrade(1, PlazaAmenityKind::Lanterns);
        assert_eq!(tier, 1);

        let (bond, learned) = board.perform_pet_trick(1, "Biscuit", PetTrick::Spin);
        assert!(bond > 0.35);
        assert_eq!(learned, 1);
    }
}

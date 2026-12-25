//! The show the aliens watch (topside-show; topside todo Show 1 to 8):
//! a channel running day and night, its viewers, their chat and vote,
//! each person's popularity, the recaps edited to tell a better story,
//! and the sponsors. Engine-free: the game feeds it what its people do
//! (each `Did` from their memory) and the alien director's ratings, and
//! draws what it says. The content (`ShowDef`) is the game's.
//!
//! Prior art: Twitch's viewer count, chat and polls; reality TV's edit
//! (UnREAL); The Hunger Games' sponsors; Big Brother's audience votes;
//! The Running Man.

use serde::{Deserialize, Serialize};

use crate::actor::ActorId;
use crate::memory::Did;
use crate::roll::salted_index;

/// What is on the channel now (topside-show "The television": "clips and
/// little commercials and little, next time on topside and last time").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Segment {
    /// The star live, over their shoulder.
    Live,
    /// A clip of something done.
    Clip,
    /// An ad for a sponsor's thing.
    Commercial,
    /// "Last time on" the show: the recap.
    LastTime,
    /// "Next time on" the show: what is coming.
    NextTime,
}

/// How the viewers take one kind of deed (`Did::kind`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reaction {
    /// The deed's kind ("killed", "hit", "ate"...).
    pub kind: String,
    /// What it does to the doer's popularity, -1 to 1.
    pub popularity: f32,
    /// How much it stirs the viewers, added to the ratings and fading.
    pub stir: f32,
    /// What the chat says, one picked.
    pub chat: Vec<String>,
}

/// A game's show, as its content holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowDef {
    /// Its name ("topside").
    pub name: String,
    /// How many watch at full ratings.
    pub audience: u32,
    /// The channel's running order, each segment and its seconds, round
    /// and round.
    pub cycle: Vec<(Segment, f32)>,
    /// How each kind of deed is taken.
    pub reactions: Vec<Reaction>,
    /// The edit: plain words and what the recap says instead.
    pub edits: Vec<(String, String)>,
    /// The episode titles, one picked for each recap.
    pub titles: Vec<String>,
    /// The things sponsors sell (the game's item names).
    pub sponsors: Vec<String>,
    /// What the chat says when it sees the star watching.
    pub watched: Vec<String>,
    /// How much of the stir is left after a second.
    pub stir_fades: f32,
    /// How many clips and chat lines are kept.
    pub keeps: usize,
}

/// One clip: what someone did, and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub tick: u64,
    pub who: ActorId,
    pub words: String,
}

/// The show's state. Saved by the game.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Show {
    pub clips: Vec<Clip>,
    pub chat: Vec<String>,
    /// Each person's popularity, -1 (hated) to 1 (a favourite).
    pub popularity: Vec<(ActorId, f32)>,
    /// How stirred the viewers are now, over the ratings.
    pub stir: f32,
    /// The last thing a commercial sold, until it turns up in loot.
    pub sponsored: Option<String>,
    /// The other channels paid for, by their show's name.
    pub tuned: Vec<String>,
}

/// The segment on at `secs` into the channel's day.
pub fn segment(def: &ShowDef, secs: f32) -> Segment {
    let round: f32 = def.cycle.iter().map(|(_, s)| *s).sum();
    if round <= 0.0 {
        return Segment::Live;
    }
    let mut at = secs.rem_euclid(round);
    for (segment, len) in &def.cycle {
        if at < *len {
            return *segment;
        }
        at -= len;
    }
    Segment::Live
}

impl Show {
    /// `who` did `did` at `tick`: the viewers react, the chat says so,
    /// and it is kept as a clip.
    pub fn saw(&mut self, def: &ShowDef, who: ActorId, did: &Did, tick: u64) {
        let Some(reaction) = def.reactions.iter().find(|r| r.kind == did.kind()) else {
            return;
        };
        let liked = self.popularity_of(who) + reaction.popularity;
        self.set_popularity(who, liked);
        self.stir += reaction.stir;
        if !reaction.chat.is_empty() {
            let line =
                &reaction.chat[salted_index(tick, who.0, reaction.chat.len() as u64) as usize];
            self.say(def, line.clone());
        }
        self.clips.push(Clip {
            tick,
            who,
            words: did.words(),
        });
        while self.clips.len() > def.keeps {
            self.clips.remove(0);
        }
    }

    /// The chat says `line`.
    pub fn say(&mut self, def: &ShowDef, line: String) {
        self.chat.push(line);
        while self.chat.len() > def.keeps {
            self.chat.remove(0);
        }
    }

    /// The chat sees the star watching them (topside-show "The viewers":
    /// "they would see that you're watching them").
    pub fn seen_watching(&mut self, def: &ShowDef, seed: u64) {
        if !def.watched.is_empty() {
            let line =
                def.watched[salted_index(seed, 0x5EE, def.watched.len() as u64) as usize].clone();
            self.say(def, line);
        }
    }

    /// A second passes: the stir fades.
    pub fn fade(&mut self, def: &ShowDef) {
        self.stir *= def.stir_fades;
    }

    /// How many watch now, from the alien director's ratings (0 to 1)
    /// and the stir.
    pub fn viewers(&self, def: &ShowDef, ratings: f32) -> u32 {
        (def.audience as f32 * (ratings + self.stir).clamp(0.0, 1.0)) as u32
    }

    /// The stir, as the director takes it into its ratings.
    pub fn ratings(&self, ratings: f32) -> f32 {
        (ratings + self.stir).clamp(0.0, 1.0)
    }

    pub fn popularity_of(&self, who: ActorId) -> f32 {
        self.popularity
            .iter()
            .find(|(w, _)| *w == who)
            .map_or(0.0, |(_, p)| *p)
    }

    pub fn set_popularity(&mut self, who: ActorId, to: f32) {
        let to = to.clamp(-1.0, 1.0);
        match self.popularity.iter_mut().find(|(w, _)| *w == who) {
            Some((_, p)) => *p = to,
            None => self.popularity.push((who, to)),
        }
    }

    /// A vote cast on another bunker's show against its people (topside-
    /// show "Other channels": "spy on them and even vote"): each of them
    /// less liked by `by`, so their storms come harder (Claude's).
    pub fn vote_against(&mut self, people: &[ActorId], by: f32) {
        for who in people {
            self.set_popularity(*who, self.popularity_of(*who) - by);
        }
    }

    /// "Last time on" the show: a title and the clips, edited to tell a
    /// better story than what happened (topside-show "What the show
    /// does" 1).
    pub fn recap(&self, def: &ShowDef, seed: u64) -> (String, Vec<String>) {
        let title = if def.titles.is_empty() {
            def.name.clone()
        } else {
            def.titles[salted_index(seed, 0x7171E, def.titles.len() as u64) as usize].clone()
        };
        let lines = self.clips.iter().map(|c| edit(def, &c.words)).collect();
        (title, lines)
    }

    /// A commercial airs: a sponsor's thing is sold, and is owed to the
    /// loot (topside-show "What the show does" 2).
    pub fn commercial(&mut self, def: &ShowDef, seed: u64) -> Option<String> {
        if def.sponsors.is_empty() {
            return None;
        }
        let item =
            def.sponsors[salted_index(seed, 0xAD, def.sponsors.len() as u64) as usize].clone();
        self.sponsored = Some(item.clone());
        Some(item)
    }
}

/// The edit: every plain phrase the recap knows a stronger word for.
pub fn edit(def: &ShowDef, words: &str) -> String {
    def.edits.iter().fold(words.to_string(), |w, (plain, cut)| {
        w.replace(plain.as_str(), cut)
    })
}

/// "Next time on" the show: what is coming, if anything is foretold.
pub fn next_time(def: &ShowDef, coming: Option<&str>) -> String {
    match coming {
        Some(what) => format!("Next time on {}: {what}", def.name),
        None => format!("Next time on {}...", def.name),
    }
}

/// How hard a storm is on someone of `popularity`: the favourites get a
/// kinder one, the hated a harder (topside-show "Popularity and playing
/// to the camera"). A factor on the storm's harm, 0.5 to 1.5.
pub fn storm_factor(popularity: f32) -> f32 {
    1.0 - 0.5 * popularity.clamp(-1.0, 1.0)
}

// ---------------------------------------------------------------------------
// Mind Game 1: player profile derived from real memory (no scripted paths)
// ---------------------------------------------------------------------------

/// The player's emergent habit profile derived purely from what they actually
/// did (`memory.done`), used to weight future realities, episodes, and echoes
/// (todo Mind Game 1; *Ender's Game* Mind Game).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MindProfile {
    pub aggression: f32,
    pub generosity: f32,
    pub builder: f32,
    pub explorer: f32,
    pub caution: f32,
    pub deeds_seen: usize,
}

impl MindProfile {
    /// Derive a normalized habit profile (0.0..=1.0 per axis) from a memory log.
    pub fn from_memory(done: &[(u64, Did)]) -> Self {
        let mut p = Self {
            deeds_seen: done.len(),
            ..Default::default()
        };
        if done.is_empty() {
            return p;
        }
        let (mut agg, mut kindness, mut bld, mut exp, mut cau) =
            (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for (_, did) in done {
            match did.kind() {
                "killed" | "hit" | "raided" => agg += 1.0,
                "gave" | "traded" | "healed" | "stocked" => kindness += 1.0,
                "built" | "crafted" | "researched" | "planted" => bld += 1.0,
                "found" | "visited" | "opened" | "took" => exp += 1.0,
                "fled" | "slept" | "hid" | "ate" | "drank" => cau += 1.0,
                _ => exp += 0.25,
            }
        }
        let scale = (done.len() as f32).max(1.0);
        p.aggression = (agg / scale).clamp(0.0, 1.0);
        p.generosity = (kindness / scale).clamp(0.0, 1.0);
        p.builder = (bld / scale).clamp(0.0, 1.0);
        p.explorer = (exp / scale).clamp(0.0, 1.0);
        p.caution = (cau / scale).clamp(0.0, 1.0);
        p
    }

    /// Dominant behavioral habit label for weighting realities & echoes.
    pub fn dominant_habit(&self) -> &'static str {
        let axes = [
            ("aggression", self.aggression),
            ("generosity", self.generosity),
            ("builder", self.builder),
            ("explorer", self.explorer),
            ("caution", self.caution),
        ];
        axes.into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or("explorer", |(name, _)| name)
    }

    /// Weight multiplier (0.5..=2.0) for a candidate reality or episode tag.
    pub fn reality_weight(&self, tag: &str) -> f32 {
        let axis = match tag {
            "conflict" | "war" | "raid" | "hunt" => self.aggression,
            "community" | "trade" | "ally" => self.generosity,
            "industry" | "fortress" | "tech" => self.builder,
            "mystery" | "ruins" | "secret" => self.explorer,
            "survival" | "storm" | "scarcity" => self.caution,
            _ => 0.25,
        };
        0.5 + 1.5 * axis.clamp(0.0, 1.0)
    }

    /// Generate a concrete world echo reflecting the player's dominant habit (Mind Game 1).
    pub fn world_echo(&self, seed: u64, shift: u32) -> WorldEcho {
        let habit = self.dominant_habit();
        let (label, kind) = match habit {
            "aggression" => ("Fortified War-Camp Echo", EchoKind::WarCamp),
            "generosity" => ("Memorial Shrine & Free Cache", EchoKind::Shrine),
            "builder" => ("Salvage Foundry Echo", EchoKind::Foundry),
            "caution" => ("Sealed Shelter Echo", EchoKind::Shelter),
            _ => ("Cryptic Signal Ruin", EchoKind::SignalRuin),
        };
        let angle = (salted_index(seed ^ u64::from(shift), 0xEC40, 360) as f32).to_radians();
        let dist = 120.0 + (salted_index(seed ^ u64::from(shift), 0xEC41, 200) as f32);
        WorldEcho {
            label: label.to_string(),
            kind,
            at: [angle.cos() * dist, angle.sin() * dist],
            mirrors_habit: habit.to_string(),
        }
    }
}

/// Kind of emergent world echo generated by the Mind Game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EchoKind {
    WarCamp,
    Shrine,
    Foundry,
    Shelter,
    SignalRuin,
}

/// A real landmark/echo placed in the world reflecting the player's past habits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldEcho {
    pub label: String,
    pub kind: EchoKind,
    pub at: [f32; 2],
    pub mirrors_habit: String,
}

// ---------------------------------------------------------------------------
// Viewers 1..3: off-screen simulated alien audience, votes, and betting
// ---------------------------------------------------------------------------

/// What an individual simulated alien viewer enjoys watching.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Taste {
    Bloodlust,
    Builder,
    Drama,
    Underdog,
    Cruelty,
    Generosity,
}

impl Taste {
    pub const ALL: [Taste; 6] = [
        Taste::Bloodlust,
        Taste::Builder,
        Taste::Drama,
        Taste::Underdog,
        Taste::Cruelty,
        Taste::Generosity,
    ];
}

/// A real bet placed by an off-screen alien viewer on a contestant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wager {
    pub target: ActorId,
    /// True = betting they survive / win; false = betting they die or fail.
    pub on_survival: bool,
    pub stake: u32,
}

/// A vote cast by a simulated alien viewer (Hunger Games / Dancing with the Stars).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoteKind {
    Sponsor,
    Torment,
    Sabotage,
    Mercy,
}

/// One simulated off-screen alien viewer entity (never rendered until the wall breaks).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewer {
    pub id: u64,
    pub handle: String,
    pub taste: Taste,
    /// 0.0 (riveted) to 1.0 (bored out of their mind).
    pub boredom: f32,
    pub favourite: Option<ActorId>,
    pub grudge: Option<ActorId>,
    pub credits: u32,
    /// High-roller alien whale who funds big bounties and tier-5 sponsor drops.
    #[serde(default)]
    pub is_whale: bool,
    /// Which bunker channel this viewer is currently watching ("player", "bunker_east", ...).
    #[serde(default)]
    pub channel: String,
    pub wager: Option<Wager>,
    pub last_vote: Option<(ActorId, VoteKind)>,
}

/// Concrete world consequence tallied from simulated alien viewer votes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VoteOutcome {
    SponsorDrop {
        target: ActorId,
        votes: u32,
    },
    WhaleDrop {
        target: ActorId,
        tier_bonus: u32,
        donor: String,
    },
    Torment {
        target: ActorId,
        votes: u32,
        severity: f32,
    },
    Bounty {
        target: ActorId,
        pool: u32,
    },
    BoredomEscalation {
        avg_boredom: f32,
    },
}

/// Summary intercepted by deep alien-signal / betting research (todo Viewers 3).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InterceptReport {
    pub active_viewers: usize,
    pub avg_boredom: f32,
    pub sponsor_votes: Vec<(ActorId, u32)>,
    pub torment_votes: Vec<(ActorId, u32)>,
    pub death_bets_pool: Vec<(ActorId, u32)>,
    pub survival_bets_pool: Vec<(ActorId, u32)>,
}

/// The off-screen simulated alien audience (todo Viewers 1..3).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Audience {
    pub viewers: Vec<Viewer>,
}

impl Audience {
    /// Deterministically populate `count` simulated alien viewers from `seed`.
    pub fn seed(seed: u64, count: usize) -> Self {
        const PREFIXES: [&str; 8] = ["zor", "vex", "krix", "mylo", "tala", "qor", "nyx", "bren"];
        const SUFFIXES: [&str; 8] = ["_prime", "_99", "_tv", "_bet", "_x", "_live", "_fan", "_07"];
        let mut viewers = Vec::with_capacity(count);
        for i in 0..count {
            let id = i as u64 + 1;
            let taste =
                Taste::ALL[salted_index(seed, id ^ 0x7A57E, Taste::ALL.len() as u64) as usize];
            let p = PREFIXES[salted_index(seed, id ^ 0x11, PREFIXES.len() as u64) as usize];
            let s = SUFFIXES[salted_index(seed, id ^ 0x22, SUFFIXES.len() as u64) as usize];
            let is_whale = salted_index(seed, id ^ 0x99A1, 10) == 0;
            let credits = if is_whale {
                1000 + (salted_index(seed, id ^ 0xC4ED, 2500) as u32)
            } else {
                50 + (salted_index(seed, id ^ 0xC4ED, 450) as u32)
            };
            viewers.push(Viewer {
                id,
                handle: format!("{p}{s}{id}"),
                taste,
                boredom: 0.25,
                favourite: None,
                grudge: None,
                credits,
                is_whale,
                channel: "player".to_string(),
                wager: None,
                last_vote: None,
            });
        }
        Self { viewers }
    }

    /// Simulated viewers witness `who` doing `did` at `tick`: each reacts by
    /// their own taste, shifting boredom, favourites, grudges, votes, and bets.
    pub fn witness(&mut self, who: ActorId, did: &Did, tick: u64) {
        let kind = did.kind();
        for v in &mut self.viewers {
            let excites = match (v.taste, kind) {
                (Taste::Bloodlust, "killed" | "hit" | "raided") => 0.35,
                (Taste::Builder, "built" | "crafted" | "researched") => 0.30,
                (Taste::Generosity, "gave" | "traded" | "healed" | "stocked") => 0.30,
                (Taste::Drama, "killed" | "stole" | "traded" | "raided") => 0.25,
                (Taste::Cruelty, "hit" | "killed" | "fled") => 0.30,
                (Taste::Underdog, "fled" | "healed" | "crafted") => 0.25,
                _ => 0.05,
            };
            v.boredom = (v.boredom - excites).clamp(0.0, 1.0);
            if excites >= 0.25 {
                if v.taste == Taste::Cruelty {
                    v.grudge = Some(who);
                    v.last_vote = Some((who, VoteKind::Torment));
                    if v.credits >= 20 {
                        v.wager = Some(Wager {
                            target: who,
                            on_survival: false,
                            stake: 20,
                        });
                    }
                } else {
                    v.favourite = Some(who);
                    v.last_vote = Some((who, VoteKind::Sponsor));
                    if v.credits >= 15 {
                        v.wager = Some(Wager {
                            target: who,
                            on_survival: true,
                            stake: 15,
                        });
                    }
                }
            } else if v.boredom > 0.7 && salted_index(tick, v.id, 4) == 0 {
                v.last_vote = Some((who, VoteKind::Sabotage));
            }
        }
    }

    /// Time passes without enough action: every viewer grows a little more bored.
    pub fn tick_boredom(&mut self, dt_secs: f32) {
        let delta = (dt_secs * 0.008).max(0.0);
        for v in &mut self.viewers {
            v.boredom = (v.boredom + delta).clamp(0.0, 1.0);
        }
    }

    pub fn avg_boredom(&self) -> f32 {
        if self.viewers.is_empty() {
            return 0.0;
        }
        self.viewers.iter().map(|v| v.boredom).sum::<f32>() / self.viewers.len() as f32
    }

    /// Viewers switch channels to whichever bunker puts on a more exciting show.
    pub fn rebalance_channels(&mut self, channel_excitement: &[(&str, f32)], tick: u64) {
        let Some((best, best_score)) = channel_excitement
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .copied()
        else {
            return;
        };
        for v in &mut self.viewers {
            if v.boredom > 0.65
                && v.channel != best
                && best_score > 0.3
                && salted_index(tick, v.id, 3) == 0
            {
                v.channel = best.to_string();
                v.boredom = (v.boredom - 0.2).max(0.1);
            }
        }
    }

    /// Count how many viewers are currently tuned to `channel`.
    pub fn viewers_on(&self, channel: &str) -> usize {
        self.viewers.iter().filter(|v| v.channel == channel).count()
    }

    /// High-risk spectacle during an active storm (Risk 1 + Risk 2): if alien
    /// cameras are NOT blacked out, bold actions at high Icarus heat excite
    /// whale viewers into dropping high-tier sponsor crates.
    pub fn witness_storm_spectacle(
        &mut self,
        who: ActorId,
        icarus_heat: f32,
        camera_blackout: bool,
        tick: u64,
    ) -> Option<VoteOutcome> {
        if camera_blackout || icarus_heat < 0.45 {
            return None;
        }
        let mut donor: Option<String> = None;
        for v in &mut self.viewers {
            v.boredom = (v.boredom - 0.35 * icarus_heat).clamp(0.0, 1.0);
            if v.is_whale && v.credits >= 200 && donor.is_none() && salted_index(tick, v.id, 3) == 0
            {
                v.credits -= 200;
                v.favourite = Some(who);
                donor = Some(v.handle.clone());
            }
        }
        donor.map(|d| VoteOutcome::WhaleDrop {
            target: who,
            tier_bonus: if icarus_heat >= 0.8 { 3 } else { 2 },
            donor: d,
        })
    }

    /// Tally simulated viewer votes into concrete world outcomes (todo Viewers 2).
    pub fn tally_votes(&self) -> Vec<VoteOutcome> {
        use std::collections::BTreeMap;
        let mut sponsor: BTreeMap<ActorId, u32> = BTreeMap::new();
        let mut torment: BTreeMap<ActorId, u32> = BTreeMap::new();
        let mut death_pool: BTreeMap<ActorId, u32> = BTreeMap::new();
        for v in &self.viewers {
            if let Some((who, kind)) = v.last_vote {
                match kind {
                    VoteKind::Sponsor | VoteKind::Mercy => *sponsor.entry(who).or_default() += 1,
                    VoteKind::Torment | VoteKind::Sabotage => *torment.entry(who).or_default() += 1,
                }
            }
            if let Some(ref w) = v.wager
                && !w.on_survival
            {
                *death_pool.entry(w.target).or_default() += w.stake;
            }
        }
        let mut out = Vec::new();
        if let Some((&target, &votes)) = sponsor.iter().max_by_key(|(_, c)| *c)
            && votes >= 3
        {
            out.push(VoteOutcome::SponsorDrop { target, votes });
        }
        if let Some((&target, &votes)) = torment.iter().max_by_key(|(_, c)| *c)
            && votes >= 3
        {
            let severity = (votes as f32 / self.viewers.len().max(1) as f32).clamp(0.1, 1.0);
            out.push(VoteOutcome::Torment {
                target,
                votes,
                severity,
            });
        }
        if let Some((&target, &pool)) = death_pool.iter().max_by_key(|(_, p)| *p)
            && pool >= 60
        {
            out.push(VoteOutcome::Bounty { target, pool });
        }
        let avg = self.avg_boredom();
        if avg >= 0.75 {
            out.push(VoteOutcome::BoredomEscalation { avg_boredom: avg });
        }
        out
    }

    /// Produce an intercepted vote + betting market report for research (todo Viewers 3).
    pub fn intercept_report(&self) -> InterceptReport {
        use std::collections::BTreeMap;
        let mut sponsor: BTreeMap<ActorId, u32> = BTreeMap::new();
        let mut torment: BTreeMap<ActorId, u32> = BTreeMap::new();
        let mut death: BTreeMap<ActorId, u32> = BTreeMap::new();
        let mut survival: BTreeMap<ActorId, u32> = BTreeMap::new();
        for v in &self.viewers {
            if let Some((who, kind)) = v.last_vote {
                match kind {
                    VoteKind::Sponsor | VoteKind::Mercy => *sponsor.entry(who).or_default() += 1,
                    VoteKind::Torment | VoteKind::Sabotage => *torment.entry(who).or_default() += 1,
                }
            }
            if let Some(ref w) = v.wager {
                if w.on_survival {
                    *survival.entry(w.target).or_default() += w.stake;
                } else {
                    *death.entry(w.target).or_default() += w.stake;
                }
            }
        }
        InterceptReport {
            active_viewers: self.viewers.len(),
            avg_boredom: self.avg_boredom(),
            sponsor_votes: sponsor.into_iter().collect(),
            torment_votes: torment.into_iter().collect(),
            death_bets_pool: death.into_iter().collect(),
            survival_bets_pool: survival.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def() -> ShowDef {
        ShowDef {
            name: "topside".into(),
            audience: 1000,
            cycle: vec![(Segment::Live, 10.0), (Segment::Commercial, 2.0)],
            reactions: vec![Reaction {
                kind: "killed".into(),
                popularity: -0.3,
                stir: 0.4,
                chat: vec!["no way".into()],
            }],
            edits: vec![("killed".into(), "murdered".into())],
            titles: vec!["Blood in the Water".into()],
            sponsors: vec!["canned food".into()],
            watched: vec!["they see us".into()],
            stir_fades: 0.5,
            keeps: 3,
        }
    }

    #[test]
    fn the_cycle_goes_round() {
        let d = def();
        assert_eq!(segment(&d, 5.0), Segment::Live);
        assert_eq!(segment(&d, 11.0), Segment::Commercial);
        assert_eq!(segment(&d, 13.0), Segment::Live);
    }

    #[test]
    fn a_killing_stirs_them_and_the_recap_lies() {
        let d = def();
        let mut show = Show::default();
        show.saw(&d, ActorId(1), &Did::Killed(ActorId(2)), 7);
        assert!(show.viewers(&d, 0.2) > d.audience / 5);
        assert!(show.popularity_of(ActorId(1)) < 0.0);
        assert_eq!(show.chat, vec!["no way".to_string()]);
        let (_, lines) = show.recap(&d, 1);
        assert!(lines[0].contains("murdered"));
        show.fade(&d);
        assert!(show.stir < 0.4);
    }

    #[test]
    fn the_hated_get_harder_storms() {
        assert!(storm_factor(1.0) < 1.0);
        assert!(storm_factor(-1.0) > 1.0);
    }

    #[test]
    fn mind_profile_weights_realities_from_memory() {
        let aggressive = MindProfile::from_memory(&[
            (1, Did::Killed(ActorId(2))),
            (2, Did::Killed(ActorId(3))),
            (3, Did::Killed(ActorId(4))),
        ]);
        assert_eq!(aggressive.dominant_habit(), "aggression");
        assert!(aggressive.reality_weight("conflict") > aggressive.reality_weight("community"));
    }

    #[test]
    fn simulated_audience_votes_bets_and_gets_bored() {
        let mut aud = Audience::seed(42, 36);
        assert_eq!(aud.viewers.len(), 36);
        aud.witness(ActorId(1), &Did::Killed(ActorId(2)), 10);
        let report = aud.intercept_report();
        assert_eq!(report.active_viewers, 36);
        assert!(!report.sponsor_votes.is_empty() || !report.torment_votes.is_empty());
        assert!(!report.death_bets_pool.is_empty() || !report.survival_bets_pool.is_empty());
        let outcomes = aud.tally_votes();
        assert!(!outcomes.is_empty());
        // Long stretch with no action drives boredom escalation.
        aud.tick_boredom(120.0);
        assert!(aud.avg_boredom() >= 0.75);
        assert!(
            aud.tally_votes()
                .iter()
                .any(|o| matches!(o, VoteOutcome::BoredomEscalation { .. }))
        );
    }
}

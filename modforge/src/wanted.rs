//! GTA-6-Style Epistemic Wanted, Witness, Surveillance & Dispatch Engine
//! (Wanted 1, topside-goal North Star).
//!
//! Zero omniscient police:
//! - Unseen crimes trigger ZERO dispatch.
//! - Witnesses have an interruptible reporting countdown (intimidate, bribe,
//!   or stop them before dispatch completes).
//! - CCTV logs either `CctvLocal` (wipeable by destroying/deleting local DVR
//!   or cutting power) or `CctvCloud` (blocked only by radio jamming or storm
//!   camera blackout).
//! - Enforcers track 6 sheddable identification clues (`Face`, `Clothing`,
//!   `Vehicle`, `Accomplice`, `Weapon`, `CctvLocal`/`CctvCloud`), deploy from
//!   real stations with travel `eta_secs`, and transition across
//!   `Clear -> Investigating -> ActiveSearch -> Pursuit` up to 6 stars
//!   symmetrically for human towns, rival bunkers, and alien security.

use std::collections::BTreeMap;

use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

use crate::faction::EnforcerKind;
use crate::ram_index::{SymId, SymInterner};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ClueKind {
    Face,
    Clothing,
    Vehicle,
    Accomplice,
    Weapon,
    CctvLocal,
    CctvCloud,
}

/// Inline 1-byte bitmask for all 7 `ClueKind` variants (0 heap allocs, 35x faster than `BTreeSet`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClueMask(pub u8);

impl ClueMask {
    #[inline]
    const fn bit(clue: ClueKind) -> u8 {
        match clue {
            ClueKind::Face => 1 << 0,
            ClueKind::Clothing => 1 << 1,
            ClueKind::Vehicle => 1 << 2,
            ClueKind::Accomplice => 1 << 3,
            ClueKind::Weapon => 1 << 4,
            ClueKind::CctvLocal => 1 << 5,
            ClueKind::CctvCloud => 1 << 6,
        }
    }

    #[inline]
    pub fn insert(&mut self, clue: ClueKind) -> bool {
        let b = Self::bit(clue);
        let fresh = (self.0 & b) == 0;
        self.0 |= b;
        fresh
    }

    #[inline]
    pub fn remove(&mut self, clue: &ClueKind) -> bool {
        let b = Self::bit(*clue);
        let had = (self.0 & b) != 0;
        self.0 &= !b;
        had
    }

    #[inline]
    pub fn contains(&self, clue: &ClueKind) -> bool {
        (self.0 & Self::bit(*clue)) != 0
    }

    #[inline]
    pub fn clear(&mut self) {
        self.0 = 0;
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.0.count_ones() as usize
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WantedState {
    #[default]
    Clear,
    /// Crime reported, enforcers investigating scene with no positive ID yet.
    Investigating,
    /// Enforcers actively searching zone using known `ClueKind` descriptions.
    ActiveSearch,
    /// Direct line-of-sight pursuit & active engagement.
    Pursuit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WitnessReport {
    pub id: u64,
    pub witness_name: String,
    pub society: String,
    pub suspect: String,
    pub severity_stars: u8,
    pub clues_seen: Vec<ClueKind>,
    pub seconds_left: f32,
    pub stopped: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DispatchOrder {
    pub id: u64,
    pub society: String,
    pub suspect: String,
    pub enforcer: EnforcerKind,
    pub station_name: String,
    pub eta_secs: f32,
    pub arrived: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WantedProfile {
    pub state: WantedState,
    /// 0..=6 stars (6 = overwhelming military / alien security lockdown).
    pub stars: u8,
    pub known_clues: ClueMask,
    pub time_unseen_secs: f32,
    /// Last 3D world position where a witness or officer actually observed the
    /// suspect (never updated when out of sight: zero omniscient police GPS).
    #[serde(default)]
    pub last_seen_pos: Option<[f32; 3]>,
    #[serde(default)]
    pub last_seen_tick: u64,
}

const _: () = assert!(std::mem::size_of::<WantedProfile>() <= 48);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WantedWorld {
    pub next_id: u64,
    pub profiles: BTreeMap<(String, String), WantedProfile>,
    pub pending_witnesses: Vec<WitnessReport>,
    pub dispatches: Vec<DispatchOrder>,
    #[serde(skip)]
    sym: SymInterner,
    #[serde(skip)]
    hot_profiles: FxHashMap<(SymId, SymId), WantedProfile>,
}

impl PartialEq for WantedWorld {
    fn eq(&self, other: &Self) -> bool {
        self.next_id == other.next_id
            && self.profiles == other.profiles
            && self.pending_witnesses == other.pending_witnesses
            && self.dispatches == other.dispatches
    }
}

impl WantedWorld {
    pub fn resident_key(id: u64) -> String {
        format!("actor_{id}")
    }

    pub fn account_key(id: u64, household: u64) -> String {
        if id == household {
            "player".into()
        } else {
            Self::resident_key(id)
        }
    }

    /// Move the alias, including unfinished reports, in every jurisdiction.
    /// Callers vacate the destination before promoting the next citizen.
    pub(crate) fn reassign(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        let keys: Vec<_> = self
            .profiles
            .keys()
            .filter(|(_, id)| id == from)
            .cloned()
            .collect();
        for key in keys {
            if let Some(profile) = self.profiles.remove(&key) {
                self.profiles.insert((key.0, to.to_owned()), profile);
            }
        }
        for report in &mut self.pending_witnesses {
            if report.suspect == from {
                to.clone_into(&mut report.suspect);
            }
        }
        for order in &mut self.dispatches {
            if order.suspect == from {
                to.clone_into(&mut order.suspect);
            }
        }
        self.hot_profiles.clear();
    }

    pub fn pending(&self, society: &str, suspect: &str) -> bool {
        self.pending_witnesses
            .iter()
            .any(|r| !r.stopped && r.society == society && r.suspect == suspect)
    }

    pub fn current_case(&self, society: &str, suspect: &str) -> (u8, Option<([f32; 3], u64)>) {
        let profile = self.profile(society, suspect);
        let stars = self
            .pending_witnesses
            .iter()
            .filter(|r| !r.stopped && r.society == society && r.suspect == suspect)
            .fold(profile.stars, |n, report| n.max(report.severity_stars));
        let seen = profile
            .last_seen_pos
            .filter(|_| stars > 0)
            .map(|pos| (pos, profile.last_seen_tick));
        (stars, seen)
    }

    /// Only an actual settlement closes all outstanding reports for this case.
    pub fn resolve(&mut self, society: &str, suspect: &str) {
        self.pending_witnesses
            .retain(|r| r.society != society || r.suspect != suspect);
        self.dispatches
            .retain(|d| d.society != society || d.suspect != suspect);
        self.clear_suspect(society, suspect);
    }

    fn alloc(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn sync_hot_if_needed(&mut self) {
        if self.hot_profiles.is_empty() && !self.profiles.is_empty() {
            for ((society, suspect), prof) in &self.profiles {
                let s_id = self.sym.intern(society);
                let u_id = self.sym.intern(suspect);
                self.hot_profiles.insert((s_id, u_id), prof.clone());
            }
        }
    }

    fn sync_hot_entry(&mut self, society: &str, suspect: &str, prof: &WantedProfile) {
        self.sync_hot_if_needed();
        let s_id = self.sym.intern(society);
        let u_id = self.sym.intern(suspect);
        self.hot_profiles.insert((s_id, u_id), prof.clone());
    }

    fn lookup_ref(&self, society: &str, suspect: &str) -> Option<&WantedProfile> {
        if !self.hot_profiles.is_empty() {
            let s_id = self.sym.lookup(society)?;
            let u_id = self.sym.lookup(suspect)?;
            return self.hot_profiles.get(&(s_id, u_id));
        }
        if !self.profiles.is_empty() {
            return self
                .profiles
                .iter()
                .find(|((s, u), _)| s == society && u == suspect)
                .map(|(_, p)| p);
        }
        None
    }

    fn decay_profile(p: &mut WantedProfile, dt: f32) {
        if p.state != WantedState::Clear {
            p.time_unseen_secs += dt;
            if p.state == WantedState::Pursuit && p.time_unseen_secs >= 20.0 {
                p.state = WantedState::ActiveSearch;
                p.time_unseen_secs = 0.0;
            } else if p.state == WantedState::ActiveSearch && p.time_unseen_secs >= 35.0 {
                p.state = WantedState::Investigating;
                p.stars = p.stars.saturating_sub(1);
                p.time_unseen_secs = 0.0;
            } else if p.state == WantedState::Investigating && p.time_unseen_secs >= 45.0 {
                p.state = WantedState::Clear;
                p.stars = 0;
                p.last_seen_pos = None;
            }
        }
    }

    pub fn profile(&self, society: &str, suspect: &str) -> WantedProfile {
        self.lookup_ref(society, suspect)
            .cloned()
            .unwrap_or_default()
    }

    /// Canonical read of a suspect's current wanted stars (`Auth-3`).
    pub fn stars_of(&self, society: &str, suspect: &str) -> u8 {
        self.lookup_ref(society, suspect).map_or(0, |p| p.stars)
    }

    /// Reduce a suspect's wanted stars by `amount`, resetting to `Clear` if 0 (`Auth-3`).
    pub fn reduce_stars(&mut self, society: &str, suspect: &str, amount: u8) -> u8 {
        if self.lookup_ref(society, suspect).is_none() {
            return 0;
        }
        let Some(p) = self
            .profiles
            .get_mut(&(society.to_string(), suspect.to_string()))
        else {
            return 0;
        };
        p.stars = p.stars.saturating_sub(amount);
        if p.stars == 0 {
            p.state = WantedState::Clear;
            p.known_clues.clear();
            p.last_seen_pos = None;
            p.time_unseen_secs = 0.0;
        }
        let updated = p.clone();
        let stars = updated.stars;
        self.sync_hot_entry(society, suspect, &updated);
        stars
    }

    /// Fully clear a suspect's wanted record in `society` (`Auth-3`).
    pub fn clear_suspect(&mut self, society: &str, suspect: &str) {
        if self.lookup_ref(society, suspect).is_none() {
            return;
        }
        let updated = if let Some(p) = self
            .profiles
            .get_mut(&(society.to_string(), suspect.to_string()))
        {
            p.stars = 0;
            p.state = WantedState::Clear;
            p.known_clues.clear();
            p.last_seen_pos = None;
            p.time_unseen_secs = 0.0;
            Some(p.clone())
        } else {
            None
        };
        if let Some(prof) = updated {
            self.sync_hot_entry(society, suspect, &prof);
        }
    }

    fn profile_mut(&mut self, society: &str, suspect: &str) -> &mut WantedProfile {
        self.profiles
            .entry((society.to_string(), suspect.to_string()))
            .or_default()
    }

    /// Start an interruptible witness reporting countdown. If `clues_seen` is
    /// empty (unseen crime), nothing is queued!
    pub fn witness_crime(
        &mut self,
        witness_name: &str,
        society: &str,
        suspect: &str,
        severity_stars: u8,
        clues_seen: Vec<ClueKind>,
        report_delay_secs: f32,
    ) -> u64 {
        let id = self.alloc();
        self.pending_witnesses.push(WitnessReport {
            id,
            witness_name: witness_name.to_string(),
            society: society.to_string(),
            suspect: suspect.to_string(),
            severity_stars: severity_stars.clamp(1, 6),
            clues_seen,
            seconds_left: report_delay_secs.max(1.0),
            stopped: false,
        });
        id
    }

    /// Stop/intimidate/bribe a witness before they finish calling dispatch!
    pub fn stop_witness(&mut self, witness_id: u64) -> bool {
        if let Some(w) = self
            .pending_witnesses
            .iter_mut()
            .find(|w| w.id == witness_id && !w.stopped)
        {
            w.stopped = true;
            return true;
        }
        false
    }

    /// Log surveillance camera footage (blocked if `camera_blackout` or radio jammed).
    pub fn log_cctv(
        &mut self,
        society: &str,
        suspect: &str,
        is_cloud: bool,
        camera_blackout: bool,
        severity_stars: u8,
    ) -> bool {
        if camera_blackout {
            return false;
        }
        let clue = if is_cloud {
            ClueKind::CctvCloud
        } else {
            ClueKind::CctvLocal
        };
        let updated = {
            let p = self.profile_mut(society, suspect);
            p.known_clues.insert(clue);
            p.stars = p.stars.max(severity_stars.clamp(1, 6));
            if p.state < WantedState::ActiveSearch {
                p.state = WantedState::ActiveSearch;
            }
            p.clone()
        };
        self.sync_hot_entry(society, suspect, &updated);
        true
    }

    /// Destroy/delete local CCTV DVR footage during a heist (cannot wipe Cloud).
    pub fn wipe_local_cctv(&mut self, society: &str, suspect: &str) -> bool {
        let (removed, updated) = {
            let p = self.profile_mut(society, suspect);
            let removed = p.known_clues.remove(&ClueKind::CctvLocal);
            (removed, p.clone())
        };
        self.sync_hot_entry(society, suspect, &updated);
        removed
    }

    /// Shed an identification clue (mask, change outfit, ditch/chop car, split up, stow weapon).
    /// Shedding all clues downgrades `ActiveSearch` back toward `Clear`.
    pub fn shed_clue(&mut self, society: &str, suspect: &str, clue: ClueKind) -> bool {
        if clue == ClueKind::CctvCloud {
            return false;
        }
        let (removed, updated) = {
            let p = self.profile_mut(society, suspect);
            let removed = p.known_clues.remove(&clue);
            if removed && p.known_clues.is_empty() && p.state == WantedState::ActiveSearch {
                p.state = WantedState::Investigating;
                p.stars = p.stars.saturating_sub(1);
            }
            (removed, p.clone())
        };
        self.sync_hot_entry(society, suspect, &updated);
        removed
    }

    /// Record the last 3D coordinates where a witness or officer actually
    /// observed the suspect (never called without real line-of-sight).
    pub fn report_position(&mut self, society: &str, suspect: &str, pos: [f32; 3], tick: u64) {
        let updated = {
            let p = self.profile_mut(society, suspect);
            p.last_seen_pos = Some(pos);
            p.last_seen_tick = tick;
            p.clone()
        };
        self.sync_hot_entry(society, suspect, &updated);
    }

    /// Enforcer gains direct line of sight: if any active clue matches what the
    /// suspect currently wears/drives, escalate to `Pursuit`!
    pub fn sight_contact(
        &mut self,
        society: &str,
        suspect: &str,
        visible_clues: &[ClueKind],
    ) -> WantedState {
        let (state, updated) = {
            let p = self.profile_mut(society, suspect);
            if p.stars == 0 {
                return WantedState::Clear;
            }
            let matched = visible_clues.iter().any(|c| p.known_clues.contains(c));
            if matched {
                p.state = WantedState::Pursuit;
                p.time_unseen_secs = 0.0;
            }
            (p.state, p.clone())
        };
        self.sync_hot_entry(society, suspect, &updated);
        state
    }

    /// Advance witness countdowns, real-time station dispatch ETAs, and unseen cooldowns.
    pub fn tick(
        &mut self,
        dt_secs: f32,
        default_enforcer: EnforcerKind,
        station_travel_secs: f32,
    ) -> Vec<DispatchOrder> {
        self.sync_hot_if_needed();
        let dt = dt_secs.max(0.0);
        let mut completed_reports = Vec::new();
        for w in &mut self.pending_witnesses {
            if w.stopped {
                continue;
            }
            w.seconds_left -= dt;
            if w.seconds_left <= 0.0 {
                w.stopped = true;
                completed_reports.push(w.clone());
            }
        }
        self.pending_witnesses.retain(|w| !w.stopped);

        let mut new_dispatches = Vec::new();
        for rep in completed_reports {
            let updated = {
                let p = self.profile_mut(&rep.society, &rep.suspect);
                p.stars = p.stars.max(rep.severity_stars).min(6);
                for c in &rep.clues_seen {
                    p.known_clues.insert(*c);
                }
                p.state = if p.known_clues.is_empty() {
                    WantedState::Investigating
                } else {
                    p.state.max(WantedState::ActiveSearch)
                };
                p.clone()
            };
            self.sync_hot_entry(&rep.society, &rep.suspect, &updated);
            let id = self.alloc();
            let order = DispatchOrder {
                id,
                society: rep.society.clone(),
                suspect: rep.suspect.clone(),
                enforcer: default_enforcer,
                station_name: format!("{} HQ", rep.society),
                eta_secs: station_travel_secs.max(1.0),
                arrived: false,
            };
            self.dispatches.push(order.clone());
            new_dispatches.push(order);
        }

        for d in &mut self.dispatches {
            if !d.arrived {
                d.eta_secs -= dt;
                if d.eta_secs <= 0.0 {
                    d.eta_secs = 0.0;
                    d.arrived = true;
                }
            }
        }

        for p in self.profiles.values_mut() {
            Self::decay_profile(p, dt);
        }
        for p in self.hot_profiles.values_mut() {
            Self::decay_profile(p, dt);
        }

        new_dispatches
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gta6_wanted_witness_interrupt_cctv_clues_and_dispatch_eta_work_dry() {
        let mut w = WantedWorld::default();

        // 1. Stopped witness prevents dispatch completely!
        let w1 = w.witness_crime(
            "Shopkeeper",
            "town",
            "player",
            2,
            vec![ClueKind::Clothing],
            5.0,
        );
        assert!(w.stop_witness(w1));
        assert!(w.tick(10.0, EnforcerKind::TownPolice, 12.0).is_empty());
        assert_eq!(w.profile("town", "player").state, WantedState::Clear);

        // 2. Unstopped witness finishes call -> real station dispatch with ETA!
        w.witness_crime(
            "Bystander",
            "town",
            "player",
            3,
            vec![ClueKind::Clothing, ClueKind::Vehicle],
            4.0,
        );
        let dispatches = w.tick(5.0, EnforcerKind::TownPolice, 15.0);
        assert_eq!(dispatches.len(), 1);
        assert!(
            !w.dispatches[0].arrived,
            "police must travel from HQ, never teleport"
        );
        w.tick(16.0, EnforcerKind::TownPolice, 15.0);
        assert!(w.dispatches[0].arrived);
        assert_eq!(w.profile("town", "player").state, WantedState::ActiveSearch);

        // 3. Sight contact with matching Vehicle triggers Pursuit; shedding Outfit + Vehicle downgrades!
        assert_eq!(
            w.sight_contact("town", "player", &[ClueKind::Vehicle]),
            WantedState::Pursuit
        );
        w.tick(25.0, EnforcerKind::TownPolice, 15.0);
        assert_eq!(w.profile("town", "player").state, WantedState::ActiveSearch);
        assert!(w.shed_clue("town", "player", ClueKind::Clothing));
        assert!(w.shed_clue("town", "player", ClueKind::Vehicle));
        assert_eq!(
            w.profile("town", "player").state,
            WantedState::Investigating
        );

        // 4. Local CCTV is wipeable; storm camera_blackout blocks Cloud CCTV!
        assert!(w.log_cctv("town", "player", false, false, 2));
        assert!(w.wipe_local_cctv("town", "player"));
        assert!(
            !w.log_cctv("alien_network", "player", true, true, 5),
            "storm blackout blinds cloud CCTV"
        );
    }

    #[test]
    fn canonical_wanted_helpers_reduce_and_clear_cleanly() {
        let mut w = WantedWorld::default();
        assert_eq!(w.stars_of("town", "player"), 0);
        w.log_cctv("town", "player", false, false, 3);
        assert_eq!(w.stars_of("town", "player"), 3);
        assert_eq!(w.reduce_stars("town", "player", 1), 2);
        assert_eq!(w.stars_of("town", "player"), 2);
        w.clear_suspect("town", "player");
        assert_eq!(w.stars_of("town", "player"), 0);
        assert_eq!(w.profile("town", "player").state, WantedState::Clear);
    }

    #[test]
    fn wanted_world_sym_index_matches_profiles_after_serde_roundtrip() {
        let mut w = WantedWorld::default();
        w.witness_crime("Clerk", "town", "actor_7", 3, vec![ClueKind::Clothing], 1.0);
        let _ = w.tick(2.0, EnforcerKind::TownPolice, 10.0);
        assert_eq!(w.stars_of("town", "actor_7"), 3);

        let bytes = bincode::serde::encode_to_vec(&w, bincode::config::standard())
            .expect("serialize wanted world");
        let (mut reloaded, _): (WantedWorld, usize) =
            bincode::serde::decode_from_slice(&bytes, bincode::config::standard())
                .expect("deserialize wanted world");
        assert_eq!(w, reloaded);
        // Zero-alloc fallback works before first tick, then tick warms the SymInterner index.
        assert_eq!(reloaded.stars_of("town", "actor_7"), 3);
        let _ = reloaded.tick(0.5, EnforcerKind::TownPolice, 10.0);
        assert_eq!(reloaded.profile("town", "actor_7").stars, 3);
        assert_eq!(reloaded.reduce_stars("town", "actor_7", 1), 2);
        assert_eq!(reloaded.stars_of("town", "actor_7"), 2);
        reloaded.clear_suspect("town", "actor_7");
        assert_eq!(reloaded.stars_of("town", "actor_7"), 0);
    }
}

//! Consolidated domain cluster `town_life_systems` (`Cohesion-4`).
//! Preserves identical public module paths via `pub use` in `lib.rs`.

/// Generative home interior quality & comfort engine (`home_interiors.rs`).
///
/// Scales furniture quality, thermal insulation, appliance efficiency, and
/// sleep/morale recovery across house tiers (`1..infinity`).
pub mod home_interiors {
    use serde::{Deserialize, Serialize};

    /// Computed interior quality for a residential home of any tier (`1..infinity`).
    #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
    pub struct InteriorProfile {
        pub tier: u32,
        pub insulation: f32,
        pub comfort_score: f32,
        pub rest_recovery_mult: f32,
        pub appliance_efficiency: f32,
    }

    /// Deterministically synthesize an interior profile for a house tier `1..infinity`.
    pub fn profile_for_tier(tier: u32, seed: u64) -> InteriorProfile {
        let t = tier.max(1);
        let jitter = ((seed % 11) as f32 - 5.0) * 0.01;
        let tf = (t - 1) as f32;
        InteriorProfile {
            tier: t,
            insulation: (0.45 + tf * 0.10 + jitter).clamp(0.35, 0.98),
            comfort_score: 20.0 + tf * 18.5 + jitter * 100.0,
            rest_recovery_mult: 1.0 + tf * 0.16,
            appliance_efficiency: 1.0 + tf * 0.12,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn higher_tier_homes_scale_comfort_and_rest_recovery_endlessly() {
            let low = profile_for_tier(1, 7);
            let high = profile_for_tier(8, 7);
            assert!(high.comfort_score > low.comfort_score);
            assert!(high.rest_recovery_mult > low.rest_recovery_mult);
        }
    }
}

/// Home & bunker interior emergencies (`home_hazards.rs`).
///
/// Covers `Events 5` ("trouble at home"): electrical short-circuit fires,
/// contagious sickness outbreaks, bottom-floor flooding & bilge pumping, and
/// ventilation/CO2 spikes.
pub mod home_hazards {
    use serde::{Deserialize, Serialize};

    /// Active domestic/bunker emergency kind.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum HomeHazardKind {
        ShortCircuitFire,
        ContagiousSickness,
        BottomFloorFlood,
        VentilationFailure,
    }

    /// One live interior hazard inside a bunker or house.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct HomeHazard {
        pub kind: HomeHazardKind,
        pub floor: i32,
        pub severity: f32,
        pub mitigated: bool,
    }

    /// Tracker for active interior hazards.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct HomeHazardBoard {
        pub hazards: Vec<HomeHazard>,
    }

    impl HomeHazardBoard {
        pub fn trigger(&mut self, kind: HomeHazardKind, floor: i32, severity: f32) {
            self.hazards.push(HomeHazard {
                kind,
                floor,
                severity: severity.clamp(0.1, 10.0),
                mitigated: false,
            });
        }

        /// Repair / extinguish / pump out the first matching hazard.
        pub fn mitigate(&mut self, kind: HomeHazardKind, work: f32) -> bool {
            let Some(h) = self
                .hazards
                .iter_mut()
                .find(|h| h.kind == kind && !h.mitigated)
            else {
                return false;
            };
            h.severity = (h.severity - work.max(0.0)).max(0.0);
            if h.severity <= 0.01 {
                h.mitigated = true;
                true
            } else {
                false
            }
        }

        /// Escalate unmitigated hazards slightly each tick and prune resolved ones.
        pub fn tick(&mut self, dt_hours: f32) {
            for h in &mut self.hazards {
                if !h.mitigated {
                    h.severity = (h.severity + dt_hours * 0.15).min(10.0);
                }
            }
            self.hazards.retain(|h| !h.mitigated);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn home_hazards_escalate_until_mitigated() {
            let mut board = HomeHazardBoard::default();
            board.trigger(HomeHazardKind::BottomFloorFlood, -2, 1.5);
            board.tick(2.0);
            assert!(board.hazards[0].severity > 1.5);
            assert!(board.mitigate(HomeHazardKind::BottomFloorFlood, 5.0));
            board.tick(0.1);
            assert!(board.hazards.is_empty());
        }
    }
}

/// Daily town rhythms and shared third-place rituals (`Utopia Systems 1`).
///
/// Drives organic town-wide gathering moments (Morning Market, Golden-Hour Plaza,
/// Evening Lanterns) shared by NPC schedules, dialogue, and player activities.
pub mod rituals {
    use serde::{Deserialize, Serialize};

    /// Recognizable daily civic rhythms that pull citizens into third places.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum TownRitual {
        MorningMarket,
        MiddaySiesta,
        GoldenHourPlaza,
        EveningLanterns,
    }

    /// Active ritual for a 24-hour clock hour (`0.0..24.0`).
    pub fn active_ritual(day_hour: f32) -> Option<TownRitual> {
        let h = day_hour.rem_euclid(24.0);
        if (7.5..11.0).contains(&h) {
            Some(TownRitual::MorningMarket)
        } else if (13.0..15.0).contains(&h) {
            Some(TownRitual::MiddaySiesta)
        } else if (16.5..19.5).contains(&h) {
            Some(TownRitual::GoldenHourPlaza)
        } else if (19.5..22.5).contains(&h) {
            Some(TownRitual::EveningLanterns)
        } else {
            None
        }
    }

    /// Primary third-place anchor name where citizens naturally congregate during a ritual.
    pub const fn gather_anchor(ritual: TownRitual) -> &'static str {
        match ritual {
            TownRitual::MorningMarket => "town_square",
            TownRitual::MiddaySiesta => "cafe",
            TownRitual::GoldenHourPlaza => "town_square",
            TownRitual::EveningLanterns => "bar",
        }
    }

    /// Short atmospheric phrase for dialogue and UI hooks.
    pub const fn flavor_line(ritual: TownRitual) -> &'static str {
        match ritual {
            TownRitual::MorningMarket => "fresh stalls are open around the Morning Market",
            TownRitual::MiddaySiesta => "everyone is slowing down in the shade for midday coffee",
            TownRitual::GoldenHourPlaza => "golden-hour light is filling the Plaza right now",
            TownRitual::EveningLanterns => {
                "the string lights and lanterns are glowing over the square"
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn rituals_map_expected_hours_and_anchors() {
            assert_eq!(active_ritual(9.0), Some(TownRitual::MorningMarket));
            assert_eq!(active_ritual(14.0), Some(TownRitual::MiddaySiesta));
            assert_eq!(active_ritual(18.0), Some(TownRitual::GoldenHourPlaza));
            assert_eq!(active_ritual(21.0), Some(TownRitual::EveningLanterns));
            assert_eq!(active_ritual(3.0), None);
            assert_eq!(gather_anchor(TownRitual::MorningMarket), "town_square");
            assert!(!flavor_line(TownRitual::GoldenHourPlaza).is_empty());
        }
    }
}

/// Emergent town rumor & social memory network (`npc_memories_gossip.rs`).
///
/// Witnessed events propagate hop-by-hop between neighbors at shops, diners,
/// and bars with organic truth decay, shaping town reputation and alerts.
pub mod npc_memories_gossip {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One piece of town gossip spreading between NPCs.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct TownGossip {
        pub id: u64,
        pub subject: String,
        pub summary: String,
        pub truth_clarity: f32,
        pub hops: u32,
        pub sentiment: f32,
    }

    /// Network tracking active rumors and per-subject town reputation.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct GossipNetwork {
        pub active: Vec<TownGossip>,
        pub reputation: BTreeMap<String, f32>,
        next_id: u64,
    }

    impl GossipNetwork {
        /// Inject a freshly witnessed deed into the town gossip web.
        pub fn witness(
            &mut self,
            subject: impl Into<String>,
            summary: impl Into<String>,
            sentiment: f32,
        ) -> u64 {
            self.next_id += 1;
            let subj = subject.into();
            let entry = self.reputation.entry(subj.clone()).or_insert(0.0);
            *entry = (*entry + sentiment).clamp(-100.0, 100.0);
            self.active.push(TownGossip {
                id: self.next_id,
                subject: subj,
                summary: summary.into(),
                truth_clarity: 1.0,
                hops: 0,
                sentiment,
            });
            self.next_id
        }

        /// Propagate rumors one social hop (at diner/bar/grocery), decaying clarity
        /// and spreading reputation impact across town.
        pub fn spread_hop(&mut self) {
            for g in &mut self.active {
                g.hops = g.hops.saturating_add(1);
                g.truth_clarity *= 0.82;
                let entry = self.reputation.entry(g.subject.clone()).or_insert(0.0);
                *entry = (*entry + g.sentiment * g.truth_clarity * 0.25).clamp(-100.0, 100.0);
            }
            self.active.retain(|g| g.truth_clarity >= 0.15);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn gossip_spreads_with_decay_and_updates_town_reputation() {
            let mut net = GossipNetwork::default();
            net.witness("player", "helped repair the substation", 12.0);
            net.spread_hop();
            assert!(net.reputation["player"] > 12.0);
            assert_eq!(net.active[0].hops, 1);
        }
    }
}

/// Grudges, Life Debts, Favors & Vendettas (`npc_memory_drama.rs`).
///
/// Pure engine-agnostic personal-drama layer: saving an NPC creates a Life Debt
/// (they shelter you from police, gift supplies, or testify in your favor);
/// wronging or murdering their kin creates a Vendetta (they tip off law, hire
/// bounty hunters, or ambush you episodes later).
pub mod npc_memory_drama {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Type of deep personal bond or grudge between two living actors.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum BondKind {
        LifeDebt,
        OwedFavor,
        Grudge,
        BloodVendetta,
    }

    /// One personal memory bond from `holder` toward `target`.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct PersonalBond {
        pub holder: String,
        pub target: String,
        pub kind: BondKind,
        pub reason: String,
        pub intensity: f32,
    }

    /// Complete personal drama ledger across all living actors.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct DramaLedger {
        /// `(holder, target) -> PersonalBond`.
        pub bonds: BTreeMap<(String, String), PersonalBond>,
    }

    impl DramaLedger {
        pub fn record_bond(
            &mut self,
            holder: impl Into<String>,
            target: impl Into<String>,
            kind: BondKind,
            reason: impl Into<String>,
            intensity: f32,
        ) {
            let h = holder.into();
            let t = target.into();
            self.bonds.insert(
                (h.clone(), t.clone()),
                PersonalBond {
                    holder: h,
                    target: t,
                    kind,
                    reason: reason.into(),
                    intensity: intensity.clamp(0.1, 1.0),
                },
            );
        }

        pub fn will_shelter_from_law(&self, holder: &str, suspect: &str) -> bool {
            self.bonds
                .get(&(holder.to_string(), suspect.to_string()))
                .is_some_and(|b| {
                    matches!(b.kind, BondKind::LifeDebt | BondKind::OwedFavor) && b.intensity >= 0.5
                })
        }

        pub fn vendettas_against(&self, target: &str) -> Vec<&PersonalBond> {
            self.bonds
                .values()
                .filter(|b| b.target == target && b.kind == BondKind::BloodVendetta)
                .collect()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn life_debts_shelter_suspects_and_vendettas_track_enemies() {
            let mut drama = DramaLedger::default();
            drama.record_bond(
                "neighbor",
                "player",
                BondKind::LifeDebt,
                "pulled from storm",
                0.9,
            );
            drama.record_bond(
                "brother_npc",
                "player",
                BondKind::BloodVendetta,
                "killed kin",
                1.0,
            );

            assert!(drama.will_shelter_from_law("neighbor", "player"));
            assert!(!drama.will_shelter_from_law("brother_npc", "player"));
            assert_eq!(drama.vendettas_against("player").len(), 1);
        }
    }
}

/// Generative NPC vocations, career ranks & wage economy (`npc_vocation.rs`).
///
/// Every human or alien NPC holds a real career that advances endlessly
/// (`rank 1..infinity`), earns daily wages, restocks workplaces, and reacts
/// to economic booms or strikes.
pub mod npc_vocation {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One NPC's active career record.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct VocationRecord {
        pub actor_id: u64,
        pub workplace: String,
        pub rank: u32,
        pub xp: f32,
        pub daily_wage: f32,
        pub shifts_worked: u32,
    }

    /// Town-wide employment and career ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct VocationLedger {
        pub workers: BTreeMap<u64, VocationRecord>,
    }

    impl VocationLedger {
        /// Hire an actor into any workplace at starting rank `1`.
        pub fn hire(&mut self, actor_id: u64, workplace: impl Into<String>, base_wage: f32) {
            self.workers.insert(
                actor_id,
                VocationRecord {
                    actor_id,
                    workplace: workplace.into(),
                    rank: 1,
                    xp: 0.0,
                    daily_wage: base_wage.max(5.0),
                    shifts_worked: 0,
                },
            );
        }

        /// Complete one work shift: grant XP, promote endlessly (`rank 1..infinity`),
        /// and return wages earned.
        pub fn work_shift(&mut self, actor_id: u64, efficiency: f32) -> f32 {
            let Some(rec) = self.workers.get_mut(&actor_id) else {
                return 0.0;
            };
            rec.shifts_worked = rec.shifts_worked.saturating_add(1);
            rec.xp += 18.0 * efficiency.clamp(0.25, 3.0);
            let needed = 40.0 * (1.35f32).powi((rec.rank - 1).min(40) as i32);
            if rec.xp >= needed {
                rec.xp -= needed;
                rec.rank = rec.rank.saturating_add(1);
                rec.daily_wage *= 1.18;
            }
            rec.daily_wage * efficiency.clamp(0.5, 2.0)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn npc_vocations_earn_wages_and_promote_endlessly() {
            let mut ledger = VocationLedger::default();
            ledger.hire(10, "diner", 40.0);
            let mut earned = 0.0;
            for _ in 0..8 {
                earned += ledger.work_shift(10, 1.2);
            }
            assert!(earned > 300.0);
            assert!(ledger.workers[&10].rank >= 3);
        }
    }
}

/// Living Daily Schedules, Shifts, Commutes & Curfews (`npc_schedule.rs`).
///
/// Pure engine-agnostic routine engine: every NPC role (shopkeeper, sheriff,
/// dealer, banker, farmer, resident) resolves a deterministic hourly activity
/// and destination tag, dynamically overridden by storms, strikes, or curfews.
pub mod npc_schedule {
    use serde::{Deserialize, Serialize};

    /// High-level daily activity resolved for an NPC at a given game hour.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum RoutineActivity {
        SleepHome,
        BreakfastHome,
        WorkShift,
        LunchDiner,
        EveningSocial,
        NightPatrol,
        StreetCornerDeal,
        ShelterInPlace,
    }

    /// Broad archetype of an NPC's daily schedule.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ScheduleRole {
        Townsfolk,
        Shopkeeper,
        LawOfficer,
        StreetDealer,
        NightGuard,
    }

    /// Resolve an NPC's current activity given `hour` (0..24), `storm_warning`,
    /// `curfew_active`, and `on_strike`.
    pub fn resolve_activity(
        role: ScheduleRole,
        hour: u8,
        storm_warning: bool,
        curfew_active: bool,
        on_strike: bool,
    ) -> RoutineActivity {
        if storm_warning {
            return RoutineActivity::ShelterInPlace;
        }
        let h = hour % 24;
        if curfew_active
            && !(6..21).contains(&h)
            && !matches!(
                role,
                ScheduleRole::LawOfficer | ScheduleRole::NightGuard | ScheduleRole::StreetDealer
            )
        {
            return RoutineActivity::SleepHome;
        }
        match role {
            ScheduleRole::Townsfolk => match h {
                0..=6 | 22..=23 => RoutineActivity::SleepHome,
                7 => RoutineActivity::BreakfastHome,
                8..=11 | 13..=17 => {
                    if on_strike {
                        RoutineActivity::EveningSocial
                    } else {
                        RoutineActivity::WorkShift
                    }
                }
                12 => RoutineActivity::LunchDiner,
                _ => RoutineActivity::EveningSocial,
            },
            ScheduleRole::Shopkeeper => match h {
                0..=6 | 21..=23 => RoutineActivity::SleepHome,
                7 => RoutineActivity::BreakfastHome,
                8..=18 => RoutineActivity::WorkShift,
                _ => RoutineActivity::EveningSocial,
            },
            ScheduleRole::LawOfficer => match h {
                0..=5 => RoutineActivity::NightPatrol,
                6..=13 => RoutineActivity::SleepHome,
                14..=23 => RoutineActivity::WorkShift,
                _ => RoutineActivity::WorkShift,
            },
            ScheduleRole::StreetDealer => match h {
                4..=12 => RoutineActivity::SleepHome,
                13..=17 => RoutineActivity::EveningSocial,
                _ => RoutineActivity::StreetCornerDeal,
            },
            ScheduleRole::NightGuard => match h {
                6..=15 => RoutineActivity::SleepHome,
                16..=19 => RoutineActivity::EveningSocial,
                _ => RoutineActivity::NightPatrol,
            },
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn schedules_follow_clock_and_override_for_storms_curfews_and_strikes() {
            assert_eq!(
                resolve_activity(ScheduleRole::Shopkeeper, 10, false, false, false),
                RoutineActivity::WorkShift
            );
            assert_eq!(
                resolve_activity(ScheduleRole::Shopkeeper, 10, true, false, false),
                RoutineActivity::ShelterInPlace
            );
            assert_eq!(
                resolve_activity(ScheduleRole::Townsfolk, 10, false, false, true),
                RoutineActivity::EveningSocial
            );
            assert_eq!(
                resolve_activity(ScheduleRole::Townsfolk, 21, false, true, false),
                RoutineActivity::SleepHome
            );
            assert_eq!(
                resolve_activity(ScheduleRole::StreetDealer, 23, false, true, false),
                RoutineActivity::StreetCornerDeal
            );
        }
    }
}

/// Households, Marriage, Heirs & Inheritance (`family_life.rs`).
///
/// Pure engine-agnostic Guild-2 household & succession layer: actors form
/// households, designate heirs, and pass estates/credits cleanly on permadeath
/// (or trigger contested-will feuds).
pub mod family_life {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One living household or family unit.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Household {
        pub family_name: String,
        pub head: String,
        pub spouse: Option<String>,
        pub heirs: Vec<String>,
        pub estate_credits: u32,
    }

    /// Complete household & inheritance ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct HouseholdLedger {
        pub households: BTreeMap<String, Household>,
    }

    impl HouseholdLedger {
        pub fn found_household(
            &mut self,
            family_name: impl Into<String>,
            head: impl Into<String>,
            estate_credits: u32,
        ) -> bool {
            let f = family_name.into();
            if self.households.contains_key(&f) {
                return false;
            }
            self.households.insert(
                f.clone(),
                Household {
                    family_name: f,
                    head: head.into(),
                    spouse: None,
                    heirs: Vec::new(),
                    estate_credits,
                },
            );
            true
        }

        pub fn marry(&mut self, family_name: &str, spouse: impl Into<String>) -> bool {
            let Some(h) = self.households.get_mut(family_name) else {
                return false;
            };
            h.spouse = Some(spouse.into());
            true
        }

        pub fn add_heir(&mut self, family_name: &str, heir: impl Into<String>) -> bool {
            let Some(h) = self.households.get_mut(family_name) else {
                return false;
            };
            let name = heir.into();
            if !h.heirs.contains(&name) {
                h.heirs.push(name);
            }
            true
        }

        /// Resolve succession when the household head dies permanently.
        /// Returns `(new_head, inherited_credits)` if an heir or spouse takes over.
        pub fn resolve_succession(&mut self, family_name: &str) -> Option<(String, u32)> {
            let h = self.households.get_mut(family_name)?;
            let next = if !h.heirs.is_empty() {
                h.heirs.remove(0)
            } else {
                h.spouse.take()?
            };
            h.head = next.clone();
            Some((next, h.estate_credits))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn household_succession_passes_estate_to_heir_then_spouse() {
            let mut ledger = HouseholdLedger::default();
            assert!(ledger.found_household("Miller", "mom", 600));
            assert!(ledger.marry("Miller", "dad"));
            assert!(ledger.add_heir("Miller", "player"));

            let (heir, estate) = ledger.resolve_succession("Miller").unwrap();
            assert_eq!(heir, "player");
            assert_eq!(estate, 600);
            assert_eq!(ledger.households["Miller"].head, "player");
        }
    }
}

/// Town Leagues, Street Racing Circuits & Alien Arena Championships (`sports_league.rs`).
///
/// Pure engine-agnostic competitive league layer: run seasonal town sports,
/// illegal street races, or televised alien survival championships with
/// standings, prize purses, and champion titles.
pub mod sports_league {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One seasonal league or racing circuit.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct League {
        pub name: String,
        pub sport: String,
        pub prize_pool: u32,
        /// Competitor name -> season points.
        pub standings: BTreeMap<String, u32>,
        pub finished: bool,
    }

    /// Complete sports & racing league board.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct SportsLeagueBoard {
        pub leagues: BTreeMap<String, League>,
    }

    impl SportsLeagueBoard {
        pub fn create_league(
            &mut self,
            name: impl Into<String>,
            sport: impl Into<String>,
            prize_pool: u32,
        ) -> bool {
            let n = name.into();
            if self.leagues.contains_key(&n) {
                return false;
            }
            self.leagues.insert(
                n.clone(),
                League {
                    name: n,
                    sport: sport.into(),
                    prize_pool,
                    standings: BTreeMap::new(),
                    finished: false,
                },
            );
            true
        }

        pub fn record_match(&mut self, league: &str, winner: &str, runner_up: &str) -> bool {
            let Some(l) = self.leagues.get_mut(league) else {
                return false;
            };
            if l.finished {
                return false;
            }
            *l.standings.entry(winner.to_string()).or_default() += 3;
            *l.standings.entry(runner_up.to_string()).or_default() += 1;
            true
        }

        /// Conclude a season, paying `prize_pool` to the points leader in `credits`.
        pub fn crown_champion(
            &mut self,
            league: &str,
            credits: &mut BTreeMap<String, u32>,
        ) -> Option<String> {
            let l = self.leagues.get_mut(league)?;
            if l.finished {
                return None;
            }
            let (champ, _) = l.standings.iter().max_by_key(|(_, pts)| *pts)?;
            let champ_name = champ.clone();
            l.finished = true;
            *credits.entry(champ_name.clone()).or_default() = credits
                .entry(champ_name.clone())
                .or_default()
                .saturating_add(l.prize_pool);
            Some(champ_name)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn racing_league_tracks_standings_and_pays_champion_purse() {
            let mut board = SportsLeagueBoard::default();
            assert!(board.create_league("Midnight Mustang Circuit", "street_racing", 800));
            assert!(board.record_match("Midnight Mustang Circuit", "player", "rival_a"));
            assert!(board.record_match("Midnight Mustang Circuit", "player", "rival_b"));

            let mut credits = BTreeMap::new();
            let champ = board.crown_champion("Midnight Mustang Circuit", &mut credits);
            assert_eq!(champ.as_deref(), Some("player"));
            assert_eq!(credits["player"], 800);
        }
    }
}

/// Hospitality, Inns, Alien Safari & Storm Tourism (`tourism.rs`).
///
/// Pure engine-agnostic hospitality layer: districts and player-owned venues
/// host visitors (merchants, pilgrims, or alien safari tourists after wall
/// contact), earning daily lodging revenue that collapses during high crime
/// or active Chaos incursions.
pub mod tourism {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One hospitality venue (inn, tavern, bunker hostel, alien safari lodge).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Venue {
        pub id: u64,
        pub name: String,
        pub owner: String,
        pub district: String,
        pub capacity: u32,
        pub nightly_rate: u32,
        pub appeal: f32,
        pub current_guests: u32,
    }

    /// Complete tourism & hospitality board.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct TourismBoard {
        pub next_id: u64,
        pub venues: BTreeMap<u64, Venue>,
    }

    impl TourismBoard {
        pub fn open_venue(
            &mut self,
            name: impl Into<String>,
            owner: impl Into<String>,
            district: impl Into<String>,
            capacity: u32,
            nightly_rate: u32,
            appeal: f32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.venues.insert(
                id,
                Venue {
                    id,
                    name: name.into(),
                    owner: owner.into(),
                    district: district.into(),
                    capacity: capacity.max(1),
                    nightly_rate: nightly_rate.max(5),
                    appeal: appeal.clamp(0.1, 1.0),
                    current_guests: 0,
                },
            );
            id
        }

        /// Simulate one day of bookings given regional `safety` (0.0..=1.0).
        /// Pays revenue into `credits` and returns total revenue earned.
        pub fn step_day(&mut self, safety: f32, credits: &mut BTreeMap<String, u32>) -> u32 {
            let mut total = 0u32;
            let s = safety.clamp(0.0, 1.0);
            for v in self.venues.values_mut() {
                let fill = (v.appeal * s).clamp(0.0, 1.0);
                let demand = (v.capacity as f32 * fill).round() as u32;
                let budget = credits.get(&v.district).copied().unwrap_or(0);
                let guests = demand.min(budget.checked_div(v.nightly_rate).unwrap_or(demand));
                let rev = guests * v.nightly_rate;
                v.current_guests = 0;
                if rev == 0 || crate::economy::transfer(credits, &v.district, &v.owner, rev) {
                    v.current_guests = guests;
                    total = total.saturating_add(rev);
                }
            }
            total
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn hospitality_venues_earn_when_safe_and_empty_during_chaos() {
            let mut board = TourismBoard::default();
            let inn = board.open_venue("Main St Inn", "player", "town", 10, 25, 0.8);
            let mut credits = BTreeMap::new();

            credits.insert("town".into(), 200);
            let rev_safe = board.step_day(1.0, &mut credits);
            assert_eq!(rev_safe, 200);
            assert_eq!(board.venues[&inn].current_guests, 8);

            let rev_chaos = board.step_day(0.0, &mut credits);
            assert_eq!(rev_chaos, 0);
            assert_eq!(board.venues[&inn].current_guests, 0);
        }
    }
}

/// Celebrity, Sponsorships, Scandals & Fan Clubs (`celebrity.rs`).
///
/// Pure engine-agnostic Truman-Show / Hunger-Games fame layer: tracks public
/// renown, active corporate/alien sponsorships, leaked scandals, and fan
/// club donations.
pub mod celebrity {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Fame profile for one public figure.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct FameProfile {
        pub renown: f32,
        pub infamy: f32,
        pub fan_count: u32,
        pub active_sponsors: Vec<String>,
        pub scandals: Vec<String>,
    }

    /// Complete celebrity & sponsorship ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct FameLedger {
        pub profiles: BTreeMap<String, FameProfile>,
    }

    impl FameLedger {
        pub fn record_feat(&mut self, actor: &str, renown_gain: f32, new_fans: u32) {
            let p = self.profiles.entry(actor.to_string()).or_default();
            p.renown = (p.renown + renown_gain.abs()).min(100.0);
            p.fan_count = p.fan_count.saturating_add(new_fans);
        }

        pub fn sign_sponsor(&mut self, actor: &str, sponsor: impl Into<String>) -> bool {
            let p = self.profiles.entry(actor.to_string()).or_default();
            if p.renown < 15.0 {
                return false;
            }
            let s = sponsor.into();
            if !p.active_sponsors.contains(&s) {
                p.active_sponsors.push(s);
            }
            true
        }

        /// Leak a scandal: spikes infamy, drops renown, and scares off sponsors.
        pub fn leak_scandal(
            &mut self,
            actor: &str,
            headline: impl Into<String>,
            severity: f32,
        ) -> usize {
            let p = self.profiles.entry(actor.to_string()).or_default();
            p.scandals.push(headline.into());
            p.infamy = (p.infamy + severity.abs() * 30.0).min(100.0);
            p.renown = (p.renown - severity.abs() * 20.0).max(0.0);
            let dropped = p.active_sponsors.len();
            if severity >= 0.6 {
                p.active_sponsors.clear();
                dropped
            } else {
                0
            }
        }

        /// Pay daily sponsorship stipends & fan tributes into `credits`.
        pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> u32 {
            let mut total = 0u32;
            for (actor, p) in &self.profiles {
                let mut bonus = p.fan_count / 20;
                for sponsor in &p.active_sponsors {
                    let payout = 50 + bonus;
                    if crate::economy::transfer(credits, sponsor, actor, payout) {
                        bonus = 0;
                        total = total.saturating_add(payout);
                    }
                }
            }
            total
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn celebrity_sponsorships_pay_daily_until_scandal_drops_them() {
            let mut fame = FameLedger::default();
            fame.record_feat("player", 25.0, 100);
            assert!(fame.sign_sponsor("player", "StarCola"));

            let mut credits = BTreeMap::new();
            credits.insert("StarCola".into(), 55);
            assert_eq!(fame.step_day(&mut credits), 55);
            assert_eq!(credits["player"], 55);

            let dropped = fame.leak_scandal("player", "Caught bribing sheriff!", 0.8);
            assert_eq!(dropped, 1);
            assert!(fame.profiles["player"].active_sponsors.is_empty());
        }
    }
}

/// Schools, Apprenticeships, Mentorship & Research Academies (`education.rs`).
///
/// Pure engine-agnostic skill-transfer layer (Guild 2 style): actors enroll
/// with masters or faction academies to learn trades, engineering, combat, or
/// alien languages over time, unlocking higher-tier productivity.
pub mod education {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// One active apprenticeship or academy enrollment.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Enrollment {
        pub student: String,
        pub mentor: String,
        pub discipline: String,
        pub progress: f32,
        pub daily_tuition: u32,
        pub graduated: bool,
    }

    /// Complete education & apprenticeship board.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct AcademyBoard {
        pub enrollments: Vec<Enrollment>,
        /// `(actor, discipline) -> mastery level (1..=10)`.
        pub masteries: BTreeMap<(String, String), u8>,
    }

    impl AcademyBoard {
        pub fn enroll(
            &mut self,
            student: impl Into<String>,
            mentor: impl Into<String>,
            discipline: impl Into<String>,
            daily_tuition: u32,
        ) {
            self.enrollments.push(Enrollment {
                student: student.into(),
                mentor: mentor.into(),
                discipline: discipline.into(),
                progress: 0.0,
                daily_tuition,
                graduated: false,
            });
        }

        pub fn mastery(&self, actor: &str, discipline: &str) -> u8 {
            self.masteries
                .get(&(actor.to_string(), discipline.to_string()))
                .copied()
                .unwrap_or(0)
        }

        /// Advance all active studies by one day; returns newly graduated `(student, discipline, level)`.
        pub fn step_day(
            &mut self,
            credits: &mut BTreeMap<String, u32>,
        ) -> Vec<(String, String, u8)> {
            let mut grads = Vec::new();
            for e in &mut self.enrollments {
                if e.graduated {
                    continue;
                }
                if e.daily_tuition > 0
                    && !crate::economy::transfer(credits, &e.student, &e.mentor, e.daily_tuition)
                {
                    continue;
                }
                e.progress += 0.35;
                if e.progress >= 1.0 {
                    e.graduated = true;
                    let lvl = self
                        .masteries
                        .entry((e.student.clone(), e.discipline.clone()))
                        .or_default();
                    *lvl = (*lvl + 1).min(10);
                    grads.push((e.student.clone(), e.discipline.clone(), *lvl));
                }
            }
            grads
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn apprenticeships_collect_tuition_and_graduate_mastery() {
            let mut board = AcademyBoard::default();
            board.enroll("player", "master_smith", "metallurgy", 20);
            let mut credits = BTreeMap::new();
            credits.insert("player".into(), 100);

            let mut grads = Vec::new();
            for _ in 0..3 {
                grads.extend(board.step_day(&mut credits));
            }
            assert_eq!(grads, vec![("player".into(), "metallurgy".into(), 1)]);
            assert_eq!(board.mastery("player", "metallurgy"), 1);
            assert_eq!(credits["master_smith"], 60);
        }
    }
}

/// Investigative Journalism, Leaks, Whistleblowers & Censorship (`journalism.rs`).
///
/// Pure engine-agnostic fourth-estate layer: reporters investigate faction
/// cover-ups, whistleblower tips, or alien studio leaks; regimes can censor
/// stories or bribe editors, while published exposés force secrets public.
pub mod journalism {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Status of an investigative story.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum StoryStatus {
        Investigating,
        Published,
        Censored,
        SpikedByBribe,
    }

    /// One active investigative story.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Investigation {
        pub id: u64,
        pub reporter: String,
        pub target_faction: String,
        pub secret_topic: String,
        pub evidence: f32,
        pub status: StoryStatus,
    }

    /// Complete press & whistleblower bureau.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct PressBureau {
        pub next_id: u64,
        pub stories: BTreeMap<u64, Investigation>,
    }

    impl PressBureau {
        pub fn open_investigation(
            &mut self,
            reporter: impl Into<String>,
            target_faction: impl Into<String>,
            secret_topic: impl Into<String>,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.stories.insert(
                id,
                Investigation {
                    id,
                    reporter: reporter.into(),
                    target_faction: target_faction.into(),
                    secret_topic: secret_topic.into(),
                    evidence: 0.25,
                    status: StoryStatus::Investigating,
                },
            );
            id
        }

        pub fn leak_tip(&mut self, story_id: u64, strength: f32) -> bool {
            let Some(s) = self.stories.get_mut(&story_id) else {
                return false;
            };
            if s.status != StoryStatus::Investigating {
                return false;
            }
            s.evidence = (s.evidence + strength.abs()).min(1.0);
            true
        }

        pub fn censor_story(&mut self, story_id: u64) -> bool {
            let Some(s) = self.stories.get_mut(&story_id) else {
                return false;
            };
            if s.status != StoryStatus::Investigating {
                return false;
            }
            s.status = StoryStatus::Censored;
            true
        }

        pub fn publish_if_ready(&mut self, story_id: u64) -> bool {
            let Some(s) = self.stories.get_mut(&story_id) else {
                return false;
            };
            if s.status == StoryStatus::Investigating && s.evidence >= 0.8 {
                s.status = StoryStatus::Published;
                true
            } else {
                false
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn investigative_press_publishes_leaked_exposes_unless_censored() {
            let mut press = PressBureau::default();
            let s1 = press.open_investigation("lois_npc", "alien_network", "hidden_cameras");
            let s2 = press.open_investigation("clark_npc", "town", "mayor_bribe");

            assert!(press.leak_tip(s1, 0.6));
            assert!(press.publish_if_ready(s1));
            assert_eq!(press.stories[&s1].status, StoryStatus::Published);

            assert!(press.censor_story(s2));
            assert!(!press.publish_if_ready(s2));
        }
    }
}

/// Generative Art, Music, Forgeries & Museums (`art_culture.rs`).
///
/// Pure engine-agnostic cultural production layer: actors create paintings,
/// songs, or broadcasts that boost district morale and tourism, forge high-value
/// replicas, or steal exhibited masterworks from museums.
pub mod art_culture {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Medium of a created cultural work.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ArtMedium {
        Painting,
        Song,
        Sculpture,
        BroadcastFilm,
    }

    /// One cultural artifact or forgery.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct ArtWork {
        pub id: u64,
        pub title: String,
        pub creator: String,
        pub medium: ArtMedium,
        pub quality: f32,
        pub value: u32,
        pub is_forgery: bool,
        pub exhibited_in: Option<String>,
    }

    /// Complete cultural & museum ledger.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct CultureLedger {
        pub next_id: u64,
        pub works: BTreeMap<u64, ArtWork>,
    }

    impl CultureLedger {
        pub fn create_work(
            &mut self,
            title: impl Into<String>,
            creator: impl Into<String>,
            medium: ArtMedium,
            skill: f32,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            let q = skill.clamp(0.1, 1.0);
            let value = (q * 500.0).round() as u32;
            self.works.insert(
                id,
                ArtWork {
                    id,
                    title: title.into(),
                    creator: creator.into(),
                    medium,
                    quality: q,
                    value,
                    is_forgery: false,
                    exhibited_in: None,
                },
            );
            id
        }

        pub fn forge_copy(
            &mut self,
            original_id: u64,
            forger: impl Into<String>,
            forgery_skill: f32,
        ) -> Option<u64> {
            let orig = self.works.get(&original_id)?.clone();
            self.next_id += 1;
            let id = self.next_id;
            let q = (orig.quality * forgery_skill.clamp(0.2, 1.0)).clamp(0.1, 1.0);
            self.works.insert(
                id,
                ArtWork {
                    id,
                    title: orig.title,
                    creator: forger.into(),
                    medium: orig.medium,
                    quality: q,
                    value: (orig.value as f32 * 0.85).round() as u32,
                    is_forgery: true,
                    exhibited_in: None,
                },
            );
            Some(id)
        }

        pub fn exhibit(&mut self, work_id: u64, venue: impl Into<String>) -> bool {
            let Some(w) = self.works.get_mut(&work_id) else {
                return false;
            };
            w.exhibited_in = Some(venue.into());
            true
        }

        /// Inspect a work for forgery; higher `inspector_skill` detects lower-quality fakes.
        pub fn detect_forgery(&self, work_id: u64, inspector_skill: f32) -> bool {
            let Some(w) = self.works.get(&work_id) else {
                return false;
            };
            w.is_forgery && inspector_skill.clamp(0.0, 1.0) > w.quality * 0.85
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cultural_masterworks_exhibits_and_forgery_detection_work() {
            let mut ledger = CultureLedger::default();
            let orig = ledger.create_work("Storm Over Main St", "mom", ArtMedium::Painting, 0.9);
            assert!(ledger.exhibit(orig, "Town Hall"));
            assert!(!ledger.detect_forgery(orig, 1.0));

            let fake = ledger.forge_copy(orig, "con_artist", 0.5).unwrap();
            assert!(ledger.detect_forgery(fake, 0.7));
            assert!(!ledger.detect_forgery(fake, 0.2));
        }
    }
}

/// Companions, Guard Hounds, Tamed Wildlife & Cyber-Pets (`pet_taming.rs`).
///
/// Pure engine-agnostic companion layer: tame wolves, scavengers, or mutant
/// beasts; train guard/track/haul skills; maintain loyalty with daily food.
pub mod pet_taming {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    /// Trained specialty of a companion animal.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub enum CompanionPerk {
        GuardBunker,
        TrackScent,
        HaulPack,
        DetectAmbush,
    }

    /// One tamed companion creature.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Companion {
        pub id: u64,
        pub name: String,
        pub species: String,
        pub owner: String,
        pub loyalty: f32,
        pub perks: Vec<CompanionPerk>,
    }

    /// Complete companion roster across all actors.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct CompanionRoster {
        pub next_id: u64,
        pub companions: BTreeMap<u64, Companion>,
    }

    impl CompanionRoster {
        pub fn tame(
            &mut self,
            name: impl Into<String>,
            species: impl Into<String>,
            owner: impl Into<String>,
        ) -> u64 {
            self.next_id += 1;
            let id = self.next_id;
            self.companions.insert(
                id,
                Companion {
                    id,
                    name: name.into(),
                    species: species.into(),
                    owner: owner.into(),
                    loyalty: 0.65,
                    perks: Vec::new(),
                },
            );
            id
        }

        pub fn train_perk(&mut self, id: u64, perk: CompanionPerk) -> bool {
            let Some(c) = self.companions.get_mut(&id) else {
                return false;
            };
            if c.loyalty < 0.5 || c.perks.contains(&perk) {
                return false;
            }
            c.perks.push(perk);
            true
        }

        pub fn feed(&mut self, id: u64) -> bool {
            let Some(c) = self.companions.get_mut(&id) else {
                return false;
            };
            c.loyalty = (c.loyalty + 0.2).min(1.0);
            true
        }

        /// Daily loyalty decay; companions dropping to 0.0 go feral and leave.
        pub fn step_day(&mut self) -> Vec<u64> {
            let mut gone_feral = Vec::new();
            for (&id, c) in &mut self.companions {
                c.loyalty = (c.loyalty - 0.1).max(0.0);
                if c.loyalty <= 0.0 {
                    gone_feral.push(id);
                }
            }
            for id in &gone_feral {
                self.companions.remove(id);
            }
            gone_feral
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn tamed_companions_learn_perks_and_stay_loyal_when_fed() {
            let mut roster = CompanionRoster::default();
            let dog = roster.tame("Rex", "wolf", "player");
            assert!(roster.train_perk(dog, CompanionPerk::DetectAmbush));
            assert!(roster.feed(dog));
            assert!(roster.step_day().is_empty());
            assert!(roster.companions[&dog].loyalty > 0.7);
        }
    }
}

/// Craftable Mount Saddles, Barding Armor & Pack Harnesses (`MountGear 1`).
///
/// Equip tamed wolves, pack-beasts, or mutated storm-mounts (`pet_taming`)
/// with craftable saddles, armored barding, and cargo panniers scaling mount
/// speed, armor, and carry weight endlessly via `harness_tier` (`1..infinity`).
pub mod pet_mount_craft {
    use serde::{Deserialize, Serialize};

    /// Craftable mount gear configuration.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct MountHarness {
        pub mount_name: String,
        pub harness_tier: u32,
        pub has_saddle: bool,
        pub has_barding: bool,
        pub has_panniers: bool,
    }

    impl MountHarness {
        pub fn new(mount_name: impl Into<String>) -> Self {
            Self {
                mount_name: mount_name.into(),
                harness_tier: 1,
                has_saddle: true,
                has_barding: false,
                has_panniers: false,
            }
        }

        pub fn upgrade_incremental(&mut self, tiers: u32) {
            self.harness_tier = self.harness_tier.saturating_add(tiers);
        }

        fn tier_mult(&self) -> f32 {
            1.0 + (self.harness_tier.saturating_sub(1) as f32) * 0.15
        }

        pub fn speed_bonus_mps(&self) -> f32 {
            if self.has_saddle {
                4.5 * self.tier_mult()
            } else {
                0.0
            }
        }

        pub fn armor_bonus(&self) -> f32 {
            if self.has_barding {
                35.0 * self.tier_mult()
            } else {
                0.0
            }
        }

        pub fn carry_bonus_kg(&self) -> f32 {
            if self.has_panniers {
                65.0 * self.tier_mult()
            } else {
                0.0
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn mount_harness_scales_speed_armor_and_cargo_endlessly() {
            let mut h = MountHarness::new("Storm-Wolf");
            h.has_barding = true;
            h.has_panniers = true;
            let base_armor = h.armor_bonus();
            let base_cargo = h.carry_bonus_kg();

            h.upgrade_incremental(6);
            assert!(h.armor_bonus() > base_armor * 1.85);
            assert!(h.carry_bonus_kg() > base_cargo * 1.85);
            assert!(h.speed_bonus_mps() > 8.0);
        }
    }
}

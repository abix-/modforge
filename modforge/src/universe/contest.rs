//! Live invitations are intentionally transient. Only a resolved round
//! can change accounts, skills and the history at a physical site.
use super::{
    UniverseSim,
    service::{DodgeCue, PracticeRound, TableMatch},
    trade::{Representative, SupplyHistory},
    work::{Recipe, WorkQueue},
};
use glam::{Vec2, Vec3, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Pool,
    Poker,
    Spar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terms {
    pub activity: Activity,
    pub history: &'static str,
    pub stake: i64,
    pub experience: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Invitation<S> {
    pub station: S,
    pub site: [i32; 3],
    pub host: u64,
    pub opponent: u64,
    pub terms: Terms,
    pub started: u64,
    pub target: Vec3,
    deadline: u64,
}

impl<S> Invitation<S> {
    pub fn current(&self, tick: u64) -> bool {
        self.started <= tick && tick <= self.deadline
    }

    pub fn includes(&self, citizen: u64) -> bool {
        self.host == citizen || self.opponent == citizen
    }
}

/// A routine shift cannot be interrupted by an invitation.
pub fn off_duty(activity: crate::npc_schedule::RoutineActivity) -> bool {
    use crate::npc_schedule::RoutineActivity::*;
    !matches!(
        activity,
        WorkShift | NightPatrol | ShelterInPlace | SleepHome
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Attendance<S> {
    pub station: S,
    pub started: u64,
    pub target: Vec3,
    pub tick: u64,
}

pub struct Turn<'a, S> {
    pub offer: Invitation<S>,
    pub host: Representative,
    pub guest: Representative,
    pub name: &'a str,
    pub position: Vec3,
    pub patron: Vec3,
    pub attendance: Option<Attendance<S>>,
    pub tick: u64,
    pub max_age: u64,
    pub now: f32,
    pub start: bool,
    pub play: Option<u64>,
    pub dodged: bool,
}

#[derive(Clone, Debug)]
pub struct Challenge<S> {
    pub invite: Invitation<S>,
    ready: Option<f32>,
    cue: Option<f32>,
    approach: Option<Vec3>,
}

pub enum Progress {
    Cancelled,
    Waiting,
    MoveCloser,
    Approaching,
    Dodge(DodgeCue),
    Aim(i32, i32),
    Reveal,
    Scored {
        net: i64,
        shots: Option<(i32, i32)>,
        hands: Option<([u8; 6], [u8; 6])>,
    },
}

impl UniverseSim {
    pub fn partner_distance(&self, first: u64, second: u64, metres: f32) -> f32 {
        SupplyHistory::familiar_distance(
            metres,
            self.flourishing.played_with(first, second).is_some(),
        )
    }

    /// Meeting and playing can happen in either order. Reputation is
    /// personal and reciprocal, independent of who was controlling a body.
    pub(super) fn recognize_partner(&mut self, first: u64, second: u64) {
        if first == second
            || self.flourishing.last_greeting(first, second).is_none()
            || self.flourishing.played_with(first, second).is_none()
        {
            return;
        }
        self.befriend(first, second);
        self.befriend(second, first);
    }

    fn finished_together(&mut self, first: u64, second: u64, activity: Activity, tick: u64) {
        let note = match activity {
            Activity::Pool => "played pool together",
            Activity::Poker => "played poker together",
            Activity::Spar => "trained together in the ring",
        };
        for (person, partner) in [(first, second), (second, first)] {
            self.flourishing.record_memory(
                person,
                partner,
                crate::flourishing::CozyVerb::PlayedTogether,
                note,
                tick,
            );
        }
        self.recognize_partner(first, second);
    }

    /// A bag drill cannot be redeemed with a station press. The caller
    /// takes the live round out of its slot before submitting the input.
    #[allow(clippy::too_many_arguments)]
    pub fn practice<K: Recipe>(
        &mut self,
        orders: &WorkQueue<K>,
        trainee: Representative,
        household: u64,
        name: &str,
        activity: &str,
        site: [i32; 3],
        round: &mut PracticeRound,
        now: f32,
        dodged: bool,
        tick: u64,
        body: &mut crate::combat::Health,
        xp: u32,
    ) -> Option<DodgeCue> {
        if body.is_dead()
            || !now.is_finite()
            || now < round.began
            || !orders.site_free(site)
            || !self.can_play(orders, trainee, 0)
            || self
                .supply_history
                .completed_at(activity, site, trainee.citizen, tick)
        {
            return None;
        }
        let cue = round.step(now, dodged);
        if cue == DodgeCue::OnTime {
            body.body.recover(100.0, false);
            let gym_tier = self.site_upgrades.effective_max_tier(
                super::site_upgrades::SiteKind::PracticeGym,
                &self.municipal_grid,
            );
            let scaled_xp = match gym_tier {
                0 => xp,
                1 => (xp.saturating_mul(125) + 50) / 100,
                _ => (xp.saturating_mul(150) + 50) / 100,
            };
            self.earned_at(
                super::service::EarnedActivity {
                    account: trainee.account,
                    household,
                    participant: (trainee.citizen, name),
                    activity,
                    site,
                    tick,
                },
                &[(crate::skill_tree::Discipline::Combat, scaled_xp)],
            );
            self.credit_service(trainee.citizen);
        }
        Some(cue)
    }

    /// Execute a timed drill for an autonomous resident through the exact same
    /// `practice` rule, `orders.site_free`, `can_play`, `Health` recovery, and
    /// `SupplyHistory` commit used by the player's live cue window.
    #[allow(clippy::too_many_arguments)]
    pub fn practice_drill<K: Recipe>(
        &mut self,
        orders: &WorkQueue<K>,
        trainee: Representative,
        household: u64,
        name: &str,
        activity: &str,
        site: [i32; 3],
        tick: u64,
        body: &mut crate::combat::Health,
        xp: u32,
    ) -> bool {
        let mut round = PracticeRound {
            began: 0.0,
            cue_at: Some(DodgeCue::WINDUP),
        };
        self.practice(
            orders,
            trainee,
            household,
            name,
            activity,
            site,
            &mut round,
            DodgeCue::WINDUP,
            true,
            tick,
            body,
            xp,
        ) == Some(DodgeCue::OnTime)
    }

    pub fn pair_available<K: Recipe>(
        &self,
        orders: &WorkQueue<K>,
        host: Representative,
        guest: Representative,
        stake: i64,
    ) -> bool {
        host.citizen != 0
            && guest.citizen != 0
            && host.citizen != guest.citizen
            && host.account != guest.account
            && self.can_play(orders, host, stake)
            && self.can_play(orders, guest, stake)
            && self.can_choose(host.account, stake)
            && self.can_choose(guest.account, stake)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn invite<S, K: Recipe>(
        &self,
        orders: &WorkQueue<K>,
        host: Representative,
        guest: Representative,
        station: S,
        site: [i32; 3],
        at: Vec3,
        patron: Vec3,
        terms: Terms,
        tick: u64,
        lifetime: u64,
    ) -> Option<Invitation<S>> {
        if !at.is_finite()
            || !patron.is_finite()
            || !orders.site_free(site)
            || (terms.activity == Activity::Spar) != (terms.stake == 0)
            || patron.distance_squared(at) > 100.0
            || (patron.y - at.y).abs() >= 2.0
            || !self.pair_available(orders, host, guest, terms.stake)
        {
            return None;
        }
        let mut side = (patron - at).xz().normalize_or_zero();
        if side == Vec2::ZERO {
            side = Vec2::X;
        }
        Some(Invitation {
            station,
            site,
            host: host.citizen,
            opponent: guest.citizen,
            terms,
            target: Vec3::new(at.x + side.x * 1.6, patron.y, at.z + side.y * 1.6),
            started: tick,
            deadline: tick.saturating_add(lifetime),
        })
    }

    /// Both actors must still be present. Take the reservation before
    /// resolving so every terminal path, including rejection, releases it.
    #[allow(clippy::too_many_arguments)]
    pub fn play<S: Copy + Eq, K: Recipe>(
        &mut self,
        slot: &mut Option<Challenge<S>>,
        orders: &WorkQueue<K>,
        turn: Turn<'_, S>,
        seed: u64,
        household: u64,
    ) -> Progress {
        let Turn {
            offer,
            host,
            guest,
            name,
            position,
            patron,
            attendance,
            tick,
            max_age,
            now,
            start,
            play,
            dodged,
        } = turn;
        let continuing = slot.is_some();
        let previous = slot.take();
        if !offer.current(tick)
            || !now.is_finite()
            || !position.is_finite()
            || !patron.is_finite()
            || !orders.site_free(offer.site)
            || !self.pair_available(orders, host, guest, offer.terms.stake)
            || host.citizen != offer.host
            || guest.citizen != offer.opponent
        {
            return Progress::Cancelled;
        }
        let mut game = match previous {
            Some(game) => game,
            None if start => Challenge {
                invite: offer,
                ready: None,
                cue: None,
                approach: None,
            },
            None => return Progress::Cancelled,
        };
        let active = game.invite;
        if active.station != offer.station
            || active.site != offer.site
            || active.terms != offer.terms
            || active.host != offer.host
            || active.opponent != offer.opponent
            || !active.current(tick)
        {
            return Progress::Cancelled;
        }
        let hold = |slot: &mut Option<Challenge<S>>, game, state| {
            *slot = Some(game);
            state
        };
        let accepted = continuing
            && attendance.is_some_and(|a| {
                a.station == active.station
                    && a.started == active.started
                    && a.target == active.target
                    && a.tick >= active.started
                    && tick.checked_sub(a.tick).is_some_and(|age| age <= max_age)
            });
        if !accepted
            || (patron.y - active.target.y).abs() > 0.6
            || patron.xz().distance_squared(active.target.xz()) >= 1.0
        {
            if game.ready.is_some() {
                return Progress::Cancelled;
            }
            return hold(slot, game, Progress::Waiting);
        }
        let began = *game.ready.get_or_insert(now);
        if now < began {
            return Progress::Cancelled;
        }
        let key = crate::ground::tile_hash(
            seed,
            (guest.citizen as i32, host.citizen as i32),
            self.completed_matches,
        );
        let terms = active.terms;
        let (outcome, shots, hands) = match terms.activity {
            Activity::Spar => {
                if position.xz().distance_squared(patron.xz()) > 9.0 {
                    if game.approach.is_some() {
                        return Progress::Cancelled;
                    }
                    game.ready = None;
                    return hold(slot, game, Progress::MoveCloser);
                }
                if let Some(from) = game.approach {
                    if from.xz().distance(patron.xz()) < 0.25 {
                        return Progress::Cancelled;
                    }
                } else {
                    let toward = (position - patron).xz().normalize_or_zero();
                    if toward == Vec2::ZERO {
                        return Progress::Cancelled;
                    }
                    game.approach = Some(patron);
                    game.invite.target = patron + Vec3::new(toward.x, 0.0, toward.y) * 1.25;
                    game.ready = None;
                    return hold(slot, game, Progress::Approaching);
                }
                let mut round = PracticeRound {
                    began,
                    cue_at: game.cue,
                };
                let cue = round.step(now, dodged);
                game.cue = round.cue_at;
                match cue {
                    DodgeCue::Wait | DodgeCue::Now => *slot = Some(game),
                    DodgeCue::OnTime => {
                        self.finished_together(host.citizen, guest.citizen, terms.activity, tick);
                        self.earned_at(
                            super::service::EarnedActivity {
                                account: host.account,
                                household,
                                participant: (guest.citizen, name),
                                activity: terms.history,
                                site: active.site,
                                tick,
                            },
                            &[(crate::skill_tree::Discipline::Combat, terms.experience)],
                        );
                    }
                    _ => {}
                }
                return Progress::Dodge(cue);
            }
            Activity::Pool => {
                let aim = (((now - began) * 0.65).fract() * 100.0).round() as i32;
                let rival = (key % 31) as i32 + 35;
                if play != Some(active.started) {
                    return hold(slot, game, Progress::Aim(aim, rival));
                }
                (
                    (rival - 50).abs().cmp(&(aim - 50).abs()),
                    Some((aim, rival)),
                    None,
                )
            }
            Activity::Poker => {
                if play != Some(active.started) {
                    return hold(slot, game, Progress::Reveal);
                }
                let (ours, theirs) = showdown(key);
                (ours.cmp(&theirs), None, Some((ours, theirs)))
            }
        };
        let matched = TableMatch {
            host,
            guest,
            guest_name: name,
            kind: terms.history,
            site: active.site,
            stake: terms.stake,
        };
        let Some(net) = self.settle_match(orders, matched, household, outcome) else {
            return Progress::Cancelled;
        };
        self.finished_together(host.citizen, guest.citizen, terms.activity, tick);
        let hall_tier = self.site_upgrades.effective_max_tier(
            super::site_upgrades::SiteKind::GameHall,
            &self.municipal_grid,
        );
        let mult = self.social_game_xp_multiplier();
        let base_xp = if terms.experience > 0 {
            terms.experience
        } else {
            15
        };
        let scaled_xp = ((base_xp as f32) * mult).round().max(1.0) as u32;
        self.earned_at(
            super::service::EarnedActivity {
                account: host.account,
                household,
                participant: (host.citizen, name),
                activity: terms.history,
                site: active.site,
                tick,
            },
            &[(crate::skill_tree::Discipline::Diplomacy, scaled_xp)],
        );
        let mood_boost = match hall_tier {
            0 => 0.04,
            1 => 0.09,
            _ => 0.15,
        };
        for person in [host.citizen, guest.citizen] {
            let d = self.flourishing.drives_mut(person);
            d.community += mood_boost;
            d.clamp();
        }
        self.completed_matches = self.completed_matches.wrapping_add(1);
        Progress::Scored { net, shots, hands }
    }
}

// Deal without replacement. A new deal requires completing the current one.
fn showdown(seed: u64) -> ([u8; 6], [u8; 6]) {
    let mut deck: [u8; 52] = std::array::from_fn(|i| i as u8);
    for i in 0..10 {
        let j = crate::ground::tile_hash(seed, (i as i32, 52), 0xCA4D) as usize % (52 - i);
        deck.swap(i, i + j);
    }
    let ours = hand(&deck[..5]);
    let theirs = hand(&deck[5..10]);
    (ours, theirs)
}

fn hand(cards: &[u8]) -> [u8; 6] {
    let mut counts = [0u8; 15];
    for card in cards {
        counts[(card % 13 + 2) as usize] += 1;
    }
    let mut ranks = [0u8; 5];
    for (slot, rank) in ranks
        .iter_mut()
        .zip((2..=14u8).rev().filter(|&r| counts[r as usize] > 0))
    {
        *slot = rank;
    }
    ranks.sort_by_key(|&r| std::cmp::Reverse((counts[r as usize], r)));
    let [a, b, c, d, e] = ranks;
    let flush = cards.iter().all(|&card| card / 13 == cards[0] / 13);
    let wheel = ranks == [14, 5, 4, 3, 2];
    if wheel || (e != 0 && a - e == 4) {
        return [
            if flush { 8 } else { 4 },
            if wheel { 5 } else { a },
            0,
            0,
            0,
            0,
        ];
    }
    let class = match (counts[a as usize], counts[b as usize]) {
        (4, _) => 7,
        (3, 2) => 6,
        _ if flush => 5,
        (3, _) => 3,
        (2, 2) => 2,
        (2, _) => 1,
        _ => 0,
    };
    [class, a, b, c, d, e]
}

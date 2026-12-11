//! The world's history before the player wakes (topside todo History 1;
//! operator, 2026-11-23: "a history of like 1 week beforehand... a
//! calculated history. We don't actually run the game. You just roll the
//! events exactly, and then the events become history"). Prior art: Dwarf
//! Fortress's world generation, which rolls its history as events over
//! its figures and sites and never runs the game; the map is then laid
//! down from what happened. Here the figures are the world's people, the
//! places where they live and go, and the events what each day did. The
//! consumer lays them down: where each ends, who died where, what was
//! taken, each in its people's memory. Every odd here is Claude's.

use crate::monument::Roll;

/// One person in the history: their id, their kind (a raider, a wolf), their
/// group (faction), and the place they start the week at (their home, an
/// index into the places).
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub id: u64,
    pub kind: String,
    pub group: Option<String>,
    pub home: usize,
}

/// What one day of the history did.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `who` went to the place and stayed.
    Moved { day: u32, who: u64, to: usize },
    /// `who` and `with` fought at the place, neither died.
    Fought { day: u32, who: u64, with: u64, at: usize },
    /// `who` was killed at the place by `by`.
    Died { day: u32, who: u64, by: u64, at: usize },
    /// `who` took something from the place, not their home.
    Took { day: u32, who: u64, at: usize },
}

/// Each day, of 1000: a living person goes to another place.
const MOVES: u64 = 250;
/// A fight ends with one dead.
const KILLS: u64 = 400;
/// A person at a place not their home takes something.
const TAKES: u64 = 350;

/// Rolls `days` days of history over the figures and `places` places, the
/// same events every time for a seed. `fights` gives, of 1000, the chance
/// that two figures meeting at a place come to blows (operator,
/// 2026-11-23: raiders are hostile by definition, scavengers and wolves
/// might be, "all of those is a chance for hostility to occur... then we
/// roll it to see what happens"). Answers every event in the order it
/// happened.
pub fn roll(figures: &[Figure], places: usize, days: u32, fights: &dyn Fn(&Figure, &Figure) -> u64, seed: u64) -> Vec<Event> {
    let mut roll = Roll::new(seed);
    let mut at: Vec<usize> = figures.iter().map(|f| f.home).collect();
    let mut alive = vec![true; figures.len()];
    let mut events = Vec::new();
    if places == 0 {
        return events;
    }
    // Every place a figure can be: the rolled ones, and any home past them.
    let size = at.iter().copied().max().map_or(places, |home| places.max(home + 1));
    let mut by_place: Vec<Vec<usize>> = vec![Vec::new(); size];
    for day in 0..days {
        for (i, f) in figures.iter().enumerate() {
            if alive[i] && roll.chance(MOVES) {
                let to = roll.next(places as u64) as usize;
                if to != at[i] {
                    at[i] = to;
                    events.push(Event::Moved { day, who: f.id, to });
                }
            }
        }
        // Who is at each place, in order: a pair meets only where both
        // are, taken in the same order as every pair would be (i, then
        // each j after it), so the rolls fall the same.
        for here in by_place.iter_mut() {
            here.clear();
        }
        for (i, place) in at.iter().enumerate() {
            by_place[*place].push(i);
        }
        for i in 0..figures.len() {
            let here = &by_place[at[i]];
            let after = here.partition_point(|&k| k <= i);
            for &j in &here[after..] {
                if !(alive[i] && alive[j]) {
                    continue;
                }
                let (a, b) = (&figures[i], &figures[j]);
                if !roll.chance(fights(a, b)) {
                    continue;
                }
                if roll.chance(KILLS) {
                    let (dead, killer) = if roll.chance(500) { (j, i) } else { (i, j) };
                    alive[dead] = false;
                    events.push(Event::Died { day, who: figures[dead].id, by: figures[killer].id, at: at[i] });
                } else {
                    events.push(Event::Fought { day, who: a.id, with: b.id, at: at[i] });
                }
            }
        }
        for (i, f) in figures.iter().enumerate() {
            if alive[i] && at[i] != f.home && roll.chance(TAKES) {
                events.push(Event::Took { day, who: f.id, at: at[i] });
            }
        }
    }
    events
}

/// Where each figure is when the history ends: its last move, else home.
pub fn ends_at(figures: &[Figure], events: &[Event]) -> Vec<usize> {
    figures
        .iter()
        .map(|f| {
            events
                .iter()
                .rev()
                .find_map(|e| match e {
                    Event::Moved { who, to, .. } if *who == f.id => Some(*to),
                    _ => None,
                })
                .unwrap_or(f.home)
        })
        .collect()
}

/// Relationship category derived purely from calculated 7-day history events (`NPC-Individuality 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TieKind {
    Neighbor,
    Rival,
    CoWorker,
    SharedCrisis,
}

/// One real historical tie connecting two figures from calculated pre-wake events (`NPC-Individuality 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SocialTie {
    pub other: u64,
    pub day: u32,
    pub place: usize,
    pub kind: TieKind,
}

/// Derive real social ties and shared memories for every figure directly from `history::roll` events.
pub fn derive_social_ties(figures: &[Figure], events: &[Event]) -> Vec<(u64, SocialTie)> {
    let mut ties = Vec::new();
    for (i, a) in figures.iter().enumerate() {
        for b in &figures[i + 1..] {
            if a.home == b.home {
                ties.push((a.id, SocialTie { other: b.id, day: 0, place: a.home, kind: TieKind::Neighbor }));
                ties.push((b.id, SocialTie { other: a.id, day: 0, place: a.home, kind: TieKind::Neighbor }));
            }
        }
    }
    let mut visited: Vec<(u32, usize, u64)> = Vec::new();
    for ev in events {
        match *ev {
            Event::Fought { day, who, with, at } => {
                ties.push((who, SocialTie { other: with, day, place: at, kind: TieKind::Rival }));
                ties.push((with, SocialTie { other: who, day, place: at, kind: TieKind::Rival }));
            }
            Event::Died { day, who, by, at } => {
                ties.push((by, SocialTie { other: who, day, place: at, kind: TieKind::SharedCrisis }));
            }
            Event::Moved { day, who, to } => {
                for &(prev_day, prev_to, prev_who) in &visited {
                    if prev_day == day && prev_to == to && prev_who != who {
                        ties.push((who, SocialTie { other: prev_who, day, place: to, kind: TieKind::CoWorker }));
                        ties.push((prev_who, SocialTie { other: who, day, place: to, kind: TieKind::CoWorker }));
                    }
                }
                visited.push((day, to, who));
            }
            Event::Took { .. } => {}
        }
    }
    ties
}

/// Render a short diegetic memory clause from a calculated `SocialTie` for dialogue voice injection.
pub fn summarize_tie_memory(tie: &SocialTie) -> String {
    match tie.kind {
        TieKind::Neighbor => format!("lived on the same block at lot {}", tie.place),
        TieKind::Rival => format!("still sore after a scuffle at lot {} on day {}", tie.place, tie.day + 1),
        TieKind::CoWorker => format!("crossed paths at lot {} on day {}", tie.place, tie.day + 1),
        TieKind::SharedCrisis => format!("saw trouble at lot {} on day {}", tie.place, tie.day + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_social_ties_extracts_neighbors_rivals_and_coworkers_from_history() {
        let figs = vec![
            Figure { id: 1, kind: "citizen".into(), group: Some("town".into()), home: 0 },
            Figure { id: 2, kind: "citizen".into(), group: Some("town".into()), home: 0 },
            Figure { id: 3, kind: "raider".into(), group: Some("raiders".into()), home: 2 },
        ];
        let events = vec![
            Event::Moved { day: 1, who: 1, to: 1 },
            Event::Moved { day: 1, who: 2, to: 1 },
            Event::Fought { day: 2, who: 1, with: 3, at: 1 },
        ];
        let ties = derive_social_ties(&figs, &events);
        assert!(ties.iter().any(|(a, t)| *a == 1 && t.kind == TieKind::Neighbor && t.other == 2));
        assert!(ties.iter().any(|(a, t)| *a == 1 && t.kind == TieKind::CoWorker && t.other == 2));
        assert!(ties.iter().any(|(a, t)| *a == 1 && t.kind == TieKind::Rival && t.other == 3));
        let summary = summarize_tie_memory(&SocialTie { other: 3, day: 2, place: 1, kind: TieKind::Rival });
        assert!(summary.contains("day 3"));
    }
}

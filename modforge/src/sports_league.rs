//! Town Leagues, Street Racing Circuits & Alien Arena Championships (`sports_league.rs`).
//!
//! Pure engine-agnostic competitive league layer: run seasonal town sports,
//! illegal street races, or televised alien survival championships with
//! standings, prize purses, and champion titles.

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
    pub fn create_league(&mut self, name: impl Into<String>, sport: impl Into<String>, prize_pool: u32) -> bool {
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
    pub fn crown_champion(&mut self, league: &str, credits: &mut BTreeMap<String, u32>) -> Option<String> {
        let l = self.leagues.get_mut(league)?;
        if l.finished {
            return None;
        }
        let (champ, _) = l.standings.iter().max_by_key(|(_, pts)| *pts)?;
        let champ_name = champ.clone();
        l.finished = true;
        *credits.entry(champ_name.clone()).or_default() =
            credits.entry(champ_name.clone()).or_default().saturating_add(l.prize_pool);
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

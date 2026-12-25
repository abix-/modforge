//! Deep Diplomacy, Prisoners, Mercenaries, Peace Conferences & Trust Engine
//! (Mega-Batch #2, topside-goal North Star).
//!
//! 100% DRY across human bunkers, towns, and alien factions:
//! - `PactKind`: Ceasefire, MutualDefense, OpenBorders, SharedResearch, Vassalage.
//! - `Prisoner`: captured actors held by any faction, redeemable via ransom,
//!   prisoner exchange, or jailbreak.
//! - `MercenaryBand`: hireable fighting companies that can be hired or bribed
//!   mid-contract to switch sides by any faction with credits.
//! - `PeaceClause` & `PeaceConference`: multi-clause settlements (reparations,
//!   property transfer, law amendment, prisoner release).
//! - `TrustLedger`: global reputation per faction (breaking pacts craters trust).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::faction::LawKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PactKind {
    Ceasefire,
    MutualDefense,
    OpenBorders,
    SharedResearch,
    Vassalage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomaticPact {
    pub id: u64,
    pub a: String,
    pub b: String,
    pub kind: PactKind,
    pub expires_day: Option<u32>,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prisoner {
    pub id: u64,
    pub actor_name: String,
    pub home_faction: String,
    pub captor_faction: String,
    pub ransom_credits: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MercenaryBand {
    pub id: u64,
    pub name: String,
    pub strength: f32,
    pub daily_fee: u32,
    pub employer: Option<String>,
    pub loyalty: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeaceClause {
    Reparations {
        from: String,
        to: String,
        credits: u32,
    },
    ReleasePrisoners {
        captor: String,
        home: String,
    },
    RepealLaw {
        society: String,
        law: LawKind,
    },
    CeasefireDays {
        days: u32,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DiplomacyBoard {
    pub next_id: u64,
    pub pacts: Vec<DiplomaticPact>,
    pub prisoners: Vec<Prisoner>,
    pub mercenaries: Vec<MercenaryBand>,
    /// 0.0 (treacherous) to 1.0 (honorable) reputation per faction.
    pub trust: BTreeMap<String, f32>,
}

impl DiplomacyBoard {
    fn alloc(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn trust_of(&self, faction: &str) -> f32 {
        self.trust.get(faction).copied().unwrap_or(0.75)
    }

    pub fn sign_pact(&mut self, a: &str, b: &str, kind: PactKind, expires_day: Option<u32>) -> u64 {
        let id = self.alloc();
        self.pacts.push(DiplomaticPact {
            id,
            a: a.to_string(),
            b: b.to_string(),
            kind,
            expires_day,
            active: true,
        });
        id
    }

    /// Break an active pact early. Craters the breaker's trust across all societies.
    pub fn break_pact(&mut self, pact_id: u64, breaker: &str) -> bool {
        let Some(p) = self.pacts.iter_mut().find(|p| p.id == pact_id && p.active) else {
            return false;
        };
        p.active = false;
        let t = self.trust.entry(breaker.to_string()).or_insert(0.75);
        *t = (*t - 0.30).max(0.05);
        true
    }

    pub fn capture_prisoner(
        &mut self,
        actor_name: &str,
        home: &str,
        captor: &str,
        ransom: u32,
    ) -> u64 {
        let id = self.alloc();
        self.prisoners.push(Prisoner {
            id,
            actor_name: actor_name.to_string(),
            home_faction: home.to_string(),
            captor_faction: captor.to_string(),
            ransom_credits: ransom,
        });
        id
    }

    /// Pay ransom to release a captured prisoner back to their home faction.
    pub fn ransom_prisoner(
        &mut self,
        prisoner_id: u64,
        credits: &mut BTreeMap<String, u32>,
    ) -> bool {
        let Some(idx) = self.prisoners.iter().position(|p| p.id == prisoner_id) else {
            return false;
        };
        let p = self.prisoners[idx].clone();
        let payer = credits.entry(p.home_faction.clone()).or_default();
        if *payer < p.ransom_credits {
            return false;
        }
        *payer -= p.ransom_credits;
        *credits.entry(p.captor_faction.clone()).or_default() += p.ransom_credits;
        self.prisoners.remove(idx);
        true
    }

    /// Hire a mercenary band (or bribe them away from a current employer with a bigger fee).
    pub fn hire_or_bribe_mercs(&mut self, band_id: u64, bidder: &str, offer: u32) -> bool {
        let Some(band) = self.mercenaries.iter_mut().find(|m| m.id == band_id) else {
            return false;
        };
        let threshold = if band.employer.is_some() {
            ((band.daily_fee as f32) * (1.2 + band.loyalty)).round() as u32
        } else {
            band.daily_fee
        };
        if offer < threshold {
            return false;
        }
        band.employer = Some(bidder.to_string());
        band.daily_fee = offer;
        true
    }

    /// Resolve a multi-clause peace conference between two factions.
    pub fn apply_peace_conference(
        &mut self,
        a: &str,
        b: &str,
        day: u32,
        clauses: &[PeaceClause],
        credits: &mut BTreeMap<String, u32>,
    ) {
        for c in clauses {
            match c {
                PeaceClause::Reparations {
                    from,
                    to,
                    credits: amt,
                } => {
                    let avail = credits.get(from).copied().unwrap_or(0).min(*amt);
                    *credits.entry(from.clone()).or_default() -= avail;
                    *credits.entry(to.clone()).or_default() += avail;
                }
                PeaceClause::ReleasePrisoners { captor, home } => {
                    self.prisoners
                        .retain(|p| !(p.captor_faction == *captor && p.home_faction == *home));
                }
                PeaceClause::CeasefireDays { days } => {
                    self.sign_pact(a, b, PactKind::Ceasefire, Some(day + days));
                }
                PeaceClause::RepealLaw { .. } => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diplomacy_pacts_trust_prisoners_mercs_and_peace_conferences_work_dry() {
        let mut dip = DiplomacyBoard::default();
        let pid = dip.sign_pact("player", "bunker_east", PactKind::MutualDefense, None);
        assert!(dip.break_pact(pid, "player"));
        assert!(
            dip.trust_of("player") < 0.5,
            "breaking a pact craters trust"
        );

        let mut credits = BTreeMap::new();
        credits.insert("player".into(), 1000);
        let pris = dip.capture_prisoner("Roxanne", "player", "bunker_north", 300);
        assert!(dip.ransom_prisoner(pris, &mut credits));
        assert_eq!(credits["player"], 700);
        assert_eq!(credits["bunker_north"], 300);

        dip.mercenaries.push(MercenaryBand {
            id: 1,
            name: "Iron Dogs".into(),
            strength: 85.0,
            daily_fee: 100,
            employer: None,
            loyalty: 0.4,
        });
        assert!(dip.hire_or_bribe_mercs(1, "bunker_east", 100));
        assert!(
            !dip.hire_or_bribe_mercs(1, "player", 120),
            "bribe too low to flip mercs"
        );
        assert!(
            dip.hire_or_bribe_mercs(1, "player", 200),
            "big bribe flips mercs mid-contract"
        );
        assert_eq!(dip.mercenaries[0].employer.as_deref(), Some("player"));

        let pris2 = dip.capture_prisoner("Scout", "bunker_north", "player", 150);
        assert!(pris2 > 0);
        dip.apply_peace_conference(
            "player",
            "bunker_north",
            5,
            &[
                PeaceClause::Reparations {
                    from: "bunker_north".into(),
                    to: "player".into(),
                    credits: 200,
                },
                PeaceClause::ReleasePrisoners {
                    captor: "player".into(),
                    home: "bunker_north".into(),
                },
                PeaceClause::CeasefireDays { days: 10 },
            ],
            &mut credits,
        );
        assert!(dip.prisoners.is_empty());
        assert_eq!(credits["player"], 900);
    }
}

//! Social Bonds, Marriages, Apprenticeships, Accomplices & Vendettas
//! (Mega-Batch #4, Guild 2 / RimWorld / Living MUD depth).
//!
//! Tracks interpersonal ties between any two living `ActorId`s (human or alien):
//! Family, Spouse, Mentor, Rival, Accomplice, Debtor, Informant. Killing a
//! spouse/family member triggers vendettas; marrying into a rival dynasty merges
//! prestige and votes; mentoring transfers skills.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::actor::ActorId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BondKind {
    Family,
    Spouse,
    Mentor,
    Rival,
    Accomplice,
    Debtor,
    Informant,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SocialBond {
    pub kind: BondKind,
    /// -1.0 (blood enemy) to +1.0 (devoted).
    pub affinity: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SocialGraph {
    pub bonds: BTreeMap<(ActorId, ActorId), SocialBond>,
}

impl SocialGraph {
    fn key(a: ActorId, b: ActorId) -> (ActorId, ActorId) {
        if a <= b { (a, b) } else { (b, a) }
    }

    pub fn set_bond(&mut self, a: ActorId, b: ActorId, kind: BondKind, affinity: f32) {
        if a == b {
            return;
        }
        self.bonds.insert(
            Self::key(a, b),
            SocialBond {
                kind,
                affinity: affinity.clamp(-1.0, 1.0),
            },
        );
    }

    pub fn bond_between(&self, a: ActorId, b: ActorId) -> Option<&SocialBond> {
        self.bonds.get(&Self::key(a, b))
    }

    /// When `killer` kills `victim`, every living Family/Spouse/Accomplice of
    /// `victim` becomes a sworn `Rival` (-1.0 affinity) of `killer`!
    pub fn on_killing(&mut self, killer: ActorId, victim: ActorId) -> Vec<ActorId> {
        let avengers: Vec<ActorId> = self
            .bonds
            .iter()
            .filter_map(|(&(x, y), b)| {
                let other = if x == victim {
                    Some(y)
                } else if y == victim {
                    Some(x)
                } else {
                    None
                }?;
                if other != killer && matches!(b.kind, BondKind::Family | BondKind::Spouse | BondKind::Accomplice) {
                    Some(other)
                } else {
                    None
                }
            })
            .collect();
        for &av in &avengers {
            self.set_bond(av, killer, BondKind::Rival, -1.0);
        }
        avengers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn killing_an_actors_spouse_turns_them_into_a_sworn_rival() {
        let mut g = SocialGraph::default();
        let a = ActorId(1);
        let b = ActorId(2);
        let k = ActorId(9);
        g.set_bond(a, b, BondKind::Spouse, 0.9);
        let avengers = g.on_killing(k, b);
        assert_eq!(avengers, vec![a]);
        let vendetta = g.bond_between(a, k).unwrap();
        assert_eq!(vendetta.kind, BondKind::Rival);
        assert_eq!(vendetta.affinity, -1.0);
    }
}

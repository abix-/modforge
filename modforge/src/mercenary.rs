//! Mercenary Companies, Bodyguards & Payroll Mutinies (`mercenary.rs`).
//!
//! Pure engine-agnostic hired-gun layer: hire bodyguards or assault squads
//! from independent mercenary outfits, pay daily retainer wages, track unit
//! morale, and trigger mutiny/contract abandonment when unpaid.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Role of a hired mercenary unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MercRole {
    Bodyguard,
    AssaultSquad,
    ReconSniper,
    ConvoyEscort,
}

/// Active mercenary contract.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MercContract {
    pub id: u64,
    pub company: String,
    pub employer: String,
    pub role: MercRole,
    pub strength: f32,
    pub daily_wage: i64,
    pub morale: f32,
    pub unpaid_days: u32,
    pub active: bool,
}

/// Complete mercenary registry across the world.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MercenaryBoard {
    pub next_id: u64,
    pub contracts: BTreeMap<u64, MercContract>,
}

impl MercenaryBoard {
    pub fn hire(
        &mut self,
        company: impl Into<String>,
        employer: impl Into<String>,
        role: MercRole,
        strength: f32,
        daily_wage: i64,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.contracts.insert(
            id,
            MercContract {
                id,
                company: company.into(),
                employer: employer.into(),
                role,
                strength: strength.max(5.0),
                daily_wage: daily_wage.max(10),
                morale: 0.85,
                unpaid_days: 0,
                active: true,
            },
        );
        id
    }

    /// Process daily payroll against `credits`. Returns `(paid_total, mutinied_contract_ids)`.
    pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> (u32, Vec<u64>) {
        let mut paid_total = 0u32;
        let mut mutinies = Vec::new();
        for c in self.contracts.values_mut() {
            if !c.active {
                continue;
            }
            let wage = c.daily_wage.max(0) as u32;
            let bal = *credits.entry(c.employer.clone()).or_default();
            if bal >= wage {
                *credits.entry(c.employer.clone()).or_default() -= wage;
                *credits.entry(c.company.clone()).or_default() =
                    credits.entry(c.company.clone()).or_default().saturating_add(wage);
                paid_total = paid_total.saturating_add(wage);
                c.unpaid_days = 0;
                c.morale = (c.morale + 0.05).min(1.0);
            } else {
                c.unpaid_days += 1;
                c.morale = (c.morale - 0.35).max(0.0);
                if c.unpaid_days >= 2 || c.morale <= 0.15 {
                    c.active = false;
                    mutinies.push(c.id);
                }
            }
        }
        (paid_total, mutinies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mercenary_payroll_keeps_loyal_and_unpaid_triggers_mutiny() {
        let mut board = MercenaryBoard::default();
        let paid_id = board.hire("Iron Wolves", "player", MercRole::Bodyguard, 40.0, 100);
        let broke_id = board.hire("Red Hawks", "raider_boss", MercRole::AssaultSquad, 60.0, 200);

        let mut credits = BTreeMap::new();
        credits.insert("player".into(), 500);
        credits.insert("raider_boss".into(), 0);

        let (p1, m1) = board.step_day(&mut credits);
        assert_eq!(p1, 100);
        assert!(m1.is_empty());

        let (p2, m2) = board.step_day(&mut credits);
        assert_eq!(p2, 100);
        assert_eq!(m2, vec![broke_id]);
        assert!(board.contracts[&paid_id].active);
        assert!(!board.contracts[&broke_id].active);
    }
}

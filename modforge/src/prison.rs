//! Prison, Detention & Escape Simulation (`prison.rs`).
//!
//! Pure engine-agnostic detention system connected to `WantedWorld` and
//! `LegalAndBountyBoard`: holding cells, sentences, bail/parole, prison
//! factions/contraband, and stealth/riot escape attempts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Status of an inmate inside a facility.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InmateStatus {
    Detained,
    Paroled,
    Escaped,
    Released,
}

/// One detained actor in a town jail, corporate lockup, or alien holding block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InmateRecord {
    pub actor: String,
    pub facility: String,
    pub faction: String,
    pub days_remaining: u32,
    pub bail_amount: i64,
    pub contraband: Vec<String>,
    pub escape_progress: f32,
    pub status: InmateStatus,
}

/// Outcome of an escape attempt from detention.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EscapeOutcome {
    Escaped,
    Progressed,
    CaughtAndExtended,
    NotDetained,
}

/// Endgame LOTJ 5: Outcome of a courtroom trial / lawyer defense hearing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrialVerdict {
    Acquitted,
    ReducedSentence { new_days: u32, fine: i64 },
    Convicted { sentence_days: u32 },
    NotDetained,
}

/// Complete prison & detention ledger across all factions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PrisonSystem {
    pub inmates: BTreeMap<String, InmateRecord>,
    /// Facility security rating (0.1..=1.0). Higher = harder to escape or smuggle.
    pub facility_security: BTreeMap<String, f32>,
}

impl PrisonSystem {
    pub fn register_facility(&mut self, facility: impl Into<String>, security: f32) {
        self.facility_security
            .insert(facility.into(), security.clamp(0.1, 1.0));
    }

    pub fn detain(
        &mut self,
        actor: impl Into<String>,
        facility: impl Into<String>,
        faction: impl Into<String>,
        sentence_days: u32,
        bail_amount: i64,
    ) {
        let actor_s = actor.into();
        let fac_s = facility.into();
        self.facility_security.entry(fac_s.clone()).or_insert(0.5);
        self.inmates.insert(
            actor_s.clone(),
            InmateRecord {
                actor: actor_s,
                facility: fac_s,
                faction: faction.into(),
                days_remaining: sentence_days.max(1),
                bail_amount: bail_amount.max(0),
                contraband: Vec::new(),
                escape_progress: 0.0,
                status: InmateStatus::Detained,
            },
        );
    }

    pub fn smuggle_contraband(&mut self, actor: &str, item: impl Into<String>) -> bool {
        let Some(rec) = self.inmates.get_mut(actor) else {
            return false;
        };
        if rec.status != InmateStatus::Detained {
            return false;
        }
        rec.contraband.push(item.into());
        true
    }

    /// Attempt to advance or complete a prison escape.
    /// Having contraband tools or high stealth skill improves progress.
    pub fn attempt_escape(
        &mut self,
        actor: &str,
        stealth_skill: f32,
        has_inside_help: bool,
    ) -> EscapeOutcome {
        let Some(rec) = self.inmates.get_mut(actor) else {
            return EscapeOutcome::NotDetained;
        };
        if rec.status != InmateStatus::Detained {
            return EscapeOutcome::NotDetained;
        }
        let sec = self
            .facility_security
            .get(&rec.facility)
            .copied()
            .unwrap_or(0.5);
        let tool_bonus = (rec.contraband.len() as f32 * 0.2).min(0.4);
        let help_bonus = if has_inside_help { 0.35 } else { 0.0 };
        let power = stealth_skill.clamp(0.0, 1.0) * 0.55 + tool_bonus + help_bonus;

        if power < sec * 0.45 {
            rec.days_remaining = rec.days_remaining.saturating_add(2);
            rec.contraband.clear();
            rec.escape_progress = (rec.escape_progress - 0.3).max(0.0);
            return EscapeOutcome::CaughtAndExtended;
        }

        rec.escape_progress += (power - sec * 0.25).max(0.25);
        if rec.escape_progress >= 1.0 {
            rec.status = InmateStatus::Escaped;
            rec.days_remaining = 0;
            EscapeOutcome::Escaped
        } else {
            EscapeOutcome::Progressed
        }
    }

    /// Release an inmate early on parole or bail.
    pub fn release_on_parole(&mut self, actor: &str) -> bool {
        let Some(rec) = self.inmates.get_mut(actor) else {
            return false;
        };
        if rec.status != InmateStatus::Detained {
            return false;
        }
        rec.status = InmateStatus::Paroled;
        rec.days_remaining = 0;
        true
    }

    /// Endgame LOTJ 5: Hold a courtroom trial with a defense lawyer (`lawyer_skill` 0.0..=1.0)
    /// weighed against prosecution `evidence_weight` (0.0..=1.0).
    pub fn hold_trial(
        &mut self,
        actor: &str,
        lawyer_skill: f32,
        evidence_weight: f32,
    ) -> TrialVerdict {
        let Some(rec) = self.inmates.get_mut(actor) else {
            return TrialVerdict::NotDetained;
        };
        if rec.status != InmateStatus::Detained {
            return TrialVerdict::NotDetained;
        }
        let defense = lawyer_skill.clamp(0.0, 1.0);
        let prosecution = evidence_weight.clamp(0.0, 1.0);
        if defense >= prosecution + 0.15 {
            rec.status = InmateStatus::Released;
            rec.days_remaining = 0;
            TrialVerdict::Acquitted
        } else if defense + 0.15 >= prosecution {
            rec.days_remaining = (rec.days_remaining / 2).max(1);
            let fine = (rec.bail_amount / 2).max(250);
            TrialVerdict::ReducedSentence {
                new_days: rec.days_remaining,
                fine,
            }
        } else {
            TrialVerdict::Convicted {
                sentence_days: rec.days_remaining,
            }
        }
    }

    /// Advance all active sentences by one day, returning actors released today.
    pub fn step_day(&mut self) -> Vec<String> {
        let mut released = Vec::new();
        for rec in self.inmates.values_mut() {
            if rec.status == InmateStatus::Detained {
                rec.days_remaining = rec.days_remaining.saturating_sub(1);
                if rec.days_remaining == 0 {
                    rec.status = InmateStatus::Released;
                    released.push(rec.actor.clone());
                }
            }
        }
        released
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prison_detention_contraband_escape_and_sentence_completion_work() {
        let mut prison = PrisonSystem::default();
        prison.register_facility("town_jail", 0.5);
        prison.detain("player", "town_jail", "town", 3, 250);
        prison.detain("petty_thief", "town_jail", "town", 1, 50);

        assert!(prison.smuggle_contraband("player", "lockpick"));
        let r1 = prison.attempt_escape("player", 0.8, true);
        assert!(matches!(
            r1,
            EscapeOutcome::Escaped | EscapeOutcome::Progressed
        ));
        if r1 == EscapeOutcome::Progressed {
            assert_eq!(
                prison.attempt_escape("player", 0.8, true),
                EscapeOutcome::Escaped
            );
        }
        assert_eq!(prison.inmates["player"].status, InmateStatus::Escaped);

        let released = prison.step_day();
        assert_eq!(released, vec!["petty_thief".to_string()]);
        assert_eq!(prison.inmates["petty_thief"].status, InmateStatus::Released);
    }
}

//! Schools, Apprenticeships, Mentorship & Research Academies (`education.rs`).
//!
//! Pure engine-agnostic skill-transfer layer (Guild 2 style): actors enroll
//! with masters or faction academies to learn trades, engineering, combat, or
//! alien languages over time, unlocking higher-tier productivity.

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
    pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> Vec<(String, String, u8)> {
        let mut grads = Vec::new();
        for e in &mut self.enrollments {
            if e.graduated {
                continue;
            }
            let bal = *credits.entry(e.student.clone()).or_default();
            if bal < e.daily_tuition {
                continue;
            }
            *credits.entry(e.student.clone()).or_default() -= e.daily_tuition;
            *credits.entry(e.mentor.clone()).or_default() =
                credits.entry(e.mentor.clone()).or_default().saturating_add(e.daily_tuition);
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

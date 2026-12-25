//! Crime-Scene Forensics, Ballistics, DNA/Matter Traces & Cold Cases (`forensics.rs`).
//!
//! Pure engine-agnostic investigation layer complementing GTA-6 `WantedWorld`:
//! even when no witness saw a crime, detectives can analyze physical traces
//! (ballistics, blood/ichor, toolmarks) left at the scene to open a warrant
//! unless the culprit cleans or burns the evidence first.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Type of physical trace left at a crime scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TraceKind {
    Ballistics,
    BiologicalTrace,
    Toolmarks,
    BootPrint,
    ChemResidue,
}

/// One active crime scene under investigation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrimeScene {
    pub id: u64,
    pub society: String,
    pub suspect: String,
    pub traces: Vec<TraceKind>,
    pub analysis_progress: f32,
    pub solved: bool,
}

/// Complete forensics & cold-case lab.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ForensicsLab {
    pub next_id: u64,
    pub scenes: BTreeMap<u64, CrimeScene>,
}

impl ForensicsLab {
    pub fn record_scene(
        &mut self,
        society: impl Into<String>,
        suspect: impl Into<String>,
        traces: Vec<TraceKind>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.scenes.insert(
            id,
            CrimeScene {
                id,
                society: society.into(),
                suspect: suspect.into(),
                traces,
                analysis_progress: 0.0,
                solved: false,
            },
        );
        id
    }

    /// Scrub or burn physical traces at a scene before detectives finish analysis.
    pub fn scrub_scene(&mut self, scene_id: u64) -> bool {
        let Some(s) = self.scenes.get_mut(&scene_id) else {
            return false;
        };
        if s.solved {
            return false;
        }
        s.traces.clear();
        s.analysis_progress = 0.0;
        true
    }

    /// Advance lab analysis across all unsolved scenes; returns newly solved `(society, suspect)`.
    pub fn step_day(&mut self, lab_skill: f32) -> Vec<(String, String)> {
        let mut solved = Vec::new();
        for s in self.scenes.values_mut() {
            if s.solved || s.traces.is_empty() {
                continue;
            }
            let gain = (0.2 + s.traces.len() as f32 * 0.15) * lab_skill.clamp(0.2, 1.5);
            s.analysis_progress += gain;
            if s.analysis_progress >= 1.0 {
                s.solved = true;
                solved.push((s.society.clone(), s.suspect.clone()));
            }
        }
        solved
    }

    /// Project solved crime scenes into the canonical `kernels::KnowledgeLedger` (`DRY-6`).
    pub fn sync_solved_to_knowledge_ledger(
        &self,
        ledger: &mut crate::kernels::KnowledgeLedger,
        observer: &str,
    ) -> usize {
        let mut added = 0usize;
        for s in self.scenes.values() {
            if !s.solved {
                continue;
            }
            if !ledger.knows_society(observer, &s.society) {
                ledger.discover_society(observer, &s.society);
                added += 1;
            }
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forensics_solves_uncleaned_scenes_and_stalls_on_scrubbed_scenes() {
        let mut lab = ForensicsLab::default();
        let s1 = lab.record_scene(
            "town",
            "killer_a",
            vec![TraceKind::Ballistics, TraceKind::BootPrint],
        );
        let s2 = lab.record_scene("town", "smart_thief", vec![TraceKind::Toolmarks]);
        assert!(lab.scrub_scene(s2));

        let mut solved = Vec::new();
        for _ in 0..3 {
            solved.extend(lab.step_day(1.0));
        }
        assert_eq!(solved, vec![("town".into(), "killer_a".into())]);
        assert!(lab.scenes[&s1].solved);
        assert!(!lab.scenes[&s2].solved);
    }
}

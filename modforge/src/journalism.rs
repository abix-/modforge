//! Investigative Journalism, Leaks, Whistleblowers & Censorship (`journalism.rs`).
//!
//! Pure engine-agnostic fourth-estate layer: reporters investigate faction
//! cover-ups, whistleblower tips, or alien studio leaks; regimes can censor
//! stories or bribe editors, while published exposés force secrets public.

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

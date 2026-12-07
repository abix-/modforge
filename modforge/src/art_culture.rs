//! Generative Art, Music, Forgeries & Museums (`art_culture.rs`).
//!
//! Pure engine-agnostic cultural production layer: actors create paintings,
//! songs, or broadcasts that boost district morale and tourism, forge high-value
//! replicas, or steal exhibited masterworks from museums.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Medium of a created cultural work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArtMedium {
    Painting,
    Song,
    Sculpture,
    BroadcastFilm,
}

/// One cultural artifact or forgery.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtWork {
    pub id: u64,
    pub title: String,
    pub creator: String,
    pub medium: ArtMedium,
    pub quality: f32,
    pub value: u32,
    pub is_forgery: bool,
    pub exhibited_in: Option<String>,
}

/// Complete cultural & museum ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CultureLedger {
    pub next_id: u64,
    pub works: BTreeMap<u64, ArtWork>,
}

impl CultureLedger {
    pub fn create_work(
        &mut self,
        title: impl Into<String>,
        creator: impl Into<String>,
        medium: ArtMedium,
        skill: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let q = skill.clamp(0.1, 1.0);
        let value = (q * 500.0).round() as u32;
        self.works.insert(
            id,
            ArtWork {
                id,
                title: title.into(),
                creator: creator.into(),
                medium,
                quality: q,
                value,
                is_forgery: false,
                exhibited_in: None,
            },
        );
        id
    }

    pub fn forge_copy(&mut self, original_id: u64, forger: impl Into<String>, forgery_skill: f32) -> Option<u64> {
        let orig = self.works.get(&original_id)?.clone();
        self.next_id += 1;
        let id = self.next_id;
        let q = (orig.quality * forgery_skill.clamp(0.2, 1.0)).clamp(0.1, 1.0);
        self.works.insert(
            id,
            ArtWork {
                id,
                title: orig.title,
                creator: forger.into(),
                medium: orig.medium,
                quality: q,
                value: (orig.value as f32 * 0.85).round() as u32,
                is_forgery: true,
                exhibited_in: None,
            },
        );
        Some(id)
    }

    pub fn exhibit(&mut self, work_id: u64, venue: impl Into<String>) -> bool {
        let Some(w) = self.works.get_mut(&work_id) else {
            return false;
        };
        w.exhibited_in = Some(venue.into());
        true
    }

    /// Inspect a work for forgery; higher `inspector_skill` detects lower-quality fakes.
    pub fn detect_forgery(&self, work_id: u64, inspector_skill: f32) -> bool {
        let Some(w) = self.works.get(&work_id) else {
            return false;
        };
        w.is_forgery && inspector_skill.clamp(0.0, 1.0) > w.quality * 0.85
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cultural_masterworks_exhibits_and_forgery_detection_work() {
        let mut ledger = CultureLedger::default();
        let orig = ledger.create_work("Storm Over Main St", "mom", ArtMedium::Painting, 0.9);
        assert!(ledger.exhibit(orig, "Town Hall"));
        assert!(!ledger.detect_forgery(orig, 1.0));

        let fake = ledger.forge_copy(orig, "con_artist", 0.5).unwrap();
        assert!(ledger.detect_forgery(fake, 0.7));
        assert!(!ledger.detect_forgery(fake, 0.2));
    }
}

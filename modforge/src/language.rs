//! Procedural Languages, Alien Dialects & Epistemic Fluency Translation
//! (Mega-Batch #4, topside-goal North Star).
//!
//! When you first encounter an alien civilization or isolated enclave, you
//! cannot read their laws, markets, or speech until you learn their language
//! through exposure, radio decryption, books, or sleeper agents.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::roll::salted_index;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Language {
    pub name: String,
    pub seed: u64,
    pub syllables: Vec<String>,
}

impl Language {
    /// Synthesize a distinct deterministic phonetic lexicon from `seed`.
    pub fn generate(seed: u64, species: &str) -> Self {
        const ONSETS: [&str; 10] = ["v", "k", "z", "th", "kr", "sh", "dr", "m", "n", "x"];
        const VOWELS: [&str; 6] = ["a", "e", "i", "o", "u", "ae"];
        const CODAS: [&str; 6] = ["", "n", "r", "x", "k", "l"];
        let mut syllables = Vec::with_capacity(16);
        for i in 0..16u64 {
            let s = seed ^ (i.wrapping_mul(0x9E37_79B9));
            let o = ONSETS[salted_index(s, 1, ONSETS.len() as u64) as usize];
            let v = VOWELS[salted_index(s, 2, VOWELS.len() as u64) as usize];
            let c = CODAS[salted_index(s, 3, CODAS.len() as u64) as usize];
            syllables.push(format!("{o}{v}{c}"));
        }
        Self {
            name: format!("{species} Tongue"),
            seed,
            syllables,
        }
    }

    /// Translate `plaintext` for a listener with `fluency` (0.0 = total alien
    /// gibberish, 1.0 = crystal-clear plaintext). Deterministically scrambles
    /// unlearned words into this language's own phonetic syllables!
    pub fn render_for_fluency(&self, plaintext: &str, fluency: f32) -> String {
        let f = fluency.clamp(0.0, 1.0);
        if f >= 0.99 {
            return plaintext.to_string();
        }
        plaintext
            .split_whitespace()
            .map(|word| {
                let mut h = self.seed;
                for b in word.bytes() {
                    h = h.wrapping_mul(31).wrapping_add(u64::from(b));
                }
                let known_roll = (salted_index(h, 7, 100) as f32) / 100.0;
                if known_roll < f {
                    word.to_string()
                } else {
                    let s1 =
                        &self.syllables[salted_index(h, 1, self.syllables.len() as u64) as usize];
                    let s2 =
                        &self.syllables[salted_index(h, 2, self.syllables.len() as u64) as usize];
                    format!("{s1}{s2}")
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Per-faction fluency map (`(faction, language_name) -> 0.0..=1.0`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FluencyLedger {
    pub scores: BTreeMap<(String, String), f32>,
}

impl FluencyLedger {
    pub fn fluency(&self, faction: &str, language: &str) -> f32 {
        self.scores
            .get(&(faction.to_string(), language.to_string()))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn study(&mut self, faction: &str, language: &str, gain: f32) -> f32 {
        let slot = self
            .scores
            .entry((faction.to_string(), language.to_string()))
            .or_insert(0.0);
        *slot = (*slot + gain.max(0.0)).clamp(0.0, 1.0);
        *slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alien_language_is_unreadable_at_zero_fluency_and_clear_once_learned() {
        let lang = Language::generate(404, "Vakkex");
        let msg = "Breach gate alpha opens at dawn";
        let unknown = lang.render_for_fluency(msg, 0.0);
        assert_ne!(unknown, msg);
        assert!(!unknown.contains("Breach"));

        let mut led = FluencyLedger::default();
        led.study("player", &lang.name, 0.5);
        led.study("player", &lang.name, 0.6);
        let clear = lang.render_for_fluency(msg, led.fluency("player", &lang.name));
        assert_eq!(clear, msg);
    }
}

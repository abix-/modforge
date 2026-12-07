//! Celebrity, Sponsorships, Scandals & Fan Clubs (`celebrity.rs`).
//!
//! Pure engine-agnostic Truman-Show / Hunger-Games fame layer: tracks public
//! renown, active corporate/alien sponsorships, leaked scandals, and fan
//! club donations.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Fame profile for one public figure.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FameProfile {
    pub renown: f32,
    pub infamy: f32,
    pub fan_count: u32,
    pub active_sponsors: Vec<String>,
    pub scandals: Vec<String>,
}

/// Complete celebrity & sponsorship ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FameLedger {
    pub profiles: BTreeMap<String, FameProfile>,
}

impl FameLedger {
    pub fn record_feat(&mut self, actor: &str, renown_gain: f32, new_fans: u32) {
        let p = self.profiles.entry(actor.to_string()).or_default();
        p.renown = (p.renown + renown_gain.abs()).min(100.0);
        p.fan_count = p.fan_count.saturating_add(new_fans);
    }

    pub fn sign_sponsor(&mut self, actor: &str, sponsor: impl Into<String>) -> bool {
        let p = self.profiles.entry(actor.to_string()).or_default();
        if p.renown < 15.0 {
            return false;
        }
        let s = sponsor.into();
        if !p.active_sponsors.contains(&s) {
            p.active_sponsors.push(s);
        }
        true
    }

    /// Leak a scandal: spikes infamy, drops renown, and scares off sponsors.
    pub fn leak_scandal(&mut self, actor: &str, headline: impl Into<String>, severity: f32) -> usize {
        let p = self.profiles.entry(actor.to_string()).or_default();
        p.scandals.push(headline.into());
        p.infamy = (p.infamy + severity.abs() * 30.0).min(100.0);
        p.renown = (p.renown - severity.abs() * 20.0).max(0.0);
        let dropped = p.active_sponsors.len();
        if severity >= 0.6 {
            p.active_sponsors.clear();
            dropped
        } else {
            0
        }
    }

    /// Pay daily sponsorship stipends & fan tributes into `credits`.
    pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> u32 {
        let mut total = 0u32;
        for (actor, p) in &self.profiles {
            let payout = (p.active_sponsors.len() as u32 * 50) + (p.fan_count / 20);
            if payout > 0 {
                *credits.entry(actor.clone()).or_default() =
                    credits.entry(actor.clone()).or_default().saturating_add(payout);
                total = total.saturating_add(payout);
            }
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn celebrity_sponsorships_pay_daily_until_scandal_drops_them() {
        let mut fame = FameLedger::default();
        fame.record_feat("player", 25.0, 100);
        assert!(fame.sign_sponsor("player", "StarCola"));

        let mut credits = BTreeMap::new();
        assert_eq!(fame.step_day(&mut credits), 55);
        assert_eq!(credits["player"], 55);

        let dropped = fame.leak_scandal("player", "Caught bribing sheriff!", 0.8);
        assert_eq!(dropped, 1);
        assert!(fame.profiles["player"].active_sponsors.is_empty());
    }
}

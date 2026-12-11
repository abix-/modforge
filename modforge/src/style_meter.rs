//! Style Meter, Killstreaks & Truman-Show Hype Feedback (`style_meter.rs`).
//!
//! Pure engine-agnostic dopamine & spectacle meter (FUN 7): landing sweetspot
//! crits, perfect ripostes, headshots, and multi-kills escalates a Smash /
//! Devil-May-Cry style rank (`D -> C -> B -> A -> S -> SS`) that boosts
//! alien-show ratings & sponsor drop odds without forcing complexity on beginners.

use serde::{Deserialize, Serialize};

/// Style rank earned by fluid, varied combat & movement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StyleRank {
    #[default]
    None,
    D,
    C,
    B,
    A,
    S,
    SS,
}

/// Live combo & style meter for an actor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StyleMeter {
    pub points: f32,
    pub streak_kills: u32,
    pub decay_delay_secs: f32,
    pub last_callout: Option<String>,
}

const _: () = assert!(std::mem::size_of::<StyleMeter>() <= 40);

impl StyleMeter {
    pub fn rank(&self) -> StyleRank {
        if self.points >= 120.0 {
            StyleRank::SS
        } else if self.points >= 85.0 {
            StyleRank::S
        } else if self.points >= 55.0 {
            StyleRank::A
        } else if self.points >= 32.0 {
            StyleRank::B
        } else if self.points >= 15.0 {
            StyleRank::C
        } else if self.points >= 5.0 {
            StyleRank::D
        } else {
            StyleRank::None
        }
    }

    pub fn record_event(&mut self, callout: impl Into<String>, pts: f32, is_kill: bool) -> StyleRank {
        self.points = (self.points + pts.abs()).min(150.0);
        self.decay_delay_secs = 3.5;
        if is_kill {
            self.streak_kills += 1;
            let k = self.streak_kills;
            self.last_callout = Some(match k {
                2 => "DOUBLE KILL!".into(),
                3 => "TRIPLE KILL!".into(),
                n if n >= 4 => format!("{n}x RAMPAGE!"),
                _ => callout.into(),
            });
        } else {
            self.last_callout = Some(callout.into());
        }
        self.rank()
    }

    pub fn tick(&mut self, dt_secs: f32) {
        let dt = dt_secs.max(0.0);
        if self.decay_delay_secs > 0.0 {
            self.decay_delay_secs = (self.decay_delay_secs - dt).max(0.0);
            return;
        }
        self.points = (self.points - dt * 12.0).max(0.0);
        if self.points <= 0.0 {
            self.streak_kills = 0;
            self.last_callout = None;
        }
    }

    /// Bonus multiplier fed into Truman-Show viewer excitement when styling!
    pub fn viewer_hype_mult(&self) -> f32 {
        match self.rank() {
            StyleRank::None | StyleRank::D => 1.0,
            StyleRank::C => 1.2,
            StyleRank::B => 1.45,
            StyleRank::A => 1.75,
            StyleRank::S => 2.2,
            StyleRank::SS => 3.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_meter_escalates_on_skillful_plays_and_decays_after_pause() {
        let mut sm = StyleMeter::default();
        assert_eq!(sm.record_event("SWEETSPOT!", 20.0, false), StyleRank::C);
        assert_eq!(sm.record_event("RIPOSTE!", 40.0, true), StyleRank::A);
        assert_eq!(sm.record_event("HEADSHOT!", 40.0, true), StyleRank::S);
        assert_eq!(sm.last_callout.as_deref(), Some("DOUBLE KILL!"));
        assert!(sm.viewer_hype_mult() >= 2.2);

        sm.tick(4.0); // Exhausts grace period
        sm.tick(10.0); // Decays to 0
        assert_eq!(sm.rank(), StyleRank::None);
        assert_eq!(sm.streak_kills, 0);
    }
}

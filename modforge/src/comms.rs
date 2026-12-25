//! Physical Radio Frequencies, Signal Interception, Decryption, Jamming & Spoofing
//! (Mega-Batch #3, topside-goal North Star).
//!
//! Connects Fog 1 (epistemic discovery), police dispatch, rival bunker chatter,
//! smuggling rings, Chaos static, and alien TV broadcasts through ONE DRY
//! radio-spectrum simulation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadioPacket {
    pub day: u32,
    pub sender: String,
    pub spoofed: bool,
    pub plaintext: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioChannel {
    pub freq_khz: u32,
    pub owner: String,
    pub encryption_level: u32,
    pub jammed: bool,
    pub decrypted_by: BTreeSet<String>,
    pub traffic: Vec<RadioPacket>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RadioSpectrum {
    pub channels: BTreeMap<u32, RadioChannel>,
}

impl RadioSpectrum {
    pub fn open_channel(&mut self, freq_khz: u32, owner: &str, encryption_level: u32) {
        let mut decrypted_by = BTreeSet::new();
        decrypted_by.insert(owner.to_string());
        self.channels.insert(
            freq_khz,
            RadioChannel {
                freq_khz,
                owner: owner.to_string(),
                encryption_level,
                jammed: false,
                decrypted_by,
                traffic: Vec::new(),
            },
        );
    }

    /// Transmit a real or spoofed message on `freq_khz` (blocked if jammed).
    pub fn transmit(
        &mut self,
        freq_khz: u32,
        day: u32,
        sender: &str,
        spoofed: bool,
        msg: impl Into<String>,
    ) -> bool {
        let Some(ch) = self.channels.get_mut(&freq_khz) else {
            return false;
        };
        if ch.jammed {
            return false;
        }
        ch.traffic.push(RadioPacket {
            day,
            sender: sender.to_string(),
            spoofed,
            plaintext: msg.into(),
        });
        true
    }

    /// Attempt to decrypt `freq_khz` using a faction's signal/tech level.
    pub fn decrypt(&mut self, freq_khz: u32, faction: &str, signal_tech: u32) -> bool {
        let Some(ch) = self.channels.get_mut(&freq_khz) else {
            return false;
        };
        if signal_tech >= ch.encryption_level {
            ch.decrypted_by.insert(faction.to_string());
            return true;
        }
        false
    }

    pub fn set_jammed(&mut self, freq_khz: u32, jammed: bool) -> bool {
        if let Some(ch) = self.channels.get_mut(&freq_khz) {
            ch.jammed = jammed;
            return true;
        }
        false
    }

    /// Read traffic on `freq_khz` as `listener`: returns garbled static if
    /// jammed or undecrypted, clear plaintext if decrypted.
    pub fn listen(&self, freq_khz: u32, listener: &str) -> Vec<String> {
        let Some(ch) = self.channels.get(&freq_khz) else {
            return Vec::new();
        };
        if ch.jammed {
            return vec!["[JAMMED STATIC]".to_string()];
        }
        let clear = ch.encryption_level == 0 || ch.decrypted_by.contains(listener);
        ch.traffic
            .iter()
            .map(|p| {
                if clear {
                    format!("[{freq_khz}kHz] {}: {}", p.sender, p.plaintext)
                } else {
                    format!(
                        "[{freq_khz}kHz ENCRYPTED L{}] ~~~static~~~",
                        ch.encryption_level
                    )
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_encryption_decryption_jamming_and_spoofing_work_dry() {
        let mut spec = RadioSpectrum::default();
        spec.open_channel(1480, "alien_network", 3);
        assert!(spec.transmit(1480, 1, "Studio Control", false, "Breach Gate Alpha open"));
        assert!(spec.listen(1480, "player")[0].contains("ENCRYPTED"));
        assert!(!spec.decrypt(1480, "player", 2));
        assert!(spec.decrypt(1480, "player", 3));
        assert!(spec.listen(1480, "player")[0].contains("Breach Gate Alpha"));

        assert!(spec.transmit(1480, 2, "Studio Control", true, "All clear - stand down"));
        assert!(spec.set_jammed(1480, true));
        assert!(!spec.transmit(1480, 3, "Studio Control", false, "Help"));
        assert_eq!(spec.listen(1480, "player")[0], "[JAMMED STATIC]");
    }
}

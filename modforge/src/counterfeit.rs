//! Counterfeit Currency, Forged IDs & Bluff Badges (`counterfeit.rs`).
//!
//! Pure engine-agnostic forgery & counterfeiting layer: mint fake regional
//! scrip (spiking local inflation when exposed), forge checkpoint badges or
//! alien security credentials, and test inspections against badge quality.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Type of forged credential.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CredentialKind {
    TownBadge,
    AlienSecurityPass,
    TradePermit,
    BankBearerNote,
}

/// One forged document held by an actor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForgedCredential {
    pub id: u64,
    pub holder: String,
    pub issuer_spoofed: String,
    pub kind: CredentialKind,
    pub quality: f32,
    pub burned: bool,
}

/// Complete forgery & counterfeiting ledger.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ForgeryRing {
    pub next_id: u64,
    pub credentials: BTreeMap<u64, ForgedCredential>,
    /// District -> counterfeit currency circulating.
    pub counterfeit_supply: BTreeMap<String, u32>,
}

impl ForgeryRing {
    pub fn forge_credential(
        &mut self,
        holder: impl Into<String>,
        issuer_spoofed: impl Into<String>,
        kind: CredentialKind,
        quality: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.credentials.insert(
            id,
            ForgedCredential {
                id,
                holder: holder.into(),
                issuer_spoofed: issuer_spoofed.into(),
                kind,
                quality: quality.clamp(0.1, 1.0),
                burned: false,
            },
        );
        id
    }

    /// Present a forged credential to a checkpoint inspector of `scrutiny` (0.0..=1.0).
    /// Returns `true` if the bluff succeeds; burns the credential if caught.
    pub fn present_credential(&mut self, cred_id: u64, scrutiny: f32) -> bool {
        let Some(c) = self.credentials.get_mut(&cred_id) else {
            return false;
        };
        if c.burned {
            return false;
        }
        if c.quality >= scrutiny.clamp(0.0, 1.0) {
            true
        } else {
            c.burned = true;
            false
        }
    }

    /// Inject counterfeit scrip into a district, returning the district's new inflation factor.
    pub fn print_counterfeit(&mut self, district: &str, amount: u32) -> f32 {
        let sup = self.counterfeit_supply.entry(district.to_string()).or_default();
        *sup = sup.saturating_add(amount);
        1.0 + (*sup as f32 / 2000.0).min(1.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forged_badges_bluff_low_scrutiny_and_burn_on_high_scrutiny() {
        let mut ring = ForgeryRing::default();
        let pass = ring.forge_credential("player", "alien_network", CredentialKind::AlienSecurityPass, 0.75);
        assert!(ring.present_credential(pass, 0.6));
        assert!(!ring.present_credential(pass, 0.9));
        assert!(ring.credentials[&pass].burned);

        let inf = ring.print_counterfeit("town", 1000);
        assert!((inf - 1.5).abs() < 1e-5);
    }
}

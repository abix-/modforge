//! Insurance Policies, Claims & Arson Fraud Detection (`insurance.rs`).
//!
//! Pure engine-agnostic risk & fraud layer: insure buildings, enterprises, or
//! vehicles against storms, raids, and fire; file claims; fraud investigators
//! catch inside-job arson/scuttling and deny payouts + flag criminal fraud.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Type of insured asset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsuredAsset {
    Property(u64),
    Enterprise(u64),
    Vehicle(String),
}

/// Active insurance policy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InsurancePolicy {
    pub id: u64,
    pub holder: String,
    pub insurer: String,
    pub asset: InsuredAsset,
    pub coverage_amount: i64,
    pub daily_premium: i64,
    pub active: bool,
}

/// Outcome of submitting a damage/loss claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClaimOutcome {
    Paid(i64),
    DeniedFraud { suspect: String },
    PolicyInactive,
}

/// Complete insurance bureau across all factions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InsuranceBureau {
    pub next_id: u64,
    pub policies: BTreeMap<u64, InsurancePolicy>,
}

impl InsuranceBureau {
    pub fn underwrite(
        &mut self,
        holder: impl Into<String>,
        insurer: impl Into<String>,
        asset: InsuredAsset,
        coverage_amount: i64,
        risk_rate: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let premium = ((coverage_amount.max(50) as f32) * risk_rate.clamp(0.01, 0.25)).round() as i64;
        self.policies.insert(
            id,
            InsurancePolicy {
                id,
                holder: holder.into(),
                insurer: insurer.into(),
                asset,
                coverage_amount: coverage_amount.max(50),
                daily_premium: premium.max(1),
                active: true,
            },
        );
        id
    }

    /// File a loss claim. `inside_job_evidence` (0.0..=1.0) above 0.5 triggers fraud denial.
    pub fn file_claim(&mut self, policy_id: u64, inside_job_evidence: f32) -> ClaimOutcome {
        let Some(p) = self.policies.get_mut(&policy_id) else {
            return ClaimOutcome::PolicyInactive;
        };
        if !p.active {
            return ClaimOutcome::PolicyInactive;
        }
        p.active = false;
        if inside_job_evidence >= 0.5 {
            return ClaimOutcome::DeniedFraud {
                suspect: p.holder.clone(),
            };
        }
        ClaimOutcome::Paid(p.coverage_amount)
    }

    /// Collect daily premiums; policies with unpaid premiums lapse.
    pub fn step_day(&mut self, credits: &mut BTreeMap<String, u32>) -> Vec<u64> {
        let mut lapsed = Vec::new();
        for p in self.policies.values_mut() {
            if !p.active {
                continue;
            }
            let prem = p.daily_premium.max(0) as u32;
            let bal = *credits.entry(p.holder.clone()).or_default();
            if bal >= prem {
                *credits.entry(p.holder.clone()).or_default() -= prem;
                *credits.entry(p.insurer.clone()).or_default() =
                    credits.entry(p.insurer.clone()).or_default().saturating_add(prem);
            } else {
                p.active = false;
                lapsed.push(p.id);
            }
        }
        lapsed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insurance_claims_pay_legitimate_loss_and_catch_arson_fraud() {
        let mut bureau = InsuranceBureau::default();
        let legit = bureau.underwrite("player", "valley_ins", InsuredAsset::Property(1), 1000, 0.05);
        let scam = bureau.underwrite("shady_boss", "valley_ins", InsuredAsset::Enterprise(2), 2000, 0.05);

        assert_eq!(bureau.file_claim(legit, 0.1), ClaimOutcome::Paid(1000));
        assert_eq!(
            bureau.file_claim(scam, 0.75),
            ClaimOutcome::DeniedFraud {
                suspect: "shady_boss".to_string()
            }
        );
    }
}

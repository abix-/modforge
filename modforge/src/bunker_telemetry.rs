//! Bunker Central Control Console & Readiness Telemetry (`Console 1`).
//!
//! Aggregates power watts, clean water reserves, mature hydroponic crops,
//! defense DPS, and Cozy Comfort into one crisp bunker health score &
//! actionable alert list so managing a deep multi-floor bunker stays effortless.

use serde::{Deserialize, Serialize};

/// Snapshot of bunker infrastructure inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BunkerMetrics {
    pub watts_generated: f32,
    pub watts_consumed: f32,
    pub clean_water_litres: f32,
    pub mature_hydro_beds: u32,
    pub total_defense_dps: f32,
    pub cozy_comfort: u32,
}

/// Computed bunker readiness report & alerts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BunkerHealthReport {
    pub readiness_score: u32,
    pub net_watts: f32,
    pub alerts: Vec<String>,
}

/// Evaluate overall bunker readiness and generate concise operator alerts.
pub fn evaluate_bunker_health(m: &BunkerMetrics) -> BunkerHealthReport {
    let net_watts = m.watts_generated - m.watts_consumed;
    let mut alerts = Vec::new();
    let mut score: i32 = 100;

    if net_watts < 0.0 {
        alerts.push(format!("POWER DEFICIT ({net_watts:+.0}W)"));
        score -= 30;
    }
    if m.clean_water_litres < 5.0 {
        alerts.push(format!("LOW CLEAN WATER ({:.1}L)", m.clean_water_litres));
        score -= 25;
    }
    if m.total_defense_dps < 20.0 {
        alerts.push("WEAK PERIMETER DEFENSES".into());
        score -= 15;
    }
    if m.mature_hydro_beds > 0 {
        alerts.push(format!("{} HYDRO BED(S) READY TO HARVEST", m.mature_hydro_beds));
    }

    score += (m.cozy_comfort as i32).min(25);
    BunkerHealthReport {
        readiness_score: score.max(0) as u32,
        net_watts,
        alerts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bunker_telemetry_flags_deficits_and_rewards_cozy_power_surplus() {
        let weak = evaluate_bunker_health(&BunkerMetrics {
            watts_generated: 40.0,
            watts_consumed: 90.0,
            clean_water_litres: 2.0,
            mature_hydro_beds: 0,
            total_defense_dps: 0.0,
            cozy_comfort: 1,
        });
        assert!(weak.readiness_score < 40);
        assert_eq!(weak.alerts.len(), 3);

        let strong = evaluate_bunker_health(&BunkerMetrics {
            watts_generated: 300.0,
            watts_consumed: 110.0,
            clean_water_litres: 45.0,
            mature_hydro_beds: 2,
            total_defense_dps: 120.0,
            cozy_comfort: 14,
        });
        assert!(strong.readiness_score >= 114);
        assert!(strong.alerts.iter().any(|a| a.contains("READY TO HARVEST")));
    }
}

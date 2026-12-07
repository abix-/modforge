//! Bulk Freight, Rail/Airship Shipments & Hijacking (`shipping.rs`).
//!
//! Pure engine-agnostic bulk freight layer: dispatch multi-day cargo shipments
//! across districts or bunkers with escort strength, pirate/raider hijacking
//! checks, and physical arrival accounting.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Status of a freight shipment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipmentStatus {
    InTransit,
    Arrived,
    Hijacked { by: String },
}

/// One bulk freight shipment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FreightShipment {
    pub id: u64,
    pub sender: String,
    pub receiver: String,
    pub commodity: String,
    pub qty: u32,
    pub escort_strength: f32,
    pub days_remaining: u32,
    pub status: ShipmentStatus,
}

/// Complete bulk freight network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FreightNetwork {
    pub next_id: u64,
    pub shipments: BTreeMap<u64, FreightShipment>,
}

impl FreightNetwork {
    pub fn dispatch(
        &mut self,
        sender: impl Into<String>,
        receiver: impl Into<String>,
        commodity: impl Into<String>,
        qty: u32,
        escort_strength: f32,
        transit_days: u32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.shipments.insert(
            id,
            FreightShipment {
                id,
                sender: sender.into(),
                receiver: receiver.into(),
                commodity: commodity.into(),
                qty: qty.max(1),
                escort_strength: escort_strength.max(0.0),
                days_remaining: transit_days.max(1),
                status: ShipmentStatus::InTransit,
            },
        );
        id
    }

    pub fn attempt_hijack(&mut self, shipment_id: u64, attacker: impl Into<String>, attack_power: f32) -> bool {
        let Some(s) = self.shipments.get_mut(&shipment_id) else {
            return false;
        };
        if s.status != ShipmentStatus::InTransit {
            return false;
        }
        if attack_power > s.escort_strength {
            s.status = ShipmentStatus::Hijacked { by: attacker.into() };
            true
        } else {
            false
        }
    }

    /// Advance all active shipments by one day; returns arrived `(receiver, commodity, qty)`.
    pub fn step_day(&mut self) -> Vec<(String, String, u32)> {
        let mut arrived = Vec::new();
        for s in self.shipments.values_mut() {
            if s.status != ShipmentStatus::InTransit {
                continue;
            }
            s.days_remaining = s.days_remaining.saturating_sub(1);
            if s.days_remaining == 0 {
                s.status = ShipmentStatus::Arrived;
                arrived.push((s.receiver.clone(), s.commodity.clone(), s.qty));
            }
        }
        arrived
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulk_freight_delivers_escorted_cargo_and_allows_hijacking_weak_convoys() {
        let mut net = FreightNetwork::default();
        let safe = net.dispatch("bunker_east", "town", "metal", 50, 80.0, 1);
        let weak = net.dispatch("town", "bunker_north", "fuel", 30, 15.0, 2);

        assert!(!net.attempt_hijack(safe, "raiders", 50.0));
        assert!(net.attempt_hijack(weak, "raiders", 40.0));
        assert_eq!(
            net.shipments[&weak].status,
            ShipmentStatus::Hijacked { by: "raiders".into() }
        );

        let delivered = net.step_day();
        assert_eq!(delivered, vec![("town".into(), "metal".into(), 50)]);
    }
}

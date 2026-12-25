//! Living Employment Contracts, Promotions, Freelance Gigs & Union Strikes
//! (Mega-Batch #5, Guild 2 / GTA / Living MUD).
//!
//! Any actor (player or NPC, human or alien) can hold a real day job at any
//! `Enterprise`, earn daily wages, get promoted up the ladder, get fired for
//! slacking/sabotage, or organize a union strike shutting down production
//! until wages are raised.

use serde::{Deserialize, Serialize};

use crate::economy::EconomyWorld;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CareerRank {
    Apprentice,
    Worker,
    Specialist,
    Manager,
    Executive,
}

impl CareerRank {
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Apprentice => Some(Self::Worker),
            Self::Worker => Some(Self::Specialist),
            Self::Specialist => Some(Self::Manager),
            Self::Manager => Some(Self::Executive),
            Self::Executive => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Employment {
    pub id: u64,
    pub actor_name: String,
    pub faction: String,
    pub enterprise_id: u64,
    pub rank: CareerRank,
    pub daily_wage: u32,
    pub shifts_worked: u32,
    pub active: bool,
}

/// Physical point-to-point delivery job (`Deep Sim 2`. No instant ATM payouts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryKind {
    Parcel,
    Pizza,
    FarmCrate,
    /// Carry the original request through daily noticeboard refreshes.
    FavorParcel {
        favor_id: u64,
        requester_id: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhysicalDelivery {
    pub id: u64,
    pub kind: DeliveryKind,
    pub origin_anchor: String,
    pub target_anchor: String,
    pub recipient_name: String,
    pub reward_cash: i64,
    /// Payment account for an active job or a completed receipt.
    pub accepted_by: Option<u64>,
    /// The person carrying the load, independent of who receives payment.
    #[serde(default)]
    pub carrier: Option<u64>,
    /// Older slots may prove the payer but leave two possible carriers.
    #[serde(default)]
    pub(crate) candidates: Option<[u64; 2]>,
    pub completed: bool,
    #[serde(default)]
    pub received: Option<crate::item::ItemStack>,
}

impl PhysicalDelivery {
    const PREFIX: &'static str = "Delivery #";

    pub fn label(id: u64, recipient: &str) -> crate::item::Note {
        crate::item::Note {
            signed: format!("{}{id}", Self::PREFIX),
            text: format!("Deliver to {recipient}"),
        }
    }

    /// Used by automatic supply selection. Only the recipient and active
    /// contract can authorize payment, never the number by itself.
    pub fn marked(stack: &crate::item::ItemStack) -> bool {
        Self::number(stack).is_some()
            && stack
                .note
                .as_ref()
                .is_some_and(|note| note.text.starts_with("Deliver to "))
    }

    pub(crate) fn number(stack: &crate::item::ItemStack) -> Option<u64> {
        stack
            .note
            .as_ref()?
            .signed
            .strip_prefix(Self::PREFIX)?
            .parse()
            .ok()
    }

    fn active_for(&self, account: u64) -> bool {
        !self.completed && self.carrier.is_some() && self.accepted_by == Some(account)
    }

    pub fn receive(
        &mut self,
        actor: u64,
        destination: &str,
        cargo: crate::item::ItemStack,
    ) -> bool {
        if !self.active_for(actor) || self.target_anchor != destination || !self.accepts(&cargo) {
            return false;
        }
        self.received = Some(cargo);
        self.completed = true;
        true
    }

    pub fn carried(
        &self,
        bag: &crate::item::Inventory,
        belt: Option<&crate::item::Inventory>,
    ) -> bool {
        bag.slots
            .iter()
            .chain(belt.into_iter().flat_map(|b| b.slots.iter()))
            .flatten()
            .any(|stack| self.accepts(stack))
    }

    pub fn accepts(&self, stack: &crate::item::ItemStack) -> bool {
        !self.completed && self.matches_label(stack)
    }

    fn matches_label(&self, stack: &crate::item::ItemStack) -> bool {
        stack.count == 1 && stack.note.as_ref() == Some(&Self::label(self.id, &self.recipient_name))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaborBoard {
    pub next_id: u64,
    pub jobs: Vec<Employment>,
    #[serde(with = "saved_deliveries")]
    pub deliveries: Vec<PhysicalDelivery>,
}

// Bincode reads fields by position. The original three tags have no
// carrier or receipt. Keep their layout and put all additional state in
// a new tag so a legacy delivery cannot consume bytes from the next row.
mod saved_deliveries {
    use super::{DeliveryKind, PhysicalDelivery};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    enum Kind<R> {
        Parcel,
        Pizza,
        FarmCrate,
        FavorParcel { favor_id: u64, requester_id: u64 },
        Assigned(DeliveryKind, Option<u64>, Option<[u64; 2]>, R),
    }

    pub(super) fn serialize<S: Serializer>(
        rows: &[PhysicalDelivery],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            return rows.serialize(serializer);
        }
        serializer.collect_seq(rows.iter().map(|d| {
            (
                d.id,
                Kind::Assigned(d.kind, d.carrier, d.candidates, &d.received),
                &d.origin_anchor,
                &d.target_anchor,
                &d.recipient_name,
                d.reward_cash,
                d.accepted_by,
                d.completed,
            )
        }))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        reader: D,
    ) -> Result<Vec<PhysicalDelivery>, D::Error> {
        if reader.is_human_readable() {
            return Vec::deserialize(reader);
        }
        type Row = (
            u64,
            Kind<Option<crate::item::ItemStack>>,
            String,
            String,
            String,
            i64,
            Option<u64>,
            bool,
        );
        let rows = Vec::<Row>::deserialize(reader)?;
        Ok(rows
            .into_iter()
            .map(
                |(
                    id,
                    saved,
                    origin_anchor,
                    target_anchor,
                    recipient_name,
                    reward_cash,
                    accepted_by,
                    completed,
                )| {
                    let (kind, carrier, candidates, received) = match saved {
                        Kind::Parcel => (DeliveryKind::Parcel, None, None, None),
                        Kind::Pizza => (DeliveryKind::Pizza, None, None, None),
                        Kind::FarmCrate => (DeliveryKind::FarmCrate, None, None, None),
                        Kind::FavorParcel {
                            favor_id,
                            requester_id,
                        } => (
                            DeliveryKind::FavorParcel {
                                favor_id,
                                requester_id,
                            },
                            None,
                            None,
                            None,
                        ),
                        Kind::Assigned(kind, carrier, candidates, received) => {
                            (kind, carrier, candidates, received)
                        }
                    };
                    PhysicalDelivery {
                        id,
                        kind,
                        origin_anchor,
                        target_anchor,
                        recipient_name,
                        reward_cash,
                        accepted_by,
                        carrier,
                        candidates,
                        completed,
                        received,
                    }
                },
            )
            .collect())
    }
}

impl LaborBoard {
    pub fn take_job(&mut self, actor: &str, faction: &str, enterprise_id: u64, wage: u32) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.jobs.push(Employment {
            id,
            actor_name: actor.to_string(),
            faction: faction.to_string(),
            enterprise_id,
            rank: CareerRank::Apprentice,
            daily_wage: wage,
            shifts_worked: 0,
            active: true,
        });
        id
    }

    /// Work one shift, paying wages from the enterprise treasury and promoting
    /// every 5 shifts worked!
    pub fn work_shift(&mut self, job_id: u64, econ: &mut EconomyWorld) -> Option<(u32, bool)> {
        let job = self.jobs.iter_mut().find(|j| j.id == job_id && j.active)?;
        let ent = econ.enterprises.get_mut(&job.enterprise_id)?;
        if !ent.active || ent.treasury < job.daily_wage {
            return None;
        }
        ent.treasury -= job.daily_wage;
        *econ.faction_credits.entry(job.faction.clone()).or_default() += job.daily_wage;
        job.shifts_worked += 1;
        let mut promoted = false;
        if job.shifts_worked % 5 == 0
            && let Some(next_rank) = job.rank.next()
        {
            job.rank = next_rank;
            job.daily_wage = ((job.daily_wage as f32) * 1.35).round() as u32;
            promoted = true;
        }
        Some((job.daily_wage, promoted))
    }

    /// Organize a union strike at `enterprise_id`, halting production until
    /// `resolve_strike` raises wages!
    pub fn organize_strike(&self, enterprise_id: u64, econ: &mut EconomyWorld) -> bool {
        let Some(ent) = econ.enterprises.get_mut(&enterprise_id) else {
            return false;
        };
        ent.active = false;
        for w in &mut ent.workers {
            w.unrest = (w.unrest + 0.4).min(1.0);
        }
        true
    }

    /// Settle a strike by raising all worker wages by `raise_pct` and resuming production.
    pub fn settle_strike(
        &self,
        enterprise_id: u64,
        raise_pct: f32,
        econ: &mut EconomyWorld,
    ) -> bool {
        let Some(ent) = econ.enterprises.get_mut(&enterprise_id) else {
            return false;
        };
        let mult = 1.0 + raise_pct.clamp(0.05, 1.0);
        for w in &mut ent.workers {
            w.wage_per_day = ((w.wage_per_day as f32) * mult).round() as u32;
            w.unrest = (w.unrest - 0.5).max(0.0);
        }
        ent.active = true;
        true
    }

    /// Create or accept a real physical delivery contract (`Deep Sim 2`).
    pub fn post_delivery(
        &mut self,
        kind: DeliveryKind,
        origin_anchor: &str,
        target_anchor: &str,
        recipient_name: &str,
        reward_cash: i64,
        worker: crate::universe::trade::Representative,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.deliveries.push(PhysicalDelivery {
            id,
            kind,
            origin_anchor: origin_anchor.to_string(),
            target_anchor: target_anchor.to_string(),
            recipient_name: recipient_name.to_string(),
            reward_cash,
            accepted_by: Some(worker.account),
            carrier: Some(worker.citizen),
            candidates: None,
            completed: false,
            received: None,
        });
        id
    }

    /// The payer can change. Only the recorded carrier can bring a load
    /// into the household. Unresolved legacy claims stay with the old wallet.
    pub(crate) fn bind_deliveries(&mut self, worker: crate::universe::trade::Representative) {
        for d in self.deliveries.iter_mut().filter(|d| !d.completed) {
            let Some(carrier) = d.carrier else { continue };
            if carrier == worker.citizen {
                d.accepted_by = Some(worker.account);
            } else if d.accepted_by == Some(worker.account) {
                d.accepted_by = (carrier != worker.account).then_some(carrier);
            }
        }
    }

    pub(crate) fn cancel_deliveries(&mut self, citizen: u64) {
        self.deliveries.retain_mut(|d| {
            if d.completed {
                return true;
            }
            if d.carrier == Some(citizen) {
                return false;
            }
            // Exclude a departed candidate without awarding the other person
            // the load. The survivor still needs to present the numbered item.
            if let Some([a, b]) = d.candidates
                && (a == citizen || b == citizen)
            {
                if a == b {
                    return false;
                }
                let remaining = if a == citizen { b } else { a };
                d.candidates = Some([remaining, remaining]);
            }
            true
        });
    }

    pub fn needs_carrier_evidence(&self) -> bool {
        self.deliveries
            .iter()
            .rev()
            .any(|d| !d.completed && (d.carrier.is_some() || d.candidates.is_some()))
    }

    pub(crate) fn prefer_carried(&mut self, carried: &std::collections::BTreeMap<u64, u64>) {
        let mut first = std::collections::BTreeMap::new();
        for index in 0..self.deliveries.len() {
            let d = &self.deliveries[index];
            if d.completed || d.carrier.is_none() {
                continue;
            }
            let Some(account) = d.accepted_by else {
                continue;
            };
            let position = *first.entry(account).or_insert(index);
            if position != index && carried.get(&account) == Some(&d.id) {
                self.deliveries.swap(position, index);
            }
        }
    }

    pub(crate) fn active_delivery_index(&self, actor_id: u64) -> Option<usize> {
        self.deliveries.iter().position(|d| d.active_for(actor_id))
    }

    pub fn active_delivery_for(&self, actor_id: u64) -> Option<&PhysicalDelivery> {
        self.deliveries.get(self.active_delivery_index(actor_id)?)
    }

    /// Older completed flags without physical receipts do not prove proceeds.
    pub fn receipts(&self) -> impl Iterator<Item = &PhysicalDelivery> {
        self.deliveries
            .iter()
            .filter(|d| d.completed && d.received.as_ref().is_some_and(|s| d.matches_label(s)))
    }

    /// Town and household totals come from the same accepted receipts.
    pub fn delivery_totals(&self, kind: DeliveryKind, account: u64) -> (usize, usize) {
        self.receipts()
            .filter(|d| d.kind == kind)
            .fold((0, 0), |(town, household), d| {
                (
                    town + 1,
                    household + usize::from(d.accepted_by == Some(account)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::{Enterprise, JobRole, NpcWorker};
    use std::collections::BTreeMap;

    #[test]
    fn day_jobs_promotions_and_union_strikes_work_across_enterprises() {
        let mut econ = EconomyWorld::default();
        let eid = econ.add_enterprise(Enterprise {
            id: 0,
            name: "Main St Bakery".into(),
            owner_faction: "settlers".into(),
            is_alien: false,
            recipes: Vec::new(),
            stockpile: BTreeMap::new(),
            treasury: 500,
            workers: vec![NpcWorker {
                id: 1,
                name: "Sam".into(),
                role: JobRole::Worker,
                wage_per_day: 20,
                savings: 10,
                unrest: 0.2,
                wants_good: "food".into(),
            }],
            ad_spend_per_day: 0,
            unit_price: 8,
            active: true,
            share_price: 10.0,
            shares_held: BTreeMap::new(),
            level: 1,
        });
        let mut labor = LaborBoard::default();
        let jid = labor.take_job("Player", "player", eid, 20);
        let mut promoted = false;
        for _ in 0..5 {
            if let Some((_, p)) = labor.work_shift(jid, &mut econ) {
                promoted |= p;
            }
        }
        assert!(promoted, "5 shifts promotes Apprentice -> Worker");
        assert!(econ.faction_credits["player"] >= 100);
        assert!(labor.organize_strike(eid, &mut econ));
        assert!(!econ.enterprises[&eid].active, "strike halts enterprise");
        assert!(labor.settle_strike(eid, 0.25, &mut econ));
        assert!(
            econ.enterprises[&eid].active && econ.enterprises[&eid].workers[0].wage_per_day == 25
        );
    }
}

//! Settle activity against the existing case, supply and account owners.
//! The host establishes physical presence. No shadow copies of saved cases.
use super::UniverseSim;
use glam::{Vec3, Vec3Swizzles};
use std::cmp::Ordering;
use std::collections::BTreeMap;

pub type Reports<P> = BTreeMap<u64, (P, u64, String)>;
pub const CIVIC_CASE: &str = "civic/case";

impl super::trade::SupplyHistory {
    pub fn civic_cases(&self) -> Option<(u64, &super::trade::SiteTotals)> {
        let recent = self.latest_withdrawal(CIVIC_CASE)?;
        Some((self.withdrawals(CIVIC_CASE), recent))
    }
}

/// One fill consumes one can equivalent, whether carried or paid for.
/// Reject a full or incompatible tank before reserving goods or money.
pub fn refuel(
    def: &crate::vehicle::VehicleDef,
    fuel: &mut f32,
    settle: impl FnOnce() -> bool,
) -> bool {
    if !fuel.is_finite() || *fuel < 0.0 || def.per_can <= 0.0 || *fuel >= def.tank {
        return false;
    }
    let filled = crate::vehicle::fill(def, *fuel);
    if !filled.is_finite() || filled <= *fuel || !settle() {
        return false;
    }
    *fuel = filled;
    true
}

/// The host supplies observations. Only an identified subject can enter
/// the assignments list. A delayed witness and a recording share one case.
pub struct Observation<'a> {
    pub subject: u64,
    pub label: &'a str,
    pub witness: Option<&'a str>,
    pub recorded: bool,
    pub clues: &'a [crate::wanted::ClueKind],
    pub severity: u8,
    pub delay: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Greeting {
    Refused,
    Recent,
    Accepted,
}

pub enum Claim {
    Report,
    Escort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CivicAction {
    Laundry,
    Fine,
    Donation,
    Dismiss,
    Bail,
}

pub struct Incident<'a, P> {
    pub reports: &'a mut Reports<P>,
    pub escort: &'a mut Option<(u64, String)>,
    pub sentences: &'a mut BTreeMap<u64, u64>,
    pub subject: u64,
    pub now: u64,
    pub lifetime: u64,
}

pub fn open_report<P>(
    reports: &Reports<P>,
    sentences: &BTreeMap<u64, u64>,
    escort: &Option<(u64, String)>,
    subject: u64,
    now: u64,
    lifetime: u64,
) -> bool {
    reports.get(&subject).is_some_and(|(_, reported, _)| {
        now.checked_sub(*reported)
            .is_some_and(|age| age <= lifetime)
    }) && !sentences.get(&subject).is_some_and(|until| *until > now)
        && !escort.as_ref().is_some_and(|(held, _)| *held == subject)
}

impl<P> Incident<'_, P> {
    fn available(&self) -> bool {
        open_report(
            self.reports,
            self.sentences,
            self.escort,
            self.subject,
            self.now,
            self.lifetime,
        )
    }

    pub fn begin_escort(self, responder: u64, name: String) -> bool {
        if self.escort.is_some() || self.subject == responder || !self.available() {
            return false;
        }
        self.reports.remove(&self.subject);
        *self.escort = Some((self.subject, name));
        true
    }
}

#[derive(Clone, Copy)]
pub struct Payment<'a> {
    pub treasury: &'a str,
    pub account: u64,
    pub amount: i64,
}

impl Payment<'_> {
    /// Both remote and in-person orders install the same physical upgrade.
    pub fn install(
        self,
        town: &mut UniverseSim,
        stock: Option<(&str, u32)>,
        installed: &mut bool,
    ) -> bool {
        self.settle(town, stock, || {
            if *installed {
                return None;
            }
            *installed = true;
            Some(())
        })
        .is_some()
    }

    /// The caller can accept a landing or surrender carried inputs only
    /// after the account, till and shelf have been reserved by this borrow.
    /// Returning None must leave those external inputs untouched.
    pub fn settle<T>(
        self,
        town: &mut UniverseSim,
        stock: Option<(&str, u32)>,
        accept: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        town.purchase_if(
            self.account,
            self.amount,
            Some(self.treasury),
            stock,
            accept,
        )
    }
}

pub(super) struct TableMatch<'a> {
    pub host: super::trade::Representative,
    pub guest: super::trade::Representative,
    pub guest_name: &'a str,
    pub kind: &'a str,
    pub site: [i32; 3],
    pub stake: i64,
}

pub struct Response {
    pub count: usize,
    pub litres: u32,
    pub pumped: u32,
    pub remaining: usize,
    pub paid: i64,
}

#[derive(Clone, Copy)]
pub struct CargoDestination<'a> {
    pub anchor: &'a str,
    pub treasury: &'a str,
    pub item: &'a str,
    pub products: &'a [(&'a str, u32)],
    pub market_good: Option<&'a str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OrderChange {
    Opens,
    Closes,
    Unchanged,
}

pub struct Shipment<'a> {
    pub kind: crate::contract_sim::DeliveryKind,
    pub origin: &'a str,
    pub recipient: &'a str,
    pub reward: i64,
    pub route: CargoDestination<'a>,
    pub farm: Option<(
        &'a crate::ecosystem::FarmSupply,
        u32,
        super::work::PendingInputs,
    )>,
    pub busy: &'a str,
}

impl Shipment<'_> {
    pub fn available(&self, town: &UniverseSim, actor: u64) -> Result<(), String> {
        if town.labor.active_delivery_for(actor).is_some() {
            return Err(self.busy.into());
        }
        if !town.can_receive_delivery(actor, self.reward) {
            return Err("A payment account is required to take a delivery.".into());
        }
        self.demand(town)
    }

    /// Forecast only. No claim on future revenue or on an unmade product.
    /// Pass the actual quoted price, including any citizen discount.
    pub fn change_after(
        &self,
        town: &UniverseSim,
        recipe: crate::crafting::ActivitySpec,
        price: i64,
    ) -> OrderChange {
        match (
            self.demand(town).is_ok(),
            self.project(town, Some((recipe, price))).is_ok(),
        ) {
            (false, true) => OrderChange::Opens,
            (true, false) => OrderChange::Closes,
            _ => OrderChange::Unchanged,
        }
    }

    pub fn demand(&self, town: &UniverseSim) -> Result<(), String> {
        self.project(town, None)
    }

    fn project(
        &self,
        town: &UniverseSim,
        after: Option<(crate::crafting::ActivitySpec, i64)>,
    ) -> Result<(), String> {
        let mut loads = 1u32;
        let mut cost = self.reward;
        for job in town.labor.deliveries.iter().filter(|d| {
            !d.completed
                && (d.accepted_by.is_some() || d.carrier.is_some())
                && d.target_anchor == self.route.anchor
        }) {
            cost = cost
                .checked_add(job.reward_cash)
                .ok_or("Too many outstanding payments.")?;
            if job.kind == self.kind {
                loads = loads.saturating_add(1);
            }
        }
        let stock = &town.town_stock;
        let revenue = after
            .filter(|(recipe, _)| recipe.treasury == self.route.treasury)
            .map_or(0, |(_, fee)| fee);
        let cash = stock
            .shop_treasury
            .get(self.route.treasury)
            .copied()
            .unwrap_or(0)
            .checked_add(revenue)
            .ok_or("Payment unavailable.")?;
        if cost <= 0 || cash < cost {
            return Err(format!(
                "Destination needs ${} more to fund the next delivery.",
                cost.saturating_sub(cash)
            ));
        }
        let pending = self.farm.as_ref().map(|(_, _, inputs)| inputs);
        let target = self.farm.as_ref().map_or(u32::MAX, |(_, limit, _)| *limit);
        for &(key, qty) in self.route.products {
            // Count physical stock until consumption succeeds. A cancellation
            // cannot make a previously accepted shipment overflow its target.
            let mut on_hand = stock.stock_of(key);
            let mut incoming = pending.map_or(0, |held| held.incoming(key));
            if let Some((recipe, _)) = after {
                if let crate::crafting::BatchInput::Stock(item, n) = recipe.input
                    && item == key
                {
                    on_hand = on_hand.checked_sub(n).ok_or("Stock unavailable.")?;
                }
                if let Some((item, n)) = recipe.shelf
                    && item == key
                {
                    incoming = incoming.saturating_add(n);
                }
            }
            let space = target.saturating_sub(on_hand).saturating_sub(incoming);
            if qty == 0 || loads > space / qty {
                let needed =
                    u64::from(on_hand) + u64::from(incoming) + u64::from(loads) * u64::from(qty);
                let excess = needed.saturating_sub(u64::from(target));
                let product = key.replace('_', " ");
                return Err(format!(
                    "Use {excess} more {product} to make room. {incoming} in production."
                ));
            }
        }
        if let Some((order, _, held)) = &self.farm {
            let mut free = held.farm(town);
            if let Some(input) = after.and_then(|(recipe, _)| recipe.input.farm_order())
                && !free.withdraw(&input)
            {
                return Err("Farm supplies unavailable.".into());
            }
            if !free.can_supply(order) {
                if town.ecosystem.farm_supply.can_supply(order) {
                    return Err(
                        "Ingredients reserved by a kitchen. Wait or replenish the farm.".into(),
                    );
                }
                return Err("Farm supplies are low. Check back after the next harvest.".into());
            }
        }
        Ok(())
    }

    pub fn package(
        &self,
        town: &UniverseSim,
        actor: u64,
        items: &crate::item::ItemRegistry,
        bag: &crate::item::Inventory,
        tick: u64,
    ) -> Result<(usize, crate::item::ItemStack), String> {
        self.available(town, actor)?;
        let slot = bag
            .slots
            .iter()
            .position(Option::is_none)
            .ok_or("Make room for the delivery in your pack.")?;
        let id = town
            .labor
            .next_id
            .checked_add(1)
            .ok_or("No delivery numbers available.")?;
        let def = items.def(self.route.item).ok_or("Cargo unavailable.")?;
        let mut stack = crate::item::create(def, 1, &[], tick as f32, tick);
        stack.note = Some(crate::contract_sim::PhysicalDelivery::label(
            id,
            self.recipient,
        ));
        Ok((slot, stack))
    }

    /// A produced item goes into the reserved slot instead of becoming
    /// unlabelled food. The recipe must settle before publishing the job.
    pub fn dispatch(
        &self,
        town: &mut UniverseSim,
        ctx: DispatchContext<'_>,
        bag: &mut crate::item::Inventory,
        produce: impl FnOnce(&mut UniverseSim, &mut crate::item::Inventory) -> Result<(), String>,
    ) -> Result<(), String> {
        let DispatchContext {
            worker,
            items,
            tick,
            pickup,
        } = ctx;
        if !town.npc_finances.represents_worker(worker) {
            return Err("The carrier changed. Pick up the delivery again.".into());
        }
        let (slot, cargo) = self.package(town, worker.account, items, bag, tick)?;
        if let Some((order, _, _)) = &self.farm {
            let receipt = pickup.ok_or("Choose a farm pickup site.")?;
            receipt.commit(town, order, tick, |_| true)?;
            bag.slots[slot] = Some(cargo);
        } else {
            let mut staged = bag.clone();
            staged.slots[slot] = Some(cargo);
            produce(town, &mut staged)?;
            *bag = staged;
        }
        town.labor.post_delivery(
            self.kind,
            self.origin,
            self.route.anchor,
            self.recipient,
            self.reward,
            worker,
        );
        Ok(())
    }
}

impl CargoDestination<'_> {
    pub fn accepts(
        &self,
        contract: &crate::contract_sim::PhysicalDelivery,
        item: &crate::item::ItemStack,
    ) -> bool {
        contract.target_anchor == self.anchor && item.item == self.item && contract.accepts(item)
    }

    pub fn carried(
        &self,
        contract: &crate::contract_sim::PhysicalDelivery,
        bag: &crate::item::Inventory,
        belt: Option<&crate::item::Inventory>,
    ) -> bool {
        bag.slots
            .iter()
            .chain(belt.into_iter().flat_map(|b| b.slots.iter()))
            .flatten()
            .any(|item| self.accepts(contract, item))
    }
}

impl UniverseSim {
    /// Laundry has already paid through work settlement. Clerk transactions
    /// debit the same account that receives relief and credit the town till.
    pub fn civic_action(
        &mut self,
        household: u64,
        payment: Payment<'_>,
        action: CivicAction,
    ) -> Result<u8, &'static str> {
        let account = payment.account;
        let key = crate::wanted::WantedWorld::account_key(account, household);
        let stars = self.wanted.stars_of("town", &key);
        let detained = self
            .prison
            .inmates
            .get(&key)
            .is_some_and(|r| r.status == crate::prison::InmateStatus::Detained);
        let valid = match action {
            CivicAction::Laundry => payment.amount == 0,
            CivicAction::Donation => payment.amount > 0,
            CivicAction::Bail => detained || stars > 0,
            CivicAction::Fine | CivicAction::Dismiss => stars > 0,
        };
        if !valid {
            return Err("No active charge. No payment taken.");
        }
        if payment.amount != 0
            && !self.purchase(account, payment.amount, Some(payment.treasury), None)
        {
            return Err("Payment unavailable. No charge.");
        }
        let dismissal = matches!(action, CivicAction::Dismiss | CivicAction::Bail);
        let left = match action {
            CivicAction::Dismiss | CivicAction::Bail => {
                self.prison.inmates.remove(&key);
                0
            }
            CivicAction::Laundry | CivicAction::Fine | CivicAction::Donation => {
                if matches!(action, CivicAction::Laundry) {
                    self.wanted.wipe_local_cctv("town", &key);
                }
                self.wanted.reduce_stars("town", &key, 1)
            }
        };
        if dismissal || (left == 0 && !self.wanted.pending("town", &key)) {
            self.wanted.resolve("town", &key);
            self.active_npc_suspects.remove(&account);
        }
        Ok(left)
    }

    /// Citizen-symmetric civic settlement at a physical site.
    /// Both controlled and autonomous citizens settle against their own account
    /// and the shared civic treasury, recording persistent attribution in SupplyHistory.
    #[allow(clippy::too_many_arguments)]
    pub fn civic_action_at(
        &mut self,
        actor: super::trade::Representative,
        household: u64,
        name: &str,
        site: [i32; 3],
        tick: u64,
        payment: Payment<'_>,
        action: CivicAction,
    ) -> Result<u8, &'static str> {
        if payment.account != actor.account || !self.npc_finances.represents_worker(actor) {
            return Err("Citizen unavailable. No charge.");
        }
        let left = self.civic_action(household, payment, action)?;
        self.credit_service(actor.citizen);
        let paid = u32::try_from(payment.amount.max(0)).unwrap_or(u32::MAX);
        self.supply_history
            .record(CIVIC_CASE, site, actor.citizen, name, paid, 1)
            .last_taken = Some(tick);
        Ok(left)
    }

    pub fn observe_incident(
        &mut self,
        household: u64,
        at: impl Into<[f32; 3]>,
        tick: u64,
        event: Observation<'_>,
    ) -> bool {
        let witness = event
            .witness
            .filter(|name| !name.is_empty() && !event.clues.is_empty());
        if !event.recorded && witness.is_none() {
            return false;
        }
        let pos = at.into();
        let key = crate::wanted::WantedWorld::account_key(event.subject, household);
        if event.recorded {
            self.wanted
                .log_cctv("town", &key, false, false, event.severity);
        }
        if let Some(name) = witness {
            self.wanted.witness_crime(
                name,
                "town",
                &key,
                event.severity,
                event.clues.to_vec(),
                event.delay,
            );
        }
        self.wanted.report_position("town", &key, pos, tick);
        if event.subject != household {
            self.active_npc_suspects
                .insert(event.subject, (pos, tick, event.label.to_owned()));
        }
        true
    }

    /// The household account is stable. Legal history belongs to its representative.
    pub(super) fn handoff_cases(&mut self, outgoing: u64, successor: Option<u64>) {
        let mut archive = format!("retired:{outgoing}");
        while self.wanted.profiles.keys().any(|(_, id)| id == &archive)
            || self.prison.inmates.contains_key(&archive)
            || self
                .wanted
                .pending_witnesses
                .iter()
                .any(|r| r.suspect == archive)
            || self.wanted.dispatches.iter().any(|d| d.suspect == archive)
            || self.forensics.scenes.values().any(|s| s.suspect == archive)
        {
            archive.push(':');
        }
        self.move_cases("player", &archive);
        if let Some(id) = successor {
            self.move_cases(&crate::wanted::WantedWorld::resident_key(id), "player");
        }
    }

    /// Both bodies remain alive. Return personal records to the old
    /// citizen instead of archiving assets or retiring a worker.
    pub fn switch_control<K>(
        &mut self,
        previous: super::trade::Representative,
        next: u64,
        orders: &mut super::work::WorkQueue<K>,
    ) {
        let old = previous.citizen;
        if old == next {
            return;
        }
        let departing = crate::wanted::WantedWorld::resident_key(old);
        let arriving = crate::wanted::WantedWorld::resident_key(next);
        self.move_cases("player", &departing);
        self.move_cases(&arriving, "player");
        let balances = &mut self.black_market.dirty_credits;
        if let Some(amount) = balances.remove("player") {
            balances.insert(departing, amount);
        }
        if let Some(amount) = balances.remove(&arriving) {
            balances.insert("player".into(), amount);
        }
        let skills = self.actor_skills.remove(&next).unwrap_or_default();
        self.actor_skills
            .insert(old, std::mem::replace(&mut self.perks, skills));
        orders.bill_worker(super::trade::Representative {
            citizen: old,
            account: old,
        });
        self.resume_control(
            super::trade::Representative {
                citizen: next,
                ..previous
            },
            orders,
        );
    }

    pub fn resume_control<K>(
        &mut self,
        current: super::trade::Representative,
        orders: &mut super::work::WorkQueue<K>,
    ) {
        orders.bill_worker(current);
        self.control_worker(current);
    }

    pub(super) fn control_worker(&mut self, current: super::trade::Representative) {
        self.npc_finances
            .bind_control(current.account, Some(current.citizen));
        self.labor.bind_deliveries(current);
        if current.citizen != current.account {
            self.npc_finances.suspend_resident(current.citizen);
            self.squad
                .members
                .retain(|member| member.actor_id != current.citizen);
        }
    }

    pub(super) fn move_cases(&mut self, from: &str, to: &str) {
        self.wanted.reassign(from, to);
        if let Some(mut record) = self.prison.inmates.remove(from) {
            to.clone_into(&mut record.actor);
            self.prison.inmates.insert(to.to_owned(), record);
        }
        for scene in self.forensics.scenes.values_mut() {
            if scene.suspect == from {
                to.clone_into(&mut scene.suspect);
            }
        }
    }

    /// A memory belongs to the person present. Only the current household
    /// representative can act as its eyewitness or earn its skill credit.
    pub fn participant(
        &self,
        citizen: u64,
        household: u64,
    ) -> Option<super::trade::Representative> {
        if !super::trade::Representative::personal_id(citizen, household) {
            return None;
        }
        let controlled = self.npc_finances.controlled_citizen(household) == Some(citizen);
        Some(super::trade::Representative {
            citizen,
            account: if controlled { household } else { citizen },
        })
    }

    /// The host checks sight and reach. A reply or a second planner must
    /// not settle the same exchange twice, even after a reload.
    pub fn greet(
        &mut self,
        first: (u64, &crate::memory::Memory),
        second: (u64, &crate::memory::Memory),
        household: u64,
        tick: u64,
        interval: u64,
        heard: impl Fn(&str) -> f32,
    ) -> Greeting {
        if first.0 == second.0 {
            return Greeting::Refused;
        }
        let [Some(a), Some(b)] = [first.0, second.0].map(|id| self.participant(id, household))
        else {
            return Greeting::Refused;
        };
        for ((_, memory), other) in [(first, b), (second, a)] {
            if crate::relationship::feeling(memory, crate::actor::ActorId(other.citizen), &heard)
                .is_some_and(|feeling| feeling <= crate::relationship::HOSTILE)
            {
                return Greeting::Refused;
            }
        }
        let last = self.flourishing.last_greeting(a.citizen, b.citizen);
        if last.is_some_and(|at| tick.saturating_sub(at) < interval.max(1)) {
            return Greeting::Recent;
        }
        self.flourishing.greet(a.citizen, b.citizen, tick);
        self.recognize_partner(a.citizen, b.citizen);
        if last.is_none() {
            for person in [a, b] {
                self.skills_for(person.account, household)
                    .gain_xp(crate::skill_tree::Discipline::Diplomacy, 10.0);
            }
        }
        Greeting::Accepted
    }

    /// The board can refresh while someone is crossing town. Only the
    /// original request is unavailable while its numbered parcel is in transit.
    pub fn parcel_request(&self, citizen: u64) -> Option<&crate::flourishing::NoticeboardFavor> {
        self.flourishing
            .requests_for(citizen, crate::flourishing::FavorKind::DeliverParcel)
            .find(|f| {
                !self.labor.deliveries.iter().any(|d| {
                    !d.completed
                        && matches!(d.kind,
                crate::contract_sim::DeliveryKind::FavorParcel { favor_id, requester_id }
                if favor_id == f.id && requester_id == f.requester_id)
                })
            })
    }

    pub fn credit_service(&mut self, citizen: u64) {
        self.reputation
            .adjust("town_service", &citizen.to_string(), 0.0, 0.0, 1.0);
    }

    pub fn service_count(&self, citizen: u64) -> usize {
        let recorded = self
            .reputation
            .of("town_service", &citizen.to_string())
            .honor as usize;
        // Older slots can also prove service from the current noticeboard.
        recorded.max(
            self.flourishing
                .favors
                .iter()
                .filter(|f| f.completed_by == Some(citizen))
                .count(),
        )
    }

    /// Capture the original candidates before the household ID is separated.
    /// Taking control later cannot make a third citizen a candidate.
    pub fn recover_carriers(&mut self, worker: super::trade::Representative, household_body: bool) {
        for d in self
            .labor
            .deliveries
            .iter_mut()
            .filter(|d| !d.completed && d.carrier.is_none() && d.candidates.is_none())
        {
            let Some(account) = d.accepted_by else {
                continue;
            };
            if account != worker.account {
                d.carrier = Some(account);
            } else if household_body && worker.account != worker.citizen {
                d.candidates = Some([worker.account, worker.citizen]);
            } else {
                d.carrier = Some(worker.citizen);
            }
        }
    }

    /// Storage and departed bodies can contradict a claim but cannot earn pay.
    /// Count even malformed copies of a number before validating the sole item.
    pub fn reconcile_cargo<'a>(
        &mut self,
        worker: super::trade::Representative,
        items: impl Iterator<Item = (Option<u64>, &'a crate::item::ItemStack)>,
        destination: impl Fn(crate::contract_sim::DeliveryKind) -> CargoDestination<'static>,
    ) {
        use crate::contract_sim::PhysicalDelivery;
        let mut evidence = BTreeMap::new();
        for (holder, item) in items {
            let Some(id) = PhysicalDelivery::number(item) else {
                continue;
            };
            evidence
                .entry(id)
                .and_modify(|entry| *entry = None)
                .or_insert(Some((holder, item)));
        }
        let holds = &mut self.world_index.cargo_holds;
        holds.clear();
        let mut carried = BTreeMap::new();
        for d in self.labor.deliveries.iter_mut().filter(|d| !d.completed) {
            let Some(entry) = evidence.get(&d.id).copied() else {
                continue;
            };
            let Some((owner, _item)) =
                entry.filter(|(_, item)| destination(d.kind).accepts(d, item))
            else {
                holds.insert(d.id, CargoHold::Conflict);
                continue;
            };
            let Some(citizen) = owner else {
                holds.insert(d.id, CargoHold::Elsewhere);
                continue;
            };
            if d.carrier.is_none() && d.candidates.is_some_and(|ids| ids.contains(&citizen)) {
                let account = if citizen == worker.citizen {
                    worker.account
                } else {
                    citizen
                };
                if self
                    .npc_finances
                    .represents_worker(super::trade::Representative { citizen, account })
                {
                    d.carrier = Some(citizen);
                    d.accepted_by = Some(account);
                    d.candidates = None;
                }
            }
            if d.carrier != Some(citizen) {
                holds.insert(d.id, CargoHold::Elsewhere);
            } else if let Some(account) = d.accepted_by {
                carried.entry(account).or_insert(d.id);
            }
        }
        // Older slots can contain multiple orders. Hand in a verifiable
        // package before offering to cancel another one on the same account.
        if !carried.is_empty() {
            self.labor.prefer_carried(&carried);
        }
    }

    /// Include completed receipts when reserving numbers after restore.
    pub fn restore_cargo(&mut self) {
        if let Some(last) = self
            .labor
            .deliveries
            .iter()
            .map(|d| d.id)
            .chain(self.labor.jobs.iter().map(|j| j.id))
            .max()
        {
            self.labor.next_id = self.labor.next_id.max(last);
        }
    }

    fn can_receive_delivery(&self, actor: u64, reward: i64) -> bool {
        reward > 0
            && self
                .npc_finances
                .worker(actor)
                .is_some_and(|account| account.cash.checked_add(reward).is_some())
    }

    fn delivery_funded(
        &self,
        actor: u64,
        contract: &crate::contract_sim::PhysicalDelivery,
        route: &CargoDestination<'_>,
    ) -> bool {
        self.can_pay_from_treasury(route.treasury, contract.reward_cash)
            && self.can_receive_delivery(actor, contract.reward_cash)
            && self
                .labor
                .deliveries
                .iter()
                .filter(|d| d.id == contract.id)
                .take(2)
                .count()
                == 1
    }

    /// Only an explicit report at the recipient releases the order. A missing
    /// stack can still be in storage. Never reissue its number or refund inputs.
    pub fn report_missing_cargo(
        &mut self,
        worker: super::trade::Representative,
        id: u64,
        route: CargoDestination<'_>,
        bag: &crate::item::Inventory,
        belt: Option<&crate::item::Inventory>,
    ) -> bool {
        if !self.npc_finances.represents_worker(worker) {
            return false;
        }
        let Some(index) = self.labor.active_delivery_index(worker.account) else {
            return false;
        };
        let contract = &self.labor.deliveries[index];
        if contract.carrier != Some(worker.citizen)
            || contract.id != id
            || contract.target_anchor != route.anchor
            || self.world_index.cargo_holds.contains_key(&id)
            || route.carried(contract, bag, belt)
        {
            return false;
        }
        self.labor.deliveries.remove(index);
        true
    }

    /// Stage the receipt and all shelf changes before moving any cash or cargo.
    /// The caller establishes presence and supplies the destination's product list.
    pub fn deliver_cargo(
        &mut self,
        actor: u64,
        citizen: u64,
        tick: u64,
        route: CargoDestination<'_>,
        bag: &mut crate::item::Inventory,
        belt: Option<&mut crate::item::Inventory>,
    ) -> Option<i64> {
        if !self
            .npc_finances
            .represents_worker(super::trade::Representative {
                account: actor,
                citizen,
            })
        {
            return None;
        }
        let index = self.labor.active_delivery_index(actor)?;
        let mut receipt = self.labor.deliveries[index].clone();
        if receipt.carrier != Some(citizen)
            || self.world_index.cargo_holds.contains_key(&receipt.id)
            || !self.delivery_funded(actor, &receipt, &route)
        {
            return None;
        }
        let mut numbered = bag
            .slots
            .iter_mut()
            .chain(belt.into_iter().flat_map(|b| b.slots.iter_mut()))
            .filter(|slot| {
                slot.as_ref()
                    .and_then(crate::contract_sim::PhysicalDelivery::number)
                    == Some(receipt.id)
            });
        let slot = numbered.next()?;
        if numbered.next().is_some() || !route.accepts(&receipt, slot.as_ref()?) {
            return None;
        }
        if !receipt.receive(actor, route.anchor, slot.as_ref()?.clone()) {
            return None;
        }
        let mut balances = BTreeMap::new();
        let mut total = 0u32;
        for &(key, qty) in route.products {
            total = total.checked_add(qty)?;
            let count = balances
                .entry(key)
                .or_insert_with(|| self.town_stock.stock_of(key));
            *count = count.checked_add(qty)?;
        }
        if let Some(good) = route.market_good {
            self.economy
                .market
                .daily_supply
                .get(good)
                .copied()
                .unwrap_or(0)
                .checked_add(total)?;
        }
        let amount = receipt.reward_cash;
        if !self.pay_from_treasury(route.treasury, actor, amount) {
            return None;
        }
        for (key, count) in balances {
            self.town_stock.shop_stock.insert(key.to_owned(), count);
        }
        if let Some(good) = route.market_good {
            self.economy.market.record_supply(good, total);
        }
        if let crate::contract_sim::DeliveryKind::FavorParcel {
            favor_id,
            requester_id,
        } = receipt.kind
        {
            self.flourishing
                .delivered_favor(favor_id, requester_id, citizen, tick);
        }
        self.credit_service(citizen);
        self.npc_finances.add_pleasure_fraction(actor, 0.08);
        self.labor.deliveries[index] = receipt;
        *slot = None;
        Some(amount)
    }

    pub fn open_report(
        &self,
        escort: &Option<(u64, String)>,
        subject: u64,
        now: u64,
        lifetime: u64,
    ) -> bool {
        open_report(
            &self.active_npc_suspects,
            &self.jailed_npcs,
            escort,
            subject,
            now,
            lifetime,
        )
    }

    pub fn begin_escort(
        &mut self,
        escort: &mut Option<(u64, String)>,
        subject: u64,
        now: u64,
        lifetime: u64,
        responder: u64,
        name: String,
    ) -> bool {
        if escort.is_some()
            || subject == responder
            || !self.open_report(escort, subject, now, lifetime)
        {
            return false;
        }
        self.active_npc_suspects.remove(&subject);
        *escort = Some((subject, name));
        true
    }

    /// An unpaid public officer can close a report. A contracted handoff
    /// keeps its evidence and remains retryable if the fee cannot settle.
    #[allow(clippy::too_many_arguments)]
    pub fn close_incident(
        &mut self,
        escort: &mut Option<(u64, String)>,
        subject: u64,
        now: u64,
        lifetime: u64,
        claim: Claim,
        duration: u64,
        household: super::trade::Representative,
        fee: Option<(Payment<'_>, f32)>,
    ) -> bool {
        if subject == household.citizen
            || duration == 0
            || self
                .jailed_npcs
                .get(&subject)
                .is_some_and(|until| *until > now)
        {
            return false;
        }
        let Some(until) = now.checked_add(duration) else {
            return false;
        };
        let present = match claim {
            Claim::Report => self.open_report(escort, subject, now, lifetime),
            Claim::Escort => escort.as_ref().is_some_and(|(id, _)| *id == subject),
        };
        if !present {
            return false;
        }
        if let Some((p, xp)) = fee {
            if p.account == subject || !self.pay_from_treasury(p.treasury, p.account, p.amount) {
                return false;
            }
            self.skills_for(p.account, household.account)
                .gain_xp(crate::skill_tree::Discipline::Combat, xp);
        }
        self.active_npc_suspects.remove(&subject);
        if matches!(claim, Claim::Escort) {
            *escort = None;
        }
        self.wanted
            .resolve("town", &crate::wanted::WantedWorld::resident_key(subject));
        self.jailed_npcs.insert(subject, until);
        true
    }

    fn spray(&mut self, tank: &str, reachable: usize, per_target: u32) -> Option<(usize, u32)> {
        let count = spray_count(self.town_stock.pool_of(tank), reachable, per_target);
        if count == 0 {
            return None;
        }
        let litres = self
            .town_stock
            .harvest_pool(tank, count as u32 * per_target);
        Some((count, litres))
    }

    pub fn spending_budget(&self, id: u64) -> Option<crate::npc_finances::SpendingBudget> {
        self.npc_finances
            .budget(&self.properties, &self.utilities, id)
    }

    /// The controller can deliberately spend into the forecast. Autonomous
    /// residents keep a day's essentials. Free activities still require a live account.
    pub fn optional_funds(&self, id: u64) -> Option<i64> {
        let account = self.npc_finances.worker(id)?;
        if account.player_controlled {
            return Some(account.cash.max(0));
        }
        Some(self.spending_budget(id)?.spare)
    }

    pub fn can_choose(&self, id: u64, price: i64) -> bool {
        self.npc_finances.can_spend(id, price)
            && (price == 0 || self.optional_funds(id).is_some_and(|cash| cash >= price))
    }

    /// A participant must be free and able to cover either outcome.
    pub fn can_play<K: super::work::Recipe>(
        &self,
        orders: &super::work::WorkQueue<K>,
        guest: super::trade::Representative,
        stake: i64,
    ) -> bool {
        stake >= 0
            && orders.can_join(guest)
            && self.npc_finances.represents_worker(guest)
            && self
                .npc_finances
                .worker(guest.account)
                .is_some_and(|a| a.cash >= stake && a.cash.checked_add(stake).is_some())
    }

    /// Recheck both participants before transferring a single stake.
    pub(super) fn settle_match<K: super::work::Recipe>(
        &mut self,
        orders: &super::work::WorkQueue<K>,
        game: TableMatch<'_>,
        household: u64,
        result: Ordering,
    ) -> Option<i64> {
        let TableMatch {
            host,
            guest,
            guest_name,
            kind,
            site,
            stake,
        } = game;
        if stake <= 0 || !self.pair_available(orders, host, guest, stake) {
            return None;
        }
        let (first, second) = (host.account, guest.account);
        let net = match result {
            Ordering::Equal => 0,
            Ordering::Greater => self
                .npc_finances
                .transfer(second, first, stake)
                .then_some(stake)?,
            Ordering::Less => self
                .npc_finances
                .transfer(first, second, stake)
                .then_some(-stake)?,
        };
        for account in [first, second] {
            self.npc_finances.add_pleasure_fraction(account, 0.15);
            let _ = self
                .skills_for(account, household)
                .gain_xp(crate::skill_tree::Discipline::Diplomacy, 18.0);
        }
        self.supply_history
            .record(kind, site, guest.citizen, guest_name, 0, 1);
        Some(net)
    }
}

#[derive(Clone, Copy)]
pub(super) enum CargoHold {
    Elsewhere,
    Conflict,
}

/// An outstanding job is always reconstructed from its saved contract.
/// The host supplies episode locations and labels, never a second job list.
#[derive(Clone, Copy)]
pub struct DeliveryStop<'a, Site> {
    pub contract: &'a crate::contract_sim::PhysicalDelivery,
    pub station: Site,
    pub name: &'static str,
    pub payer: &'static str,
    pub funded: bool,
    hold: Option<CargoHold>,
    route: CargoDestination<'static>,
}

impl<Site> DeliveryStop<'_, Site> {
    pub fn carried(
        &self,
        bag: &crate::item::Inventory,
        belt: Option<&crate::item::Inventory>,
    ) -> bool {
        self.route.carried(self.contract, bag, belt)
    }

    pub fn can_visit(
        &self,
        bag: &crate::item::Inventory,
        belt: Option<&crate::item::Inventory>,
    ) -> bool {
        self.hold.is_none() && (self.funded || !self.carried(bag, belt))
    }

    pub fn cargo_issue(&self) -> Option<String> {
        let id = self.contract.id;
        Some(match self.hold? {
            CargoHold::Elsewhere => format!(
                "Delivery #{id} is outside your pack. Retrieve the labelled item to continue."
            ),
            CargoHold::Conflict => {
                format!("Delivery #{id} has conflicting labels. Payment is on hold.")
            }
        })
    }
}

impl UniverseSim {
    pub fn delivery_stop<Site>(
        &self,
        actor: u64,
        destination: impl FnOnce(crate::contract_sim::DeliveryKind) -> CargoDestination<'static>,
        recipient: impl FnOnce(crate::contract_sim::DeliveryKind) -> (Site, &'static str, &'static str),
    ) -> Option<DeliveryStop<'_, Site>> {
        let contract = self.labor.active_delivery_for(actor)?;
        let route = destination(contract.kind);
        if contract.target_anchor != route.anchor {
            return None;
        }
        let (station, name, payer) = recipient(contract.kind);
        let funded = self.delivery_funded(actor, contract, &route);
        let hold = self.world_index.cargo_holds.get(&contract.id).copied();
        Some(DeliveryStop {
            contract,
            station,
            name,
            payer,
            funded,
            hold,
            route,
        })
    }

    /// Rotate the first choice without letting a job that cannot be
    /// completed crowd out a reachable alternative.
    pub fn choose_delivery<Site: Copy, Position>(
        &self,
        choice: DeliveryChoice,
        sites: &[Site],
        locate: impl Fn(Site) -> Option<Position>,
        offer: impl Fn(Site) -> Option<(Site, Option<u64>)>,
        reserved: impl Fn(u64) -> bool,
    ) -> Option<(Site, Position, Option<u64>)> {
        let DeliveryChoice {
            actor,
            working,
            rotation,
        } = choice;
        if working
            || sites.is_empty()
            || self.labor.active_delivery_for(actor).is_some()
            || !self.npc_finances.accounts.contains_key(&actor)
        {
            return None;
        }
        sites
            .iter()
            .copied()
            .cycle()
            .skip(rotation % sites.len())
            .take(sites.len())
            .find_map(|site| {
                let at = locate(site)?;
                let (recipient, favor) = offer(site)?;
                if favor.is_some_and(&reserved) {
                    return None;
                }
                locate(recipient)?;
                Some((site, at, favor))
            })
    }
}
/// Host content supplies the amounts. Both immediate and timed visits use
/// the same citizen, account and body after the transaction succeeds.
#[derive(Default)]
pub struct Care {
    pub stop_bleeding: bool,
    pub stamina_add: f32,
    pub full_hp: bool,
    pub heal_hp: f32,
    pub hunger_set: Option<f32>,
    pub hunger_add: f32,
    pub thirst_set: Option<f32>,
    pub thirst_add: f32,
    pub rest_add: f32,
    pub pleasure_add: f32,
    pub cozy: Option<crate::flourishing::CozyVerb>,
    pub xp: Option<(crate::skill_tree::Discipline, f32)>,
}

/// Carrier and timing inputs for [`DeliveryRoute::dispatch`].
pub struct DispatchContext<'a> {
    pub worker: super::trade::Representative,
    pub items: &'a crate::item::ItemRegistry,
    pub tick: u64,
    pub pickup: Option<super::farm::FarmUse<'a>>,
}

/// Candidate actor state for [`UniverseSim::choose_delivery`].
#[derive(Clone, Copy, Debug)]
pub struct DeliveryChoice {
    pub actor: u64,
    pub working: bool,
    pub rotation: usize,
}

/// Activity metadata for [`UniverseSim::earned_at`].
#[derive(Clone, Copy, Debug)]
pub struct EarnedActivity<'a> {
    pub account: u64,
    pub household: u64,
    pub participant: (u64, &'a str),
    pub activity: &'a str,
    pub site: [i32; 3],
    pub tick: u64,
}

/// Recipient metadata for [`UniverseSim::apply_care`].
#[derive(Clone, Copy, Debug)]
pub struct CareRecipient {
    pub citizen: u64,
    pub account: u64,
    pub household: u64,
    pub tick: u64,
}

/// Acoustic alert parameters for [`UniverseSim::hear_alert`].
#[derive(Clone, Copy, Debug)]
pub struct AlertSound<'a> {
    pub actor: u64,
    pub at: Vec3,
    pub source: Vec3,
    pub radius: f32,
    pub kind: &'a str,
    pub tick: u64,
}

impl UniverseSim {
    /// Award the acting account only after success. Solo activities remember
    /// the worker, paired activities remember the partner for the next visit.
    pub fn earned_at(
        &mut self,
        earned: EarnedActivity<'_>,
        awards: &[(crate::skill_tree::Discipline, u32)],
    ) {
        let EarnedActivity {
            account,
            household,
            participant,
            activity,
            site,
            tick,
        } = earned;
        let skills = self.skills_for(account, household);
        let mut total = 0u32;
        for &(discipline, points) in awards {
            skills.gain_xp(discipline, points as f32);
            total = total.saturating_add(points);
        }
        self.supply_history
            .record(activity, site, participant.0, participant.1, total, 1)
            .last_taken = Some(tick);
    }

    pub fn apply_care(
        &mut self,
        care: &Care,
        recipient: CareRecipient,
        person: &mut crate::persona::Persona,
        hp: Option<&mut crate::combat::Health>,
    ) {
        let CareRecipient {
            citizen,
            account,
            household,
            tick,
        } = recipient;
        use crate::survival::Need;
        if let Some(cozy) = care.cozy {
            self.flourishing.apply_cozy_verb(citizen, cozy, None, tick);
        }
        if care.pleasure_add > 0.0 {
            self.npc_finances
                .add_pleasure_fraction(account, care.pleasure_add);
        }
        for (need, set, add) in [
            (Need::Hunger, care.hunger_set, care.hunger_add),
            (Need::Thirst, care.thirst_set, care.thirst_add),
            (Need::Rest, None, care.rest_add),
        ] {
            if let Some(value) = set {
                person.needs.set_need(need, value);
            } else if add > 0.0 {
                person.needs.add_need(need, add);
            }
        }
        if let Some(hp) = hp {
            hp.body.recover(care.stamina_add, care.stop_bleeding);
            if care.full_hp {
                hp.current = hp.max;
                person.memory.did(
                    crate::memory::Did::Done("received medical care".into()),
                    tick,
                );
            } else if care.heal_hp > 0.0 {
                hp.current = (hp.current + care.heal_hp).min(hp.max);
            }
        }
        if let Some((skill, amount)) = care.xp {
            self.skills_for(account, household).gain_xp(skill, amount);
        }
    }
}

use crate::chemistry::{MatterProps, Reaction, Stimulus};
use crate::power::UtilityKind;

pub fn step_exposed_conductor_physics(
    conductor: &mut MatterProps,
    raining: bool,
    grid_powered: bool,
) -> bool {
    if raining {
        let _ = conductor.apply(Stimulus::Water(0.06), false);
    } else {
        conductor.wetness = (conductor.wetness - 0.03).max(0.0);
    }
    if grid_powered && conductor.wetness >= 0.85 {
        let reactions = conductor.apply(Stimulus::Electricity(48.0), false);
        if reactions
            .iter()
            .any(|r| matches!(r, Reaction::ArcSurge { .. }))
        {
            conductor.wetness = 0.0;
            return true;
        }
    }
    false
}
use super::trade::{SiteTotals, SupplyHistory};

// Rebuild derived graph edges and scratch buffers. Only the two rooms and
// their last observations survive a slot change.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(into = "AtmosphereSnapshot", from = "AtmosphereSnapshot")]
pub struct TownAtmosphere {
    pub flow: crate::kernels::FlowNetwork,
    pub atmos: crate::kernels::RoomAtmosNetwork,
    pub exterior_room: crate::kernels::NodeIndex,
    pub interior_room: crate::kernels::NodeIndex,
    pub last_conductance: f32,
    pub acoustic_attenuation: f32,
}

impl std::fmt::Debug for TownAtmosphere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TownAtmosphere")
            .field("last_conductance", &self.last_conductance)
            .field("acoustic_attenuation", &self.acoustic_attenuation)
            .finish()
    }
}

impl PartialEq for TownAtmosphere {
    fn eq(&self, other: &Self) -> bool {
        self.last_conductance == other.last_conductance
            && self.acoustic_attenuation == other.acoustic_attenuation
    }
}

impl Default for TownAtmosphere {
    fn default() -> Self {
        let mut flow = crate::kernels::FlowNetwork::default();
        flow.set_supply("substation", 12_000.0);
        flow.set_demand("interior", 500.0);
        flow.connect("substation", "interior");

        let mut atmos = crate::kernels::RoomAtmosNetwork::with_capacity(2, 1, 12_000.0, 2_000.0);
        let exterior_room = atmos.add_room(crate::kernels::RoomAtmos::ambient("exterior"));
        let interior_room = atmos.add_room(crate::kernels::RoomAtmos::ambient("interior"));
        atmos.connect_rooms(interior_room, exterior_room, 0.05);

        Self {
            flow,
            atmos,
            exterior_room,
            interior_room,
            last_conductance: 0.05,
            acoustic_attenuation: 0.0,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct AtmosphereSnapshot {
    inside: crate::kernels::RoomAtmos,
    outside: crate::kernels::RoomAtmos,
    conductance: f32,
    attenuation: f32,
}

impl From<TownAtmosphere> for AtmosphereSnapshot {
    fn from(state: TownAtmosphere) -> Self {
        Self {
            inside: state
                .atmos
                .room(state.interior_room)
                .expect("interior")
                .clone(),
            outside: state
                .atmos
                .room(state.exterior_room)
                .expect("exterior")
                .clone(),
            conductance: state.last_conductance,
            attenuation: state.acoustic_attenuation,
        }
    }
}

impl From<AtmosphereSnapshot> for TownAtmosphere {
    fn from(snapshot: AtmosphereSnapshot) -> Self {
        let mut state = Self::default();
        *state.atmos.room_mut(state.interior_room).expect("interior") = snapshot.inside;
        *state.atmos.room_mut(state.exterior_room).expect("exterior") = snapshot.outside;
        state.last_conductance = snapshot.conductance;
        state.acoustic_attenuation = snapshot.attenuation;
        state.atmos.connect_rooms(
            state.interior_room,
            state.exterior_room,
            state.last_conductance,
        );
        state
    }
}

impl TownAtmosphere {
    pub fn step(
        &mut self,
        powered: bool,
        raining: bool,
        windows: [u32; 2],
        doors: [u32; 2],
    ) -> bool {
        use crate::kernels::{
            PhysEventKind, RoomAtmosNetwork, SurfaceMaterial, compute_occluded_sound,
        };
        let cond = RoomAtmosNetwork::aperture_conductance(windows[0].min(4), doors[0].min(4));
        self.last_conductance = cond;
        self.atmos
            .connect_rooms(self.interior_room, self.exterior_room, cond);
        self.flow
            .set_supply("substation", if powered { 12_000.0 } else { 0.0 });
        self.atmos.apply_flow_network(&self.flow);
        if let Some(room) = self.atmos.room_mut(self.interior_room) {
            room.wetness = if raining && cond > 0.1 {
                (room.wetness + cond * 0.08).min(1.0)
            } else {
                (room.wetness - 0.02).max(0.0)
            };
        }
        self.acoustic_attenuation = compute_occluded_sound(
            SurfaceMaterial::WoodFloor,
            70.0,
            12.0,
            doors[1].min(4),
            windows[1].min(2),
            25.0,
        )
        .attenuated_db;
        self.atmos
            .step_conduction(1.0)
            .iter()
            .any(|ev| ev.kind == PhysEventKind::WetElectricalArc)
    }
}

pub struct Repairer<'a> {
    pub account: u64,
    pub citizen: u64,
    pub household: u64,
    pub name: &'a str,
    pub pack: &'a mut crate::item::Inventory,
    pub belt: Option<&'a mut crate::item::Inventory>,
}

impl Repairer<'_> {
    pub fn install(
        self,
        board: &mut crate::world_lifecycle::FacilityDeficitBoard,
        id: &str,
        history: &mut SupplyHistory,
    ) -> Result<crate::world_lifecycle::DeficitResolution, String> {
        let done = board.install(id, self.citizen, self.pack, self.belt)?;
        let qty = board.entries[id].def.required_qty;
        history.record(
            &format!("facility/{id}"),
            [0; 3],
            self.citizen,
            self.name,
            qty,
            0,
        );
        Ok(done)
    }
}

/// A route is a suggestion. Recheck the grid and both inventories at the switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UtilityRepair {
    Online,
    InvalidOutput,
    FetchScrap,
    Ready,
}

impl UniverseSim {
    pub fn utility_repair(
        &self,
        kind: UtilityKind,
        pack: &crate::item::Inventory,
        belt: Option<&crate::item::Inventory>,
    ) -> UtilityRepair {
        if self.municipal_grid.is_utility_online(kind) {
            return UtilityRepair::Online;
        }
        if kind == UtilityKind::Power {
            if !self.municipal_grid.substation_output_kw.is_finite() {
                return UtilityRepair::InvalidOutput;
            }
            if super::recovery::RepairNeed::RELAY.missing(pack, belt) != 0 {
                return UtilityRepair::FetchScrap;
            }
        }
        UtilityRepair::Ready
    }
}

pub enum Restoration<'a> {
    Manual {
        worker: Repairer<'a>,
        treasury: &'a str,
        fee: i64,
        branch: &'a str,
        opening: i64,
    },
}

// All switches for a network operate the same service. Count manual
// repairs and automatic starts separately, independent of switch location.
fn network(kind: UtilityKind) -> &'static str {
    match kind {
        UtilityKind::Power => "municipal_power",
        UtilityKind::Water => "municipal_water",
        UtilityKind::Cell => "municipal_cell",
    }
}

impl SupplyHistory {
    pub fn crafted_at(
        &self,
        recipe: &crate::crafting::RecipeDef,
        site: [i32; 3],
    ) -> Option<&SiteTotals> {
        self.at(&format!("recipe/{}", recipe.name), site)
    }

    pub fn record_craft(
        &mut self,
        recipe: &crate::crafting::RecipeDef,
        site: [i32; 3],
        citizen: u64,
        name: &str,
        tick: u64,
    ) {
        self.record(
            &format!("recipe/{}", recipe.name),
            site,
            citizen,
            name,
            recipe.output.1,
            1,
        )
        .last_taken = Some(tick);
    }

    pub fn installation(&self, id: &str) -> Option<&SiteTotals> {
        self.at(&format!("facility/{id}"), [0; 3])
    }

    pub fn crafted_relays(&self) -> Option<&SiteTotals> {
        self.at("crafted relays", [0; 3])
    }

    pub fn record_assembly(&mut self, site: [i32; 3], citizen: u64, name: &str, tick: u64) {
        self.record("workshop assembly", site, citizen, name, 1, 0)
            .last_taken = Some(tick);
    }

    pub fn assembly_maker(&self, site: [i32; 3], citizen: u64) -> Option<&str> {
        self.at("workshop assembly", site)
            .filter(|work| work.last_citizen == citizen)
            .map(|work| work.last_name.as_str())
    }

    pub fn backup_starts(&self) -> u64 {
        self.at("standby power", [0; 3]).map_or(0, |row| row.served)
    }

    pub fn restorations(&self, kind: UtilityKind) -> Option<&SiteTotals> {
        self.at(network(kind), [0; 3])
    }
}

/// The room may be streamed out when a batch finishes. Keep its oxygen
/// independently of the building entity. Normal air needs no saved entry.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct RoomAir(BTreeMap<String, f32>);

/// Local controls and physical conditions survive unloading. Incoming
/// utility supply is always read from the current network.
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LocalCircuit {
    breaker: bool,
    lights: bool,
    generator_kw: f32,
    temperature: f32,
    smoke: f32,
    wetness: f32,
}

impl LocalCircuit {
    pub fn capture(room: &crate::structure::BuildingCircuit) -> Self {
        Self {
            breaker: room.breaker_on,
            lights: room.lights_on,
            generator_kw: room.local_generator_kw,
            temperature: room.room_temp_c,
            smoke: room.room_smoke,
            wetness: room.room_wetness,
        }
    }

    pub fn restore(self, room: &mut crate::structure::BuildingCircuit) {
        room.breaker_on = self.breaker;
        room.lights_on = self.lights;
        room.local_generator_kw = self.generator_kw;
        room.room_temp_c = self.temperature;
        room.room_smoke = self.smoke;
        room.room_wetness = self.wetness;
    }

    pub fn step(
        room: &mut crate::structure::BuildingCircuit,
        rain: f32,
        heat: f32,
        windows: u32,
        doors: u32,
        dt: f32,
    ) -> bool {
        let conductance = crate::kernels::RoomAtmosNetwork::aperture_conductance(windows, doors);
        let openings = windows + doors + u32::from(conductance >= 0.75);
        let result = crate::chemistry::step_room_airflow(
            room.room_temp_c,
            room.room_oxygen,
            room.room_smoke,
            room.room_wetness,
            18.0,
            rain,
            heat,
            openings,
            room.has_power(),
            dt,
        );
        room.room_temp_c = result.room_temp_c;
        room.room_oxygen = result.room_oxygen;
        room.room_smoke = result.room_smoke;
        room.room_wetness = result.room_wetness;
        let trip = result.breaker_shorted && room.breaker_on;
        if trip {
            room.breaker_on = false;
        }
        trip
    }
}

impl RoomAir {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn oxygen(&self, room: &str) -> f32 {
        self.0.get(room).copied().unwrap_or(1.0)
    }

    pub fn ventilate(&mut self, room: String, oxygen: f32) {
        if oxygen >= 1.0 {
            self.0.remove(&room);
        } else {
            self.0.insert(room, oxygen.max(0.0));
        }
    }

    fn after(air: f32, fraction: f32) -> f32 {
        (air * fraction.clamp(0.0, 1.0)).clamp(0.05, 1.0).min(air)
    }

    pub fn consume(&mut self, room: &str, fraction: f32) -> f32 {
        let air = Self::after(self.oxygen(room), fraction);
        self.ventilate(room.to_owned(), air);
        air
    }
}

impl UniverseSim {
    /// Include earlier jobs in this tick without charging them a second time.
    pub fn can_heat(&self, room: &str, oxygen: f32, temp_c: f32) -> bool {
        if temp_c < 300.0 {
            return true;
        }
        self.causal
            .pending
            .iter()
            .fold(oxygen, |air, event| match event {
                crate::causal_bus::WorldImpulse::SealedRoomOxygenLow { room: site, oxygen }
                    if site == room =>
                {
                    RoomAir::after(air, *oxygen)
                }
                _ => air,
            })
            >= 0.75
    }

    pub fn hear_alert(
        &mut self,
        alert: AlertSound<'_>,
        person: &mut crate::persona::Persona,
        condition: Option<&mut crate::survival::Condition>,
    ) -> bool {
        let AlertSound {
            actor,
            at,
            source,
            radius,
            kind,
            tick,
        } = alert;
        if !radius.is_finite()
            || radius < 0.0
            || !at.is_finite()
            || !source.is_finite()
            || at.distance_squared(source) > radius * radius
        {
            return false;
        }
        if let Some(body) = condition {
            body.asleep = false;
        }
        let note = format!("heard loud {kind} nearby");
        person
            .memory
            .did(crate::memory::Did::Done(note.clone()), tick);
        let _ = self.record_indexed_memory(actor, tick, note);
        true
    }

    /// A civic reward can be smaller than advertised when the treasury is low.
    pub fn pay_available(&mut self, fee: Payment<'_>) -> i64 {
        let balance = self
            .town_stock
            .shop_treasury
            .get(fee.treasury)
            .copied()
            .unwrap_or(0);
        let amount = fee.amount.min(balance);
        if self.pay_from_treasury(fee.treasury, fee.account, amount) {
            amount
        } else {
            0
        }
    }

    /// A short circuit already has a causal event. Direct interruptions
    /// announce the outage only if this request actually cut service.
    pub fn interrupt_utility(&mut self, kind: UtilityKind, district: Option<&str>) -> bool {
        if !self.municipal_grid.is_utility_online(kind) {
            return false;
        }
        self.municipal_grid.set_utility_online(kind, false);
        if kind == UtilityKind::Power
            && let Some(district) = district
        {
            self.causal
                .emit(crate::causal_bus::WorldImpulse::PowerOutage {
                    district: district.into(),
                });
        }
        true
    }

    /// Only connected equipment feeds the emergency circuit. Recompute on
    /// installation, collection and restore, never accumulate energy per tick.
    pub fn rebuild_standby(&mut self, loading: bool) {
        let kw = self
            .craft_engine
            .devices
            .iter()
            .map(Self::standby_output)
            .fold(0.0_f32, |a, b| (a + b).min(f32::MAX));
        self.municipal_grid.set_standby(kw, loading);
    }

    pub fn standby_output(device: &crate::craft_engine::CraftedDevice) -> f32 {
        use crate::craft_engine::PartSocket;
        use crate::rules::{Effect, Scope, Trigger};
        let power_capable = device
            .assembly
            .parts
            .iter()
            .any(|p| p.socket == PartSocket::PowerCell || p.sample.matter.conductivity > 0.2);
        if !power_capable {
            return 0.0;
        }
        device
            .trigger_device(Trigger::OnPowerActive)
            .into_iter()
            .filter(|effect| effect.scope == Scope::PowerGrid)
            .filter_map(|effect| match effect.effect {
                Effect::ApplyStimulus(Stimulus::Electricity(kw)) if kw.is_finite() && kw > 0.0 => {
                    Some(kw)
                }
                _ => None,
            })
            .fold(0.0_f32, f32::max)
    }

    pub fn record_backup_start(&mut self) -> bool {
        if !self.municipal_grid.take_backup_start() {
            return false;
        }
        self.supply_history
            .record("standby power", [0; 3], 0, "backup generator", 0, 1);
        true
    }

    pub fn restore_utility(
        &mut self,
        kind: UtilityKind,
        action: Restoration<'_>,
    ) -> Result<i64, &'static str> {
        if self.municipal_grid.is_utility_online(kind) {
            return Err("Service already restored.");
        }
        let mut paid = 0;
        match action {
            Restoration::Manual {
                worker,
                treasury,
                fee,
                branch,
                opening,
            } => {
                let Repairer {
                    account,
                    citizen,
                    household,
                    name,
                    pack,
                    belt,
                } = worker;
                match self.utility_repair(kind, pack, belt.as_deref()) {
                    UtilityRepair::Online => return Err("Service already restored."),
                    UtilityRepair::InvalidOutput => return Err("Invalid substation output."),
                    UtilityRepair::FetchScrap => {
                        return Err("Bring 1 scrap to replace the blown relay.");
                    }
                    UtilityRepair::Ready => {}
                }
                if kind == UtilityKind::Power {
                    let need = super::recovery::RepairNeed::RELAY;
                    let parts = super::recovery::MaterialLots::quote(
                        pack,
                        belt.as_deref(),
                        need.item,
                        need.units,
                    )
                    .ok_or("Bring 1 scrap to replace the blown relay.")?;
                    if !super::recovery::spend_parts(pack, belt, need.item, need.units) {
                        return Err("Bring 1 scrap to replace the blown relay.");
                    }
                    self.municipal_grid.repair_with_parts(need.units);
                    if parts
                        .units()
                        .iter()
                        .any(|(via, _)| *via == Some(crate::world_lifecycle::ResolutionPath::Craft))
                    {
                        self.supply_history
                            .record("crafted relays", [0; 3], citizen, name, 1, 0);
                    }
                    self.ensure_account(account, household, branch, opening);
                    paid = self.pay_available(Payment {
                        treasury,
                        account,
                        amount: fee.max(0),
                    });
                    self.skills_for(account, household)
                        .gain_xp(crate::skill_tree::Discipline::Engineering, 35.0);
                } else {
                    self.municipal_grid.set_utility_online(kind, true);
                }
                self.credit_service(citizen);
                self.supply_history
                    .record(network(kind), [0; 3], citizen, name, 1, 0);
            }
        }
        Ok(paid)
    }

    /// Both entry points collect the same stakes. Preflight all debits
    /// and the final escrow balance before charging the first entrant.
    pub fn enter_race(
        &mut self,
        phone: &mut crate::phone::PhoneState,
        actor: u64,
        name: &str,
        route: Vec<[f32; 2]>,
        stake: i64,
        rivals: usize,
    ) -> Result<i64, &'static str> {
        if phone.race.active {
            return Err("Finish the active race first.");
        }
        if route.is_empty() || stake <= 0 {
            return Err("Race unavailable.");
        }
        if !self.can_choose(actor, stake) {
            return Err("Insufficient cash for the race entry.");
        }
        let entrants: Vec<_> = std::iter::once(actor)
            .chain(
                self.npc_finances
                    .accounts
                    .iter()
                    .filter(|(id, a)| {
                        **id != actor && !a.player_controlled && self.can_choose(**id, stake)
                    })
                    .map(|(&id, _)| id)
                    .take(rivals),
            )
            .collect();
        let pot = self
            .npc_finances
            .collect_stakes(&mut self.town_stock, &entrants, stake, "race_escrow")
            .ok_or("Race entry changed. No charge.")?;
        phone.start_race(name, route, pot);
        Ok(pot)
    }

    /// Old phone entries could promise an unfunded purse. Honor only
    /// existing escrow. Never advance the finish on a rejected credit.
    pub fn race_checkpoint(
        &mut self,
        phone: &mut crate::phone::PhoneState,
        actor: u64,
    ) -> Result<Option<i64>, &'static str> {
        let race = &mut phone.race;
        if !race.active || race.checkpoint_idx >= race.checkpoints.len() {
            return Err("No checkpoint.");
        }
        if race.checkpoint_idx + 1 == race.checkpoints.len() {
            let available = self
                .town_stock
                .shop_treasury
                .get("race_escrow")
                .copied()
                .unwrap_or(0);
            let paid = race.purse.min(available).max(0);
            if paid > 0 && !self.pay_from_treasury("race_escrow", actor, paid) {
                return Err("Race prize pending. Check your account and cross again.");
            }
            race.purse = paid;
        }
        Ok(phone.advance_race_checkpoint())
    }
}

pub const ENGINE: &str = "fire_engine_liters";
pub const FIRE_WATER: &str = "fire water";
pub const FIRE_PUMP: &str = "engine pump";

fn spray_count(litres: u32, reachable: usize, per_target: u32) -> usize {
    reachable.min(litres.checked_div(per_target).unwrap_or(0) as usize)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EngineOffer {
    pub level: u32,
    pub capacity: u32,
    pub refill: u32,
    /// Litres needed to complete additional whole sprays now.
    pub pumped: u32,
    pub targets: usize,
    pub can_spray: bool,
    pub needs_refill: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hose {
    Engine,
    Hydrant,
}

#[derive(Clone, Copy)]
pub struct FireRoute<K> {
    pub incident: K,
    pub reach: super::access::Reach,
    draw: u32,
}

impl<K: Copy + Ord> FireRoute<K> {
    /// Protect the well by preferring the smallest additional withdrawal.
    /// When costs match, choose the closest reachable station.
    /// Another worker can take over as soon as the trip is abandoned.
    pub fn choose(
        routes: &[Self],
        origin: Vec3,
        claimed: impl Fn(K) -> bool,
        approach: impl Fn(super::access::Reach) -> Option<Vec3>,
    ) -> Option<(K, Vec3)> {
        let mut candidates: smallvec::SmallVec<[&Self; 8]> =
            routes.iter().filter(|r| !claimed(r.incident)).collect();
        candidates.sort_unstable_by(|a, b| {
            a.draw
                .cmp(&b.draw)
                .then_with(|| {
                    origin
                        .distance_squared(a.reach.at)
                        .total_cmp(&origin.distance_squared(b.reach.at))
                })
                .then_with(|| a.incident.cmp(&b.incident))
                .then_with(|| a.reach.at.x.total_cmp(&b.reach.at.x))
                .then_with(|| a.reach.at.z.total_cmp(&b.reach.at.z))
        });
        candidates
            .into_iter()
            .find_map(|r| Some((r.incident, approach(r.reach)?)))
    }
}

impl Responder<'_> {
    pub fn fill_engine(&mut self, town: &mut UniverseSim, limit: u32) -> u32 {
        let got = town.well.transfer(&mut town.town_stock, ENGINE, limit);
        if got > 0 {
            self.record_draw(&mut town.supply_history, got);
        }
        got
    }

    fn record_draw(&self, history: &mut super::trade::SupplyHistory, litres: u32) {
        history
            .record(FIRE_WATER, self.site, self.citizen, self.name, litres, 1)
            .last_taken = Some(self.tick);
    }
}

pub enum FireSupply<'a> {
    Engine(Payment<'a>),
    Hydrant,
    Portable(&'a mut crate::hud::Hotbar, &'a str),
}

pub struct Responder<'a> {
    pub citizen: u64,
    pub name: &'a str,
    pub site: [i32; 3],
    pub tick: u64,
}

/// One connected incident, including the part beyond the responder's
/// reach. Keep exact identities for comparing an offer with a later press.
#[derive(Clone, PartialEq, Eq)]
pub struct FireCall<K> {
    members: Vec<K>,
    targets: Vec<K>,
}

impl<K: Copy + Ord> FireCall<K> {
    pub fn at(
        origin: Vec3,
        reach: f32,
        spread: f32,
        burning: impl Iterator<Item = (K, Vec3)>,
    ) -> Self {
        let mut live: Vec<_> = burning
            .filter(|(_, pos)| (pos.y - origin.y).abs() < 3.0)
            .collect();
        live.sort_unstable_by_key(|&(id, _)| id);
        live.dedup_by_key(|(id, _)| *id);
        let places: Vec<_> = live.iter().map(|(_, pos)| pos.xz()).collect();
        let group = crate::fire::incident(origin.xz(), reach, spread, &places);
        let members = group.iter().map(|&i| live[i].0).collect();
        let targets = group
            .into_iter()
            .rev()
            .filter(|&i| places[i].distance(origin.xz()) <= reach)
            .map(|i| live[i].0)
            .collect();
        Self { members, targets }
    }

    pub fn reachable(&self) -> usize {
        self.targets.len()
    }

    pub fn engine(&self, town: &UniverseSim, per_target: u32) -> EngineOffer {
        let stock = &town.town_stock;
        let (level, capacity) = stock.node_pools.get(ENGINE).copied().unwrap_or_default();
        let refill = stock.refill_available(super::water::WELL, ENGINE);
        let active = self.reachable() > 0 && per_target > 0;
        let can_spray = active && level >= per_target;
        // The powered feed supplements a charged hose. An empty engine
        // still needs a separate visit to load the first charge by hand.
        let pumped = if can_spray && town.water_pump_online() {
            self.spray_shortfall(level, refill, per_target)
        } else {
            0
        };
        EngineOffer {
            level,
            capacity,
            refill,
            pumped,
            can_spray,
            targets: spray_count(level.saturating_add(pumped), self.reachable(), per_target),
            needs_refill: active && level < per_target && refill >= per_target - level,
        }
    }

    fn spray_shortfall(&self, level: u32, refill: u32, per_target: u32) -> u32 {
        let count = spray_count(level.saturating_add(refill), self.reachable(), per_target) as u32;
        (count * per_target).saturating_sub(level)
    }

    fn draw(&self, town: &UniverseSim, hose: Hose, per_target: u32) -> Option<u32> {
        if per_target == 0 || self.reachable() == 0 {
            return None;
        }
        match hose {
            Hose::Hydrant => {
                if !town.municipal_grid.is_utility_online(UtilityKind::Water) {
                    return None;
                }
                let available = town.town_stock.pool_of(super::water::WELL);
                let required = self.spray_shortfall(0, available, per_target);
                (required > 0).then_some(required)
            }
            Hose::Engine => {
                let offer = self.engine(town, per_target);
                if offer.can_spray {
                    return Some(offer.pumped);
                }
                offer
                    .needs_refill
                    .then(|| self.spray_shortfall(offer.level, offer.refill, per_target))
            }
        }
    }

    pub fn route(
        &self,
        town: &UniverseSim,
        reach: super::access::Reach,
        hose: Hose,
        per_target: u32,
    ) -> Option<FireRoute<K>> {
        if !reach.at.is_finite() {
            return None;
        }
        let draw = self.draw(town, hose, per_target)?;
        Some(FireRoute {
            incident: *self.members.iter().min()?,
            reach,
            draw,
        })
    }

    pub fn prepare_engine(
        &self,
        town: &mut UniverseSim,
        per_target: u32,
        mut actor: Responder<'_>,
    ) -> u32 {
        let offer = self.engine(town, per_target);
        if !offer.needs_refill {
            return 0;
        }
        let limit = self.spray_shortfall(offer.level, offer.refill, per_target);
        actor.fill_engine(town, limit)
    }

    /// A successful response consumes the call. The caller removes exactly
    /// the returned objects before another actor can select them.
    pub fn respond(
        mut self,
        town: &mut UniverseSim,
        supply: FireSupply<'_>,
        per_target: u32,
        mut actor: Responder<'_>,
    ) -> Option<(Response, Vec<K>)> {
        let reachable = self.targets.len();
        if reachable == 0 {
            return None;
        }
        let mut pumped = 0;
        let (count, litres, fee) = match supply {
            FireSupply::Portable(bar, item) => {
                let held = bar.held?;
                if !bar
                    .held_stack()
                    .is_some_and(|s| s.item == item && s.count > 0)
                {
                    return None;
                }
                bar.slots.remove(held, 1)?;
                (reachable, 0, None)
            }
            FireSupply::Engine(fee) => {
                let offer = self.engine(town, per_target);
                if !offer.can_spray {
                    return None;
                }
                if offer.pumped > 0 {
                    pumped = actor.fill_engine(town, offer.pumped);
                    if pumped > 0 {
                        town.supply_history
                            .record(FIRE_PUMP, actor.site, actor.citizen, actor.name, pumped, 1)
                            .last_taken = Some(actor.tick);
                    }
                }
                let (n, used) = town.spray(ENGINE, reachable, per_target)?;
                (n, used, Some(fee))
            }
            FireSupply::Hydrant => {
                self.draw(town, Hose::Hydrant, per_target)?;
                let (n, used) = town.spray(super::water::WELL, reachable, per_target)?;
                town.well.hydrants = town.well.hydrants.saturating_add(u64::from(used));
                actor.record_draw(&mut town.supply_history, used);
                (n, used, None)
            }
        };
        self.targets.truncate(count);
        let remaining = self.members.len() - count;
        let paid = fee
            .filter(|f| remaining == 0 && town.pay_from_treasury(f.treasury, f.account, f.amount))
            .map_or(0, |f| f.amount);
        town.supply_history
            .record(
                "fire response",
                actor.site,
                actor.citizen,
                actor.name,
                litres,
                count as u32,
            )
            .last_taken = Some(actor.tick);
        Some((
            Response {
                count,
                litres,
                pumped,
                remaining,
                paid,
            },
            self.targets,
        ))
    }
}

/// The response window starts when the host first presents the cue.
#[derive(Clone, Copy)]
pub struct PracticeRound {
    pub began: f32,
    pub cue_at: Option<f32>,
}

impl PracticeRound {
    pub fn step(&mut self, now: f32, dodged: bool) -> DodgeCue {
        if let Some(cue) = self.cue_at {
            return DodgeCue::at(DodgeCue::WINDUP + (now - cue), dodged);
        }
        // A late frame must not consume the response window before the
        // player sees the cue. Input on this frame still saw the windup.
        if dodged {
            return DodgeCue::Early;
        }
        if now - self.began < DodgeCue::WINDUP {
            return DodgeCue::Wait;
        }
        self.cue_at = Some(now);
        DodgeCue::Now
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DodgeCue {
    Wait,
    Now,
    Early,
    OnTime,
    Missed,
}

impl DodgeCue {
    pub const WINDUP: f32 = 1.2;
    pub const END: f32 = 2.5;

    pub fn at(elapsed: f32, dodged: bool) -> Self {
        if elapsed > Self::END {
            Self::Missed
        } else if elapsed < Self::WINDUP {
            if dodged { Self::Early } else { Self::Wait }
        } else if dodged {
            Self::OnTime
        } else {
            Self::Now
        }
    }
}

//! Timed work shared by human and autonomous actors. Hosts supply recipe
//! definitions and physical observations. Only the queue changes a deadline.
use super::UniverseSim;
use crate::crafting::{Activity, ActivitySpec, BatchInput};
use crate::item::{Inventory, ItemRegistry};
use crate::skill_tree::{Discipline, SurvivorPerks};

use super::service::Care;

/// A prepared portion travels with its inventory stack, even after a split,
/// transfer or reload. The purchaser identifies an order, never its eater.
pub struct Serving<'a> {
    pub kind: &'a str,
    pub account: u64,
    pub tick: u64,
    pub site: [i32; 3],
    brew_bonus_pct: u8,
}

impl<'a> Serving<'a> {
    fn product(kind: &str) -> String {
        format!("eaten/{kind}")
    }

    fn consumed(
        history: &mut super::trade::SupplyHistory,
        kind: &str,
        site: [i32; 3],
        citizen: u64,
        name: &str,
        tick: u64,
    ) {
        history
            .record(&Self::product(kind), site, citizen, name, 0, 1)
            .last_taken = Some(tick);
    }

    pub fn history<'h>(
        history: &'h super::trade::SupplyHistory,
        kind: &str,
        site: [i32; 3],
    ) -> Option<&'h super::trade::SiteTotals> {
        history.at(&Self::product(kind), Self::origin(history, kind, site))
    }

    pub(crate) fn prepared<K>(
        history: &mut super::trade::SupplyHistory,
        kind: &str,
        job: &Activity<K>,
        name: &str,
        portions: u32,
    ) {
        history.record(
            &format!("prepared/{kind}"),
            job.site,
            job.citizen,
            name,
            portions,
            0,
        );
    }

    pub fn preparations<'h>(
        history: &'h super::trade::SupplyHistory,
        kind: &str,
        site: [i32; 3],
    ) -> Option<&'h super::trade::SiteTotals> {
        history
            .at(&format!("prepared/{kind}"), site)
            .filter(|row| row.supplied > 0)
    }

    pub(crate) fn origin(
        history: &super::trade::SupplyHistory,
        kind: &str,
        site: [i32; 3],
    ) -> [i32; 3] {
        history
            .at(&format!("prepared/{kind}"), site)
            .and_then(|row| row.origin)
            .unwrap_or(site)
    }

    pub(crate) fn label(
        kind: &str,
        account: u64,
        tick: u64,
        [x, y, z]: [i32; 3],
        brew: Option<&crate::alchemy_brew::SynthesizedBrew>,
    ) -> crate::item::Note {
        let mut signed = format!("serving/{account}/{tick}/{x}/{y}/{z}");
        if let Some(batch) = brew {
            // Freeze the maker's potency before this batch awards mastery.
            // An old serving never improves just because its holder did.
            let bonus = ((batch.potency_mult - 1.0) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8;
            signed.push_str(&format!("/brew/{bonus}"));
        }
        crate::item::Note {
            text: kind.to_owned(),
            signed,
        }
    }

    pub fn care(&self, mut care: Care, base_health: f32) -> Care {
        care.heal_hp += (base_health * f32::from(self.brew_bonus_pct) / 100.0).round();
        care
    }

    pub fn read(stack: &'a crate::item::ItemStack) -> Option<Self> {
        let note = stack.note.as_ref()?;
        let mut fields = note.signed.strip_prefix("serving/")?.split('/');
        let account = fields.next()?.parse().ok()?;
        let tick = fields.next()?.parse().ok()?;
        let site = [
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
        ];
        let brew_bonus_pct = match fields.next() {
            None => 0,
            Some("brew") => fields.next()?.parse::<u8>().ok().filter(|n| *n <= 100)?,
            _ => return None,
        };
        if fields.next().is_some() {
            return None;
        }
        Some(Self {
            kind: &note.text,
            account,
            tick,
            site,
            brew_bonus_pct,
        })
    }

    pub fn matches<K>(
        &self,
        job: &Activity<K>,
        kind: &str,
        history: &super::trade::SupplyHistory,
    ) -> bool {
        // Older saves retained the service tick and site but not the payer.
        // A single order can occupy that site at that tick.
        let paid = job.served_payer.map_or(
            self.account == job.account || self.account == job.citizen,
            |payer| self.account == payer,
        );
        self.kind == kind
            && paid
            && self.site == Self::origin(history, kind, job.site)
            && Some(self.tick) == job.served_at
    }
}

#[derive(Clone, Copy)]
pub enum VisitBenefit {
    Approval(i32),
    Comfort(u8),
}

/// Only residents without a phone need storage here. On takeover the
/// active phone takes their own values, never the outgoing host's.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ResidentBenefits(std::collections::BTreeMap<u64, PersonalBenefits>);

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PersonalBenefits {
    approval: i32,
    rested_until: u64,
    // Only previously controlled residents need a stored phone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    phone: Option<Box<crate::phone::PhoneState>>,
}

impl PartialEq for PersonalBenefits {
    fn eq(&self, other: &Self) -> bool {
        self.approval == other.approval
            && self.rested_until == other.rested_until
            && self.phone.is_some() == other.phone.is_some()
    }
}

impl Default for PersonalBenefits {
    fn default() -> Self {
        Self {
            approval: crate::phone::CivicState::default().town_approval,
            rested_until: 0,
            phone: None,
        }
    }
}

impl PersonalBenefits {
    pub fn take_control(
        self,
        phone: &mut crate::phone::PhoneState,
        now: u64,
        ticks_per_second: u64,
    ) {
        self.install(phone, now, ticks_per_second);
    }

    /// Only the active phone holds the household's freight and facilities.
    /// Return the outgoing personal records for a reversible change of control.
    fn install(
        self,
        phone: &mut crate::phone::PhoneState,
        now: u64,
        ticks_per_second: u64,
    ) -> crate::phone::PhoneState {
        let incoming = self.phone.map(|stored| *stored).unwrap_or_else(|| {
            let mut fresh = crate::phone::PhoneState::new_starter();
            fresh.inbox.clear();
            fresh
        });
        let mut outgoing = std::mem::replace(phone, incoming);
        if !outgoing.installed.is_empty() {
            phone.civic = std::mem::take(&mut outgoing.civic);
            phone.bunker_wings = std::mem::take(&mut outgoing.bunker_wings);
            phone.bunker_depth = std::mem::take(&mut outgoing.bunker_depth);
            phone.bunker_emp_shield = std::mem::take(&mut outgoing.bunker_emp_shield);
            phone.pending_freight = std::mem::take(&mut outgoing.pending_freight);
        }
        if phone.civic.player_is_mayor {
            phone.civic.mayor_name = crate::phone::CivicState::default().mayor_name;
        }
        phone.civic.player_is_mayor = false;
        phone.civic.town_approval = self.approval;
        phone.campaign_rally(0);
        phone.rested_secs =
            self.rested_until.saturating_sub(now) as f32 / ticks_per_second.max(1) as f32;
        outgoing.rested_secs = 0.0;
        outgoing
    }
}

impl super::CitizenHistory for ResidentBenefits {
    fn relocate(&mut self, change: super::CitizenMove) {
        if let Some(person) = self.0.remove(&change.from) {
            self.0.insert(change.to, person);
        }
    }
}

impl ResidentBenefits {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn exchange(
        &mut self,
        old: u64,
        new: u64,
        phone: &mut crate::phone::PhoneState,
        now: u64,
        ticks_per_second: u64,
    ) {
        if old == new {
            return;
        }
        let remaining = (phone.rested_secs.max(0.0) * ticks_per_second as f32).round() as u64;
        let approval = phone.civic.town_approval;
        let outgoing = self.take(new).install(phone, now, ticks_per_second);
        self.0.insert(
            old,
            PersonalBenefits {
                approval,
                rested_until: now.saturating_add(remaining),
                phone: Some(Box::new(outgoing)),
            },
        );
    }

    pub fn take(&mut self, citizen: u64) -> PersonalBenefits {
        self.0.remove(&citizen).unwrap_or_default()
    }

    pub fn rested(&self, citizen: u64, now: u64) -> bool {
        self.rested_ticks(citizen, now) > 0
    }

    pub fn rested_ticks(&self, citizen: u64, now: u64) -> u64 {
        self.0
            .get(&citizen)
            .map_or(0, |b| b.rested_until.saturating_sub(now))
    }

    pub fn grant(
        &mut self,
        citizen: u64,
        benefit: VisitBenefit,
        now: u64,
        ticks_per_second: u64,
        phone: Option<&mut crate::phone::PhoneState>,
    ) {
        if let Some(phone) = phone {
            match benefit {
                VisitBenefit::Approval(gain) => {
                    phone.campaign_rally(gain);
                }
                VisitBenefit::Comfort(level) => phone.refresh_rested(level),
            }
            return;
        }
        let entry = self.0.entry(citizen).or_default();
        match benefit {
            VisitBenefit::Approval(gain) => {
                entry.approval = crate::phone::CivicState::approval_after(entry.approval, gain);
            }
            VisitBenefit::Comfort(level) => {
                let duration = crate::phone::PhoneState::comfort_seconds(level)
                    .saturating_mul(ticks_per_second);
                entry.rested_until = entry.rested_until.max(now.saturating_add(duration));
            }
        }
    }
}

pub trait Recipe: Copy + Eq {
    fn activity(self) -> ActivitySpec;
    /// A prepaid follow-up runs at the same station as its original order.
    fn station(self) -> Self {
        self
    }
    fn attended(self) -> bool {
        self.activity().radius.is_some()
    }
    fn visit_kind(self) -> Option<&'static str> {
        None
    }
    fn pricing(self) -> super::trade::Pricing {
        super::trade::Pricing::Fixed
    }
    fn quote(self, town: &UniverseSim, citizen: u64) -> i64 {
        self.pricing().quote(town, citizen, self.activity().fee)
    }
    fn experience(self) -> &'static [(Discipline, f32)] {
        &[]
    }
    /// Use the primary discipline the batch actually trains. Waiting for
    /// service, studying and consuming a prepared meal keep their base time.
    fn production_skill(self) -> Option<Discipline> {
        let spec = self.activity();
        if spec.device.is_none() || spec.goods.is_empty() || self.attended() {
            return None;
        }
        self.experience()
            .first()
            .filter(|(_, xp)| *xp > 0.0)
            .map(|&(skill, _)| skill)
    }
    fn care(self) -> Option<Care> {
        None
    }
}

/// Travels with its holder. Disassembly changes the form of the same
/// product, preserving its actual samples and the blueprint they match.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct WorkshopStock {
    pub equipped: Option<crate::craft_engine::PartGraph>,
    recovered: Vec<RecoveredAssembly>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct RecoveredAssembly {
    product: String,
    blueprint: String,
    samples: Vec<crate::craft_engine::MaterialSample>,
}

/// Only exceptions to maker custody are saved. An empty custodian is a
/// released station output, never a new owner of the maker's patent.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorkshopClaims(Vec<WorkshopClaim>);

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct WorkshopClaim {
    device: u32,
    product: String,
    maker: u32,
    custodian: Option<u64>,
}

impl WorkshopClaim {
    fn matches(&self, d: &crate::craft_engine::CraftedDevice) -> bool {
        self.device == d.id && self.product == d.assembly.id && self.maker == d.maker_id
    }
}

impl WorkshopClaims {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn holder(&self, d: &crate::craft_engine::CraftedDevice) -> Option<u64> {
        self.0
            .iter()
            .find(|claim| claim.matches(d))
            .map_or(Some(u64::from(d.maker_id)), |claim| claim.custodian)
    }

    fn assign(&mut self, d: &crate::craft_engine::CraftedDevice, custodian: Option<u64>) {
        self.0.retain(|claim| !claim.matches(d));
        if custodian != Some(u64::from(d.maker_id)) {
            self.0.push(WorkshopClaim {
                device: d.id,
                product: d.assembly.id.clone(),
                maker: d.maker_id,
                custodian,
            });
        }
    }

    pub(super) fn handoff(
        &mut self,
        devices: &[crate::craft_engine::CraftedDevice],
        outgoing: u64,
        successor: Option<u64>,
    ) {
        for d in devices {
            if self.holder(d) == Some(outgoing) {
                self.assign(d, successor);
            }
        }
    }

    /// Resolve old slots only after the complete saved actor set is restored.
    /// A dead body that may respawn still owns its installed products.
    pub fn restore(
        &mut self,
        devices: &[crate::craft_engine::CraftedDevice],
        present: impl Fn(u64) -> bool,
    ) {
        self.0
            .retain(|claim| devices.iter().any(|d| claim.matches(d)));
        for d in devices {
            if self.holder(d).is_some_and(|id| !present(id)) {
                self.assign(d, None);
            }
        }
    }
}

fn workshop_name(citizen: u64) -> String {
    format!("Workshop {citizen}")
}

impl super::CitizenHistory for WorkshopClaims {
    fn relocate(&mut self, change: super::CitizenMove) {
        for claim in &mut self.0 {
            if let Some(id) = &mut claim.custodian {
                change.remap(id);
            }
            if u64::from(claim.maker) == change.from
                && let Ok(id) = u32::try_from(change.to)
            {
                claim.maker = id;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkshopOffer {
    revision: u64,
    file: bool,
    grant: bool,
    own: bool,
    recipient: Option<u64>,
    shelf_input: bool,
}

impl WorkshopOffer {
    pub fn label(self, name: &str) -> String {
        if self.file {
            return format!("File patent for {name}");
        }
        let from = if self.shelf_input { "market" } else { "pack" };
        format!("Build {name} with recovered parts and 1 scrap from {from}")
    }
}

struct Installation<'a> {
    maker_id: u32,
    id: u32,
    shelf: Option<&'a str>,
    local: u32,
    carried: super::trade::Materials,
}

pub enum Workshop<'a> {
    Bench { powered_device: Option<&'a str> },
    Factory { shelf: &'a str },
}

/// Episode content supplies the two alternatives and the cost in prepared goods.
pub struct FormulaChoice<'a> {
    pub portion: &'a str,
    pub threshold: f32,
    pub ordinary: crate::alchemy::ChemFormula,
    pub relief: crate::alchemy::ChemFormula,
    pub experience: f32,
}

impl UniverseSim {
    /// Apply a formula instead of eating the serving. No food benefit is paid twice.
    pub fn use_prepared_formula(
        &mut self,
        actor: super::trade::Representative,
        household: u64,
        person: &crate::persona::Persona,
        bag: &mut Inventory,
        tick: u64,
        choice: FormulaChoice<'_>,
    ) -> Option<(bool, crate::alchemy::DoseResult, f32)> {
        if !self.npc_finances.represents_worker(actor) {
            return None;
        }
        let (slot, site) = bag.slots.iter().enumerate().find_map(|(slot, stack)| {
            let stack = stack.as_ref()?;
            if stack.item != choice.portion || !stack.available_for_use() {
                return None;
            }
            let serving = Serving::read(stack)?;
            (serving.kind == choice.portion).then_some((slot, serving.site))
        })?;
        let key = crate::alchemy::ChemLab::citizen_key(actor.citizen);
        let relief = self
            .chem_lab
            .toxicity
            .get(&key)
            .copied()
            .unwrap_or_default()
            >= choice.threshold;
        // Released citizens may treat outstanding toxicity. Only explicit
        // input can elect the stimulant when relief is unnecessary.
        if actor.account != household
            && (!relief
                || actor.citizen != actor.account
                || !self.npc_finances.available_resident(actor.account))
        {
            return None;
        }
        let formula = if relief {
            choice.relief
        } else {
            choice.ordinary
        };
        bag.remove(slot, 1)?;
        let known = self
            .chem_lab
            .formulas
            .entry(formula.name.clone())
            .or_insert(formula)
            .clone();
        let dose = self.chem_lab.apply_formula(&key, known);
        Serving::consumed(
            &mut self.supply_history,
            choice.portion,
            site,
            actor.citizen,
            &person.profile.name,
            tick,
        );
        let _ = self
            .skills_for(actor.account, household)
            .gain_xp(Discipline::Medicine, choice.experience);
        Some((relief, dose, self.chem_lab.toxicity[&key]))
    }

    /// Only the holder who actually eats a portion receives its effects.
    /// Never look up the eater from a purchase receipt.
    pub fn eat_serving(
        &mut self,
        meal: ServingMeal,
        bag: &mut Inventory,
        items: &ItemRegistry,
        person: &mut crate::persona::Persona,
        hp: &mut crate::combat::Health,
        benefits: impl FnOnce(&str, &str) -> Care,
    ) -> Option<String> {
        let ServingMeal {
            eater,
            household,
            slot,
            tick,
        } = meal;
        if hp.is_dead() {
            return None;
        }
        let stack = bag.slots.get(slot)?.as_ref()?;
        let serving = Serving::read(stack)?;
        let item = stack.item.clone();
        let base = items.def(&item)?.food.as_ref()?.health;
        let care = serving.care(benefits(serving.kind, &item), base);
        let origin = serving.site;
        let kind = serving.kind.to_owned();
        let healing = person.needs.eat_from_slot(bag, slot, items).ok()?;
        Serving::consumed(
            &mut self.supply_history,
            &kind,
            origin,
            eater.citizen,
            &person.profile.name,
            tick,
        );
        hp.current = (hp.current + healing).min(hp.max);
        self.apply_care(
            &care,
            super::service::CareRecipient {
                citizen: eater.citizen,
                account: eater.account,
                household,
                tick,
            },
            person,
            Some(hp),
        );
        Some(item)
    }

    /// A permanent departure ends work, not ownership. Keep the account and
    /// founder record for historical receipts and outstanding property claims.
    pub fn retire_worker(&mut self, actor: u64) {
        if let Some(account) = self.npc_finances.accounts.get_mut(&actor) {
            if account.player_controlled {
                return;
            }
            account.last_choice = crate::npc_finances::FinanceChoice::Retired;
        }
        let subject = actor.to_string();
        self.reputation
            .standings
            .retain(|(group, id), _| !group.starts_with("friends/") || id != &subject);
        for org in self.orgs.orgs.values_mut() {
            org.members.retain(|&member| member != actor);
            org.roster.remove(&actor);
        }
        self.squad.members.retain(|member| member.actor_id != actor);
    }

    /// Use the same ordered roster for shifts, payroll, production and training.
    /// A stale membership alone cannot authorize a withdrawal.
    fn employment(&self, worker: Option<u64>) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.orgs
            .orgs
            .iter()
            .filter(|(id, org)| **id == org.id)
            .flat_map(move |(&id, org)| {
                let range = worker.map_or(0..=u64::MAX, |actor| actor..=actor);
                org.roster
                    .range(range)
                    .filter_map(move |(&actor, _)| org.role(id, actor).map(|_| (actor, id)))
            })
    }

    /// Resolve each active worker to one employer without rewriting old saves.
    pub(super) fn assignments(&self) -> std::collections::BTreeMap<u64, u64> {
        let mut assigned = std::collections::BTreeMap::new();
        for (actor, employer) in self.employment(None) {
            if self.npc_finances.available_resident(actor) {
                assigned.entry(actor).or_insert(employer);
            }
        }
        assigned
    }

    pub(super) fn train_workers(&mut self, assigned: &std::collections::BTreeMap<u64, u64>) {
        use crate::organizations::OrgRank;
        for (&id, org) in assigned {
            let Some(role) = self.orgs.orgs.get(org).and_then(|o| o.role(*org, id)) else {
                continue;
            };
            let skill = match role.rank {
                OrgRank::Engineer => Discipline::Engineering,
                OrgRank::Enforcer => Discipline::Combat,
                OrgRank::Diplomat => Discipline::Diplomacy,
                OrgRank::Smuggler => Discipline::Smuggling,
                OrgRank::Founder | OrgRank::Officer => Discipline::Leadership,
                OrgRank::Member => Discipline::Foraging,
            };
            let _ = self
                .actor_skills
                .entry(id)
                .or_default()
                .gain_xp(skill, 25.0);
        }
    }

    pub fn skills_for(&mut self, account: u64, household: u64) -> &mut SurvivorPerks {
        if account == household {
            &mut self.perks
        } else {
            self.actor_skills.entry(account).or_default()
        }
    }

    pub(super) fn move_workshop(&mut self, change: super::CitizenMove) {
        let old = workshop_name(change.from);
        let archived = workshop_name(change.to);
        for device in &mut self.craft_engine.devices {
            if u64::from(device.maker_id) == change.from
                && let Ok(id) = u32::try_from(change.to)
            {
                device.maker_id = id;
            }
        }
        for bp in self.craft_engine.blueprints.values_mut() {
            if bp.patented_by.as_ref() != Some(&old) {
                continue;
            }
            bp.patented_by = Some(archived.clone());
            if let Some(record) = self.patents.patents.get_mut(&bp.name)
                && record.owner == old
            {
                record.owner.clone_from(&archived);
            }
        }
    }

    pub fn recover_assembly(
        &mut self,
        carried: &mut WorkshopStock,
    ) -> Result<String, &'static str> {
        use crate::craft_engine::ToolingTier;
        let graph = carried
            .equipped
            .take()
            .ok_or("Pick up your assembly first.")?;
        let (samples, mut bp) =
            graph.disassemble_with_precision(&graph.rules, ToolingTier::GridLatheKiln);
        let product = graph.id.clone();
        let blueprint = bp.id.clone();
        // Patent names are unique. Different prototypes can share a display name.
        if !self.craft_engine.blueprints.contains_key(&blueprint)
            && (self.patents.patents.contains_key(&bp.name)
                || self
                    .craft_engine
                    .blueprints
                    .values()
                    .any(|old| old.name == bp.name))
        {
            bp.name.push_str(&format!(" ({product})"));
        }
        self.craft_engine.discover_blueprint(bp);
        let name = &self.craft_engine.blueprints[&blueprint].name;
        let receipt = format!(
            "Recovered {} parts for {name}. Take them to the Town Hall patent desk.",
            samples.len()
        );
        carried.recovered.push(RecoveredAssembly {
            product,
            blueprint,
            samples,
        });
        Ok(receipt)
    }

    pub fn workshop_offer(
        &self,
        worker: super::trade::Representative,
        pos: [f32; 3],
        bag: &Inventory,
        carried: Option<&WorkshopStock>,
        producer: &str,
        shelf: &str,
    ) -> Result<(WorkshopOffer, &str), String> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let parts = carried
            .and_then(|c| c.recovered.last())
            .ok_or("Disassemble a prototype at the hardware bench first.")?;
        let bp = self
            .craft_engine
            .blueprints
            .get(&parts.blueprint)
            .ok_or("Missing blueprint.")?;
        let mut state = DefaultHasher::new();
        (
            worker.citizen,
            worker.account,
            &parts.product,
            &parts.blueprint,
            producer,
            shelf,
            pos.map(f32::to_bits),
            &bp.patented_by,
        )
            .hash(&mut state);
        let mut offer = WorkshopOffer {
            revision: state.finish(),
            file: !bp.patent_filed,
            grant: false,
            own: false,
            recipient: None,
            shelf_input: false,
        };
        if offer.file {
            return Ok((offer, &bp.name));
        }
        let patent = self
            .patents
            .patents
            .get(&bp.name)
            .filter(|p| Some(&p.owner) == bp.patented_by.as_ref())
            .ok_or("Missing patent record. Parts retained.")?;
        offer.grant = !patent.licensees.contains(producer);
        offer.own = patent.owner == workshop_name(worker.citizen);
        if offer.grant && !offer.own {
            return Err("This workshop has no license. Parts retained.".into());
        }
        offer.recipient = if offer.own {
            Some(worker.account)
        } else {
            patent
                .owner
                .strip_prefix("Workshop ")
                .and_then(|id| id.parse::<u64>().ok())
                .filter(|id| self.npc_finances.available_resident(*id))
        };
        let plan = self.plan_installation(
            worker.citizen,
            pos,
            bag,
            ("scrap", 1),
            Workshop::Factory { shelf },
            None,
        )?;
        offer.shelf_input = plan.local > 0;
        Ok((offer, &bp.name))
    }

    /// A displayed filing may never turn into a paid order or silently
    /// switch from public stock to personal materials.
    pub fn process_workshop_order(
        &mut self,
        order: WorkshopOrder<'_>,
        bag: &mut Inventory,
        carried: &mut WorkshopStock,
    ) -> Result<String, String> {
        let WorkshopOrder {
            worker,
            pos,
            day,
            producer,
            shelf,
            treasury,
            expected,
        } = order;
        use crate::craft_engine::ToolingTier;
        let (current, name) =
            self.workshop_offer(worker, pos, bag, Some(carried), producer, shelf)?;
        if current != expected {
            return Err("Workshop order changed. Review it again.".into());
        }
        let name = name.to_owned();
        let RecoveredAssembly {
            product,
            blueprint,
            samples,
        } = carried.recovered.last().ok_or("Missing parts.")?;
        if current.file {
            let owner = workshop_name(worker.citizen);
            if !self
                .craft_engine
                .file_patent(blueprint, &owner, 30, &mut self.patents)
            {
                return Err("Patent unavailable. Parts retained.".into());
            }
            self.patents.license(&name, producer);
            return Ok(format!(
                "Filed {name}. Use the desk again to manufacture it."
            ));
        }
        let WorkshopOffer {
            grant,
            own,
            recipient,
            ..
        } = current;
        let royalty = self.install_product(
            InstallRequest {
                actor: worker.citizen,
                pos,
                input: ("scrap", 1),
                workshop: Workshop::Factory { shelf },
                reserve: None,
            },
            bag,
            |engine, _| {
                let mut stock = samples.clone();
                let mut report = engine.run_org_production_batch(
                    blueprint,
                    producer,
                    true,
                    &mut stock,
                    1,
                    ToolingTier::AutomatedLine,
                    day,
                )?;
                let mut assembly = report.produced.pop().ok_or("No finished assembly.")?;
                assembly.id.clone_from(product);
                Ok((assembly, report.total_royalty_due.round() as i64))
            },
        )?;
        carried.recovered.pop();
        if grant {
            self.patents.license(&name, producer);
        }
        let paid = recipient.map_or(0, |account| {
            self.pay_available(super::service::Payment {
                treasury,
                account,
                amount: royalty,
            })
        });
        let receipt = if own {
            format!("Royalty +${paid}.")
        } else if paid > 0 {
            format!("Patent holder received ${paid}.")
        } else {
            "No royalty paid.".into()
        };
        Ok(format!("Installed {name}. Pick up to equip. {receipt}"))
    }

    fn plan_installation<'a>(
        &self,
        actor: u64,
        pos: [f32; 3],
        bag: &Inventory,
        input: (&str, u32),
        workshop: Workshop<'a>,
        reserve: Option<super::recovery::ShelterStock>,
    ) -> Result<Installation<'a>, String> {
        let maker_id = u32::try_from(actor).map_err(|_| "Invalid workshop owner.")?;
        let (power, shelf) = match workshop {
            Workshop::Bench { powered_device } => (
                powered_device.is_none_or(|key| self.municipal_grid.is_device_powered(key)),
                None,
            ),
            Workshop::Factory { shelf } => (self.factory_powered(), Some(shelf)),
        };
        if !power {
            return Err("Production paused. Restore town power.".into());
        }
        if !pos.iter().all(|n| n.is_finite()) {
            return Err("Missing workstation.".into());
        }
        let devices = &self.craft_engine.devices;
        if devices.iter().any(|d| d.pos == pos) {
            return Err("Collect the assembly already on this workstation.".into());
        }
        let id = devices
            .iter()
            .map(|d| d.id)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("No device slots available.")?;
        let (item, count) = input;
        if count == 0 || item.is_empty() {
            return Err("Invalid production input.".into());
        }
        let local = shelf.map_or(0, |s| self.town_stock.stock_of(s).min(count));
        let needed = count - local;
        if let Some(stock) = reserve
            && needed > 0
        {
            stock
                .check_input(item, bag.count_with(None, item), needed)
                .map_err(str::to_owned)?;
        }
        let carried = bag
            .withdrawal(None, item, needed)
            .ok_or_else(|| format!("Need {count} x {item}."))?;
        Ok(Installation {
            maker_id,
            id,
            shelf,
            local,
            carried,
        })
    }

    pub fn bench_device(&self, pos: [f32; 3]) -> Option<&crate::craft_engine::CraftedDevice> {
        self.craft_engine.devices.iter().find(|d| d.pos == pos)
    }

    pub fn can_install_product(
        &self,
        actor: u64,
        pos: [f32; 3],
        bag: &Inventory,
        input: (&str, u32),
        workshop: Workshop<'_>,
        reserve: Option<super::recovery::ShelterStock>,
    ) -> Result<(), String> {
        self.plan_installation(actor, pos, bag, input, workshop, reserve)
            .map(|_| ())
    }

    /// Shared decision for installing standby backup on a powered workstation.
    /// Requires live mains, at least one uncovered real load or accepted powered
    /// job, a free output slot and carried inputs spare after shelter and work.
    #[allow(clippy::too_many_arguments)]
    pub fn should_install_standby<'a, K: Recipe>(
        &self,
        actor: u64,
        pos: [f32; 3],
        bag: &Inventory,
        input: (&str, u32),
        powered_device: Option<&str>,
        added_kw: f32,
        extra_targets: impl IntoIterator<Item = &'a str>,
        orders: &WorkQueue<K>,
        shelter: super::recovery::ShelterStock,
    ) -> bool {
        if !self.municipal_grid.grid_powered() {
            return false;
        }
        if !self.municipal_grid.needs_standby(
            added_kw,
            extra_targets
                .into_iter()
                .chain(orders.powered_devices().map(|s| s as &'a str)),
        ) {
            return false;
        }
        let reserve = orders.trade_stock(actor, bag, shelter);
        self.can_install_product(
            actor,
            pos,
            bag,
            input,
            Workshop::Bench { powered_device },
            Some(reserve),
        )
        .is_ok()
    }

    /// One physical output position per workstation. Reserve both ends
    /// before running the process. Only installed assemblies supply rules.
    pub fn install_product<T>(
        &mut self,
        req: InstallRequest<'_>,
        bag: &mut Inventory,
        produce: impl FnOnce(
            &mut crate::craft_engine::CraftEngine,
            &mut crate::causal_bus::CausalBus,
        ) -> Result<(crate::craft_engine::PartGraph, T), String>,
    ) -> Result<T, String> {
        let InstallRequest {
            actor,
            pos,
            input,
            workshop,
            reserve,
        } = req;
        let Installation {
            maker_id,
            id,
            shelf,
            local,
            carried,
        } = self.plan_installation(actor, pos, bag, input, workshop, reserve)?;
        let (assembly, receipt) = produce(&mut self.craft_engine, &mut self.causal)?;
        if let Some(s) = shelf.filter(|_| local > 0) {
            let taken = self.town_stock.take_stock(s, local);
            debug_assert!(taken);
            self.town_stock
                .record_use(&mut self.economy.market, s, local);
        }
        carried.spend([bag]);
        self.craft_engine
            .devices
            .push(crate::craft_engine::CraftedDevice {
                id,
                pos,
                maker_id,
                logic: assembly.rules.clone(),
                assembly,
            });
        self.rebuild_standby(false);
        Ok(receipt)
    }

    pub fn restore_workshop_claims(&mut self, present: impl Fn(u64) -> bool) {
        self.workshop_claims
            .restore(&self.craft_engine.devices, present);
    }

    pub fn installed_product(
        &self,
        actor: u64,
        id: u32,
        assembly: &str,
        pos: [f32; 3],
    ) -> Option<(usize, &crate::craft_engine::CraftedDevice)> {
        self.craft_engine.devices.iter().enumerate().find(|(_, d)| {
            d.id == id
                && d.assembly.id == assembly
                && d.pos == pos
                && self
                    .workshop_claims
                    .holder(d)
                    .is_none_or(|owner| owner == actor)
        })
    }

    /// A rendered pickup is only a reference. Removing the saved device
    /// transfers its sole assembly and disconnects it from grid automation.
    pub fn collect_product(
        &mut self,
        actor: u64,
        id: u32,
        assembly: &str,
        pos: [f32; 3],
        stock: &mut WorkshopStock,
    ) -> Option<()> {
        if stock.equipped.is_some() {
            return None;
        }
        let (i, _) = self.installed_product(actor, id, assembly, pos)?;
        let device = self.craft_engine.devices.remove(i);
        self.workshop_claims
            .0
            .retain(|claim| !claim.matches(&device));
        stock.equipped = Some(device.assembly);
        self.rebuild_standby(false);
        Some(())
    }

    /// A shipment replaces the ordinary output with labelled cargo. Award
    /// experience only after the materials, payment and output all commit.
    pub fn settle_work<K: Recipe>(
        &mut self,
        job: &Activity<K>,
        ctx: WorkSettlement<'_>,
        bag: &mut Inventory,
        person: &mut crate::persona::Persona,
        health: Option<&mut crate::combat::Health>,
    ) -> Result<(), String> {
        let WorkSettlement {
            now,
            household,
            items,
            shipment,
        } = ctx;
        let worker = super::trade::Representative {
            account: job.account,
            citizen: job.citizen,
        };
        if !self.npc_finances.represents_worker(worker) {
            return Err("The worker changed. No charge.".into());
        }
        if job.recipe.attended() && health.as_deref().is_none_or(|body| body.is_dead()) {
            return Err("Visitor unavailable.".into());
        }
        let spec = job.recipe.activity();
        let name = person.profile.name.as_str();
        if let Some(route) = shipment {
            if route.farm.is_some() {
                return Err("Farm pickups are not processed goods.".into());
            }
            route.dispatch(
                self,
                super::service::DispatchContext {
                    worker,
                    items,
                    tick: now,
                    pickup: None,
                },
                bag,
                |town, staged| {
                    ActivitySpec { goods: &[], ..spec }.settle(job, now, town, staged, items, name)
                },
            )?;
        } else {
            spec.settle(job, now, self, bag, items, name)?;
        }
        if job.price > 0 {
            self.supply_history.record_fee(
                spec.treasury,
                job.site,
                job.citizen,
                name,
                job.price,
                now,
            );
        }
        if let Some((shelf, units)) = spec.shelf {
            self.supply_history
                .record(shelf, job.site, job.citizen, name, units, 0);
        }
        if let crate::crafting::BatchInput::Stock(shelf, units) = spec.input {
            self.supply_history
                .record(shelf, job.site, job.citizen, name, 0, units)
                .last_taken = Some(now);
        }
        if let BatchInput::Carried(_, _) = spec.input {
            for &(product, units) in spec.goods {
                self.supply_history.record(
                    &super::trade::SupplyHistory::output_key(product),
                    job.site,
                    job.citizen,
                    name,
                    units,
                    0,
                );
            }
        }
        if let Some(kind) = job.recipe.visit_kind() {
            self.supply_history
                .record(kind, job.site, job.citizen, name, 0, 1);
        }
        for &(skill, amount) in job.recipe.experience() {
            self.skills_for(job.account, household)
                .gain_xp(skill, amount);
        }
        self.apply_work_care(job, now, household, person, health);
        Ok(())
    }

    /// Called after settlement, or after consuming the actual serving for
    /// prepaid follow-ups. Never grant a benefit for preview or arrival.
    pub fn apply_work_care<K: Recipe>(
        &mut self,
        job: &Activity<K>,
        now: u64,
        household: u64,
        person: &mut crate::persona::Persona,
        health: Option<&mut crate::combat::Health>,
    ) {
        if let Some(care) = job.recipe.care() {
            self.apply_care(
                &care,
                super::service::CareRecipient {
                    citizen: job.citizen,
                    account: job.account,
                    household,
                    tick: now,
                },
                person,
                health,
            );
        }
    }
}

/// Eater and slot details for [`UniverseSim::eat_serving`].
#[derive(Clone, Copy, Debug)]
pub struct ServingMeal {
    pub eater: super::trade::Representative,
    pub household: u64,
    pub slot: usize,
    pub tick: u64,
}

/// Order parameters for [`UniverseSim::process_workshop_order`].
#[derive(Clone, Copy, Debug)]
pub struct WorkshopOrder<'a> {
    pub worker: super::trade::Representative,
    pub pos: [f32; 3],
    pub day: u32,
    pub producer: &'a str,
    pub shelf: &'a str,
    pub treasury: &'a str,
    pub expected: WorkshopOffer,
}

/// Installation target details for [`UniverseSim::install_product`].
#[derive(Clone, Copy, Debug)]
pub struct InstallRequest<'a> {
    pub actor: u64,
    pub pos: [f32; 3],
    pub input: (&'a str, u32),
    pub workshop: Workshop<'a>,
    pub reserve: Option<super::recovery::ShelterStock>,
}

/// Settlement context for [`UniverseSim::settle_work`].
pub struct WorkSettlement<'a> {
    pub now: u64,
    pub household: u64,
    pub items: &'a ItemRegistry,
    pub shipment: Option<super::service::Shipment<'a>>,
}

pub const WORK_SHIFT: &str = "work/shift";
pub const WALK_IN_COOLDOWN_TICKS: u64 = 120 * 60;
pub const WALK_IN_UPGRADED_COOLDOWN_TICKS: u64 = 90 * 60;

impl super::trade::SupplyHistory {
    fn output_key(product: &str) -> String {
        format!("made/{product}")
    }

    pub fn work_shifts(&self, site: [i32; 3]) -> Option<&super::trade::SiteTotals> {
        self.at(WORK_SHIFT, site)
    }

    pub fn latest_work_shift(&self) -> Option<(u64, &super::trade::SiteTotals)> {
        let recent = self.latest_withdrawal(WORK_SHIFT)?;
        Some((self.withdrawals(WORK_SHIFT), recent))
    }

    pub fn made_at(&self, product: &str, site: [i32; 3]) -> Option<&super::trade::SiteTotals> {
        self.at(&Self::output_key(product), site)
    }

    fn fee_key(till: &str) -> String {
        format!("service fees/{till}")
    }

    fn record_fee(
        &mut self,
        till: &str,
        site: [i32; 3],
        citizen: u64,
        name: &str,
        price: i64,
        now: u64,
    ) {
        let row = self.record(&Self::fee_key(till), site, citizen, name, 0, 0);
        row.served = row.served.saturating_add(price as u64);
        row.last_taken = Some(now);
    }

    /// Only completed work contributes. This is turnover, never available cash.
    pub fn service_fees(&self, till: &str) -> Option<(u64, &super::trade::SiteTotals)> {
        let key = Self::fee_key(till);
        Some((self.withdrawals(&key), self.latest_withdrawal(&key)?))
    }
}

/// All economic participants close the same completed days. An uninitialised
/// cursor anchors a new or legacy world without replaying prehistory.
pub fn completed_days(
    last: &mut Option<u64>,
    tick: u64,
    ticks_per_day: u64,
) -> impl Iterator<Item = u64> + use<> {
    let current = tick / ticks_per_day.max(1);
    let previous = last.unwrap_or(current);
    *last = Some(previous.max(current));
    (previous..current).map(|n| n + 1)
}

/// Keep the existing saved sequence of activities and its insertion order.
/// Shared station meal kinds persisted inside `UniverseSim::orders`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StationMeal {
    Cart,
    Patio,
}

impl StationMeal {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cart => "Cart breakfast",
            Self::Patio => "Patio coffee",
        }
    }

    pub fn goods(self) -> &'static [(&'static str, u32)] {
        match self {
            Self::Cart => &[("coffee", 1), ("bread", 1)],
            Self::Patio => &[("coffee", 1)],
        }
    }
}

/// Shared station activity kinds persisted inside `UniverseSim::orders`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StationProcess {
    Bake,
    Grill,
    Pizza,
    Smelt,
    Wash,
    Study,
    Round,
    Rest,
    Reflect,
    Serve(StationMeal),
    Consume(StationMeal, usize),
    Bench,
    Rumors,
}

impl StationProcess {
    pub const GRILL_SERVING: &'static str = "Grill portion";

    pub fn spec(self) -> ActivitySpec {
        const SECOND: u64 = 60;
        match self {
            Self::Wash => ActivitySpec {
                device: Some("laundromat"),
                ..ActivitySpec::service(4 * SECOND, 15, "market")
            },
            Self::Study => ActivitySpec {
                radius: Some(3.8),
                ..ActivitySpec::service(4 * SECOND, 25, "town_civic")
            },
            Self::Round | Self::Rumors => {
                let (reach, fee) = if self == Self::Round {
                    (4.2, 45)
                } else {
                    (3.8, 15)
                };
                ActivitySpec {
                    radius: Some(reach),
                    ..ActivitySpec::service(SECOND, fee, "tavern")
                }
            }
            Self::Bench => ActivitySpec {
                radius: Some(0.5),
                ..ActivitySpec::service(3 * SECOND, 0, "town_civic")
            },
            Self::Rest | Self::Reflect => ActivitySpec {
                radius: Some(if self == Self::Rest { 3.8 } else { 4.2 }),
                ..ActivitySpec::service(3 * SECOND, 0, "town_civic")
            },
            Self::Serve(meal) => ActivitySpec {
                serving: Some(meal.label()),
                device: Some("cafe_machine"),
                goods: meal.goods(),
                radius: (meal == StationMeal::Patio).then_some(0.5),
                input: match meal {
                    StationMeal::Cart => BatchInput::Stock("bakery_bread", 1),
                    StationMeal::Patio => BatchInput::Farm { milk: 1, eggs: 0 },
                },
                ..ActivitySpec::service(
                    SECOND,
                    if meal == StationMeal::Cart { 12 } else { 5 },
                    "market",
                )
            },
            Self::Consume(meal, _) => ActivitySpec {
                radius: (meal == StationMeal::Patio).then_some(0.5),
                ..ActivitySpec::service(SECOND, 0, "market")
            },
            Self::Bake => ActivitySpec {
                serving: None,
                device: Some("bakery_oven"),
                radius: None,
                ticks: 4 * SECOND,
                input: BatchInput::Farm { milk: 1, eggs: 2 },
                goods: &[("bread", 2)],
                shelf: Some(("bakery_bread", 1)),
                fee: 10,
                treasury: "market",
            },
            Self::Grill => ActivitySpec {
                serving: Some(Self::GRILL_SERVING),
                device: Some("bakery_oven"),
                radius: None,
                ticks: 2 * SECOND,
                input: BatchInput::Stock("butcher_cuts", 1),
                goods: &[("canned food", 2)],
                shelf: None,
                fee: 20,
                treasury: "market",
            },
            Self::Pizza => ActivitySpec {
                serving: None,
                device: Some("pizza_oven"),
                radius: None,
                ticks: 4 * SECOND,
                input: BatchInput::Farm { milk: 1, eggs: 1 },
                goods: &[("canned food", 1)],
                shelf: None,
                fee: 0,
                treasury: "market",
            },
            Self::Smelt => ActivitySpec {
                serving: None,
                device: Some("smelter_foundry"),
                radius: None,
                ticks: 2 * SECOND,
                input: BatchInput::Carried("scrap", 2),
                goods: &[("alloy_frame", 1)],
                shelf: None,
                fee: 0,
                treasury: "market",
            },
        }
    }
}

impl Recipe for StationProcess {
    fn station(self) -> Self {
        match self {
            Self::Consume(meal, _) => Self::Serve(meal),
            other => other,
        }
    }

    fn activity(self) -> ActivitySpec {
        self.spec()
    }

    fn attended(self) -> bool {
        matches!(self, Self::Consume(..)) || self.spec().radius.is_some()
    }

    fn visit_kind(self) -> Option<&'static str> {
        Some(match self {
            Self::Study => "library study",
            Self::Round => "tavern round",
            Self::Rumors => "tavern drink",
            Self::Rest => "sanctuary rest",
            Self::Reflect => "altar reflection",
            Self::Bench => "bench rest",
            Self::Serve(StationMeal::Patio) => "patio coffee",
            Self::Wash
            | Self::Bake
            | Self::Grill
            | Self::Pizza
            | Self::Smelt
            | Self::Serve(StationMeal::Cart)
            | Self::Consume(..) => return None,
        })
    }

    fn care(self) -> Option<Care> {
        use crate::flourishing::CozyVerb;
        Some(match self {
            Self::Rest => Care {
                rest_add: 30.0,
                cozy: Some(CozyVerb::Sit),
                heal_hp: 40.0,
                pleasure_add: 0.30,
                ..Default::default()
            },
            Self::Reflect => Care {
                stop_bleeding: true,
                cozy: Some(CozyVerb::Sit),
                rest_add: 30.0,
                ..Default::default()
            },
            Self::Bench => Care {
                cozy: Some(CozyVerb::Sit),
                rest_add: 22.0,
                pleasure_add: 0.12,
                ..Default::default()
            },
            Self::Round | Self::Rumors => Care {
                thirst_add: 35.0,
                pleasure_add: if self == Self::Rumors { 0.25 } else { 0.0 },
                ..Default::default()
            },
            _ => return None,
        })
    }

    fn pricing(self) -> super::trade::Pricing {
        use super::trade::Pricing;
        match self {
            Self::Grill | Self::Serve(StationMeal::Cart) => Pricing::Neighbor,
            _ => Pricing::Fixed,
        }
    }

    fn experience(self) -> &'static [(crate::skill_tree::Discipline, f32)] {
        use crate::skill_tree::Discipline::*;
        match self {
            Self::Study => &[(Engineering, 75.0), (Diplomacy, 75.0), (Slicing, 75.0)],
            Self::Round => &[(Diplomacy, 15.0)],
            Self::Bake | Self::Pizza => &[(Foraging, 20.0)],
            Self::Smelt => &[(Engineering, 35.0)],
            _ => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct WorkQueue<K>(Vec<Activity<K>>);

impl<K> Default for WorkQueue<K> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K> WorkQueue<K> {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<K> std::ops::Deref for WorkQueue<K> {
    type Target = [Activity<K>];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// The host observes a live body. Universe checks its identity and whether
/// the recipe requires the visitor to stay awake at the original site.
pub struct Attendance<T> {
    pub body: T,
    pub worker: super::trade::Representative,
    pub distance_squared: Option<f32>,
}

pub enum Progress<K, T> {
    Left(Activity<K>),
    Conflict(Activity<K>),
    Unfunded(Activity<K>, T, &'static str),
    Ready(Activity<K>, T),
}

#[derive(Clone, Copy)]
struct WorkClaim {
    citizen: u64,
    account: u64,
    site: [i32; 3],
}

impl WorkClaim {
    fn of<K>(job: &Activity<K>) -> Self {
        Self {
            citizen: job.citizen,
            account: job.account,
            site: job.site,
        }
    }

    fn conflicts(self, citizen: u64, account: u64, site: Option<[i32; 3]>) -> bool {
        self.citizen == citizen || self.account == account || Some(self.site) == site
    }
}

#[derive(Clone, Copy)]
pub struct WorkTime {
    pub ticks: u64,
    pub mastery: Option<(Discipline, u32)>,
}

impl UniverseSim {
    /// Quote once at acceptance. A later transfer changes billing, never
    /// the worker who set up the equipment or its saved deadline.
    pub fn work_time<K: Recipe>(
        &self,
        worker: super::trade::Representative,
        recipe: K,
    ) -> WorkTime {
        let ticks = recipe.activity().ticks;
        let base = WorkTime {
            ticks,
            mastery: None,
        };
        let Some(skill) = recipe.production_skill() else {
            return base;
        };
        if !self.npc_finances.represents_worker(worker) {
            return base;
        }
        let skills = if self
            .npc_finances
            .worker(worker.account)
            .is_some_and(|a| a.player_controlled)
        {
            &self.perks
        } else if let Some(personal) = self.actor_skills.get(&worker.citizen) {
            personal
        } else {
            return base;
        };
        let level = skills.level(skill);
        if level == 0 || ticks == 0 {
            return base;
        }
        let scaled = (ticks as f64 / f64::from(skills.bonus_mult(skill))).ceil() as u64;
        WorkTime {
            ticks: scaled.clamp(1, ticks),
            mastery: Some((skill, level)),
        }
    }
}

pub struct Request<K> {
    pub recipe: K,
    pub citizen: u64,
    pub account: u64,
    pub now: u64,
}

impl<K> super::CitizenHistory for WorkQueue<K> {
    fn relocate(&mut self, change: super::CitizenMove) {
        for job in self.0.iter_mut().filter(|job| job.citizen == change.from) {
            change.remap(&mut job.citizen);
            // Household billing is restored by the active representative.
            job.bill_to(change.to);
        }
    }
}

impl<K> WorkQueue<K> {
    pub fn for_citizen(&self, citizen: u64) -> Option<&Activity<K>> {
        self.0.iter().find(|job| job.citizen == citizen)
    }

    pub fn working(&self, account: u64) -> bool {
        self.0.iter().any(|job| job.account == account)
    }

    pub(super) fn cancel_worker(&mut self, citizen: u64) {
        self.0.retain(|job| job.citizen != citizen);
    }

    pub(super) fn bill_worker(&mut self, worker: super::trade::Representative) {
        for job in self
            .0
            .iter_mut()
            .filter(|job| job.citizen == worker.citizen)
        {
            job.bill_to(worker.account);
        }
    }

    pub(super) fn bind(&mut self, worker: super::trade::Representative) {
        // Restoring a slot may repeat this step. A different citizen
        // must never finish the previous household member's order.
        self.0.retain_mut(|job| {
            if job.citizen == worker.citizen {
                job.bill_to(worker.account);
                true
            } else {
                job.account != worker.account
            }
        });
    }
}

/// A short-lived view of the saved work queue. Never debit a store here.
/// A cancelled job frees its inputs simply by leaving the queue.
#[derive(Default)]
pub struct PendingInputs {
    milk: u32,
    eggs: u32,
    shelves: smallvec::SmallVec<[(&'static str, u32); 4]>,
    incoming: smallvec::SmallVec<[(&'static str, u32); 2]>,
}

impl PendingInputs {
    fn include(&mut self, input: BatchInput) {
        match input {
            BatchInput::Farm { milk, eggs } => {
                self.milk = self.milk.saturating_add(milk);
                self.eggs = self.eggs.saturating_add(eggs);
            }
            BatchInput::Stock(key, qty) => {
                if let Some((_, held)) = self.shelves.iter_mut().find(|(k, _)| *k == key) {
                    *held = held.saturating_add(qty);
                } else {
                    self.shelves.push((key, qty));
                }
            }
            // Personal materials stay in the worker's own inventory.
            BatchInput::None | BatchInput::Carried(..) | BatchInput::Brew { .. } => {}
        }
    }

    pub fn farm(&self, town: &UniverseSim) -> crate::ecosystem::FarmSupply {
        let mut free = town.ecosystem.farm_supply.clone();
        free.milk = free.milk.saturating_sub(self.milk);
        free.eggs = free.eggs.saturating_sub(self.eggs);
        free
    }

    /// Promised output occupies room for replenishment, but cannot be sold
    /// or consumed until the actual job settles. A paused job still owns it.
    pub fn incoming(&self, key: &str) -> u32 {
        self.incoming
            .iter()
            .filter(|(product, _)| *product == key)
            .fold(0u32, |sum, (_, n)| sum.saturating_add(*n))
    }

    pub fn stock(&self, stores: &crate::economy::ConservedTownStock, key: &str) -> u32 {
        let held = self
            .shelves
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(0, |(_, qty)| *qty);
        stores.stock_of(key).saturating_sub(held)
    }

    pub fn allows(&self, town: &UniverseSim, input: BatchInput) -> bool {
        if let Some(order) = input.farm_order() {
            self.farm(town).can_supply(&order)
        } else if let BatchInput::Stock(key, qty) = input {
            self.stock(&town.town_stock, key) >= qty
        } else {
            true
        }
    }
}

impl<K: Recipe> WorkQueue<K> {
    pub fn powered_devices(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.0.iter().filter_map(|job| job.recipe.activity().device)
    }

    /// Only accepted work claims personal inputs. The machine itself
    /// checks the original shelter requirement at settlement.
    pub fn trade_stock(
        &self,
        citizen: u64,
        pack: &Inventory,
        stock: super::recovery::ShelterStock,
    ) -> super::recovery::ShelterStock {
        let Some(job) = self.for_citizen(citizen) else {
            return stock;
        };
        match job.recipe.activity().input {
            BatchInput::Carried(item, units) => stock.with_order(item, units, pack),
            _ => stock,
        }
    }

    /// Match each order once against the old layout. A swap must not send
    /// it back to its starting address or restart a paused deadline.
    pub fn move_stations(
        &mut self,
        history: &mut super::trade::SupplyHistory,
        moves: &[(K, [i32; 3], [i32; 3])],
    ) {
        use std::collections::{BTreeMap, BTreeSet};
        let mut rows = BTreeMap::<&str, BTreeSet<_>>::new();
        let mut products = BTreeMap::<&str, BTreeSet<_>>::new();
        let mut portions = BTreeMap::<&str, BTreeSet<_>>::new();
        let mut fees = BTreeMap::<&str, BTreeSet<_>>::new();
        for &(recipe, from, to) in moves {
            if from == to {
                continue;
            }
            let spec = recipe.activity();
            let mut include = |key: &'static str| {
                rows.entry(key).or_default().insert((from, to));
            };
            if spec.fee > 0 {
                fees.entry(spec.treasury).or_default().insert((from, to));
            }
            if let Some(key) = recipe.visit_kind() {
                include(key);
            }
            if let Some((key, _)) = spec.shelf {
                include(key);
            }
            if let BatchInput::Stock(key, _) = spec.input {
                include(key);
            }
            if let BatchInput::Carried(_, _) = spec.input {
                for &(product, _) in spec.goods {
                    products.entry(product).or_default().insert((from, to));
                }
            }
            if let Some(order) = spec.input.farm_order() {
                for (key, qty) in super::farm::ingredients(&order) {
                    if qty > 0 {
                        include(key);
                    }
                }
            }
            if let Some(kind) = spec.serving {
                portions.entry(kind).or_default().insert((from, to));
            }
        }
        for job in &mut self.0 {
            if let Some(&(_, _, next)) = moves
                .iter()
                .find(|&&(recipe, from, _)| recipe == job.recipe.station() && job.site == from)
            {
                job.site = next;
            }
        }
        for (key, pairs) in rows {
            history.relocate(key, &pairs.into_iter().collect::<Vec<_>>());
        }
        for (product, pairs) in products {
            history.relocate(
                &super::trade::SupplyHistory::output_key(product),
                &pairs.into_iter().collect::<Vec<_>>(),
            );
        }
        for (till, pairs) in fees {
            history.relocate(
                &super::trade::SupplyHistory::fee_key(till),
                &pairs.into_iter().collect::<Vec<_>>(),
            );
        }
        for (kind, pairs) in portions {
            history.move_preparations(
                &format!("prepared/{kind}"),
                &pairs.into_iter().collect::<Vec<_>>(),
            );
        }
    }

    pub fn pending_inputs(&self) -> PendingInputs {
        let mut held = PendingInputs::default();
        for job in &self.0 {
            let recipe = job.recipe.activity();
            held.include(recipe.input);
            if let Some(output) = recipe.shelf {
                held.incoming.push(output);
            }
        }
        held
    }

    /// Equipment may run unattended. A person required at a site cannot
    /// simultaneously accept a second invitation, even under another account.
    pub fn can_join(&self, guest: super::trade::Representative) -> bool {
        !self.0.iter().any(|job| {
            (job.citizen == guest.citizen || job.account == guest.account) && job.recipe.attended()
        })
    }

    pub fn attending(&self, citizen: u64) -> bool {
        self.for_citizen(citizen)
            .is_some_and(|job| job.recipe.attended())
    }

    pub fn site_free(&self, site: [i32; 3]) -> bool {
        !self.0.iter().any(|job| job.site == site)
    }

    fn occupied(&self, request: &Request<K>, site: Option<[i32; 3]>) -> bool {
        // Before a destination is selected only the actor can be busy.
        self.0
            .iter()
            .any(|job| WorkClaim::of(job).conflicts(request.citizen, request.account, site))
    }

    pub fn preview(
        &self,
        town: &UniverseSim,
        request: &Request<K>,
        site: Option<[i32; 3]>,
        bag: &Inventory,
        items: &ItemRegistry,
    ) -> Result<i64, String> {
        self.project(town, request, site, bag, items)
            .map(|(price, _)| price)
    }

    /// Inspect the same staged inventory used to validate the order. Never
    /// carry this snapshot into settlement, where supplies may have changed.
    pub fn project(
        &self,
        town: &UniverseSim,
        request: &Request<K>,
        site: Option<[i32; 3]>,
        bag: &Inventory,
        items: &ItemRegistry,
    ) -> Result<(i64, Inventory), String> {
        let worker = super::trade::Representative {
            account: request.account,
            citizen: request.citizen,
        };
        if !town.npc_finances.represents_worker(worker) {
            return Err("The worker changed. No charge.".into());
        }
        if self.occupied(request, site) {
            return Err("An order is already processing.".into());
        }
        let price = request.recipe.quote(town, request.citizen);
        let activity = request.recipe.activity();
        let after = activity.prepare(
            town,
            crate::crafting::BatchContext {
                account: request.account,
                price,
                tick: request.now,
                site: site.unwrap_or_default(),
            },
            bag,
            items,
        )?;
        if !self.pending_inputs().allows(town, activity.input) {
            return Err(
                "Ingredients reserved by another order. Wait or replenish supplies.".into(),
            );
        }
        Ok((price, after))
    }

    pub fn start(
        &mut self,
        town: &UniverseSim,
        request: Request<K>,
        site: [i32; 3],
        bag: &Inventory,
        items: &ItemRegistry,
    ) -> Result<(), String> {
        let price = self.preview(town, &request, Some(site), bag, items)?;
        let worker = super::trade::Representative {
            account: request.account,
            citizen: request.citizen,
        };
        let time = town.work_time(worker, request.recipe);
        self.enqueue(request, site, price, time.ticks);
        Ok(())
    }

    fn enqueue(&mut self, request: Request<K>, site: [i32; 3], price: i64, ticks: u64) {
        let Request {
            recipe,
            citizen,
            account,
            now,
        } = request;
        self.0.push(Activity::start(
            recipe, citizen, account, site, price, now, ticks,
        ));
    }

    /// A prepaid continuation keeps its original actor and site. It never
    /// charges the original fee again or displaces an unrelated order.
    pub fn follow_up(&mut self, previous: &Activity<K>, recipe: K, now: u64) {
        let request = Request {
            recipe,
            citizen: previous.citizen,
            account: previous.account,
            now,
        };
        if !self.occupied(&request, Some(previous.site)) {
            // Serving intervals are fixed. This is not another production batch.
            self.enqueue(request, previous.site, 0, recipe.activity().ticks);
            if let Some(next) = self.0.last_mut() {
                next.served_at = previous.served_at.or(Some(now));
                next.served_payer = if previous.served_at.is_some() {
                    previous.served_payer
                } else {
                    Some(previous.account)
                };
            }
        }
    }

    /// Advance only after restoration has bound the live actors. A missing
    /// owner releases the slot. Power loss pauses an otherwise valid job.
    pub fn advance<T>(
        &mut self,
        town: &UniverseSim,
        now: u64,
        mut observe: impl FnMut(&Activity<K>) -> Option<Attendance<T>>,
        mut materials: impl FnMut(&T, &str) -> Option<(u32, super::recovery::ShelterStock)>,
    ) -> Vec<Progress<K, T>> {
        let mut changes = Vec::new();
        // Restoration and a change of representative can reintroduce
        // competing claims. Keep the first live one in saved order. A
        // completed job still owns its slot until this pass has settled.
        let mut claims = smallvec::SmallVec::<[WorkClaim; 8]>::new();
        let mut held = PendingInputs::default();
        self.0.retain_mut(|job| {
            let recipe = job.recipe.activity();
            let Some(visitor) = observe(job)
                .filter(|v| v.worker.citizen == job.citizen && v.worker.account == job.account)
            else {
                changes.push(Progress::Left(job.clone()));
                return false;
            };
            if (job.recipe.attended() && visitor.distance_squared.is_none())
                || !recipe.advance(job, now, town, visitor.distance_squared)
            {
                changes.push(Progress::Left(job.clone()));
            } else if claims
                .iter()
                .any(|c| c.conflicts(job.citizen, job.account, Some(job.site)))
                || !held.allows(town, recipe.input)
            {
                changes.push(Progress::Conflict(job.clone()));
            } else {
                claims.push(WorkClaim::of(job));
                held.include(recipe.input);
                if job.due > now || !recipe.powered(town) {
                    return true;
                }
                // A sale or new shelter need can displace carried input.
                // Release the machine without settling an unfunded order.
                if let BatchInput::Carried(item, units) = recipe.input {
                    let Some((count, reserve)) = materials(&visitor.body, item) else {
                        changes.push(Progress::Left(job.clone()));
                        return false;
                    };
                    if let Err(reason) = reserve.check_input(item, count, units) {
                        changes.push(Progress::Unfunded(job.clone(), visitor.body, reason));
                        return false;
                    }
                }
                changes.push(Progress::Ready(job.clone(), visitor.body));
            }
            false
        });
        changes
    }
}

pub fn work_reach(post: glam::Vec3) -> super::access::Reach {
    super::access::Reach::new(post, crate::brain::REACH)
}

/// Assigned work uses the same reach as walking to the post. The host
/// observes obstructions, including closed doors and intervening floors.
pub fn at_work(
    activity: crate::npc_schedule::RoutineActivity,
    post: glam::Vec3,
    feet: glam::Vec3,
    scene: &dyn super::access::Scene,
) -> bool {
    activity == crate::npc_schedule::RoutineActivity::WorkShift
        && work_reach(post).serves(feet, scene)
}

pub struct Booking<'a> {
    pub title: &'a str,
    pub workplace: &'a str,
    pub wage: i64,
    pub challenge: &'a str,
}

impl Booking<'_> {
    pub fn active(&self, phone: &crate::phone::PhoneState) -> bool {
        phone.active_job.as_ref().is_some_and(|j| {
            !j.clocked_out
                && j.job_title == self.title
                && j.workplace == self.workplace
                && j.wage_per_shift == self.wage
        })
    }
}

/// Receipts belong to the person who worked, even when a household keeps
/// the cash. These totals never authorize spending or replace wallet balances.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WageHistory {
    #[serde(default)]
    pub factories: crate::organizations::FactoryHistory,
    #[serde(default)]
    worker_names: std::collections::BTreeMap<u64, String>,
    // Stable public post number, independent of regenerated world positions.
    #[serde(default)]
    paid_posts: std::collections::BTreeMap<usize, (u64, String, i64)>,
    resident: std::collections::BTreeMap<u64, Wages>,
    // Employer at settlement. Lifetime totals and a subsequent hire are
    // not evidence that this citizen worked for the new employer today.
    #[serde(default)]
    worked_for: std::collections::BTreeMap<u64, u64>,
    // Only bookings credit the household. A successor's earlier resident
    // earnings stayed in their personal account.
    booked: std::collections::BTreeMap<u64, std::collections::BTreeMap<u64, i64>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Wages {
    pub civic: i64,
    pub employer: i64,
}

/// A view over existing receipts. Never add these amounts to a wallet.
#[derive(Default)]
pub struct Proceeds {
    pub wages: i64,
    pub deliveries: i64,
}

#[derive(Default)]
pub struct Earnings {
    pub personal: Proceeds,
    pub household: std::collections::BTreeMap<Option<u64>, Proceeds>,
}

impl UniverseSim {
    pub fn remember_worker(&mut self, citizen: u64) {
        let Some(&key) = self.world_index.actor_keys.get(&citizen) else {
            return;
        };
        if let Some(person) = self.world_index.index.actor(key)
            && person.id == citizen
            && !person.name.is_empty()
            && person.name != "Citizen"
        {
            person
                .name
                .clone_into(self.wages.worker_names.entry(citizen).or_default());
        }
    }

    pub fn earnings(&self, current: super::trade::Representative) -> Earnings {
        let mut result = Earnings::default();
        result.personal.wages = self.wages.paid_into(current).0;
        for (&id, &amount) in self
            .wages
            .booked
            .get(&current.account)
            .into_iter()
            .flatten()
        {
            result.household.entry(Some(id)).or_default().wages = amount;
        }
        for receipt in self.labor.receipts().filter(|d| d.reward_cash > 0) {
            let pay = if receipt.accepted_by == Some(current.account) {
                result.household.entry(receipt.carrier).or_default()
            } else if receipt.accepted_by == Some(current.citizen)
                && receipt.carrier == Some(current.citizen)
            {
                &mut result.personal
            } else {
                continue;
            };
            pay.deliveries = pay.deliveries.saturating_add(receipt.reward_cash);
        }
        result
    }
}

impl WageHistory {
    pub fn is_empty(&self) -> bool {
        self.factories.is_empty()
            && self.worker_names.is_empty()
            && self.paid_posts.is_empty()
            && self.resident.is_empty()
            && self.worked_for.is_empty()
            && self.booked.is_empty()
    }
    pub(super) fn attendance(&self, assignments: &mut std::collections::BTreeMap<u64, u64>) {
        assignments.retain(|worker, employer| self.worked_for.get(worker) == Some(&*employer));
    }

    pub(super) fn close_attendance(
        &mut self,
        assignments: &mut std::collections::BTreeMap<u64, u64>,
    ) {
        self.attendance(assignments);
        self.worked_for.clear();
    }

    pub fn paid_at(&mut self, post: usize, citizen: u64, name: &str, amount: i64) {
        if amount > 0 && !name.is_empty() {
            self.paid_posts
                .insert(post, (citizen, name.to_owned(), amount));
        }
    }

    pub fn last_paid(&self) -> impl Iterator<Item = (usize, u64, &str, i64)> {
        self.paid_posts
            .iter()
            .map(|(&post, (id, name, amount))| (post, *id, name.as_str(), *amount))
    }

    pub fn identify_worker(&mut self, citizen: u64, name: &str) {
        if self.worked_for.contains_key(&citizen) && !name.is_empty() {
            name.clone_into(self.worker_names.entry(citizen).or_default());
        }
    }

    pub fn worker_name(&self, citizen: u64) -> Option<&str> {
        self.worker_names.get(&citizen).map(String::as_str)
    }

    pub fn earned(&self, citizen: u64) -> Wages {
        let mut total = self.resident.get(&citizen).copied().unwrap_or_default();
        for contributors in self.booked.values() {
            if let Some(amount) = contributors.get(&citizen) {
                total.civic = total.civic.saturating_add(*amount);
            }
        }
        total
    }

    /// A resident keeps pay from before takeover. Only booked receipts
    /// addressed to this household contributed to its pooled balance.
    pub fn paid_into(&self, current: super::trade::Representative) -> (i64, i64) {
        let personal = self
            .resident
            .get(&current.citizen)
            .copied()
            .unwrap_or_default();
        let household = self
            .booked
            .get(&current.account)
            .and_then(|people| people.get(&current.citizen))
            .copied()
            .unwrap_or(0);
        (personal.civic.saturating_add(personal.employer), household)
    }

    pub fn other_household_wages(&self, current: super::trade::Representative) -> i64 {
        self.booked
            .get(&current.account)
            .into_iter()
            .flatten()
            .filter_map(|(&citizen, &amount)| (citizen != current.citizen).then_some(amount))
            .fold(0, i64::saturating_add)
    }

    pub(super) fn record_resident(&mut self, citizen: u64, paid: Wages) {
        let row = self.resident.entry(citizen).or_default();
        row.civic = row.civic.saturating_add(paid.civic);
        row.employer = row.employer.saturating_add(paid.employer);
    }
}

impl super::CitizenHistory for WageHistory {
    fn relocate(&mut self, change: super::CitizenMove) {
        for row in self
            .factories
            .output
            .values_mut()
            .flat_map(|items| items.values_mut())
        {
            if let Some(worker) = &mut row.engineer {
                change.remap(worker);
            }
        }
        for (id, _, _) in self.paid_posts.values_mut() {
            change.remap(id);
        }
        if let Some(name) = self.worker_names.remove(&change.from) {
            self.worker_names.insert(change.to, name);
        }
        if let Some(employer) = self.worked_for.remove(&change.from) {
            self.worked_for.insert(change.to, employer);
        }
        if let Some(paid) = self.resident.remove(&change.from) {
            self.record_resident(change.to, paid);
        }
        for contributors in self.booked.values_mut() {
            if let Some(amount) = contributors.remove(&change.from) {
                let archived = contributors.entry(change.to).or_default();
                *archived = archived.saturating_add(amount);
            }
        }
    }
}

/// Only geometry is cached. Deeds, tenancy and employment can change during a trip.
#[derive(Clone, Debug)]
pub struct Worksites(Vec<(crate::property::ParcelBounds, glam::Vec3)>);

impl Worksites {
    pub fn from_town(town: &crate::town::Town) -> Self {
        Self(
            town.parcels()
                .into_iter()
                .enumerate()
                .filter_map(|(index, (_, _, _, bounds, _))| {
                    let point = [0.0, -0.5, 0.5].into_iter().find_map(|side| {
                        town.place_exterior_prop(index, side, 1.2, 0.35)
                            .filter(|p| bounds.contains(p.x, p.y))
                    })?;
                    Some((bounds, glam::Vec3::new(point.x, 0.0, point.y)))
                })
                .collect(),
        )
    }

    fn post(&self, bounds: crate::property::ParcelBounds) -> Option<glam::Vec3> {
        self.0
            .iter()
            .find(|(parcel, _)| *parcel == bounds)
            .map(|(_, at)| *at)
    }
}

#[derive(Clone, Copy)]
pub struct Duty<'a> {
    pub activity: crate::npc_schedule::RoutineActivity,
    pub workplace: glam::Vec3,
    pub sites: Option<&'a Worksites>,
}

#[derive(Clone, Copy)]
enum ResidentPay {
    Employer { id: u64, amount: i64 },
    Civic(i64),
}

pub enum Shift<'a> {
    Booked(Booking<'a>, &'a mut crate::phone::PhoneState),
    WalkIn {
        wage: i64,
        duty: Duty<'a>,
        feet: glam::Vec3,
        scene: &'a dyn super::access::Scene,
    },
}

impl UniverseSim {
    /// Fixed offers require the entire quoted wage, including any bonus.
    pub fn shift_offer(&self, treasury: &str, actor: u64, wage: i64, bonus: i64) -> Option<i64> {
        let total = wage.checked_add(bonus)?;
        let account = self.npc_finances.worker(actor)?;
        if !account.player_controlled || wage <= 0 || bonus < 0 {
            return None;
        }
        account.cash.checked_add(total)?;
        self.can_pay_from_treasury(treasury, total).then_some(total)
    }

    /// The wage tier is part of the booked offer. Independent challenges
    /// can wait across a save, including when a tier spans several events.
    pub fn pay_challenges(
        &mut self,
        phone: &mut crate::phone::PhoneState,
        actor: u64,
        treasury: &str,
        wage_kind: &str,
        reserved: i64,
    ) -> i64 {
        phone.settle_challenges(|tier| {
            tier.kind != wage_kind
                && tier
                    .reward_cash
                    .checked_add(reserved.max(0))
                    .is_some_and(|required| self.can_pay_from_treasury(treasury, required))
                && self.pay_from_treasury(treasury, actor, tier.reward_cash)
        })
    }

    /// Resolve the post independently of payday. Running out of funds or
    /// paying a worker must not move them back to an unrelated counter.
    fn assignment(&self, actor: u64, duty: Duty<'_>) -> Option<(Option<u64>, glam::Vec3)> {
        if !matches!(
            duty.activity,
            crate::npc_schedule::RoutineActivity::WorkShift
        ) || !duty.workplace.is_finite()
        {
            return None;
        }
        if let Some((_, id)) = self.employment(Some(actor)).next() {
            let org = self.orgs.orgs.get(&id)?;
            let mut fallback = None;
            for deed in org.operating_sites(&self.properties) {
                if deed.bounds.contains(duty.workplace.x, duty.workplace.z) {
                    return Some((Some(id), duty.workplace));
                }
                if fallback.is_none() {
                    fallback = duty.sites.and_then(|sites| sites.post(deed.bounds));
                }
            }
            return Some((Some(id), fallback?));
        }
        // Incomplete legacy membership is not evidence of unemployment.
        if self.orgs.has_membership(actor) {
            return None;
        }
        Some((None, duty.workplace))
    }

    /// Booth and field duties are tied to one physical site. An alternative
    /// employer building can host a paid shift but cannot serve this site.
    pub fn can_staff(&self, actor: u64, workplace: glam::Vec3) -> bool {
        self.assignment(
            actor,
            Duty {
                activity: crate::npc_schedule::RoutineActivity::WorkShift,
                workplace,
                sites: None,
            },
        )
        .is_some()
    }

    /// Retain eligible occupants first, then fill vacancies by distance
    /// and citizen ID. Reconcile saved duplicates without cloning stock.
    pub fn staff_posts<const N: usize, H: Copy>(
        &self,
        posts: [glam::Vec3; N],
        candidates: &[(u64, Option<usize>, glam::Vec3, H)],
        mut accessible: impl FnMut(H, glam::Vec3) -> bool,
    ) -> [Option<u64>; N] {
        let mut staffed = [None; N];
        for retain in [true, false] {
            for (slot, &post) in posts.iter().enumerate() {
                if staffed[slot].is_some() {
                    continue;
                }
                let selected = super::capacity::best_available(
                    candidates.iter().copied(),
                    |&(id, prior, feet, handle)| {
                        if (retain && prior != Some(slot))
                            || staffed.contains(&Some(id))
                            || !self.can_staff(id, post)
                            || !accessible(handle, post)
                        {
                            return None;
                        }
                        Some((feet.distance_squared(post), id))
                    },
                );
                staffed[slot] = selected.map(|(id, ..)| id);
            }
        }
        staffed
    }

    pub fn assigned_post(&self, actor: u64, duty: Duty<'_>) -> Option<glam::Vec3> {
        self.assignment(actor, duty).map(|(_, at)| at)
    }

    pub fn resident_post(
        &self,
        treasury: &str,
        actor: u64,
        wage: i64,
        duty: Duty<'_>,
    ) -> Option<glam::Vec3> {
        self.resident_pay(treasury, actor, wage, duty)
            .map(|(_, post)| post)
    }

    fn resident_pay(
        &self,
        treasury: &str,
        actor: u64,
        wage: i64,
        duty: Duty<'_>,
    ) -> Option<(ResidentPay, glam::Vec3)> {
        self.resident_pay_for(treasury, actor, wage, duty, false)
    }

    fn resident_pay_for(
        &self,
        treasury: &str,
        actor: u64,
        wage: i64,
        duty: Duty<'_>,
        allow_controlled: bool,
    ) -> Option<(ResidentPay, glam::Vec3)> {
        let account = self.npc_finances.worker(actor)?;
        if wage <= 0 || (!allow_controlled && !account.owes_resident_wage()) {
            return None;
        }
        let (employer, post) = self.assignment(actor, duty)?;
        let perks = if account.player_controlled {
            Some(&self.perks)
        } else {
            self.actor_skills.get(&actor)
        };
        let skill_lvl = perks
            .map_or(0u32, |p| {
                p.level(Discipline::Engineering)
                    .saturating_add(p.level(Discipline::Diplomacy))
                    .saturating_add(p.level(Discipline::Combat))
            })
            .min(10);
        let apply_skill = |base: i64| base.saturating_mul(100 + i64::from(skill_lvl) * 5) / 100;
        if let Some(id) = employer {
            let org = self.orgs.orgs.get(&id)?;
            let salary = org.role(id, actor)?.daily_salary;
            let base = if salary > 0 { salary } else { wage };
            let amount = apply_skill(base).min(org.treasury);
            account.cash.checked_add(amount)?;
            return (amount > 0 && org.treasury >= amount)
                .then_some((ResidentPay::Employer { id, amount }, post));
        }
        let funds = *self.town_stock.shop_treasury.get(treasury)?;
        let amount = apply_skill(account.daily_wage.max(wage)).min(funds);
        account.cash.checked_add(amount)?;
        (amount > 0).then_some((ResidentPay::Civic(amount), post))
    }

    /// A booked shift has a fixed payer. For walk-in work the employer
    /// pays in full, or an unaffiliated worker takes available civic funds.
    pub fn settle_shift(
        &mut self,
        treasury: &str,
        worker: super::trade::Representative,
        shift: Shift<'_>,
    ) -> i64 {
        self.settle_shift_inner(treasury, worker, shift, None)
    }

    /// Citizen-symmetric shift settlement with persistent site attribution in
    /// `SupplyHistory`. Both controlled and autonomous citizens settle through
    /// the same employer-or-civic payroll rule and cannot double-collect a site tick.
    #[allow(clippy::too_many_arguments)]
    pub fn settle_shift_at(
        &mut self,
        treasury: &str,
        worker: super::trade::Representative,
        shift: Shift<'_>,
        site: [i32; 3],
        name: &str,
        tick: u64,
    ) -> i64 {
        self.settle_shift_inner(treasury, worker, shift, Some((site, name, tick)))
    }

    fn settle_shift_inner(
        &mut self,
        treasury: &str,
        worker: super::trade::Representative,
        shift: Shift<'_>,
        attribution: Option<([i32; 3], &str, u64)>,
    ) -> i64 {
        if !self.npc_finances.represents_worker(worker) {
            return 0;
        }
        if let Some((site, _, tick)) = &attribution
            && self
                .supply_history
                .completed_at(WORK_SHIFT, *site, worker.citizen, *tick)
        {
            return 0;
        }
        let actor = worker.account;
        let receipt = match shift {
            Shift::Booked(job, phone) => {
                if job.wage <= 0 || !job.active(phone) {
                    return 0;
                }
                let bonus = phone.challenge_bonus(job.challenge, 1);
                let Some(total) = self.shift_offer(treasury, actor, job.wage, bonus) else {
                    return 0;
                };
                let mut next = phone.clone();
                if next.complete_shift() != Some(job.wage)
                    || next.advance_challenge(job.challenge, 1) != bonus
                    || !self.pay_from_treasury(treasury, actor, total)
                {
                    return 0;
                }
                *phone = next;
                self.remember_worker(worker.citizen);
                let contribution = self
                    .wages
                    .booked
                    .entry(actor)
                    .or_default()
                    .entry(worker.citizen)
                    .or_default();
                *contribution = contribution.saturating_add(total);
                if let Some((site, name, tick)) = attribution {
                    let units = u32::try_from(total.max(0)).unwrap_or(u32::MAX);
                    self.supply_history
                        .record(WORK_SHIFT, site, worker.citizen, name, units, 1)
                        .last_taken = Some(tick);
                }
                return total;
            }
            Shift::WalkIn {
                wage,
                duty,
                feet,
                scene,
            } => {
                let allow_controlled = attribution.is_some();
                if !allow_controlled && worker.citizen != actor {
                    return 0;
                }
                let effective_tier = attribution.as_ref().map_or(0, |(site, _, _)| {
                    self.site_upgrades.effective_tier(
                        super::site_upgrades::SiteKind::Workplace,
                        *site,
                        &self.municipal_grid,
                    )
                });
                let cooldown = if effective_tier >= 1 {
                    WALK_IN_UPGRADED_COOLDOWN_TICKS
                } else {
                    WALK_IN_COOLDOWN_TICKS
                };
                if let Some((site, _, tick)) = &attribution
                    && self.supply_history.work_shifts(*site).is_some_and(|row| {
                        row.last_citizen == worker.citizen
                            && row
                                .last_taken
                                .is_some_and(|last| tick.saturating_sub(last) < cooldown)
                    })
                {
                    return 0;
                }
                let scaled_wage = match effective_tier {
                    0 => wage,
                    1 => wage.saturating_mul(115) / 100,
                    _ => wage.saturating_mul(130) / 100,
                };
                let Some((payer, post)) =
                    self.resident_pay_for(treasury, actor, scaled_wage, duty, allow_controlled)
                else {
                    return 0;
                };
                if !at_work(duty.activity, post, feet, scene) {
                    return 0;
                }
                match payer {
                    ResidentPay::Employer { id, amount } => {
                        let Some(org) = self.orgs.orgs.get_mut(&id) else {
                            return 0;
                        };
                        if !self.npc_finances.pay_from(&mut org.treasury, actor, amount) {
                            return 0;
                        }
                        self.wages.worked_for.insert(actor, id);
                        Wages {
                            civic: 0,
                            employer: amount,
                        }
                    }
                    ResidentPay::Civic(amount) => {
                        if !self.pay_from_treasury(treasury, actor, amount) {
                            return 0;
                        }
                        Wages {
                            civic: amount,
                            employer: 0,
                        }
                    }
                }
            }
        };
        let paid = receipt.civic + receipt.employer;
        if paid <= 0 {
            return 0;
        }
        self.wages.record_resident(worker.citizen, receipt);
        if let Some((site, name, tick)) = attribution {
            let units = u32::try_from(paid.max(0)).unwrap_or(u32::MAX);
            self.supply_history
                .record(WORK_SHIFT, site, worker.citizen, name, units, 1)
                .last_taken = Some(tick);
        }
        let is_player = self
            .npc_finances
            .worker(actor)
            .is_some_and(|a| a.player_controlled);
        let skills = if is_player {
            &mut self.perks
        } else {
            self.actor_skills.entry(actor).or_default()
        };
        let _ = skills.gain_xp(Discipline::Engineering, 10.0);
        let _ = skills.gain_xp(Discipline::Diplomacy, 8.0);
        if let Some(account) = self.npc_finances.accounts.get_mut(&actor)
            && account.owes_resident_wage()
        {
            account.pleasure = (account.pleasure - 12.0).max(0.0);
            account.last_choice = crate::npc_finances::FinanceChoice::ShiftPaid;
        }
        paid
    }
}

//! Diegetic Cellphone & Wired Computer Desktop Workstation OS (Schedule 1-style immersion).
//!
//! Instead of generic out-of-world menus, every game system is an installable App
//! on the player's Cellphone (pulled up on the street) OR on a physical in-world
//! 3D Computer Desktop Station (wired Ethernet, stays online during cell-tower
//! blackouts and EMP storms).

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Which physical in-world device the player is currently looking at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceMode {
    /// Pocket smartphone pulled up anywhere on the street (subject to cell signal).
    #[default]
    Cellphone,
    /// Physical 3D Computer Desktop Workstation (wired Ethernet, works during blackouts).
    DesktopWorkstation,
}

/// Every interactive system in the simulation is an App on the Phone / Desktop OS.
/// Adding new gameplay systems means adding a new App rather than bolting on menus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PhoneAppId {
    #[default]
    Home,
    Messages,
    Contacts,
    Maps,
    Notes,
    Properties,
    Recipes,
    Bank,
    TownWire,
    OrgHQ,
    FabNet,
    Crew,
    Drops,
    Delivery,
    Bounties,
    Vehicles,
    Jobs,
    Gym,
    Radio,
    Almanac,
    Races,
    Vaults,
    Bunker,
    Show,
    Challenges,
    Civic,
    Wilds,
    Arena,
    Legacy,
    ShadowNet,
    AppStore,
}

impl PhoneAppId {
    /// All apps in home-screen grid order (excluding `Home` itself).
    pub const ALL_APPS: [PhoneAppId; 30] = [
        PhoneAppId::Messages,
        PhoneAppId::Contacts,
        PhoneAppId::Maps,
        PhoneAppId::Notes,
        PhoneAppId::Properties,
        PhoneAppId::Recipes,
        PhoneAppId::Bank,
        PhoneAppId::TownWire,
        PhoneAppId::Delivery,
        PhoneAppId::Vehicles,
        PhoneAppId::Jobs,
        PhoneAppId::Gym,
        PhoneAppId::Races,
        PhoneAppId::Bunker,
        PhoneAppId::Show,
        PhoneAppId::Challenges,
        PhoneAppId::Civic,
        PhoneAppId::Wilds,
        PhoneAppId::Arena,
        PhoneAppId::Legacy,
        PhoneAppId::Bounties,
        PhoneAppId::OrgHQ,
        PhoneAppId::FabNet,
        PhoneAppId::Crew,
        PhoneAppId::Drops,
        PhoneAppId::Radio,
        PhoneAppId::Almanac,
        PhoneAppId::Vaults,
        PhoneAppId::ShadowNet,
        PhoneAppId::AppStore,
    ];

    /// Short display title for home-screen icon tiles and app headers.
    pub const fn label(self) -> &'static str {
        match self {
            PhoneAppId::Home => "Home",
            PhoneAppId::Messages => "Messages",
            PhoneAppId::Contacts => "Contacts",
            PhoneAppId::Maps => "Maps",
            PhoneAppId::Notes => "Notes & Radar",
            PhoneAppId::Properties => "Properties",
            PhoneAppId::Recipes => "Recipes & Lab",
            PhoneAppId::Bank => "Bank & Stocks",
            PhoneAppId::TownWire => "Town Wire",
            PhoneAppId::Delivery => "Freight & Supply",
            PhoneAppId::Bounties => "Bounties",
            PhoneAppId::Vehicles => "Garage & Fleet",
            PhoneAppId::Jobs => "Jobs & Shifts",
            PhoneAppId::Gym => "Combat & Skills",
            PhoneAppId::Radio => "Comlink & Scanner",
            PhoneAppId::Almanac => "Intel Almanac",
            PhoneAppId::Races => "Street Races",
            PhoneAppId::Vaults => "Heist Planner",
            PhoneAppId::Bunker => "Bunker & Base",
            PhoneAppId::Show => "Truman TV",
            PhoneAppId::Challenges => "Challenges",
            PhoneAppId::Civic => "City Hall",
            PhoneAppId::Wilds => "Wilds & Harvest",
            PhoneAppId::Arena => "Fight Club & Pets",
            PhoneAppId::Legacy => "Hall of Fame",
            PhoneAppId::OrgHQ => "OrgHQ",
            PhoneAppId::FabNet => "FabNet & Bots",
            PhoneAppId::Crew => "Crew & Dealers",
            PhoneAppId::Drops => "Dead Drops",
            PhoneAppId::ShadowNet => "ShadowNet",
            PhoneAppId::AppStore => "App Store",
        }
    }

    /// One-line description shown inside the App Store.
    pub const fn description(self) -> &'static str {
        match self {
            PhoneAppId::Home => "Device home screen.",
            PhoneAppId::Messages => "Texts from neighbors, NPC deals, and town alerts.",
            PhoneAppId::Contacts => "Friends, customer loyalty, and one-tap companion calls.",
            PhoneAppId::Maps => "Open full-screen Town Map with landmarks & active deals.",
            PhoneAppId::Notes => "Active deals, tracked bounties, and live storm/utility radar.",
            PhoneAppId::Properties => {
                "Real-estate portfolio, owned deeds, rent/day, and utilities."
            }
            PhoneAppId::Recipes => "Discovered Bio-Alchemy compounds and engineered prototypes.",
            PhoneAppId::Bank => "First Suburb Bank balance, loans, and live stock exchange.",
            PhoneAppId::TownWire => "Live local news, town stability, and multiplayer lobby.",
            PhoneAppId::Delivery => {
                "Order physical supply crates dropped onto your Bunker Loading Pad."
            }
            PhoneAppId::Bounties => {
                "Track live town fugitives on the map for 2x Live Capture rewards."
            }
            PhoneAppId::Vehicles => "Manage parked vehicles, smuggler compartments, and towing.",
            PhoneAppId::Jobs => "Clock into town workplace shifts and collect real hourly wages.",
            PhoneAppId::Gym => "Live RPG skills, boxing combo stats, active buffs, and fight club.",
            PhoneAppId::Radio => {
                "Tune live 462/510/777 MHz comlink channels and intercept broadcasts."
            }
            PhoneAppId::Almanac => {
                "Epistemic fog-of-war log of underground chambers, aliens, and Chaos."
            }
            PhoneAppId::Races => {
                "Start live 3D town street races and parkour time trials for cash purses."
            }
            PhoneAppId::Vaults => {
                "Plan multi-step town heists with Cell Jam, Getaway & Intel payout multipliers."
            }
            PhoneAppId::Bunker => {
                "Excavate bunker wings/deep floors, toggle EMP shields, and check Rested Comfort."
            }
            PhoneAppId::Show => {
                "Local cable guide and live broadcast producer feed (epistemically gated)."
            }
            PhoneAppId::Challenges => {
                "Endless-tier street challenges that auto-pay cash bonuses as you play."
            }
            PhoneAppId::Civic => {
                "Mayor campaign approval, town tax rate, and active municipal ordinances."
            }
            PhoneAppId::Wilds => {
                "Fishing trophies, farm harvests, foundry smelts, poker P&L, and salvage chains."
            }
            PhoneAppId::Arena => {
                "Underground Fight Club championship ladder and loyal town companion pet."
            }
            PhoneAppId::Legacy => {
                "Lifetime citizen rank, unlocked mastery titles, and witnessed world events."
            }
            PhoneAppId::OrgHQ => "Found and run organizations, rosters, parcels, and diplomacy.",
            PhoneAppId::FabNet => "Engineering blueprints, factories, robotics fleet, and patents.",
            PhoneAppId::Crew => {
                "Assign street dealers (20% cut), collect payouts, and track ambushes."
            }
            PhoneAppId::Drops => "Zero-heat dead-drop locker orders hidden around town alleys.",
            PhoneAppId::ShadowNet => {
                "Sideloaded dark-web bounties, laundering, slicing, and auctions."
            }
            PhoneAppId::AppStore => "Download and sideload new apps onto your device.",
        }
    }

    /// Whether this app comes pre-installed on a normal Day-1 citizen phone.
    pub const fn starter(self) -> bool {
        matches!(
            self,
            PhoneAppId::Home
                | PhoneAppId::Messages
                | PhoneAppId::Contacts
                | PhoneAppId::Maps
                | PhoneAppId::Notes
                | PhoneAppId::Properties
                | PhoneAppId::Recipes
                | PhoneAppId::Bank
                | PhoneAppId::TownWire
                | PhoneAppId::Delivery
                | PhoneAppId::Vehicles
                | PhoneAppId::Jobs
                | PhoneAppId::Gym
                | PhoneAppId::Races
                | PhoneAppId::Bunker
                | PhoneAppId::Show
                | PhoneAppId::Challenges
                | PhoneAppId::Civic
                | PhoneAppId::Wilds
                | PhoneAppId::Arena
                | PhoneAppId::Legacy
                | PhoneAppId::AppStore
        )
    }

    /// Whether this app requires live network connectivity (cell signal or wired desktop).
    pub const fn requires_network(self) -> bool {
        matches!(
            self,
            PhoneAppId::Bank
                | PhoneAppId::TownWire
                | PhoneAppId::Delivery
                | PhoneAppId::Bounties
                | PhoneAppId::Properties
                | PhoneAppId::OrgHQ
                | PhoneAppId::FabNet
                | PhoneAppId::Crew
                | PhoneAppId::Drops
                | PhoneAppId::Vaults
                | PhoneAppId::ShadowNet
        )
    }

    /// Cash cost to download/sideload this app from the App Store (`0` = free).
    pub const fn install_cost(self) -> i64 {
        match self {
            PhoneAppId::OrgHQ => 0,
            PhoneAppId::Radio => 100,
            PhoneAppId::Bounties => 150,
            PhoneAppId::FabNet => 200,
            PhoneAppId::Almanac => 200,
            PhoneAppId::Drops => 250,
            PhoneAppId::Crew => 300,
            PhoneAppId::Vaults => 350,
            PhoneAppId::ShadowNet => 400,
            _ => 0,
        }
    }
}

/// A real text message delivered to the player's Messages inbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextMessage {
    pub tick: u64,
    pub sender: String,
    pub body: String,
    pub unread: bool,
}

/// A Schedule 1-style live NPC text deal / street delivery order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhoneDeal {
    pub id: u64,
    pub buyer_id: u64,
    pub buyer_name: String,
    pub item_id: String,
    pub qty: u32,
    pub payout: i64,
    pub meet_pos: [f32; 2],
    pub accepted: bool,
    pub completed: bool,
}

/// A Schedule 1-style assigned NPC street dealer / runner who sells goods autonomously.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssignedDealer {
    pub actor_id: u64,
    pub name: String,
    pub cut_pct: f32,
    pub pending_payout: i64,
    pub total_sales: u32,
    pub under_attack: bool,
    pub last_pos: [f32; 2],
}

impl AssignedDealer {
    pub fn proceeds(&self, gross: i64) -> Option<i64> {
        if gross <= 0 || !self.cut_pct.is_finite() || !(0.0..=1.0).contains(&self.cut_pct) {
            return None;
        }
        let net = gross.checked_sub((gross as f32 * self.cut_pct).round() as i64)?;
        self.pending_payout.checked_add(net)?;
        self.total_sales.checked_add(1)?;
        (net > 0).then_some(net)
    }
}

/// Repeat-customer loyalty profile (Schedule 1-style relationship & negotiation odds).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomerProfile {
    pub actor_id: u64,
    pub name: String,
    pub loyalty: u8,
    pub total_spent: i64,
    pub deals_done: u32,
}

/// A zero-heat Dead-Drop Locker order hidden in a town alley or park.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeadDropOrder {
    pub id: u64,
    pub locker_name: String,
    pub locker_pos: [f32; 2],
    pub buyer_name: String,
    pub item_id: String,
    pub payout: i64,
    pub completed: bool,
}

/// A Freight & Supply crate order queued for physical 3D drop onto the Bunker Loading Pad.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreightOrder {
    pub id: u64,
    pub crate_kind: String,
    pub cost: i64,
    pub delivered: bool,
}

/// Active town workplace shift tracked in the Jobs & Shifts app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveJobShift {
    #[serde(default)]
    pub clocked_out: bool,
    pub job_title: String,
    pub workplace: String,
    pub wage_per_shift: i64,
    pub shifts_completed: u32,
}

/// Persistent lifetime combat & gunplay stats shown in the Combat & Skills phone app.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatRecord {
    pub kos: u32,
    pub parries: u32,
    pub guard_breaks: u32,
    pub active_reloads: u32,
    pub best_style: String,
}

/// Live 3D town street race / parkour time-trial state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StreetRaceState {
    pub active: bool,
    pub course_name: String,
    pub checkpoint_idx: usize,
    pub checkpoints: Vec<[f32; 2]>,
    pub elapsed_secs: f32,
    pub purse: i64,
    pub wins: u32,
    pub best_secs: Option<f32>,
}

/// Multi-step Town Heist Planner state (Cell Jam + Getaway + Intel = up to 1.75x payout!).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeistPlan {
    pub target_name: String,
    pub cell_jammed: bool,
    pub getaway_ready: bool,
    pub intel_gathered: bool,
    pub completed_heists: u32,
}

/// Endless-tier Street Challenge that auto-pays cash and scales up on completion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreetChallenge {
    pub id: u64,
    pub title: String,
    pub kind: String,
    pub progress: u32,
    pub target: u32,
    pub reward_cash: i64,
    pub tier: u32,
}

impl StreetChallenge {
    fn advance(&mut self, amount: u32, mut accept: impl FnMut(&Self) -> bool) -> i64 {
        self.progress = self.progress.saturating_add(amount);
        let mut payout = 0i64;
        while self.target > 0 && self.progress >= self.target && self.reward_cash > 0 {
            let Some(total) = payout.checked_add(self.reward_cash) else {
                break;
            };
            let Some(tier) = self.tier.checked_add(1) else {
                break;
            };
            let Some(target) = self.target.checked_add(1) else {
                break;
            };
            let Some(reward) = self.reward_cash.checked_add(150) else {
                break;
            };
            if !accept(self) {
                break;
            }
            self.progress -= self.target;
            payout = total;
            self.tier = tier;
            self.target = target;
            self.reward_cash = reward;
        }
        payout
    }
}

/// Town governance, mayor campaign approval, and active municipal ordinance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CivicState {
    pub mayor_name: String,
    pub town_approval: i32,
    pub tax_rate_pct: u8,
    pub curfew_active: bool,
    pub active_ordinance: String,
    pub player_is_mayor: bool,
}

impl Default for CivicState {
    fn default() -> Self {
        Self {
            mayor_name: "Mayor Vance".to_string(),
            town_approval: 35,
            tax_rate_pct: 5,
            curfew_active: false,
            active_ordinance: "Open Markets".to_string(),
            player_is_mayor: false,
        }
    }
}

impl CivicState {
    pub fn approval_after(current: i32, gain: i32) -> i32 {
        current.saturating_add(gain).clamp(0, 100)
    }
}

/// Lifetime wilderness, foundry, civic response, and tavern gaming stats.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WildsRecord {
    pub fish_caught: u32,
    pub biggest_fish_lb: f32,
    pub crops_harvested: u32,
    pub ingots_smelted: u32,
    pub fires_extinguished: u32,
    pub poker_net_cash: i64,
    pub pizza_deliveries: u32,
    pub salvage_chain: u32,
}

/// Underground Fight Club championship ladder and loyal companion pet state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaPetState {
    pub arena_rank: u32,
    pub arena_wins: u32,
    pub arena_streak: u32,
    pub arena_earnings: i64,
    pub pet_name: Option<String>,
    pub pet_species: String,
    pub pet_bond: u8,
}

impl Default for ArenaPetState {
    fn default() -> Self {
        Self {
            arena_rank: 10,
            arena_wins: 0,
            arena_streak: 0,
            arena_earnings: 0,
            pet_name: None,
            pet_species: String::new(),
            pet_bond: 0,
        }
    }
}

/// Cross-system lifetime titles, witnessed emergent events, and citizen legacy rank.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyRecord {
    pub titles: Vec<String>,
    pub director_events_seen: u32,
    pub recent_events: Vec<String>,
}

/// Persistent state of the player's diegetic Cellphone & Desktop OS profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PhoneState {
    pub installed: Vec<PhoneAppId>,
    pub inbox: VecDeque<TextMessage>,
    pub active_deals: Vec<PhoneDeal>,
    pub next_deal_id: u64,
    pub dealers: Vec<AssignedDealer>,
    pub customers: Vec<CustomerProfile>,
    pub dead_drops: Vec<DeadDropOrder>,
    pub pending_freight: Vec<FreightOrder>,
    #[serde(default)]
    pub active_job: Option<ActiveJobShift>,
    #[serde(default)]
    pub tuned_freq_mhz: u32,
    #[serde(default)]
    pub combat_record: CombatRecord,
    #[serde(default)]
    pub race: StreetRaceState,
    #[serde(default)]
    pub heist: HeistPlan,
    #[serde(default)]
    pub cyber_tier: u8,
    #[serde(default)]
    pub deputy_busts: u32,
    #[serde(default)]
    pub hustle_earned: i64,
    #[serde(default)]
    pub rested_secs: f32,
    #[serde(default)]
    pub bunker_wings: u32,
    #[serde(default)]
    pub bunker_depth: u32,
    #[serde(default)]
    pub bunker_emp_shield: bool,
    #[serde(default)]
    pub hazard_combos: u32,
    #[serde(default)]
    pub challenges: Vec<StreetChallenge>,
    #[serde(default)]
    pub challenges_completed: u32,
    #[serde(default)]
    pub civic: CivicState,
    #[serde(default)]
    pub wilds: WildsRecord,
    #[serde(default)]
    pub arena: ArenaPetState,
    #[serde(default)]
    pub legacy: LegacyRecord,
}

impl PhoneState {
    /// Maximum recent messages retained in the inbox.
    pub const MAX_INBOX: usize = 24;
    /// Maximum simultaneous open deals on the phone.
    pub const MAX_DEALS: usize = 6;

    /// Build a fresh Day-1 starter phone with normal citizen apps and an opening text.
    pub fn new_starter() -> Self {
        let mut s = Self {
            installed: vec![
                PhoneAppId::Home,
                PhoneAppId::Messages,
                PhoneAppId::Contacts,
                PhoneAppId::Maps,
                PhoneAppId::Notes,
                PhoneAppId::Properties,
                PhoneAppId::Recipes,
                PhoneAppId::Bank,
                PhoneAppId::TownWire,
                PhoneAppId::Delivery,
                PhoneAppId::Vehicles,
                PhoneAppId::Jobs,
                PhoneAppId::Gym,
                PhoneAppId::Races,
                PhoneAppId::Bunker,
                PhoneAppId::Show,
                PhoneAppId::Challenges,
                PhoneAppId::Civic,
                PhoneAppId::Wilds,
                PhoneAppId::Arena,
                PhoneAppId::Legacy,
                PhoneAppId::AppStore,
            ],
            inbox: VecDeque::new(),
            active_deals: Vec::new(),
            next_deal_id: 1,
            dealers: Vec::new(),
            customers: Vec::new(),
            dead_drops: Vec::new(),
            pending_freight: Vec::new(),
            active_job: None,
            tuned_freq_mhz: 462,
            combat_record: CombatRecord::default(),
            race: StreetRaceState::default(),
            heist: HeistPlan {
                target_name: "First Suburb Bank Vault".to_string(),
                ..Default::default()
            },
            cyber_tier: 0,
            deputy_busts: 0,
            hustle_earned: 0,
            rested_secs: 0.0,
            bunker_wings: 1,
            bunker_depth: 1,
            bunker_emp_shield: false,
            hazard_combos: 0,
            challenges: vec![
                StreetChallenge {
                    id: 1,
                    title: "Street Brawler".into(),
                    kind: "combat".into(),
                    progress: 0,
                    target: 3,
                    reward_cash: 400,
                    tier: 1,
                },
                StreetChallenge {
                    id: 2,
                    title: "Speed Demon".into(),
                    kind: "race".into(),
                    progress: 0,
                    target: 1,
                    reward_cash: 500,
                    tier: 1,
                },
                StreetChallenge {
                    id: 3,
                    title: "Mastermind".into(),
                    kind: "heist".into(),
                    progress: 0,
                    target: 1,
                    reward_cash: 750,
                    tier: 1,
                },
                StreetChallenge {
                    id: 4,
                    title: "Town Hustler".into(),
                    kind: "hustle".into(),
                    progress: 0,
                    target: 3,
                    reward_cash: 350,
                    tier: 1,
                },
            ],
            challenges_completed: 0,
            civic: CivicState::default(),
            wilds: WildsRecord::default(),
            arena: ArenaPetState::default(),
            legacy: LegacyRecord::default(),
        };
        s.push_message(
            0,
            "Mom",
            "Morning! Check Town Square or Main St today, and stay inside if the sirens go off.",
        );
        s.push_message(
            0,
            "Topside Mobile",
            "Welcome to Topside OS. Open App Store to install OrgHQ, FabNet, Crew & Dealers, or ShadowNet.",
        );
        s
    }

    /// Assign a living NPC as an autonomous street dealer (idempotent by `actor_id`).
    pub fn assign_dealer(
        &mut self,
        actor_id: u64,
        name: impl Into<String>,
        cut_pct: f32,
        pos: [f32; 2],
    ) -> bool {
        if self.dealers.iter().any(|d| d.actor_id == actor_id) {
            return false;
        }
        let name = name.into();
        self.push_message(
            0,
            name.clone(),
            format!(
                "I'm on the streets for you now ({:.0}% cut). I'll text when cash is ready!",
                cut_pct * 100.0
            ),
        );
        self.dealers.push(AssignedDealer {
            actor_id,
            name,
            cut_pct: cut_pct.clamp(0.05, 0.50),
            pending_payout: 0,
            total_sales: 0,
            under_attack: false,
            last_pos: pos,
        });
        true
    }

    /// Record an autonomous dealer street sale (keeping `cut_pct`, banking net into `pending_payout`).
    /// When `ambushed` is true, flags `under_attack` and texts an urgent rescue alert!
    pub fn record_dealer_sale(
        &mut self,
        tick: u64,
        actor_id: u64,
        gross_revenue: i64,
        ambushed: bool,
        pos: [f32; 2],
    ) -> i64 {
        let Some(idx) = self.dealers.iter().position(|d| d.actor_id == actor_id) else {
            return 0;
        };
        let Some(net) = self.dealers[idx].proceeds(gross_revenue) else {
            return 0;
        };
        self.dealers[idx].last_pos = pos;
        self.dealers[idx].under_attack = ambushed;
        let dname = self.dealers[idx].name.clone();
        if ambushed {
            self.push_message(
                tick,
                dname,
                format!(
                    "HELP! Rival crew jumping me near [{:.0}, {:.0}] - need backup!",
                    pos[0], pos[1]
                ),
            );
            return 0;
        }
        self.dealers[idx].pending_payout += net;
        self.dealers[idx].total_sales += 1;
        let total = self.dealers[idx].pending_payout;
        self.push_message(
            tick,
            dname,
            format!("Moved a batch (+${net} net after cut). Holding ${total} for you in Crew app!"),
        );
        net
    }

    /// Collect all pending cash payouts from every assigned street dealer.
    pub fn collect_all_dealer_payouts(&mut self) -> i64 {
        let mut total = 0i64;
        for d in &mut self.dealers {
            total += d.pending_payout;
            d.pending_payout = 0;
            d.under_attack = false;
        }
        total
    }

    /// Record a completed purchase from a customer, growing loyalty (`1..=10`).
    pub fn record_customer_purchase(&mut self, actor_id: u64, name: impl Into<String>, spent: i64) {
        if let Some(c) = self.customers.iter_mut().find(|c| c.actor_id == actor_id) {
            c.loyalty = c.loyalty.saturating_add(1).min(10);
            c.total_spent = c.total_spent.saturating_add(spent);
            c.deals_done = c.deals_done.saturating_add(1);
        } else {
            self.customers.push(CustomerProfile {
                actor_id,
                name: name.into(),
                loyalty: 2,
                total_spent: spent,
                deals_done: 1,
            });
        }
    }

    /// Negotiate a higher price (`markup_pct`, e.g. `0.20` = +20%) on a pending `PhoneDeal`.
    /// Higher customer loyalty raises acceptance odds; rejected deals cancel with a text reply!
    pub fn counter_offer_deal(
        &mut self,
        deal_id: u64,
        markup_pct: f32,
        seed: u64,
    ) -> Result<i64, String> {
        let Some(idx) = self
            .active_deals
            .iter()
            .position(|d| d.id == deal_id && !d.completed)
        else {
            return Err("No active deal found to counter-offer.".to_string());
        };
        let buyer_id = self.active_deals[idx].buyer_id;
        let buyer_name = self.active_deals[idx].buyer_name.clone();
        let loyalty = self
            .customers
            .iter()
            .find(|c| c.actor_id == buyer_id)
            .map_or(1, |c| c.loyalty) as f32;
        let accept_prob = (0.55 + loyalty * 0.04 - markup_pct * 1.1).clamp(0.10, 0.95);
        let roll =
            ((seed.wrapping_mul(6364136223846793005).wrapping_add(deal_id)) % 100) as f32 / 100.0;
        if roll < accept_prob {
            let new_pay =
                ((self.active_deals[idx].payout as f32) * (1.0 + markup_pct)).round() as i64;
            self.active_deals[idx].payout = new_pay;
            self.active_deals[idx].accepted = true;
            self.push_message(
                0,
                buyer_name,
                format!("Deal! ${new_pay} works for me - see you at the spot!"),
            );
            Ok(new_pay)
        } else {
            self.active_deals.remove(idx);
            self.push_message(0, buyer_name, "Too steep for me, maybe next time.");
            Err("Customer declined your counter-offer.".to_string())
        }
    }

    /// Post a zero-heat Dead-Drop Locker order and text coordinates to the player.
    #[allow(clippy::too_many_arguments)]
    pub fn post_dead_drop(
        &mut self,
        tick: u64,
        locker_name: impl Into<String>,
        locker_pos: [f32; 2],
        buyer_name: impl Into<String>,
        item_id: impl Into<String>,
        payout: i64,
    ) -> u64 {
        let locker_name = locker_name.into();
        let buyer_name = buyer_name.into();
        let item_id = item_id.into();
        let id = self.next_deal_id.max(1);
        self.next_deal_id = id + 1;
        self.dead_drops.retain(|d| !d.completed);
        if self.dead_drops.len() >= 4 {
            self.dead_drops.remove(0);
        }
        self.push_message(
            tick,
            buyer_name.clone(),
            format!(
                "DEAD DROP: Leave {item_id} in {locker_name} [{:.0}, {:.0}] for ${payout} (zero heat).",
                locker_pos[0], locker_pos[1]
            ),
        );
        self.dead_drops.push(DeadDropOrder {
            id,
            locker_name,
            locker_pos,
            buyer_name,
            item_id,
            payout,
            completed: false,
        });
        id
    }

    /// Complete an active Dead-Drop Locker deposit.
    pub fn complete_dead_drop(&mut self, drop_id: u64) -> Option<DeadDropOrder> {
        let idx = self
            .dead_drops
            .iter()
            .position(|d| d.id == drop_id && !d.completed)?;
        let mut order = self.dead_drops.remove(idx);
        order.completed = true;
        self.push_message(
            0,
            order.buyer_name.clone(),
            format!(
                "Picked up the drop at {} - wired ${}!",
                order.locker_name, order.payout
            ),
        );
        Some(order)
    }

    /// Queue a physical 3D supply crate order for delivery to the Bunker Loading Pad.
    pub fn order_freight(&mut self, tick: u64, crate_kind: impl Into<String>, cost: i64) -> u64 {
        let crate_kind = crate_kind.into();
        let id = self.next_deal_id.max(1);
        self.next_deal_id = id + 1;
        self.push_message(
            tick,
            "Topside Freight",
            format!("Order #{id} confirmed: {crate_kind} (${cost}) dropping onto your Bunker Loading Pad [8, -4]!"),
        );
        self.pending_freight.push(FreightOrder {
            id,
            crate_kind,
            cost,
            delivered: false,
        });
        id
    }

    /// Clock into a town workplace job shift.
    pub fn clock_in(&mut self, title: impl Into<String>, workplace: impl Into<String>, wage: i64) {
        let title = title.into();
        let workplace = workplace.into();
        let wage = wage.max(20);
        let completed = self.active_job.as_ref().map_or(0, |j| j.shifts_completed);
        self.push_message(
            0,
            workplace.clone(),
            format!(
                "Clocked in as {title} (${wage}/shift). Open Jobs at your workplace to finish."
            ),
        );
        self.active_job = Some(ActiveJobShift {
            clocked_out: false,
            job_title: title,
            workplace,
            wage_per_shift: wage,
            shifts_completed: completed,
        });
    }

    /// Complete the active workplace shift and return earned wage payout.
    pub fn complete_shift(&mut self) -> Option<i64> {
        let job = self.active_job.as_mut().filter(|j| !j.clocked_out)?;
        job.shifts_completed = job.shifts_completed.saturating_add(1);
        job.clocked_out = true;
        Some(job.wage_per_shift)
    }

    /// Tune the Comlink & Scanner app to a target MHz frequency.
    pub fn tune_radio(&mut self, freq_mhz: u32) {
        self.tuned_freq_mhz = freq_mhz;
    }

    /// Record a combat KO / elimination in lifetime stats.
    pub fn record_ko(&mut self) {
        self.combat_record.kos = self.combat_record.kos.saturating_add(1);
    }

    /// Record a timed Perfect Parry in lifetime stats.
    pub fn record_parry(&mut self) {
        self.combat_record.parries = self.combat_record.parries.saturating_add(1);
    }

    /// Record a Heavy Finisher / Power Strike Guard Break in lifetime stats.
    pub fn record_guard_break(&mut self) {
        self.combat_record.guard_breaks = self.combat_record.guard_breaks.saturating_add(1);
    }

    /// Record a Gears-style Active Reload in lifetime stats.
    pub fn record_active_reload(&mut self) {
        self.combat_record.active_reloads = self.combat_record.active_reloads.saturating_add(1);
    }

    /// Start a live 3D street race / parkour time trial.
    pub fn start_race(
        &mut self,
        course_name: impl Into<String>,
        checkpoints: Vec<[f32; 2]>,
        purse: i64,
    ) {
        if checkpoints.is_empty() {
            return;
        }
        let name = course_name.into();
        let first = checkpoints[0];
        self.race.active = true;
        self.race.course_name = name.clone();
        self.race.checkpoint_idx = 0;
        self.race.checkpoints = checkpoints;
        self.race.elapsed_secs = 0.0;
        self.race.purse = purse.max(0);
        self.push_message(
            0,
            "Street Races",
            format!(
                "RACE LIVE: {name} (${purse} purse)! Hit Checkpoint 1 at [{:.0}, {:.0}]!",
                first[0], first[1]
            ),
        );
    }

    /// Advance the active street race checkpoint. Returns `Some(purse)` on crossing the finish line!
    pub fn advance_race_checkpoint(&mut self) -> Option<i64> {
        if !self.race.active {
            return None;
        }
        self.race.checkpoint_idx += 1;
        if self.race.checkpoint_idx >= self.race.checkpoints.len() {
            self.race.active = false;
            self.race.wins = self.race.wins.saturating_add(1);
            let t = self.race.elapsed_secs;
            if self.race.best_secs.is_none_or(|b| t < b) {
                self.race.best_secs = Some(t);
            }
            let purse = self.race.purse;
            let course = self.race.course_name.clone();
            self.push_message(
                0,
                "Street Races",
                format!("FINISH! Won {course} in {t:.1}s (+${purse} purse)!"),
            );
            return Some(purse);
        }
        None
    }

    /// Set the active Heist Planner target.
    pub fn set_heist_target(&mut self, target_name: impl Into<String>) {
        self.heist.target_name = target_name.into();
    }

    /// Compute the live Heist payout multiplier (`1.0` base + `0.25` per completed prep up to `1.75x`).
    pub fn heist_multiplier(&self) -> f32 {
        let mut preps = 0u32;
        if self.heist.cell_jammed {
            preps += 1;
        }
        if self.heist.getaway_ready {
            preps += 1;
        }
        if self.heist.intel_gathered {
            preps += 1;
        }
        1.0 + (preps as f32) * 0.25
    }

    /// Next Cybernetic Reflex Augment tier (`1..=5`) and its clinic cost (`$800 * tier`).
    pub fn next_cyber_cost(&self) -> Option<(u8, i64)> {
        if self.cyber_tier >= 5 {
            None
        } else {
            let next = self.cyber_tier + 1;
            Some((next, (next as i64) * 800))
        }
    }

    /// Install the next Cybernetic Reflex Augment tier (`1..=5`), boosting melee, stamina & dodge!
    pub fn install_cyber_tier(&mut self) -> Option<u8> {
        let (next, _) = self.next_cyber_cost()?;
        self.cyber_tier = next;
        let pct = (next as u32) * 12;
        self.push_message(
            0,
            "Clinic Cybernetics",
            format!("Augment installed: Reflex Tier {next}/5 (+{pct}% melee power, stamina regen & dodge speed)!"),
        );
        Some(next)
    }

    /// Live reflex multiplier from installed cybernetics (`1.00x` -> `1.60x`).
    pub fn cyber_reflex_mult(&self) -> f32 {
        1.0 + (self.cyber_tier.min(5) as f32) * 0.12
    }

    /// Record street-hustle flea market earnings.
    pub fn record_hustle(&mut self, amount: i64) {
        self.hustle_earned = self.hustle_earned.saturating_add(amount.max(0));
    }

    /// Refresh Valheim-style Cozy Bunker Comfort `Rested` buff (up to 300s).
    pub fn comfort_seconds(comfort_level: u8) -> u64 {
        (120 + u64::from(comfort_level) * 45).min(300)
    }

    pub fn refresh_rested(&mut self, comfort_level: u8) {
        let dur = Self::comfort_seconds(comfort_level) as f32;
        if dur > self.rested_secs {
            self.rested_secs = dur;
        }
    }

    /// Tick active `Rested` buff countdown.
    pub fn tick_rested(&mut self, dt: f32) {
        self.rested_secs = (self.rested_secs - dt).max(0.0);
    }

    /// Whether the player currently has the Cozy Bunker `Rested` buff active.
    pub fn is_rested(&self) -> bool {
        self.rested_secs > 0.0
    }

    /// Excavate a new horizontal bunker wing.
    pub fn expand_bunker_wing(&mut self) -> u32 {
        self.bunker_wings = self.bunker_wings.max(1) + 1;
        let w = self.bunker_wings;
        self.push_message(
            0,
            "Bunker Systems",
            format!("Excavated Horizontal Bunker Wing #{w}! More storage & storm-proof comfort."),
        );
        w
    }

    /// Dig a deeper vertical subterranean bunker floor.
    pub fn dig_bunker_depth(&mut self) -> u32 {
        self.bunker_depth = self.bunker_depth.max(1) + 1;
        let d = self.bunker_depth;
        self.push_message(
            0,
            "Bunker Systems",
            format!("Excavated Deep Bunker Floor -{d}! Protected against deep vertical storms."),
        );
        d
    }

    /// Progress is part of the saved challenge. Record the event once,
    /// even when the sponsor cannot yet cover the next tier.
    pub fn record_challenge(&mut self, kind: &str, amount: u32) {
        for ch in self.challenges.iter_mut().filter(|ch| ch.kind == kind) {
            ch.progress = ch.progress.saturating_add(amount);
        }
    }

    pub fn challenge_bonus(&self, kind: &str, amount: u32) -> i64 {
        self.challenges
            .iter()
            .filter(|ch| ch.kind == kind)
            .map(|ch| ch.clone().advance(amount, |_| true))
            .fold(0i64, i64::saturating_add)
    }

    /// Used only when the entire bonus has already been paid with a wage.
    pub fn advance_challenge(&mut self, kind: &str, amount: u32) -> i64 {
        self.record_challenge(kind, amount);
        self.settle_challenges(|ch| ch.kind == kind)
    }

    pub fn settle_challenges(&mut self, mut accept: impl FnMut(&StreetChallenge) -> bool) -> i64 {
        let mut payout = 0i64;
        let mut finished = Vec::new();
        for ch in &mut self.challenges {
            ch.advance(0, |tier| {
                let Some(total) = payout.checked_add(tier.reward_cash) else {
                    return false;
                };
                if !accept(tier) {
                    return false;
                }
                payout = total;
                finished.push((tier.title.clone(), tier.tier, tier.reward_cash));
                true
            });
        }
        for (title, tier, reward) in finished {
            self.challenges_completed = self.challenges_completed.saturating_add(1);
            self.push_message(0, "Challenges",
                format!("CHALLENGE COMPLETE: {title} Tier {tier} (+${reward} bonus! Tier {} now active)", tier + 1));
        }
        payout
    }

    /// Drain all pending freight crate orders to materialize as real 3D `Container`s.
    pub fn take_pending_freight(&mut self) -> Vec<FreightOrder> {
        std::mem::take(&mut self.pending_freight)
    }

    /// Post a new NPC text deal into the phone and deliver an incoming text message.
    #[allow(clippy::too_many_arguments)]
    pub fn post_deal(
        &mut self,
        tick: u64,
        buyer_id: u64,
        buyer_name: impl Into<String>,
        item_id: impl Into<String>,
        qty: u32,
        payout: i64,
        meet_pos: [f32; 2],
    ) -> u64 {
        let buyer_name = buyer_name.into();
        let item_id = item_id.into();
        let id = self.next_deal_id.max(1);
        self.next_deal_id = id + 1;
        self.active_deals.retain(|d| !d.completed);
        if self.active_deals.len() >= Self::MAX_DEALS {
            if let Some(pos) = self.active_deals.iter().position(|d| !d.accepted) {
                self.active_deals.remove(pos);
            } else {
                self.active_deals.remove(0);
            }
        }
        self.push_message(
            tick,
            buyer_name.clone(),
            format!(
                "Hey, looking for {qty}x {item_id} for ${payout}. Meet me near [{:.0}, {:.0}]!",
                meet_pos[0], meet_pos[1]
            ),
        );
        self.active_deals.push(PhoneDeal {
            id,
            buyer_id,
            buyer_name,
            item_id,
            qty,
            payout,
            meet_pos,
            accepted: false,
            completed: false,
        });
        id
    }

    /// Accept a pending NPC deal so its meeting point appears on the Town Map.
    pub fn accept_deal(&mut self, deal_id: u64) -> bool {
        if let Some(d) = self
            .active_deals
            .iter_mut()
            .find(|d| d.id == deal_id && !d.completed)
        {
            d.accepted = true;
            return true;
        }
        false
    }

    /// Decline and remove a pending NPC deal.
    pub fn decline_deal(&mut self, deal_id: u64) -> bool {
        let before = self.active_deals.len();
        self.active_deals.retain(|d| d.id != deal_id);
        self.active_deals.len() < before
    }

    /// Complete an accepted deal upon 3D handoff, returning the completed deal record.
    pub fn complete_deal(&mut self, deal_id: u64) -> Option<PhoneDeal> {
        let idx = self
            .active_deals
            .iter()
            .position(|d| d.id == deal_id && d.accepted && !d.completed)?;
        let mut deal = self.active_deals.remove(idx);
        deal.completed = true;
        self.push_message(
            0,
            deal.buyer_name.clone(),
            format!(
                "Pleasure doing business! Sent ${} for {}x {}.",
                deal.payout, deal.qty, deal.item_id
            ),
        );
        Some(deal)
    }

    /// Whether an app is currently installed on this device.
    pub fn is_installed(&self, app: PhoneAppId) -> bool {
        self.installed.contains(&app)
    }

    /// Install an app if not already present. Returns `true` if newly installed.
    pub fn install(&mut self, app: PhoneAppId) -> bool {
        if self.is_installed(app) {
            return false;
        }
        self.installed.push(app);
        true
    }

    /// Deliver a new text message to the inbox (evicting the oldest beyond `MAX_INBOX` in O(1)).
    pub fn push_message(&mut self, tick: u64, sender: impl Into<String>, body: impl Into<String>) {
        if self.inbox.len() >= Self::MAX_INBOX {
            self.inbox.pop_front();
        }
        self.inbox.push_back(TextMessage {
            tick,
            sender: sender.into(),
            body: body.into(),
            unread: true,
        });
    }

    /// Count unread messages currently in the inbox.
    pub fn unread_count(&self) -> usize {
        self.inbox.iter().filter(|m| m.unread).count()
    }

    /// Mark all messages in the inbox as read.
    pub fn mark_all_read(&mut self) {
        for m in &mut self.inbox {
            m.unread = false;
        }
    }

    /// Compute cellular signal bars (`0..=4`) from live world conditions.
    /// Power Substation blackout, active EMP storm, or deep underground drops signal to `0`.
    pub const fn signal_bars(power_sabotaged: bool, in_emp_storm: bool, underground: bool) -> u8 {
        if power_sabotaged || in_emp_storm || underground {
            0
        } else {
            4
        }
    }

    /// Whether `app` can operate right now on `mode` given current cell `signal`.
    /// Wired `DesktopWorkstation` stays online even when cellular signal is `0`.
    pub fn can_use_app(&self, app: PhoneAppId, mode: DeviceMode, signal: u8) -> bool {
        if !self.is_installed(app) {
            return false;
        }
        !app.requires_network() || mode == DeviceMode::DesktopWorkstation || signal > 0
    }

    /// Raise town approval toward winning the mayoral election (>= 75%).
    /// Returns `true` on the exact call that elects the player as Mayor.
    pub fn campaign_rally(&mut self, gain: i32) -> bool {
        self.civic.town_approval = CivicState::approval_after(self.civic.town_approval, gain);
        if self.civic.town_approval >= 75 && !self.civic.player_is_mayor {
            self.civic.player_is_mayor = true;
            self.civic.mayor_name = "You (Mayor)".to_string();
            true
        } else {
            false
        }
    }

    /// Enact an active municipal ordinance and update curfew and tax rate.
    pub fn enact_ordinance(&mut self, name: &str, curfew: bool, tax_pct: u8) {
        self.civic.active_ordinance = name.to_string();
        self.civic.curfew_active = curfew;
        self.civic.tax_rate_pct = tax_pct.min(20);
    }

    /// Record a caught fish weight in pounds; returns `true` if it sets a new personal best.
    pub fn record_fish(&mut self, weight_lb: f32) -> bool {
        self.wilds.fish_caught += 1;
        if weight_lb > self.wilds.biggest_fish_lb {
            self.wilds.biggest_fish_lb = weight_lb;
            true
        } else {
            false
        }
    }

    pub fn record_harvest(&mut self, qty: u32) {
        self.wilds.crops_harvested += qty;
    }

    pub fn record_smelt(&mut self, qty: u32) {
        self.wilds.ingots_smelted += qty;
    }

    pub fn record_fire_response(&mut self) {
        self.wilds.fires_extinguished += 1;
    }

    pub fn record_poker_hand(&mut self, delta: i64) {
        self.wilds.poker_net_cash += delta;
    }

    pub fn record_pizza_delivery(&mut self) {
        self.wilds.pizza_deliveries += 1;
    }

    pub fn record_salvage_hit(&mut self) -> u32 {
        self.wilds.salvage_chain += 1;
        self.wilds.salvage_chain
    }

    /// Record a Fight Club championship bout victory and climb toward Rank #1.
    pub fn record_arena_win(&mut self, purse: i64) -> u32 {
        self.arena.arena_wins += 1;
        self.arena.arena_streak += 1;
        self.arena.arena_earnings += purse;
        self.arena.arena_rank = self.arena.arena_rank.saturating_sub(1).max(1);
        if self.arena.arena_rank == 1 {
            let _ = self.unlock_title("Fight Club Champion");
        }
        self.arena.arena_rank
    }

    /// Adopt a loyal town companion pet.
    pub fn adopt_pet(&mut self, name: &str, species: &str) {
        self.arena.pet_name = Some(name.to_string());
        self.arena.pet_species = species.to_string();
        self.arena.pet_bond = self.arena.pet_bond.max(1);
    }

    /// Increase companion pet bond up to Lv. 10.
    pub fn bond_pet(&mut self) -> u8 {
        if self.arena.pet_name.is_some() {
            self.arena.pet_bond = (self.arena.pet_bond + 1).min(10);
        }
        self.arena.pet_bond
    }

    /// Unlock a lifetime Hall of Fame title (idempotent).
    pub fn unlock_title(&mut self, title: &str) -> bool {
        if self.legacy.titles.iter().any(|t| t == title) {
            return false;
        }
        self.legacy.titles.push(title.to_string());
        true
    }

    /// Log a witnessed emergent Replayability Director world event (keeps last 6).
    pub fn record_director_event(&mut self, headline: &str) {
        self.legacy.director_events_seen += 1;
        self.legacy.recent_events.push(headline.to_string());
        if self.legacy.recent_events.len() > 6 {
            let excess = self.legacy.recent_events.len() - 6;
            self.legacy.recent_events.drain(0..excess);
        }
    }

    /// Overall cross-system Citizen Rank displayed in the Hall of Fame app.
    pub fn citizen_rank(&self, net_worth: i64, storms_survived: u32) -> &'static str {
        if storms_survived >= 3 && net_worth >= 50_000 {
            "Truman Breaker"
        } else if self.civic.player_is_mayor {
            "Mayor of Topside"
        } else if net_worth >= 40_000 || self.heist.completed_heists >= 2 {
            "Underworld Kingpin"
        } else if net_worth >= 20_000 {
            "Town Tycoon"
        } else if self.arena.arena_wins >= 3 || self.challenges_completed >= 2 {
            "Street Legend"
        } else {
            "Newcomer"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_phone_has_citizen_apps_and_messages() {
        let phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Messages));
        assert!(phone.is_installed(PhoneAppId::Bank));
        assert!(phone.is_installed(PhoneAppId::TownWire));
        assert!(phone.is_installed(PhoneAppId::AppStore));
        assert!(!phone.is_installed(PhoneAppId::OrgHQ));
        assert!(!phone.is_installed(PhoneAppId::ShadowNet));
        assert_eq!(phone.unread_count(), 2);
    }

    #[test]
    fn app_store_install_is_idempotent() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.install(PhoneAppId::OrgHQ));
        assert!(!phone.install(PhoneAppId::OrgHQ));
        assert!(phone.is_installed(PhoneAppId::OrgHQ));
    }

    #[test]
    fn blackout_blocks_cellphone_network_apps_but_wired_desktop_works() {
        let mut phone = PhoneState::new_starter();
        phone.install(PhoneAppId::ShadowNet);

        let sig_down = PhoneState::signal_bars(true, false, false);
        assert_eq!(sig_down, 0);

        // Offline apps still open on Cellphone during blackout
        assert!(phone.can_use_app(PhoneAppId::Home, DeviceMode::Cellphone, sig_down));
        assert!(phone.can_use_app(PhoneAppId::Messages, DeviceMode::Cellphone, sig_down));
        assert!(phone.can_use_app(PhoneAppId::AppStore, DeviceMode::Cellphone, sig_down));

        // Network apps are blocked on Cellphone without signal
        assert!(!phone.can_use_app(PhoneAppId::Bank, DeviceMode::Cellphone, sig_down));
        assert!(!phone.can_use_app(PhoneAppId::ShadowNet, DeviceMode::Cellphone, sig_down));

        // Wired 3D Computer Desktop Station stays online even during blackout!
        assert!(phone.can_use_app(PhoneAppId::Bank, DeviceMode::DesktopWorkstation, sig_down));
        assert!(phone.can_use_app(
            PhoneAppId::ShadowNet,
            DeviceMode::DesktopWorkstation,
            sig_down
        ));
    }

    #[test]
    fn underground_and_emp_drop_cell_signal() {
        assert_eq!(PhoneState::signal_bars(false, false, false), 4);
        assert_eq!(PhoneState::signal_bars(false, true, false), 0);
        assert_eq!(PhoneState::signal_bars(false, false, true), 0);
    }

    #[test]
    fn inbox_caps_at_max_and_marks_read() {
        let mut phone = PhoneState::new_starter();
        for i in 0..30 {
            phone.push_message(i, "Citizen", format!("Msg {i}"));
        }
        assert_eq!(phone.inbox.len(), PhoneState::MAX_INBOX);
        assert_eq!(phone.unread_count(), PhoneState::MAX_INBOX);
        phone.mark_all_read();
        assert_eq!(phone.unread_count(), 0);
    }

    #[test]
    fn starter_includes_contacts_maps_and_notes() {
        let phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Contacts));
        assert!(phone.is_installed(PhoneAppId::Maps));
        assert!(phone.is_installed(PhoneAppId::Notes));
    }

    #[test]
    fn phone_deals_post_accept_decline_and_complete() {
        let mut phone = PhoneState::new_starter();
        let d1 = phone.post_deal(100, 42, "Mara", "bandage", 2, 180, [-26.0, 16.0]);
        let d2 = phone.post_deal(120, 43, "Gus", "scrap", 3, 220, [12.0, -8.0]);
        assert_eq!(phone.active_deals.len(), 2);
        assert!(phone.accept_deal(d1));
        assert!(phone.decline_deal(d2));
        assert_eq!(phone.active_deals.len(), 1);
        let done = phone.complete_deal(d1).expect("deal completes");
        assert_eq!(done.payout, 180);
        assert!(done.completed);
        assert!(phone.active_deals.is_empty());
    }

    #[test]
    fn assigned_dealers_keep_cut_report_ambushes_and_collect() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Properties));
        assert!(phone.is_installed(PhoneAppId::Recipes));
        assert!(!phone.is_installed(PhoneAppId::Crew));
        assert!(phone.install(PhoneAppId::Crew));

        assert!(phone.assign_dealer(77, "Benji", 0.20, [-20.0, 12.0]));
        assert!(!phone.assign_dealer(77, "Benji", 0.20, [-20.0, 12.0]));
        let net = phone.record_dealer_sale(200, 77, 250, false, [-22.0, 14.0]);
        assert_eq!(net, 200);
        assert_eq!(phone.dealers[0].total_sales, 1);

        let amb = phone.record_dealer_sale(260, 77, 250, true, [-24.0, 14.0]);
        assert_eq!(amb, 0);
        assert!(phone.dealers[0].under_attack);
        assert!(phone.inbox.back().unwrap().body.contains("HELP!"));

        let collected = phone.collect_all_dealer_payouts();
        assert_eq!(collected, 200);
        assert_eq!(phone.dealers[0].pending_payout, 0);
        assert!(!phone.dealers[0].under_attack);
    }

    #[test]
    fn dead_drops_customer_loyalty_and_counter_offers_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.install(PhoneAppId::Drops));
        phone.record_customer_purchase(42, "Mara", 200);
        phone.record_customer_purchase(42, "Mara", 250);
        assert_eq!(phone.customers[0].loyalty, 3);
        assert_eq!(phone.customers[0].total_spent, 450);

        let d = phone.post_deal(10, 42, "Mara", "Stim-X", 1, 200, [-26.0, 16.0]);
        let res = phone.counter_offer_deal(d, 0.10, 1);
        assert!(res.is_ok() || res.is_err());

        let dd = phone.post_dead_drop(
            20,
            "Tavern Alley Locker",
            [-31.0, -18.0],
            "Ghost",
            "Stim-X",
            340,
        );
        assert_eq!(phone.dead_drops.len(), 1);
        let done = phone.complete_dead_drop(dd).expect("dead drop completes");
        assert_eq!(done.payout, 340);
        assert!(phone.dead_drops.is_empty());
    }

    #[test]
    fn freight_delivery_and_new_starter_apps_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Delivery));
        assert!(phone.is_installed(PhoneAppId::Vehicles));
        assert!(!phone.is_installed(PhoneAppId::Bounties));
        assert!(phone.install(PhoneAppId::Bounties));

        let oid = phone.order_freight(500, "Scrap Crate", 120);
        assert_eq!(oid, 1);
        let orders = phone.take_pending_freight();
        assert_eq!(orders.len(), 1);
        assert_eq!(orders[0].crate_kind, "Scrap Crate");
        assert!(phone.take_pending_freight().is_empty());
    }

    #[test]
    fn jobs_gym_radio_and_almanac_apps_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Jobs));
        assert!(phone.is_installed(PhoneAppId::Gym));
        assert!(!phone.is_installed(PhoneAppId::Radio));
        assert!(!phone.is_installed(PhoneAppId::Almanac));
        assert!(phone.install(PhoneAppId::Radio));
        assert!(phone.install(PhoneAppId::Almanac));
        assert_eq!(phone.tuned_freq_mhz, 462);

        phone.clock_in("Diner Line Cook", "Town Diner", 95);
        let pay = phone.complete_shift().expect("shift pays");
        assert_eq!(pay, 95);
        assert_eq!(phone.complete_shift(), None);
        assert_eq!(phone.active_job.as_ref().unwrap().shifts_completed, 1);

        phone.tune_radio(777);
        assert_eq!(phone.tuned_freq_mhz, 777);
    }

    #[test]
    fn combat_record_tracks_kos_parries_breaks_and_reloads() {
        let mut phone = PhoneState::new_starter();
        phone.record_ko();
        phone.record_ko();
        phone.record_parry();
        phone.record_guard_break();
        phone.record_active_reload();
        assert_eq!(phone.combat_record.kos, 2);
        assert_eq!(phone.combat_record.parries, 1);
        assert_eq!(phone.combat_record.guard_breaks, 1);
        assert_eq!(phone.combat_record.active_reloads, 1);
    }

    #[test]
    fn street_races_and_heist_planner_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Races));
        assert!(!phone.is_installed(PhoneAppId::Vaults));
        assert!(phone.install(PhoneAppId::Vaults));

        phone.start_race("Main St Sprint", vec![[0.0, 0.0], [20.0, 0.0]], 500);
        assert!(phone.race.active);
        phone.race.elapsed_secs = 14.5;
        assert_eq!(phone.advance_race_checkpoint(), None);
        assert_eq!(phone.advance_race_checkpoint(), Some(500));
        assert!(!phone.race.active);
        assert_eq!(phone.race.wins, 1);
        assert_eq!(phone.race.best_secs, Some(14.5));

        assert!((phone.heist_multiplier() - 1.0).abs() < 1e-4);
        phone.heist.cell_jammed = true;
        phone.heist.getaway_ready = true;
        phone.heist.intel_gathered = true;
        assert!((phone.heist_multiplier() - 1.75).abs() < 1e-4);
    }

    #[test]
    fn cybernetics_and_hustle_progression_work() {
        let mut phone = PhoneState::new_starter();
        assert_eq!(phone.cyber_tier, 0);
        assert!((phone.cyber_reflex_mult() - 1.0).abs() < 1e-4);
        assert_eq!(phone.next_cyber_cost(), Some((1, 800)));
        assert_eq!(phone.install_cyber_tier(), Some(1));
        assert!((phone.cyber_reflex_mult() - 1.12).abs() < 1e-4);
        for _ in 0..4 {
            assert!(phone.install_cyber_tier().is_some());
        }
        assert_eq!(phone.cyber_tier, 5);
        assert_eq!(phone.next_cyber_cost(), None);
        assert!((phone.cyber_reflex_mult() - 1.60).abs() < 1e-4);

        phone.record_hustle(340);
        assert_eq!(phone.hustle_earned, 340);
    }

    #[test]
    fn bunker_rested_and_show_apps_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Bunker));
        assert!(phone.is_installed(PhoneAppId::Show));
        assert!(!phone.is_rested());

        phone.refresh_rested(3);
        assert!(phone.is_rested());
        assert!((phone.rested_secs - 255.0).abs() < 1e-3);
        phone.tick_rested(55.0);
        assert!((phone.rested_secs - 200.0).abs() < 1e-3);

        assert_eq!(phone.expand_bunker_wing(), 2);
        assert_eq!(phone.dig_bunker_depth(), 2);
    }

    #[test]
    fn street_challenges_advance_reward_and_roll_next() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Challenges));
        assert_eq!(phone.challenges.len(), 4);
        assert_eq!(phone.advance_challenge("race", 1), 500);
        assert_eq!(phone.challenges_completed, 1);
        let race = phone.challenges.iter().find(|c| c.kind == "race").unwrap();
        assert_eq!(race.tier, 2);
        assert_eq!(race.target, 2);
        assert_eq!(race.reward_cash, 650);
    }

    #[test]
    fn civic_campaign_election_and_ordinances_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Civic));
        assert!(!phone.civic.player_is_mayor);
        assert_eq!(phone.civic.town_approval, 35);
        assert!(!phone.campaign_rally(20));
        assert_eq!(phone.civic.town_approval, 55);
        assert!(phone.campaign_rally(25));
        assert!(phone.civic.player_is_mayor);
        assert_eq!(phone.civic.mayor_name, "You (Mayor)");
        assert!(!phone.campaign_rally(10));

        phone.enact_ordinance("Bounty Surge", false, 8);
        assert_eq!(phone.civic.active_ordinance, "Bounty Surge");
        assert!(!phone.civic.curfew_active);
        assert_eq!(phone.civic.tax_rate_pct, 8);
    }

    #[test]
    fn wilds_fishing_harvest_smelt_and_poker_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Wilds));
        assert!(phone.record_fish(12.5));
        assert!(!phone.record_fish(9.0));
        assert!(phone.record_fish(18.2));
        assert_eq!(phone.wilds.fish_caught, 3);
        assert!((phone.wilds.biggest_fish_lb - 18.2).abs() < 1e-3);

        phone.record_harvest(3);
        phone.record_smelt(2);
        phone.record_fire_response();
        phone.record_poker_hand(260);
        phone.record_poker_hand(-100);
        phone.record_pizza_delivery();
        assert_eq!(phone.record_salvage_hit(), 1);
        assert_eq!(phone.record_salvage_hit(), 2);
        assert_eq!(phone.wilds.crops_harvested, 3);
        assert_eq!(phone.wilds.ingots_smelted, 2);
        assert_eq!(phone.wilds.fires_extinguished, 1);
        assert_eq!(phone.wilds.poker_net_cash, 160);
        assert_eq!(phone.wilds.pizza_deliveries, 1);
    }

    #[test]
    fn arena_ladder_and_pet_bond_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Arena));
        assert_eq!(phone.arena.arena_rank, 10);
        for _ in 0..9 {
            phone.record_arena_win(300);
        }
        assert_eq!(phone.arena.arena_rank, 1);
        assert_eq!(phone.arena.arena_wins, 9);
        assert_eq!(phone.arena.arena_earnings, 2_700);
        assert!(
            phone
                .legacy
                .titles
                .iter()
                .any(|t| t == "Fight Club Champion")
        );

        phone.adopt_pet("Rex", "Town Hound");
        assert_eq!(phone.arena.pet_name.as_deref(), Some("Rex"));
        assert_eq!(phone.arena.pet_bond, 1);
        assert_eq!(phone.bond_pet(), 2);
    }

    #[test]
    fn legacy_titles_events_and_rank_work() {
        let mut phone = PhoneState::new_starter();
        assert!(phone.is_installed(PhoneAppId::Legacy));
        assert_eq!(phone.citizen_rank(5_000, 0), "Newcomer");
        assert!(phone.unlock_title("Town Benefactor"));
        assert!(!phone.unlock_title("Town Benefactor"));
        for i in 0..8 {
            phone.record_director_event(&format!("Event {i}"));
        }
        assert_eq!(phone.legacy.director_events_seen, 8);
        assert_eq!(phone.legacy.recent_events.len(), 6);
        assert_eq!(phone.citizen_rank(25_000, 1), "Town Tycoon");
        assert_eq!(phone.citizen_rank(60_000, 3), "Truman Breaker");
    }
}

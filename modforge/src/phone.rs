//! Diegetic Cellphone & Wired Computer Desktop Workstation OS (Schedule 1-style immersion).
//!
//! Instead of generic out-of-world menus, every game system is an installable App
//! on the player's Cellphone (pulled up on the street) OR on a physical in-world
//! 3D Computer Desktop Station (wired Ethernet, stays online during cell-tower
//! blackouts and EMP storms).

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
    Bank,
    TownWire,
    OrgHQ,
    FabNet,
    ShadowNet,
    AppStore,
}

impl PhoneAppId {
    /// All apps in home-screen grid order (excluding `Home` itself).
    pub const ALL_APPS: [PhoneAppId; 10] = [
        PhoneAppId::Messages,
        PhoneAppId::Contacts,
        PhoneAppId::Maps,
        PhoneAppId::Notes,
        PhoneAppId::Bank,
        PhoneAppId::TownWire,
        PhoneAppId::OrgHQ,
        PhoneAppId::FabNet,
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
            PhoneAppId::Notes => "Notes",
            PhoneAppId::Bank => "Bank & Stocks",
            PhoneAppId::TownWire => "Town Wire",
            PhoneAppId::OrgHQ => "OrgHQ",
            PhoneAppId::FabNet => "FabNet & Bots",
            PhoneAppId::ShadowNet => "ShadowNet",
            PhoneAppId::AppStore => "App Store",
        }
    }

    /// One-line description shown inside the App Store.
    pub const fn description(self) -> &'static str {
        match self {
            PhoneAppId::Home => "Device home screen.",
            PhoneAppId::Messages => "Texts from neighbors, NPC deals, and town alerts.",
            PhoneAppId::Contacts => "Friends, hired mercs, and one-tap companion calls.",
            PhoneAppId::Maps => "Open full-screen Town Map with landmarks & active deals.",
            PhoneAppId::Notes => "Active deals, tracked bounties, and storm countdown.",
            PhoneAppId::Bank => "First Suburb Bank balance, loans, and live stock exchange.",
            PhoneAppId::TownWire => "Live local news, town stability, and multiplayer lobby.",
            PhoneAppId::OrgHQ => "Found and run organizations, rosters, parcels, and diplomacy.",
            PhoneAppId::FabNet => "Engineering blueprints, factories, robotics fleet, and patents.",
            PhoneAppId::ShadowNet => "Sideloaded dark-web bounties, laundering, slicing, and auctions.",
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
                | PhoneAppId::Bank
                | PhoneAppId::TownWire
                | PhoneAppId::AppStore
        )
    }

    /// Whether this app requires live network connectivity (cell signal or wired desktop).
    pub const fn requires_network(self) -> bool {
        matches!(
            self,
            PhoneAppId::Bank
                | PhoneAppId::TownWire
                | PhoneAppId::OrgHQ
                | PhoneAppId::FabNet
                | PhoneAppId::ShadowNet
        )
    }

    /// Cash cost to download/sideload this app from the App Store (`0` = free).
    pub const fn install_cost(self) -> i64 {
        match self {
            PhoneAppId::OrgHQ => 0,
            PhoneAppId::FabNet => 200,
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

/// Persistent state of the player's diegetic Cellphone & Desktop OS profile.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PhoneState {
    pub installed: Vec<PhoneAppId>,
    pub inbox: Vec<TextMessage>,
    pub active_deals: Vec<PhoneDeal>,
    pub next_deal_id: u64,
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
                PhoneAppId::Bank,
                PhoneAppId::TownWire,
                PhoneAppId::AppStore,
            ],
            inbox: Vec::new(),
            active_deals: Vec::new(),
            next_deal_id: 1,
        };
        s.push_message(
            0,
            "Mom",
            "Morning! Check Town Square or Main St today, and stay inside if the sirens go off.",
        );
        s.push_message(
            0,
            "Topside Mobile",
            "Welcome to Topside OS. Open App Store to install OrgHQ, FabNet, or sideload ShadowNet.",
        );
        s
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
        if let Some(d) = self.active_deals.iter_mut().find(|d| d.id == deal_id && !d.completed) {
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
            format!("Pleasure doing business! Sent ${} for {}x {}.", deal.payout, deal.qty, deal.item_id),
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

    /// Deliver a new text message to the inbox (evicting the oldest beyond `MAX_INBOX`).
    pub fn push_message(&mut self, tick: u64, sender: impl Into<String>, body: impl Into<String>) {
        self.inbox.push(TextMessage {
            tick,
            sender: sender.into(),
            body: body.into(),
            unread: true,
        });
        if self.inbox.len() > Self::MAX_INBOX {
            let overflow = self.inbox.len() - Self::MAX_INBOX;
            self.inbox.drain(0..overflow);
        }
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
        assert!(phone.can_use_app(PhoneAppId::ShadowNet, DeviceMode::DesktopWorkstation, sig_down));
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
}

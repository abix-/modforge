//! Merchant Guilds, Trade Charters, Tariffs & Monopolies (`trade_guild.rs`).
//!
//! Pure engine-agnostic Guild-2 commercial politics layer: merchant guilds
//! grant exclusive regional charters, levy tariffs on non-members, collect
//! guild dues, and can be challenged by rival cartels.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// One active merchant guild holding a regional charter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MerchantGuild {
    pub name: String,
    pub district: String,
    pub commodity: String,
    pub master: String,
    pub members: BTreeSet<String>,
    /// Tariff rate (0.0..=0.5) charged to non-member traders.
    pub non_member_tariff: f32,
    pub treasury: u32,
}

/// Complete guild charter board.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GuildCharterBoard {
    pub guilds: BTreeMap<String, MerchantGuild>,
}

impl GuildCharterBoard {
    pub fn charter_guild(
        &mut self,
        name: impl Into<String>,
        district: impl Into<String>,
        commodity: impl Into<String>,
        master: impl Into<String>,
        non_member_tariff: f32,
    ) -> bool {
        let name_s = name.into();
        if self.guilds.contains_key(&name_s) {
            return false;
        }
        let master_s = master.into();
        let mut members = BTreeSet::new();
        members.insert(master_s.clone());
        self.guilds.insert(
            name_s.clone(),
            MerchantGuild {
                name: name_s,
                district: district.into(),
                commodity: commodity.into(),
                master: master_s,
                members,
                non_member_tariff: non_member_tariff.clamp(0.0, 0.5),
                treasury: 0,
            },
        );
        true
    }

    pub fn admit_member(&mut self, guild_name: &str, actor: impl Into<String>) -> bool {
        let Some(g) = self.guilds.get_mut(guild_name) else {
            return false;
        };
        g.members.insert(actor.into())
    }

    /// Compute and collect tariff on a trade of `commodity` in `district`.
    /// Guild members pay 0 tariff; non-members pay `non_member_tariff`.
    pub fn assess_tariff(&mut self, district: &str, commodity: &str, trader: &str, trade_value: u32) -> u32 {
        let Some(g) = self
            .guilds
            .values_mut()
            .find(|g| g.district == district && g.commodity == commodity)
        else {
            return 0;
        };
        if g.members.contains(trader) {
            return 0;
        }
        let fee = (trade_value as f32 * g.non_member_tariff).round() as u32;
        g.treasury = g.treasury.saturating_add(fee);
        fee
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merchant_guild_charters_exempt_members_and_tax_outsiders() {
        let mut board = GuildCharterBoard::default();
        assert!(board.charter_guild("Ironmongers", "town", "scrap", "smith_boss", 0.25));
        assert!(board.admit_member("Ironmongers", "player"));

        assert_eq!(board.assess_tariff("town", "scrap", "player", 400), 0);
        assert_eq!(board.assess_tariff("town", "scrap", "outsider", 400), 100);
        assert_eq!(board.guilds["Ironmongers"].treasury, 100);
    }
}

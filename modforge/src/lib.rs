//! modforge: the engine-agnostic core shared by ueforge (UE5) and
//! unityforge (Unity Mono).
//!
//! Anything that does not touch UObject or Mono lives here once.
//! Both per-framework crates depend on `modforge = { path =
//! "../modforge" }` and call into it natively. There is no FFI:
//! both consumers are Rust.

pub mod args;
#[cfg(feature = "native-mod")]
pub mod client;
#[cfg(feature = "native-mod")]
pub mod code_patch;
pub mod counters;
pub mod debug;
pub mod envelope;
pub mod handoff;
#[cfg(feature = "native-mod")]
pub mod harness;
#[cfg(feature = "native-mod")]
pub mod hook;
#[cfg(feature = "native-mod")]
pub mod hot_reload;
#[cfg(feature = "native-mod")]
pub mod inject;
pub mod input;
#[cfg(feature = "keen")]
pub mod keen;
pub mod log;
pub mod main_thread_queue;
pub mod mcp;
#[cfg(feature = "native-mod")]
pub mod memory_research;
pub mod mods;
#[cfg(feature = "native-mod")]
pub mod msvc_std;
pub mod ops;
#[cfg(all(windows, feature = "native-mod"))]
pub mod overlay;
#[cfg(feature = "native-mod")]
pub mod patterns;
#[cfg(feature = "native-mod")]
pub mod process_memory;
#[cfg(feature = "native-mod")]
pub mod process_ops;
#[cfg(feature = "native-mod")]
pub mod read_once;
#[cfg(feature = "native-mod")]
pub mod research;
pub mod ring;
pub mod route;
pub mod rpg;
#[cfg(feature = "native-mod")]
pub mod scanner;
#[cfg(feature = "native-mod")]
pub mod seh;
pub mod server;
pub mod settings;
pub mod shutdown;
pub mod snapshots;
pub mod test_queue;
#[cfg(feature = "native-mod")]
pub mod testkit;
#[cfg(feature = "native-mod")]
pub mod ui;
#[cfg(feature = "native-mod")]
pub mod upgrade;
#[cfg(feature = "native-mod")]
pub mod vanilla;
#[cfg(feature = "native-mod")]
pub mod winproc;
pub mod worker;

// Shared engine-agnostic simulation modules used by public mods and games.
pub mod actions;
pub mod actor;
pub mod affix;
pub mod alchemy;
pub mod alchemy_brew;
pub mod alien_world;
pub mod ammo_bench;
pub mod annex;
pub mod base_automation;
pub mod base_build;
pub mod bed;
pub mod biome;
pub mod blueprint_tech;
pub mod boss_mutations;
pub mod brain;
pub mod broadcast;
pub mod building;
pub mod bunker;
pub mod bunker_foundry;
pub mod bunker_kitchen;
pub mod bunker_logistics;
pub mod buying;
pub mod causal_bus;
pub mod chance;
pub mod chaos;
pub mod chemistry;
pub mod combat;
pub mod command;
pub mod comms;
pub mod contract_sim;
pub mod craft_engine;
pub mod crafting;
pub mod cyber_ops;
pub mod diplomacy;
pub mod drug_economy;
pub mod duel;
pub mod economy;
pub mod ecosystem;
pub mod election_sim;
pub mod env_hazards;
pub mod event;
pub mod expedition;
pub mod faction;
pub mod fire;
pub mod flourishing;
pub mod fluid;
pub mod forensics;
pub mod gambling;
pub mod gear;
pub mod gen_world;
pub mod genome;
pub mod grid;
pub mod ground;
pub mod grow;
pub mod house;
pub mod hud;
pub mod icarus;
pub mod item;
pub mod item_gen;
pub mod kernels;
pub mod language;
pub mod layout;
pub mod learn;
pub mod logistics;
pub mod memory;
pub mod mining_sim;
pub mod mission;
pub mod monument;
pub mod monument_puzzle;
pub mod npc_finances;
pub mod organizations;
pub mod path;
pub mod persona;
pub mod phone;
pub mod placement;
pub mod plan;
pub mod power;
pub mod practice;
pub mod prison;
pub mod property;
pub mod quality;
pub mod ram_index;
pub mod relationship;
pub mod reputation;
pub mod resource_nodes;
pub mod roll;
pub mod rules;
pub mod sewer_network;
pub mod show;
pub mod skill_tree;
pub mod smelting_sim;
pub mod smuggling;
pub mod society;
pub mod statetree;
pub mod stealth;
pub mod storm;
pub mod storm_forge;
pub mod storyteller;
pub mod structure;
pub mod studs;
pub mod survival;
pub mod talk;
pub mod tech;
pub mod territory;
pub mod tier;
pub mod tool_mastery;
pub mod town;
pub mod trade;
pub mod transit;
pub mod trap_crafting;
pub mod trap_defense;
pub mod universe;
pub mod unknown;
pub mod vehicle;
pub mod vehicle_craft;
pub mod vehicle_sim;
pub mod vendor;
pub mod walk;
pub mod wanted;
pub mod weather;
pub mod wildlife;
pub mod worldgen;
pub use crate::kernels::advanced as advanced_kernels;
pub use crate::kernels::sim as sim_kernels;

// Consolidated domain clusters with backwards-compatible re-exports.
pub mod bunker_systems;
pub mod conflict_and_storm_systems;
pub mod frontier_and_show_systems;
pub mod town_life_systems;
pub mod world_economy_systems;
pub use bunker_systems::{
    bunker_aquarium, bunker_armory, bunker_cartography, bunker_decor, bunker_hydro, bunker_medbay,
    bunker_music, bunker_printer, bunker_radio_net, bunker_reactor, bunker_seed_vault,
    bunker_storage, bunker_telemetry, bunker_trophy_hall, bunker_vending, bunker_water,
    bunker_workshop,
};
pub use conflict_and_storm_systems::{
    combat_finishers, court_drama, crime_gangs, disaster_relief, espionage_tech, grapple_parkour,
    power_politics, raid_breach, smuggle_sub, stealth_takedown, storm_composer, storm_weather_vane,
    tactical_siege, treaty_sanctions, weather_control, weather_ecology, weather_gear,
};
pub use frontier_and_show_systems::{
    agriculture, alien_challenges, biome_forage, bounty_board, bounty_contracts, camp_blueprint,
    companion_craft, companion_squad, cooking_sim, cult_sim, dialogue_live, fishing_hunting,
    medical_sim, mercenary, monument_puzzles_v2, radio_pirate, relics, repair_bench, robotics,
    show_production, show_stunts, sign_beacon, streetscape_gen, world_events_gen, world_lifecycle,
};
pub use town_life_systems::{
    art_culture, celebrity, education, family_life, home_hazards, home_interiors, journalism,
    npc_memories_gossip, npc_memory_drama, npc_schedule, npc_vocation, pet_mount_craft, pet_taming,
    rituals, sports_league, tourism,
};
pub use world_economy_systems::{
    airdrop_auction, banking, black_market, caravan_trade, counterfeit, insurance, leather_tailor,
    market_events, neighborhood_econ, salvage_blueprint, salvage_recycler, salvage_scuba,
    salvage_sim, scavenge_detector, scavenge_events, shipping, trade_guild,
};

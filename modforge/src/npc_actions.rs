//! Unified In-World NPC Context Actions (`npc_actions.rs`).
//!
//! Pure engine-agnostic resolver for walking up to ANY NPC in 3D (townsfolk,
//! witness, sheriff, dealer, banker, alien envoy) and acting on their live
//! `UniverseSim` state. Zero hardcoded UI branches in Bevy/UE5/Unity hosts.

use serde::{Deserialize, Serialize};

use crate::universe::UniverseSim;

/// One context-sensitive action available when interacting with a live NPC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NpcAction {
    IntimidateWitness { witness_id: u64 },
    BribeWitness { witness_id: u64, cost: u32 },
    WorkShift { enterprise: String, wage: u32 },
    LaunderCash { amount: i64 },
    OfferSubstance { substance: String, target_species: String },
    PostBail { actor: String, amount: i64 },
    CheckPoacherContracts { buyer_species: String },
    HireBodyguard { company: String, daily_wage: i64 },
}

/// Human-readable option shown in the 3D host's in-world context menu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcActionOption {
    pub label: String,
    pub action: NpcAction,
}

/// Compute all context-sensitive actions available for `player` interacting with `npc_name`
/// (of `npc_faction` and `npc_species`) given the live `UniverseSim`.
pub fn available_actions(
    player: &str,
    npc_name: &str,
    npc_faction: &str,
    npc_species: &str,
    sim: &UniverseSim,
) -> Vec<NpcActionOption> {
    let mut out = Vec::new();

    // 1. Live GTA-6 Witness Interruption: if this NPC (or any active town witness)
    //    is currently calling dispatch on `player`, show Intimidate & Bribe immediately!
    for w in &sim.wanted.pending_witnesses {
        if !w.stopped && w.suspect == player && (w.witness_name == npc_name || w.witness_name == "bystander") {
            out.push(NpcActionOption {
                label: format!("Intimidate Witness ({:.0}s left!)", w.seconds_left),
                action: NpcAction::IntimidateWitness { witness_id: w.id },
            });
            out.push(NpcActionOption {
                label: "Bribe Witness to Stay Quiet (50 cr)".to_string(),
                action: NpcAction::BribeWitness {
                    witness_id: w.id,
                    cost: 50,
                },
            });
        }
    }

    // 2. Dirty cash laundering if player has dirty credits and NPC is a fence/syndicate/dealer.
    let dirty = sim.black_market.dirty_credits.get(player).copied().unwrap_or(0);
    if dirty > 0 {
        out.push(NpcActionOption {
            label: format!("Launder Dirty Cash ({dirty} cr available)"),
            action: NpcAction::LaunderCash { amount: dirty.min(500) },
        });
    }

    // 3. Cross-species substance offering (e.g. offer coffee or human_earwax to see logical reaction!).
    for sub in sim.drugs.substances.keys().take(2) {
        let label = if npc_species == "human" {
            format!("Offer {sub} to {npc_name}")
        } else {
            format!("Offer {sub} to {npc_name} ({npc_species})")
        };
        out.push(NpcActionOption {
            label,
            action: NpcAction::OfferSubstance {
                substance: sub.clone(),
                target_species: npc_species.to_string(),
            },
        });
    }

    // 4. Alien or faction poacher contracts derived logically from species biology.
    if npc_species != "human" {
        out.push(NpcActionOption {
            label: format!("Check {npc_species} Biotech/Poacher Bounties"),
            action: NpcAction::CheckPoacherContracts {
                buyer_species: npc_species.to_string(),
            },
        });
    }

    // 5. Day-job shift work & hiring bodyguards.
    out.push(NpcActionOption {
        label: "Check in for booked shift".into(),
        action: NpcAction::WorkShift {
            enterprise: npc_faction.to_string(),
            wage: 0,
        },
    });
    out.push(NpcActionOption {
        label: format!("Hire {npc_name} as Bodyguard (80 cr/day)"),
        action: NpcAction::HireBodyguard {
            company: npc_name.to_string(),
            daily_wage: 80,
        },
    });

    out
}

/// Execute an `NpcAction` directly against `UniverseSim`, returning a concise
/// diegetic result line for the 3D HUD/dialogue feed.
pub fn execute_action(player: &str, npc_name: &str, action: &NpcAction, sim: &mut UniverseSim) -> String {
    match action {
        NpcAction::IntimidateWitness { witness_id } => {
            if sim.wanted.stop_witness(*witness_id) {
                format!("{npc_name} dropped the phone and backed off - witness call stopped!")
            } else {
                "Too late - the call already went through.".to_string()
            }
        }
        NpcAction::BribeWitness { witness_id, cost } => {
            let bal = sim.economy.faction_credits.entry(player.to_string()).or_default();
            if *bal < *cost {
                return format!("Need {cost} cr to bribe {npc_name}.");
            }
            *bal -= *cost;
            if sim.wanted.stop_witness(*witness_id) {
                format!("Paid {npc_name} {cost} cr to forget what they saw.")
            } else {
                "Too late - dispatch was already alerted.".to_string()
            }
        }
        // Only a host with the active booking and a physical site can settle work.
        NpcAction::WorkShift { .. } => "Check in at your booked workplace.".into(),
        NpcAction::LaunderCash { amount } => {
            let actor = if player == "player" {
                sim.npc_finances.accounts.iter().find_map(|(&id, a)| a.player_controlled.then_some(id))
            } else {
                player.strip_prefix("actor_").and_then(|id| id.parse().ok())
            };
            let paid = actor.and_then(|id| sim.exchange_cash(id, player, *amount, Some(0.25)));
            if let Some(clean) = paid {
                format!("Laundered {amount} dirty cr -> +{clean} clean cr.")
            } else {
                "No dirty credits to launder.".to_string()
            }
        }
        NpcAction::OfferSubstance {
            substance,
            target_species,
        } => {
            if let Some((_, rx, lethal)) =
                sim.drugs
                    .consume_dose_as_species(npc_name, target_species, substance)
            {
                if lethal {
                    format!("{npc_name} ({target_species}) reacted violently to {substance}: {rx:?} (LETHAL TOXIN)!")
                } else {
                    format!("{npc_name} ({target_species}) reacted to {substance}: {rx:?}!")
                }
            } else {
                format!("Unknown substance {substance}.")
            }
        }
        NpcAction::PostBail { actor, amount } => {
            if sim.prison.release_on_parole(actor) {
                format!("Posted {amount} cr bail for {actor} - released!")
            } else {
                format!("{actor} is not currently detained.")
            }
        }
        NpcAction::CheckPoacherContracts { buyer_species } => {
            let list = sim.drugs.generate_poacher_contracts(npc_name, buyer_species);
            if let Some(first) = list.first() {
                format!(
                    "Contract: {} wants {} ({:?}) for {} cr/unit!",
                    buyer_species, first.target_substance, first.intended_use, first.bounty_per_unit
                )
            } else {
                format!("No active biotech/poacher contracts for {buyer_species}.")
            }
        }
        NpcAction::HireBodyguard { company, daily_wage } => {
            let id = sim.mercenaries.hire(
                company.clone(),
                player.to_string(),
                crate::mercenary::MercRole::Bodyguard,
                35.0,
                *daily_wage,
            );
            format!("Hired {company} as bodyguard (contract #{id}, {daily_wage} cr/day).")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drug_economy::{ChemVector, SpeciesBiology};
    use crate::wanted::ClueKind;

    #[test]
    fn context_actions_expose_live_witness_interrupt_and_species_biochemistry() {
        let mut sim = UniverseSim::default();
        let wid = sim
            .wanted
            .witness_crime("bystander", "town", "player", 3, vec![ClueKind::Face], 8.0);
        sim.drugs.register_biology(SpeciesBiology {
            species: "alien".into(),
            lipid_need: 0.95,
            alkaloid_affinity: -0.8,
            hormone_affinity: 0.1,
            sulfur_affinity: 0.2,
        });
        sim.drugs.synthesize_compound("coffee", "bean", &[], 0.9, 0.5, 0.3, 0.05, 10, false);
        let _ = sim.drugs.set_chem_vector("coffee", ChemVector { alkaloids: 0.9, ..Default::default() });

        let opts = available_actions("player", "bystander", "town", "human", &sim);
        assert!(opts.iter().any(|o| matches!(o.action, NpcAction::IntimidateWitness { witness_id } if witness_id == wid)));

        let msg = execute_action("player", "bystander", &NpcAction::IntimidateWitness { witness_id: wid }, &mut sim);
        assert!(msg.contains("stopped"));
        assert!(sim.wanted.pending_witnesses.iter().all(|w| w.stopped));

        let alien_msg = execute_action(
            "player",
            "alien_envoy",
            &NpcAction::OfferSubstance {
                substance: "coffee".into(),
                target_species: "alien".into(),
            },
            &mut sim,
        );
        assert!(alien_msg.contains("LETHAL TOXIN"));
    }
}

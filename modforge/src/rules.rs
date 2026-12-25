//! Emergence 2: composable `Trigger -> Scope -> Effect` rule graph (topside-goal).
//!
//! Instead of fixed ability enums, creatures, items, storms, and Chaos phenomena
//! carry small composable rules that chain through universal chemistry & world
//! events with a hard recursion/depth guard (Caves of Qud Parts / Noita Wands).

use serde::{Deserialize, Serialize};

use crate::chemistry::Stimulus;
use crate::roll::salted_index;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Trigger {
    OnHit,
    OnDamaged,
    OnDeath,
    OnPowerActive,
    OnDoorOpen,
    OnStorm,
    OnStarving,
    OnIgnited,
    OnArcSurge,
    OnSignalBlinded,
    OnRobbery,
    OnLawBroken,
    OnNightfall,
}

impl Trigger {
    pub const ALL: [Trigger; 13] = [
        Trigger::OnHit,
        Trigger::OnDamaged,
        Trigger::OnDeath,
        Trigger::OnPowerActive,
        Trigger::OnDoorOpen,
        Trigger::OnStorm,
        Trigger::OnStarving,
        Trigger::OnIgnited,
        Trigger::OnArcSurge,
        Trigger::OnSignalBlinded,
        Trigger::OnRobbery,
        Trigger::OnLawBroken,
        Trigger::OnNightfall,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scope {
    SelfEntity,
    Attacker,
    CurrentRoom,
    PowerGrid,
    NearbyCreatures,
    NearestBunker,
}

impl Scope {
    pub const ALL: [Scope; 6] = [
        Scope::SelfEntity,
        Scope::Attacker,
        Scope::CurrentRoom,
        Scope::PowerGrid,
        Scope::NearbyCreatures,
        Scope::NearestBunker,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    ApplyStimulus(Stimulus),
    DrainNeed(f32),
    SpawnCopy,
    MutateTarget,
    StealItem,
    Teleport(f32),
    ShiftLoyalty(f32),
}

/// One composable emergent rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub trigger: Trigger,
    pub scope: Scope,
    pub effect: Effect,
}

/// One emitted action produced when a `RuleGraph` fires.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FiredEffect {
    pub depth: usize,
    pub scope: Scope,
    pub effect: Effect,
}

/// Evidence-carrying `(scope, action, match)` audit entry (`DataDriven-2`, hush rule triple).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuleAuditEntry {
    pub tick: u64,
    pub depth: usize,
    pub scope: Scope,
    pub action: Effect,
    pub matched_trigger: Trigger,
    pub evidence: String,
}

/// Collection of composable `Trigger -> Scope -> Effect` rules on any entity.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RuleGraph {
    pub rules: Vec<Rule>,
}

impl RuleGraph {
    /// Compositionally generate `count` rules from `seed` with zero hardcoded combos.
    pub fn generate(seed: u64, count: usize) -> Self {
        let mut rules = Vec::with_capacity(count);
        for i in 0..count {
            let s = seed ^ ((i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let trigger = Trigger::ALL[salted_index(s, 1, Trigger::ALL.len() as u64) as usize];
            let scope = Scope::ALL[salted_index(s, 2, Scope::ALL.len() as u64) as usize];
            let effect = match salted_index(s, 3, 10) {
                0 => Effect::ApplyStimulus(Stimulus::Heat(240.0)),
                1 => Effect::ApplyStimulus(Stimulus::Electricity(45.0)),
                2 => Effect::ApplyStimulus(Stimulus::Toxin(0.4)),
                3 => Effect::ApplyStimulus(Stimulus::Jammer(0.9)),
                4 => Effect::ApplyStimulus(Stimulus::Cold(80.0)),
                5 => Effect::DrainNeed(20.0),
                6 => Effect::SpawnCopy,
                7 => Effect::MutateTarget,
                8 => Effect::StealItem,
                _ => Effect::Teleport(12.0),
            };
            rules.push(Rule {
                trigger,
                scope,
                effect,
            });
        }
        Self { rules }
    }

    /// Mutate this rule graph organically on storm/Chaos exposure (adds 1 new rule).
    pub fn mutate(&mut self, seed: u64) {
        if let Some(extra) = Self::generate(seed ^ (self.rules.len() as u64 + 1), 1)
            .rules
            .pop()
        {
            self.rules.push(extra);
        }
    }

    /// Combine two rule graphs (e.g. actor lineage + socketed item rules).
    pub fn combine(&self, other: &Self) -> Self {
        let mut rules = self.rules.clone();
        rules.extend(other.rules.iter().cloned());
        Self { rules }
    }

    /// Fire `initial` trigger and chain any secondary triggers (e.g., Heat -> OnIgnited,
    /// Electricity -> OnArcSurge, Jammer -> OnSignalBlinded) up to `max_depth`.
    pub fn fire(&self, initial: Trigger, max_depth: usize) -> Vec<FiredEffect> {
        let mut unused = Vec::new();
        self.fire_inner(initial, 0, max_depth, None, &mut unused)
    }

    /// Fire `initial` trigger and emit evidence-carrying `(scope, action, match)` audit entries (`DataDriven-2`).
    pub fn fire_audited(
        &self,
        initial: Trigger,
        tick: u64,
        max_depth: usize,
        audit: &mut Vec<RuleAuditEntry>,
    ) -> Vec<FiredEffect> {
        self.fire_inner(initial, tick, max_depth, Some(tick), audit)
    }

    fn fire_inner(
        &self,
        initial: Trigger,
        tick: u64,
        max_depth: usize,
        record_audit: Option<u64>,
        audit: &mut Vec<RuleAuditEntry>,
    ) -> Vec<FiredEffect> {
        let mut out = Vec::new();
        let mut queue = vec![(initial, 0usize)];
        while let Some((trig, depth)) = queue.pop() {
            if depth > max_depth {
                continue;
            }
            for r in &self.rules {
                if r.trigger != trig {
                    continue;
                }
                if record_audit.is_some() {
                    audit.push(RuleAuditEntry {
                        tick,
                        depth,
                        scope: r.scope,
                        action: r.effect.clone(),
                        matched_trigger: trig,
                        evidence: format!(
                            "tick={tick} depth={depth} trigger={trig:?} scope={:?} action={:?}",
                            r.scope, r.effect
                        ),
                    });
                }
                out.push(FiredEffect {
                    depth,
                    scope: r.scope,
                    effect: r.effect.clone(),
                });
                if depth < max_depth {
                    let next = match r.effect {
                        Effect::ApplyStimulus(Stimulus::Heat(h)) if h >= 200.0 => {
                            Some(Trigger::OnIgnited)
                        }
                        Effect::ApplyStimulus(Stimulus::Electricity(v)) if v >= 20.0 => {
                            Some(Trigger::OnArcSurge)
                        }
                        Effect::ApplyStimulus(Stimulus::Jammer(j)) if j >= 0.5 => {
                            Some(Trigger::OnSignalBlinded)
                        }
                        _ => None,
                    };
                    if let Some(nt) = next {
                        queue.push((nt, depth + 1));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_chain_triggers_without_infinite_loops() {
        let graph = RuleGraph {
            rules: vec![
                Rule {
                    trigger: Trigger::OnDamaged,
                    scope: Scope::CurrentRoom,
                    effect: Effect::ApplyStimulus(Stimulus::Electricity(50.0)),
                },
                Rule {
                    trigger: Trigger::OnArcSurge,
                    scope: Scope::PowerGrid,
                    effect: Effect::ApplyStimulus(Stimulus::Jammer(1.0)),
                },
                Rule {
                    trigger: Trigger::OnSignalBlinded,
                    scope: Scope::SelfEntity,
                    effect: Effect::Teleport(15.0),
                },
            ],
        };
        let fired = graph.fire(Trigger::OnDamaged, 4);
        assert_eq!(
            fired.len(),
            3,
            "OnDamaged -> OnArcSurge -> OnSignalBlinded chained cleanly"
        );
        assert!(matches!(fired[2].effect, Effect::Teleport(_)));

        let gen1 = RuleGraph::generate(77, 3);
        let gen2 = RuleGraph::generate(88, 3);
        assert_eq!(gen1.rules.len(), 3);
        assert_ne!(gen1.rules, gen2.rules);

        let mut audit = Vec::new();
        let audited = graph.fire_audited(Trigger::OnDamaged, 420, 4, &mut audit);
        assert_eq!(audited.len(), 3);
        assert_eq!(audit.len(), 3);
        assert_eq!(audit[0].tick, 420);
        assert_eq!(audit[0].matched_trigger, Trigger::OnDamaged);
        assert_eq!(audit[0].scope, Scope::CurrentRoom);
        assert!(audit[0].evidence.contains("OnDamaged"));
    }
}

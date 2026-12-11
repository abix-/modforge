//! Procedural Dialogue & Emergent Story-Arc Grammar Engine (Gen Content 1).
//!
//! Composes natural, context-reactive speech lines and multi-beat town story
//! arcs from independent grammatical slots (`Opener x CoreClause x WorldTag`)
//! driven by the speaker's continuous 8-axis `Personality`, live `WorldContext`
//! (hour, storm warning, economy, pleasure), and actual simulation entities
//! (organization names, market prices, wanted stars, armed status).
//!
//! Zero hardcoded one-liner scripts in game adapters: every game calls into
//! this engine once and gets deterministic, varied, reactive dialogue.

use serde::{Deserialize, Serialize};

use crate::actor::{Axis, Personality};
use crate::npc_finances::NpcFinanceLedger;
use crate::organizations::{OrgKind, OrganizationLedger};
use crate::property::PropertyLedger;

/// Continuous-personality-derived conversational tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeakerTone {
    Warm,
    Formal,
    Bold,
    Abrasive,
    Nervous,
    Weary,
}

impl SpeakerTone {
    /// Derive a speaker's tone directly from their 8-axis `Personality` and
    /// current pleasure level (`0.0..=1.0`).
    pub fn from_persona(personality: &Personality, pleasure: f32) -> Self {
        let courage = personality.get(Axis::Courage);
        let diligence = personality.get(Axis::Diligence);
        let precision = personality.get(Axis::Precision);
        let ferocity = personality.get(Axis::Ferocity);
        let fear = personality.get(Axis::Fear);

        if pleasure < 0.25 {
            Self::Weary
        } else if fear > 0.68 {
            Self::Nervous
        } else if ferocity > 0.68 {
            Self::Abrasive
        } else if courage > 0.65 && fear < 0.45 {
            Self::Bold
        } else if (diligence + precision) * 0.5 > 0.62 {
            Self::Formal
        } else {
            Self::Warm
        }
    }
}

/// Live world state snapshot fed into dialogue composition.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldContext {
    pub sim_hour: u8,
    pub storm_warning: bool,
    pub pleasure: f32,
    pub town_unrest: f32,
}

/// What the speaker is trying to communicate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SpeechIntent {
    SocialGreeting {
        listener_name: String,
        affinity: u32,
    },
    PoliceHalt {
        officer_name: String,
        stars: u8,
        suspect_armed: bool,
    },
    PolicePursuit {
        officer_name: String,
        stars: u8,
        suspect_armed: bool,
    },
    WitnessCallout {
        witness_name: String,
        crime_label: String,
        stars: u8,
    },
    ShopPitch {
        shop_name: String,
        item_name: String,
        price: i64,
    },
    RumorShare {
        subject_name: String,
        org_name: String,
    },
}

/// Deterministic splitmix-style mixer for grammar slot selection.
#[inline]
fn pick<'a>(choices: &'a [&'a str], seed: u64, salt: u64) -> &'a str {
    if choices.is_empty() {
        return "";
    }
    let mut z = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    choices[(z as usize) % choices.len()]
}

fn time_tag(hour: u8, seed: u64) -> &'static str {
    match hour {
        5..=10 => pick(&["this morning", "at this hour", "before noon"], seed, 11),
        11..=16 => pick(&["this afternoon", "out in the sun", "today"], seed, 12),
        17..=20 => pick(&["this evening", "before dark", "as the shift wraps"], seed, 13),
        _ => pick(&["this late", "out in the dark", "past curfew"], seed, 14),
    }
}

fn world_suffix(ctx: &WorldContext, tone: SpeakerTone, seed: u64) -> &'static str {
    if ctx.storm_warning {
        return match tone {
            SpeakerTone::Nervous => pick(
                &[
                    "Sky is turning ugly, we need cover now.",
                    "Hear that wind? Get to a shelter!",
                    "Storm sirens are going to blow any minute.",
                ],
                seed,
                21,
            ),
            SpeakerTone::Bold => pick(
                &[
                    "Storm front is rolling in, stay sharp.",
                    "Weather is about to break, keep your head up.",
                    "Gonna be a rough squall, watch the roofs.",
                ],
                seed,
                22,
            ),
            _ => pick(
                &[
                    "Looks like a storm is building.",
                    "Better check the doors before the weather hits.",
                    "Keep an eye on that sky.",
                ],
                seed,
                23,
            ),
        };
    }
    if ctx.town_unrest > 0.45 {
        return pick(
            &[
                "Streets have been tense lately.",
                "Whole block is on edge today.",
                "Watch your back around Main Street.",
            ],
            seed,
            24,
        );
    }
    match tone {
        SpeakerTone::Weary => pick(
            &[
                "Long week already.",
                "Just trying to make it to payday.",
                "Could use a quiet bench and a break.",
            ],
            seed,
            25,
        ),
        SpeakerTone::Formal => pick(
            &[
                "Stay safe out there.",
                "Plenty of work left on the ledger.",
                "Keep things orderly.",
            ],
            seed,
            26,
        ),
        SpeakerTone::Abrasive => pick(
            &[
                "Keep moving if you have nothing to trade.",
                "Do not get in my way.",
                "Everybody wants something around here.",
            ],
            seed,
            27,
        ),
        _ => pick(
            &[
                "Town feels alive today.",
                "Good air out here.",
                "Catch you around the block.",
            ],
            seed,
            28,
        ),
    }
}

/// Compose a complete, context-reactive line of dialogue from grammar slots.
pub fn compose_line(
    intent: &SpeechIntent,
    tone: SpeakerTone,
    ctx: &WorldContext,
    seed: u64,
) -> String {
    let t_tag = time_tag(ctx.sim_hour, seed);
    let suffix = world_suffix(ctx, tone, seed.wrapping_add(31));

    match intent {
        SpeechIntent::SocialGreeting { listener_name, affinity } => {
            let opener = match tone {
                SpeakerTone::Warm => pick(&["Hey", "Good to see you", "Well look who it is", "Hi there"], seed, 1),
                SpeakerTone::Formal => pick(&["Greetings", "Good day", "Hello", "Well met"], seed, 2),
                SpeakerTone::Bold => pick(&["Yo", "Still standing", "Look alive", "Hey"], seed, 3),
                SpeakerTone::Abrasive => pick(&["What now", "Hmph", "Yeah", "Watch it"], seed, 4),
                SpeakerTone::Nervous => pick(&["Oh, hey", "Did not hear you coming", "Ah, hello"], seed, 5),
                SpeakerTone::Weary => pick(&["Hey", "Rough one", "Still hanging in there"], seed, 6),
            };
            let bond = if *affinity >= 4 {
                pick(&["old friend", "partner", "good neighbor"], seed, 7)
            } else if !listener_name.is_empty() {
                listener_name.as_str()
            } else {
                "neighbor"
            };
            format!("{opener}, {bond}, out {t_tag}. {suffix}")
        }
        SpeechIntent::PoliceHalt { officer_name, stars, suspect_armed } => {
            let cmd = if *suspect_armed {
                pick(
                    &[
                        "Drop that weapon right now",
                        "Hands off the hardware, freeze",
                        "Put it on the ground and step back",
                    ],
                    seed,
                    41,
                )
            } else {
                pick(
                    &[
                        "Halt! Stay right where you are",
                        "Hold it! Do not take another step",
                        "Stop right there and show your hands",
                    ],
                    seed,
                    42,
                )
            };
            let reason = if *stars >= 2 {
                pick(
                    &[
                        "you match a live dispatch bulletin",
                        "witnesses placed you at the scene",
                        "central has an active warrant on you",
                    ],
                    seed,
                    43,
                )
            } else {
                pick(
                    &[
                        "we need to talk about what happened back there",
                        "you are wanted for questioning",
                        "do not make this harder than it needs to be",
                    ],
                    seed,
                    44,
                )
            };
            format!("Officer {officer_name}: \"{cmd}, {reason}!\"")
        }
        SpeechIntent::PolicePursuit { officer_name, stars, suspect_armed } => {
            let call = if *suspect_armed {
                pick(
                    &[
                        "Armed suspect in sight",
                        "Visual on armed offender",
                        "Suspect is carrying, moving to intercept",
                    ],
                    seed,
                    51,
                )
            } else {
                pick(
                    &[
                        "Suspect spotted on foot",
                        "Visual confirmed, closing distance",
                        "Eyes on the runner, cutting them off",
                    ],
                    seed,
                    52,
                )
            };
            let urgency = if *stars >= 4 {
                pick(&["requesting all units!", "code red pursuit!", "lock down the block!"], seed, 53)
            } else {
                pick(&["do not let them break line of sight!", "stay on their tail!", "box them in!"], seed, 54)
            };
            format!("Officer {officer_name}: \"{call}, {urgency}\"")
        }
        SpeechIntent::WitnessCallout { witness_name, crime_label, stars } => {
            let reaction = match tone {
                SpeakerTone::Nervous => pick(&["Somebody help!", "Oh no, call the police!", "Get away from here!"], seed, 61),
                SpeakerTone::Bold => pick(&["Hey! Stop right there!", "I saw that!", "Not on this street!"], seed, 62),
                _ => pick(&["Police! Over here!", "I just saw a crime!", "Calling dispatch right now!"], seed, 63),
            };
            format!("{witness_name}: \"{reaction}\" ({crime_label}, {stars}* report)")
        }
        SpeechIntent::ShopPitch { shop_name, item_name, price } => {
            let hook = match tone {
                SpeakerTone::Formal => pick(&["Fresh stock at", "Fair market rates at", "Open for business at"], seed, 71),
                SpeakerTone::Bold => pick(&["Best deals on the strip at", "Top gear right here at", "Step up to"], seed, 72),
                _ => pick(&["Come on in to", "Need supplies? Check", "Everything stocked at"], seed, 73),
            };
            format!("{hook} {shop_name}: {item_name} going for ${price} {t_tag}.")
        }
        SpeechIntent::RumorShare { subject_name, org_name } => {
            let lead = pick(
                &[
                    "Word on the street is",
                    "Heard down by Main Street that",
                    "Everyone is talking about how",
                    "Did you hear",
                ],
                seed,
                81,
            );
            let twist = pick(
                &[
                    "is making big moves with",
                    "has been stirring up trouble around",
                    "is buying up half the block under",
                    "cut a shady deal involving",
                ],
                seed,
                82,
            );
            format!("{lead} {subject_name} {twist} {org_name}. {suffix}")
        }
    }
}

/// An emergent 3-beat story arc generated directly from live town simulation
/// state (finances, foreclosures, organizations, storms) with zero static scripts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmergentStoryArc {
    pub arc_id: u64,
    pub title: String,
    pub inciting_beat: String,
    pub rising_beat: String,
    pub climax_beat: String,
    pub featured_org: Option<String>,
    pub reward_cash: i64,
}

/// Generate a live multi-beat town story arc from real world state.
pub fn generate_story_arc_from_world(
    seed: u64,
    day: u32,
    finances: &NpcFinanceLedger,
    properties: &PropertyLedger,
    orgs: &OrganizationLedger,
    storm_incoming: bool,
) -> EmergentStoryArc {
    let arc_seed = seed ^ ((day as u64).wrapping_mul(0x517C_C1B7_2722_0A95));
    let foreclosed = properties.deeds.values().filter(|d| d.for_sale).count();
    let indebted = finances.accounts.values().filter(|a| a.loan_debt > 2_000).count();
    let gang = orgs.orgs.values().find(|o| o.kind == OrgKind::Gang);
    let company = orgs.orgs.values().find(|o| o.kind == OrgKind::Company);

    if let Some(g) = gang {
        let turf_count = g.controlled_deeds.len().max(1);
        let title = format!("Turf Flashpoint: {}", g.name);
        let inciting = format!(
            "{} ({} members) has staked claims across {} town parcel(s).",
            g.name,
            g.members.len(),
            turf_count
        );
        let rising = pick(
            &[
                "Local shopkeepers are withholding protection money and tipping off patrol officers.",
                "Rival hustlers are undercutting street prices while witnesses watch from the windows.",
                "Police patrols have tightened their routes around the contested lots.",
            ],
            arc_seed,
            101,
        )
        .to_string();
        let climax = if storm_incoming {
            format!("Hold or challenge {} before the incoming storm locks the town down.", g.name)
        } else {
            format!("Settle the balance of power with {} through trade, alliance, or force.", g.name)
        };
        return EmergentStoryArc {
            arc_id: arc_seed,
            title,
            inciting_beat: inciting,
            rising_beat: rising,
            climax_beat: climax,
            featured_org: Some(g.name.clone()),
            reward_cash: 1_200 + (turf_count as i64) * 450,
        };
    }

    if let Some(c) = company {
        let ticker = c.ticker.as_deref().unwrap_or("CORP");
        let title = format!("Market Surge: {} ({ticker})", c.name);
        let inciting = format!(
            "{} [{ticker}] holds ${} in treasury while {} neighbors carry heavy debt.",
            c.name, c.treasury, indebted
        );
        let rising = format!(
            "With {} parcel(s) on the market, supply bottlenecks are driving Main Street bids higher.",
            foreclosed
        );
        let climax = format!(
            "Supply {}, buy into [{ticker}], or outbid them on the open street before Day {}.",
            c.name,
            day + 2
        );
        return EmergentStoryArc {
            arc_id: arc_seed,
            title,
            inciting_beat: inciting,
            rising_beat: rising,
            climax_beat: climax,
            featured_org: Some(c.name.clone()),
            reward_cash: 900 + (foreclosed as i64) * 150,
        };
    }

    let title = if storm_incoming {
        format!("Day {} Storm Scramble", day)
    } else {
        format!("Day {} Main Street Squeeze", day)
    };
    let inciting = format!(
        "{} residents owe debt across {} open property listings.",
        indebted, foreclosed
    );
    let rising = pick(
        &[
            "Shopkeepers are scrambling for raw timber, stone, and scrap before prices jump.",
            "Neighbors are trading rumors at park benches about who will buy the empty lots.",
            "Officers are watching Main Street closely after recent late-night break-ins.",
        ],
        arc_seed,
        102,
    )
    .to_string();
    let climax = if storm_incoming {
        "Stockpile supplies, lock down your deeds, and get underground before the sky breaks.".to_string()
    } else {
        "Corner a parcel, incorporate a company, or rally allies before the market shifts.".to_string()
    };
    EmergentStoryArc {
        arc_id: arc_seed,
        title,
        inciting_beat: inciting,
        rising_beat: rising,
        climax_beat: climax,
        featured_org: None,
        reward_cash: 750 + (indebted as i64) * 100,
    }
}

/// Compose a warm, personal greeting callback from shared memories, active town
/// rituals, and the speaker's hobby (`Utopia Systems 1`).
pub fn compose_memory_greeting(
    speaker_name: &str,
    memories: &[crate::flourishing::PersonalMemory],
    ritual: Option<crate::rituals::TownRitual>,
    hobby: crate::flourishing::CitizenHobby,
) -> String {
    if let Some(last) = memories.first() {
        let ritual_tail = ritual
            .map(|r| format!(" By the way, {}.", crate::rituals::flavor_line(r)))
            .unwrap_or_default();
        return format!(
            "Good to see you again! I still remember when we {}.{} ({speaker_name})",
            last.note, ritual_tail
        );
    }
    if let Some(r) = ritual {
        return format!(
            "Hey neighbor, {}! I'm out here {} today.",
            crate::rituals::flavor_line(r),
            hobby.label()
        );
    }
    format!(
        "Lovely day in Topside! I was just {} before heading back to the Plaza.",
        hobby.label()
    )
}

/// Flavor any composed speech line with the speaker's sharp traits and optional 7-day
/// history tie memory (`NPC-Individuality 1`). Works identically for every citizen.
pub fn apply_individual_voice(
    line: &str,
    profile: &crate::actor::IndividualityProfile,
    history_tie: Option<&str>,
    seed: u64,
) -> String {
    use crate::actor::SharpTrait;
    let tag = if profile.has_trait(SharpTrait::Gossip) {
        pick(
            &[
                "Keep this between us, though.",
                "Heard half the plaza talking about it already.",
                "You did not hear that from me.",
            ],
            seed,
            101,
        )
    } else if profile.has_trait(SharpTrait::Skeptic) {
        pick(
            &[
                "Something about the numbers never quite adds up.",
                "I will believe it when I see it with my own eyes.",
                "Too quiet around here if you ask me.",
            ],
            seed,
            102,
        )
    } else if profile.has_trait(SharpTrait::Protector) {
        pick(
            &[
                "Look out for your neighbors today.",
                "Sing out if anybody gives you trouble.",
                "We keep this street safe together.",
            ],
            seed,
            103,
        )
    } else if profile.has_trait(SharpTrait::Frugal) || profile.has_trait(SharpTrait::Hoarder) {
        pick(
            &[
                "Every bolt and canned peach counts.",
                "Save what you can while shelves are full.",
                "Prices never stay friendly for long.",
            ],
            seed,
            104,
        )
    } else if profile.has_trait(SharpTrait::EarlyRiser) {
        pick(
            &[
                "Best hours are right after dawn.",
                "Already had two cups before sunrise.",
            ],
            seed,
            105,
        )
    } else if profile.has_trait(SharpTrait::NightOwl) {
        pick(
            &[
                "Town only really breathes after sundown.",
                "Still waking up, honestly.",
            ],
            seed,
            106,
        )
    } else if profile.has_trait(SharpTrait::HotHeaded) {
        pick(
            &[
                "Do not waste my time with nonsense.",
                "Say what you mean and move on.",
            ],
            seed,
            107,
        )
    } else {
        pick(
            &[
                "Take it steady out there.",
                "Good to see a familiar face.",
            ],
            seed,
            108,
        )
    };

    match history_tie {
        Some(tie) if !tie.is_empty() => format!("{line} {tag} ({tie})"),
        _ => format!("{line} {tag}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialogue_grammar_varies_by_tone_context_and_seed() {
        let mut p_bold = Personality::default();
        p_bold.axes[Axis::Courage as usize] = 0.9;
        p_bold.axes[Axis::Fear as usize] = 0.1;
        assert_eq!(SpeakerTone::from_persona(&p_bold, 0.8), SpeakerTone::Bold);

        let mut p_nervous = Personality::default();
        p_nervous.axes[Axis::Fear as usize] = 0.85;
        assert_eq!(SpeakerTone::from_persona(&p_nervous, 0.7), SpeakerTone::Nervous);

        let ctx_calm = WorldContext { sim_hour: 10, storm_warning: false, pleasure: 0.8, town_unrest: 0.1 };
        let ctx_storm = WorldContext { sim_hour: 19, storm_warning: true, pleasure: 0.4, town_unrest: 0.6 };

        let greet = compose_line(
            &SpeechIntent::SocialGreeting { listener_name: "Mae".to_string(), affinity: 2 },
            SpeakerTone::Warm,
            &ctx_calm,
            42,
        );
        assert!(greet.contains("Mae"));
        assert!(!greet.is_empty());

        let halt_unarmed = compose_line(
            &SpeechIntent::PoliceHalt { officer_name: "Pearl".to_string(), stars: 1, suspect_armed: false },
            SpeakerTone::Formal,
            &ctx_calm,
            7,
        );
        let halt_armed = compose_line(
            &SpeechIntent::PoliceHalt { officer_name: "Pearl".to_string(), stars: 3, suspect_armed: true },
            SpeakerTone::Bold,
            &ctx_storm,
            7,
        );
        assert!(halt_unarmed.contains("Pearl"));
        assert_ne!(halt_unarmed, halt_armed);
    }

    #[test]
    fn emergent_story_arc_reflects_live_orgs_and_storms() {
        let finances = NpcFinanceLedger::default();
        let props = PropertyLedger::default();
        let mut orgs = OrganizationLedger::default();
        let mut prices = std::collections::BTreeMap::new();
        orgs.found(42, OrgKind::Gang, "Downtown", 1, Some(5), 5_000, &mut prices);
        let arc = generate_story_arc_from_world(42, 3, &finances, &props, &orgs, true);
        assert!(arc.title.contains("Turf Flashpoint"));
        assert!(arc.featured_org.is_some());
        assert!(arc.climax_beat.contains("storm"));
    }

    #[test]
    fn individual_voice_differentiates_citizens_and_weaves_history_ties() {
        let p1 = Personality::seed(crate::actor::ActorId(1), 99);
        let p2 = Personality::seed(crate::actor::ActorId(17), 99);
        let prof1 = crate::actor::IndividualityProfile::derive(crate::actor::ActorId(1), 99, &p1);
        let prof2 = crate::actor::IndividualityProfile::derive(crate::actor::ActorId(17), 99, &p2);
        let v1 = apply_individual_voice("Morning!", &prof1, Some("worked beside you on day 3"), 11);
        let v2 = apply_individual_voice("Morning!", &prof2, None, 29);
        assert!(v1.contains("worked beside you on day 3"));
        assert_ne!(v1, v2);
    }
}

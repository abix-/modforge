# Sophia: readiness and scope

[Research index](abiotic-factor.md)

Open and finished work is the todo on the `abioticfactor-mod` page in onelog.

## Sophia readiness: playing alongside the human

Updated 2026-09-13. This is the single readiness table for Sophia. Scores are
engineering assessments of demonstrated capability against each row's done
condition, not percentages, time estimates or a claim that the latest source
is deployed. 0 = no working capability established; 1-2 = intent/research;
3-4 = partial implementation; 5-6 = limited live proof; 7-8 = broad live proof;
9 = acceptance met with extended play pending; 10 = acceptance met repeatedly
in normal play. No overall average: strong combat cannot compensate for missing
resource collection or unresolved crashes.

Evidence: [current NPC body and design](npc-ai.md#current-custom-npc-type),
[control acceptance and limitations](npc-ai.md#ui-and-acceptance), and
[shared ownership and future work](npc-ai.md#shared-code-and-role-boundaries).
Earlier live results are retained below, but the latest damage observer and
friend filter still need live regression. Six shared decision tests and the
mod build pass; that does not establish full gameplay readiness.

| Category | Score | Current evidence / gap | Done when |
|---|---:|---|---|
| Join you in the world | 6/10 | Custom base-derived NPC spawn, replacement and destruction/GC/recreation passed; broader lifecycle reliability remains open | She joins beside you with one valid body and controller, repeatedly without duplicates or crashes |
| Be on your team | 6/10 | Copied faction and native friendship passed; latest friend-filter regression pending | She consistently distinguishes allies from enemies and never deliberately selects teammates as combat targets |
| Follow and keep up | 6/10 | Following and doubled walk speed observed; unrestricted travel and obstacle recovery unproven | She keeps the chosen distance across normal travel, resumes after combat and handles or reports blocked routes without wandering away |
| Hold, recall and pursuit limits | 6/10 | Fixed post, recall and chase-limit scenarios passed on earlier implementation | Hold stays fixed; recall ends pursuit; distance and timeout limits reliably return her to the current assignment |
| See and identify threats | 6/10 | Earlier native sight acquired a Pest; custom-body aggressive regression remains unresolved in the multi-level test location | Real perceived threats drive decisions; friends and fixtures are excluded; hearing and lost-sight behavior are verified |
| Fight with melee | 6/10 | User observed Pest/Exor fights; attributed native Sharp knife damage passed | She repeatedly approaches, hits and finishes reachable enemies, then resumes her assignment without operator setup |
| Passive, defensive and aggressive behavior | 5/10 | Custom-body Passive, explicit Attack, native-event self-defense and Recall passed; human protection is blocked by dead human and aggressive regression remains open | Passive ignores attacks, defensive protects self/designated player and aggressive engages perceived enemies, including multiple attackers and recall |
| In-game commands and status | 4/10 | UI exists and command API scenarios passed; visible panel not verified | You can join, assign, change stance, attack, recall and read blocked/dead status through the normal UI without diagnostic commands |
| Selection and groups | 4/10 | Group resolution tested; one named AI tested live | Selected/all/group commands affect only eligible AI players, tested with multiple bodies; future enemies reject human crew commands |
| Doors and world traversal | 2/10 | Native door capability identified; current body not accepted through closed doors | She opens permitted doors and navigates the routes needed to accompany you, with visible failure when passage is impossible |
| Explore independently | 3/10 | Earlier exploration prototype recorded visits; current assignments deliberately block the separate exploration loop | She chooses reachable unexplored destinations, travels and observes through the shared action path without conflicting movement |
| Collect and bring resources | 1/10 | Container travel and transfer milestones remain open | She reaches a resource/container, takes actual items and brings or deposits them at the assigned destination with exact counts |
| Own and manage inventory | 1/10 | NPC body does not yet have verified player-style item ownership | She holds, transfers and saves her own items without duplication or taking items from the human's save |
| Equip and maintain weapons fairly | 4/10 | Default knife mesh/socket and melee settings passed; ownership, swapping and durability absent | She equips owned weapons, swaps them correctly and applies the game's durability rules; ranged weapons consume real ammunition if enabled |
| Meet survival needs | 1/10 | Health participates in combat; hunger, thirst, fatigue and self-care remain unestablished | She recognizes needs and uses real food, water, rest and healing supplies to survive alongside you |
| Learn skills through play | 2/10 | Game progression research exists; Sophia's own skill progression is unimplemented | Her actions award her own XP and skills, persist correctly and affect her actual capabilities |
| Craft, build and station work | 0/10 | No working Sophia capability established; station assignments are future design | She performs assigned supported work through real game operations, consuming materials and retaining her assignment across interruptions |
| Participate in story and interactions | 1/10 | Intended scope recorded; progression ownership still needs research | Supported interactions and story triggers work for her without corrupting or silently substituting the human's progression |
| Remember observations | 4/10 | Profile, journal and seen records exist; current-body decision integration/restart proof remains incomplete | Observed knowledge survives restart and informs her decisions without granting knowledge she never acquired |
| Save and return as the same Sophia | 4/10 | Persona files and saved-order replacement exist; full character save identity is unresolved | Identity, knowledge, items and progression survive a game restart separately from the human's save |
| Recover from death | 4/10 | NPC replacement and restored orders passed; game-rule respawn/bed behavior is unimplemented | Death cleans up safely and respawn follows agreed game rules, preserving only the state those rules permit |
| Choose goals and adapt | 1/10 | Vision recorded; no accepted autonomous resource goals or experience-driven adaptation | She chooses useful goals from needs, assignments and remembered events, and changes decisions in response to outcomes |
| Stability during normal play | 3/10 | Targeted cleanup passed; historical crashes and last host-start disconnect remain unresolved | An extended ordinary session including travel, combat, death, replacement and restart completes without mod-caused crashes or orphaned actors |
| Later: persistent enemy AI player | 1/10 | Shared order code is role-neutral; enemy spawn, return and progression rules are future work | After Sophia's autonomy, an enemy reuses the same capabilities, retains encounter consequences and returns under agreed rules without accepting your commands |

Immediate priority: finish live acceptance of the latest combat/control changes
and resolve lifecycle failures. Then integrate exploration and real resource
collection. Later rows describe the agreed vision, not authorization to start
every feature at once. Keep scores here; use the onelog todo for individual tasks.

## Project scope

What this is (operator, 2026-09-13): a system for adding AI players to any
Unreal game. The engine-generic parts live in ueforge (the AI player join,
reflection, loops, behavior trees from descriptions, blackboard access,
function watching); the engine-agnostic parts in modforge (persona: a
persistent named character with identity, journal and memory on disk under
Modforge/<name>, existing across games). This mod holds only what is
Abiotic Factor: class names, world starts, the character's own calls, the
hand-off into the game's controller. Sophia is the first persistent named
character; Charles and others follow. Sessions are kept by name and every
op takes `player`; more than one AI player in the world at once is
supported by the code and not yet exercised live.

Current decision 2026-09-13: Sophia uses our custom class derived directly
from the NPC base, with explicit human rendering and the base controller.
Her faction is copied from the human before the first combat tick. Follow,
native knife damage, self-defense and replacement passed. The earlier Grunt
prototype established combat against Pest and Exor; custom-body Exor combat
has not been rerun. See npc-ai.md and the finished rows on the
`abioticfactor-mod` page in onelog.
Inventory, skills and player customization are deferred, not combat prerequisites.

Goal: play on Hard with scaled rewards, raise max skill level from 20 to 100.

Second goal: persistent AI players. Sophia is the first, currently an ally;
a recurring enemy follows after she operates independently. Both must reuse
identity, memory, perception and action capabilities, with different relationships
and goals. The long-term intent is a world that reacts to player actions and
retains consequences across encounters. See npc-ai.md for ownership and sequence.

An AI player lives in the same
world by the same rules as the human player. It knows the map layout and the
navigation mesh, but learns container contents and enemies only when it sees
them. Operator decision 2026-09-12: the AI player has no restrictions beyond
what breaks the game. Every action the human player can take, the AI player
can take, story triggers included. When it dies it respawns by the game's own
rules, and a bed it sleeps in moves its respawn point like anyone else's. It
levels its own skills by doing things. The next resource milestone is one AI
player that walks to a container and takes an item.

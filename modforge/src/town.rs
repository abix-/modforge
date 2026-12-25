//! A planned town (topside page topside-town, operator 2026-11-23: "it
//! actually feels like a planned out city, right? Or a planned out town"),
//! laid out as a small town's grid plat is: a main street through the
//! middle with its lots either side, a residential street either side of
//! it with the houses on both its sides (the inner ones back to back with
//! main street's), cul-de-sacs off the residential streets' outer sides,
//! cross streets closing the blocks, and the edge of town along main
//! street past both ends. Laid out as data from a def and a seed; the world
//! lays the streets as road and places what stands on each lot.

use std::collections::BTreeSet;

use glam::Vec2;

use crate::ground::tile_hash;
use crate::house::{
    HouseDef, bunker_offset, clothing, fixtures, heating, home_spots, house, kitchen, quarters_for,
    storage, wiring,
};
use crate::layout::{Brief, RoomPiece};
use crate::path::Cell;
use crate::plan::PlanDef;
use crate::structure::StructureDef;
use crate::walk::{cell_of, centre};

const TOWN_SALT: u64 = 0x70_3E_00;

/// How a town is laid out. Sizes are metres.
#[derive(Clone, Debug, PartialEq)]
pub struct TownDef {
    /// How many houses the town has (operator, 2026-11-23: "let's just
    /// start with 50 houses").
    pub houses: u32,
    /// A house lot: its width along its street, its depth back from it.
    pub lot: Vec2,
    /// A street's width.
    pub street: f32,
    /// Main street's lots on each side, and their size.
    pub main_lots: u32,
    pub main_lot: Vec2,
    /// How many cul-de-sacs, rolled in this range, and the houses on each
    /// side of one's street (one more stands at its end).
    pub cul_de_sacs: (u32, u32),
    pub cul_de_sac_lots: u32,
    /// The edge of town: lots on each side of main street at each end,
    /// and their size.
    pub edge_lots: u32,
    pub edge_lot: Vec2,
    /// The house every house lot stands.
    pub house: HouseDef,
    /// Who lives in the houses with no bunker: an actor def, and how many
    /// a house, fewest and most.
    pub residents: (String, (u32, u32)),
    /// The town's places, each standing on a lot of its part
    /// (topside-town "What the town has").
    pub places: Vec<PlanDef>,
    /// How many tiers the map has, and each kind of place's usual tier
    /// by its name ("house", a plan's name); one not named is tier 1
    /// (topside-town "Tiers").
    pub tiers: u32,
    pub usual_tiers: Vec<(String, u32)>,
    /// The room pieces places are laid out from, and each kind of place's
    /// brief by tier (`layout`; topside todo "Places rolled"). A house
    /// whose tier has a brief is laid out from the pieces, unless a
    /// bunker is under it; a house with none is `house`.
    pub pieces: Vec<RoomPiece>,
    pub briefs: Vec<Brief>,
    /// A house of this tier or above is boarded up and held by armed
    /// people (topside-town "Tiers": "if it's a tier 6 enemy house, maybe
    /// it's all boarded up... and there's people with guns inside"); none
    /// for a town with no such houses.
    pub boarded: Option<Boarded>,
    /// Every this many metres a lot stands out from the town's middle,
    /// its usual tier is one higher, so the town grows harder the farther
    /// out one goes (topside todo Tier 4, operator 2026-11-24: "my
    /// favorite, I think it was Icarus difficulty, right? It gets harder
    /// the closer you get to the sun"); 0 for none.
    pub tier_every: f32,
}

/// A boarded house: the least tier boarded, and who holds it, by actor
/// def.
#[derive(Clone, Debug, PartialEq)]
pub struct Boarded {
    pub tier: u32,
    pub who: String,
}

/// A rolled (laid-out) house's world-space wiring, front door, driveway,
/// safe, mailbox, and optional living-room couch (Places rolled).
#[derive(Clone, Debug, PartialEq)]
pub struct RolledHouse {
    pub lot: usize,
    pub front_door: Vec2,
    pub driveway: Vec2,
    pub breaker: glam::Vec3,
    pub rooms: Vec<(glam::Vec3, glam::Vec3)>,
    pub safe: glam::Vec3,
    pub mailbox: Vec2,
    pub couch: Option<glam::Vec3>,
}

/// Which part of the town a lot or street is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    Plaza,
    MainStreet,
    Residential,
    CulDeSac,
    Edge,
}

/// One lot: where its middle is, its size (width along its street, depth
/// back from it), the way its front faces (toward its street, a unit
/// vector), and whether a house stands on it (a residential lot left over
/// is empty).
#[derive(Clone, Debug, PartialEq)]
pub struct Lot {
    pub part: Part,
    pub at: Vec2,
    pub size: Vec2,
    pub front: Vec2,
    pub house: bool,
}

impl Lot {
    /// Whether `p` is on the lot.
    pub fn covers(&self, p: Vec2) -> bool {
        let d = p - self.at;
        d.dot(self.front.perp()).abs() <= self.size.x / 2.0
            && d.dot(self.front).abs() <= self.size.y / 2.0
    }
}

/// One straight street, from end to end, its width.
#[derive(Clone, Debug, PartialEq)]
pub struct Street {
    pub part: Part,
    pub from: Vec2,
    pub to: Vec2,
    pub width: f32,
}

/// A residential driveway strip from a house's garage/front apron to its street.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrivewaySpec {
    pub lot_idx: usize,
    pub tier: u32,
    pub center: Vec2,
    pub front: Vec2,
    pub width: f32,
    pub length: f32,
    pub surface: crate::ground::Ground,
    pub parking_spot: Vec2,
}

/// One exterior doorway opening on a built lot (house or commercial place).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExteriorDoorway {
    pub lot_idx: usize,
    pub pos: Vec2,
    pub outward: Vec2,
    pub width: f32,
}

fn driveway_tier_style(tier: u32) -> (crate::ground::Ground, f32) {
    match tier {
        0 => (crate::ground::Ground::Dirt, 3.2),
        1 => (crate::ground::Ground::Road, 3.6),
        2 => (crate::ground::Ground::Sidewalk, 4.2),
        _ => (crate::ground::Ground::Plaza, 5.4),
    }
}

/// Inputs of the generated town. The terrain seed can change independently
/// and also selects storefront stock and services.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TownLayout {
    pub terrain: u64,
    pub run: u64,
    pub bunkers: u32,
    pub shuffles: u32,
    pub wipes: u32,
}

impl TownLayout {
    pub fn shuffled_from(self, old: Self) -> bool {
        self.shuffles > old.shuffles
            && Self {
                shuffles: old.shuffles,
                ..self
            } == old
    }
}

/// A town laid out: its streets, the turning circles at its cul-de-sacs'
/// ends (a middle and a radius), its lots, and every tile its streets lie
/// on.
#[derive(Clone, Debug, PartialEq)]
pub struct Town {
    pub streets: Vec<Street>,
    pub turnarounds: Vec<(Vec2, f32)>,
    pub lots: Vec<Lot>,
    street_tiles: BTreeSet<Cell>,
    plaza_center: Vec2,
    plaza_half: f32,
    plaza_tiles: BTreeSet<Cell>,
    bike_lanes: Vec<Street>,
    bike_lane_tiles: BTreeSet<Cell>,
    driveway_tiles: rustc_hash::FxHashMap<Cell, crate::ground::Ground>,
    walkway_tiles: rustc_hash::FxHashSet<Cell>,
    plaza_portals: Vec<(Vec2, Vec2)>,
    house: HouseDef,
    seed: u64,
    layout: TownLayout,
    /// The house lots over a bunker, the first the home one.
    over: Vec<usize>,
    residents: (String, (u32, u32)),
    /// The places standing, each by its lot (`places`).
    places: Vec<(usize, PlanDef)>,
    tiers: u32,
    usual_tiers: Vec<(String, u32)>,
    pieces: Vec<RoomPiece>,
    briefs: Vec<Brief>,
    boarded: Option<Boarded>,
    tier_every: f32,
    /// A house lot's width and depth, so a laid out house stays on it.
    lot: Vec2,
}

impl Street {
    fn nearest(&self, p: Vec2) -> Vec2 {
        let d = self.to - self.from;
        self.from
            + d * ((p - self.from).dot(d) / d.length_squared().max(f32::EPSILON)).clamp(0.0, 1.0)
    }
}

impl Town {
    pub fn layout(&self, terrain: u64) -> TownLayout {
        TownLayout {
            terrain,
            ..self.layout
        }
    }

    pub const CYCLE_RADIUS: f32 = 16.0;

    /// Follow the painted line when riding along it. Crossing or turning off
    /// a lane remains under the rider's control, including at intersections.
    pub fn cycle_velocity(&self, p: Vec2, input: Vec2) -> Vec2 {
        let forward = input.normalize_or_zero();
        let mut best = 0.72;
        let mut result = input;
        for lane in &self.bike_lanes {
            let offset = lane.nearest(p) - p;
            if offset.length_squared() > 1.5 * 1.5 {
                continue;
            }
            let axis = (lane.to - lane.from).normalize_or_zero();
            let dot = axis.dot(forward);
            if dot.abs() <= best {
                continue;
            }
            best = dot.abs();
            let lateral = offset - axis * offset.dot(axis);
            result = (axis * dot.signum() + lateral * 0.55).normalize_or_zero() * input.length();
        }
        result
    }

    /// A car already inside after a load can leave, but cannot drive deeper.
    pub fn car_destination(&self, from: Vec2, to: Vec2) -> Vec2 {
        let d = from - self.plaza_center;
        let axis = if d.x.abs() > d.y.abs() {
            Vec2::X * d.x.signum()
        } else {
            Vec2::Y * d.y.signum()
        };
        let limit = (self.plaza_half + 1.5).min(d.dot(axis));
        to + axis * (limit - (to - self.plaza_center).dot(axis)).max(0.0)
    }

    /// Connect a park or public apron to the nearest unobstructed lane.
    pub fn connect_cycle_stop(&mut self, stop: Vec2) {
        let mut options: Vec<_> = self.bike_lanes.iter().map(|s| s.nearest(stop)).collect();
        options.sort_by(|a, b| {
            a.distance_squared(stop)
                .total_cmp(&b.distance_squared(stop))
        });
        for from in options {
            let steps = (from.distance(stop) * 2.0).ceil().max(1.0) as usize;
            if (0..=steps).any(|i| {
                let p = from.lerp(stop, i as f32 / steps as f32);
                self.lots
                    .iter()
                    .any(|lot| lot.covers(p) && !lot.covers(stop))
                    || self.inside_any_building(p, 0.6)
            }) {
                continue;
            }
            self.bike_lanes.push(Street {
                part: Part::Residential,
                from,
                to: stop,
                width: 2.0,
            });
            self.bike_lane_tiles = self.lay_bike_lanes();
            break;
        }
    }

    /// The town `def` lays out from `seed`, with `bunkers` of its houses
    /// over a bunker, placed so the first bunker, under the house nearest
    /// the town's middle, is at `home`. The same every time for a seed.
    pub fn around(def: &TownDef, home: Vec2, seed: u64, bunkers: u32) -> Self {
        let roll = |k: u64| tile_hash(seed, (0, 0), TOWN_SALT + k);
        let s = def.street.max(6.0);
        let (w, d) = (def.lot.x, def.lot.y);
        let rot_q = |q: u32, p: Vec2| (0..q % 4).fold(p, |acc, _| Vec2::new(-acc.y, acc.x));

        let mut lots = Vec::new();
        let mut streets = Vec::new();
        let turnarounds = Vec::new();
        let mut bike_lanes = Vec::new();
        let mut plaza_portals = Vec::new();

        // Ring 1. Car-Free Central Cobblestone Plaza (`Part::Plaza`, 40m x 40m
        // square with ~36m open core inside storefront patios) framed by 8 tight
        // shoulder-to-shoulder inward-facing storefronts and 4 offset pinwheel portals.
        let plaza_half = 20.0_f32;
        let plaza_lot = Vec2::new(24.0, 22.0);
        let lot_step = w.max(25.0);
        let ring_r = if lot_step > 20.5 {
            186.0_f32
        } else {
            168.0_f32
        };
        let portal_end = 44.0_f32;

        for q in 0..4u32 {
            // Pinwheel corner portal (car-free cobblestone corridor from 20..44m)
            plaza_portals.push((
                rot_q(q, Vec2::new(-Self::CYCLE_RADIUS, plaza_half)),
                rot_q(q, Vec2::new(0.0, -1.0)),
            ));

            // 2 shoulder-to-shoulder inward-facing Plaza storefronts per edge (8 total)
            for cx in [0.0_f32, 24.0_f32] {
                lots.push(Lot {
                    part: Part::Plaza,
                    at: rot_q(q, Vec2::new(cx, plaza_half + plaza_lot.y * 0.5)),
                    size: plaza_lot,
                    front: rot_q(q, Vec2::new(0.0, -1.0)),
                    house: false,
                });
            }

            // Ring 2 converging radial avenue (cars stop at 44m; cobbles + bike lane enter Plaza)
            streets.push(Street {
                part: Part::MainStreet,
                from: rot_q(q, Vec2::new(-Self::CYCLE_RADIUS, portal_end)),
                to: rot_q(q, Vec2::new(-Self::CYCLE_RADIUS, ring_r)),
                width: s,
            });
            // Continuous 2.0m terracotta bike lane running right into the Plaza entrance
            bike_lanes.push(Street {
                part: Part::Plaza,
                from: rot_q(q, Vec2::new(-Self::CYCLE_RADIUS, Self::CYCLE_RADIUS)),
                to: rot_q(q, Vec2::new(-Self::CYCLE_RADIUS, ring_r)),
                width: 2.0,
            });
            for radius in [Self::CYCLE_RADIUS, ring_r] {
                bike_lanes.push(Street {
                    part: Part::Plaza,
                    from: rot_q(q, Vec2::new(-radius, radius)),
                    to: rot_q(q, Vec2::new(radius, radius)),
                    width: 2.0,
                });
            }
            bike_lanes.push(Street {
                part: Part::Residential,
                from: rot_q(q, Vec2::new(-Self::CYCLE_RADIUS, 92.0)),
                to: rot_q(q, Vec2::new(ring_r, 92.0)),
                width: 2.0,
            });

            // Leafy Ring 2 residential collector street across the quadrant + connecting bike lane
            streets.push(Street {
                part: Part::Residential,
                from: rot_q(q, Vec2::new(-Self::CYCLE_RADIUS, 92.0)),
                to: rot_q(q, Vec2::new(ring_r, 92.0)),
                width: s,
            });

            // Inner quadrant civic/commercial overflow lot (4 total across the 4 quadrants)
            lots.push(Lot {
                part: Part::MainStreet,
                at: rot_q(q, Vec2::new(2.0, 65.0)),
                size: Vec2::new(20.0, 26.0),
                front: rot_q(q, Vec2::new(0.0, 1.0)),
                house: false,
            });

            // Suburban Ring 2 residential lots flanking the collector street with >= 5m side yards
            // and 10..12m front driveways from building wall to street curb.
            let south_x0 = 14.0 + lot_step * 0.5;
            for k in 0..5 {
                let cx = south_x0 + k as f32 * lot_step;
                lots.push(Lot {
                    part: Part::Residential,
                    at: rot_q(q, Vec2::new(cx, 65.0)),
                    size: Vec2::new(w, d),
                    front: rot_q(q, Vec2::new(0.0, 1.0)),
                    house: true,
                });
            }
            let north_x0 = -10.0 + lot_step * 0.5;
            for k in 0..6 {
                let cx = north_x0 + k as f32 * lot_step;
                lots.push(Lot {
                    part: Part::Residential,
                    at: rot_q(q, Vec2::new(cx, 119.0)),
                    size: Vec2::new(w, d),
                    front: rot_q(q, Vec2::new(0.0, -1.0)),
                    house: true,
                });
            }

            // Ring 3 Outer Car Ring Road segment + 4 spacious Edge lots outside it (16 total)
            streets.push(Street {
                part: Part::Edge,
                from: rot_q(q, Vec2::new(-ring_r, ring_r)),
                to: rot_q(q, Vec2::new(ring_r, ring_r)),
                width: s,
            });
            let edge_y = ring_r + s * 0.5 + def.edge_lot.y * 0.5;
            for cx in [-60.0_f32, -20.0, 20.0, 60.0] {
                lots.push(Lot {
                    part: Part::Edge,
                    at: rot_q(q, Vec2::new(cx, edge_y)),
                    size: def.edge_lot,
                    front: rot_q(q, Vec2::new(0.0, -1.0)),
                    house: false,
                });
            }
        }

        // More house lots than houses: leave the rolled spare lots open as green pocket parks.
        let mut spare: Vec<(u64, usize)> = lots
            .iter()
            .enumerate()
            .filter(|(_, l)| l.part == Part::Residential)
            .map(|(i, _)| (roll(100 + i as u64), i))
            .collect();
        spare.sort();
        let built = lots.iter().filter(|l| l.house).count();
        for (_, i) in spare
            .into_iter()
            .take(built.saturating_sub(def.houses as usize))
        {
            lots[i].house = false;
        }

        // Turned a rolled quarter, then placed around home.
        let turns = roll(99) % 4;
        let turn = |p: Vec2| (0..turns).fold(p, |p, _| Vec2::new(-p.y, p.x));
        for l in &mut lots {
            l.at = turn(l.at);
            l.front = turn(l.front);
        }
        for st in &mut streets {
            st.from = turn(st.from);
            st.to = turn(st.to);
        }
        for bl in &mut bike_lanes {
            bl.from = turn(bl.from);
            bl.to = turn(bl.to);
        }
        for (pos, dir) in &mut plaza_portals {
            *pos = turn(*pos);
            *dir = turn(*dir);
        }
        let mut plaza_center = turn(Vec2::ZERO);

        // The bunkers: `bunkers` of the houses stand over one, the first the house
        // nearest the town's middle facing +Y (unturned plan).
        let facing: Vec<usize> = {
            let up: Vec<usize> = (0..lots.len())
                .filter(|&i| lots[i].house && lots[i].front == Vec2::Y)
                .collect();
            if up.is_empty() {
                (0..lots.len()).filter(|&i| lots[i].house).collect()
            } else {
                up
            }
        };
        let mut over: Vec<usize> = Vec::new();
        if let Some(&first) = facing
            .iter()
            .min_by(|&&a, &&b| lots[a].at.length().total_cmp(&lots[b].at.length()))
        {
            over.push(first);
            let mut rest: Vec<(u64, usize)> = facing
                .iter()
                .filter(|&&i| i != first)
                .map(|&i| (roll(200 + i as u64), i))
                .collect();
            rest.sort();
            over.extend(
                rest.into_iter()
                    .take(bunkers.saturating_sub(1) as usize)
                    .map(|(_, i)| i),
            );
        }
        let middle = over.first().map_or(Vec2::ZERO, |&i| {
            let off =
                (0..quarters_for(lots[i].front)).fold(bunker_offset(), |p, _| Vec2::new(-p.y, p.x));
            lots[i].at + off
        });
        let shift = (home - middle).round();
        for l in &mut lots {
            l.at += shift;
        }
        for st in &mut streets {
            st.from += shift;
            st.to += shift;
        }
        for bl in &mut bike_lanes {
            bl.from += shift;
            bl.to += shift;
        }
        for (pos, _) in &mut plaza_portals {
            *pos += shift;
        }
        plaza_center += shift;

        let mut town = Self {
            streets,
            turnarounds,
            lots,
            street_tiles: BTreeSet::new(),
            plaza_center,
            plaza_half,
            plaza_tiles: BTreeSet::new(),
            bike_lanes,
            bike_lane_tiles: BTreeSet::new(),
            driveway_tiles: rustc_hash::FxHashMap::default(),
            walkway_tiles: rustc_hash::FxHashSet::default(),
            plaza_portals,
            house: def.house.clone(),
            seed,
            layout: TownLayout {
                terrain: seed,
                run: seed,
                bunkers,
                shuffles: 0,
                wipes: 0,
            },
            over,
            residents: def.residents.clone(),
            places: Vec::new(),
            tiers: def.tiers,
            usual_tiers: def.usual_tiers.clone(),
            pieces: def.pieces.clone(),
            briefs: def.briefs.clone(),
            boarded: def.boarded.clone(),
            tier_every: def.tier_every,
            lot: def.lot,
        };
        town.street_tiles = town.lay_streets();
        town.plaza_tiles = town.lay_plaza();
        town.bike_lane_tiles = town.lay_bike_lanes();

        // Assign places: core social/civic storefronts hug the 8 Part::Plaza lots,
        // remaining central places sit on the 4 inner avenue MainStreet lots, and
        // edge/auto-service venues (gas station, mechanic's garage, farms, utilities)
        // sit cleanly on Ring 3 Outer Ring Road Edge lots.
        let mut free: Vec<usize> = (0..town.lots.len())
            .filter(|&i| !town.lots[i].house)
            .collect();
        let plaza_priority = [
            "cafe",
            "diner",
            "bar",
            "grocery store",
            "town hall",
            "church",
            "clinic",
            "hardware store",
        ];
        let mut ordered_places: Vec<&PlanDef> = def.places.iter().collect();
        ordered_places.sort_by_key(|p| {
            plaza_priority
                .iter()
                .position(|&name| name == p.name)
                .unwrap_or(100)
        });
        for plan in ordered_places {
            let is_ring3 =
                plan.edge || plan.name == "gas station" || plan.name == "mechanic's garage";
            let picked = if is_ring3 {
                free.iter().position(|&i| town.lots[i].part == Part::Edge)
            } else {
                free.iter()
                    .position(|&i| town.lots[i].part == Part::Plaza)
                    .or_else(|| {
                        free.iter()
                            .position(|&i| town.lots[i].part == Part::MainStreet)
                    })
            };
            if let Some(k) = picked {
                town.places.push((free.remove(k), plan.clone()));
            }
        }
        town.driveway_tiles = town.lay_driveways();
        town.walkway_tiles = town.lay_walkways();
        town
    }

    /// The same town with its places moved about `times` times (topside
    /// The town after `wipes` wiping storms (topside todo Town 6: "what's
    /// on top of the bunkers... later that's going to change"): its
    /// streets, lots and bunkers stay, and what stands on every lot is
    /// rolled anew, its tier, its house and who lives there, the house
    /// over each bunker too.
    pub fn rerolled(mut self, wipes: u32) -> Self {
        if wipes > 0 {
            self.layout.wipes = wipes;
            self.seed = tile_hash(self.seed, (wipes as i32, 0), TOWN_SALT + 0x5B);
            self.driveway_tiles = self.lay_driveways();
            self.walkway_tiles = self.lay_walkways();
        }
        self
    }

    /// todo "Storm effect 2", the shuffle storm: the same town, the map
    /// wrong): each time, the places of one part (main street's, the
    /// edge's) trade lots among themselves, rolled from the town's seed.
    /// The houses and the bunkers under them stay.
    pub fn shuffled(mut self, times: u32) -> Self {
        self.layout.shuffles = self.layout.shuffles.saturating_add(times);
        for time in 0..times {
            for part in [Part::Plaza, Part::MainStreet, Part::Edge] {
                let mut lots: Vec<usize> = self
                    .places
                    .iter()
                    .map(|(lot, _)| *lot)
                    .filter(|&i| self.lots[i].part == part)
                    .collect();
                // Fisher-Yates, each pick rolled from the seed and the time.
                for k in (1..lots.len()).rev() {
                    let j = (tile_hash(self.seed, (k as i32, time as i32), TOWN_SALT + 0x5A)
                        % (k as u64 + 1)) as usize;
                    lots.swap(k, j);
                }
                let mut next = lots.into_iter();
                for (lot, _) in self
                    .places
                    .iter_mut()
                    .filter(|(lot, _)| self.lots[*lot].part == part)
                {
                    if let Some(to) = next.next() {
                        *lot = to;
                    }
                }
            }
        }
        if times > 0 {
            self.driveway_tiles = self.lay_driveways();
            self.walkway_tiles = self.lay_walkways();
        }
        self
    }

    /// The places standing in the town (topside-town "What the town
    /// has"), each by its lot.
    pub fn places(&self) -> &[(usize, PlanDef)] {
        &self.places
    }

    /// The place standing on lot `i`, if one does.
    pub fn place_on(&self, i: usize) -> Option<StructureDef> {
        let (_, plan) = self.places.iter().find(|(lot, _)| *lot == i)?;
        let seed = tile_hash(self.seed, (i as i32, 1), TOWN_SALT + 0x41);
        Some(crate::plan::build(plan, self.lots[i].front, seed))
    }

    /// Generative socio-economic neighborhood wealth bias (`0..=4`) for lot `i`:
    /// divides the town into distinct seeded districts (working-class modest
    /// blocks, middle-class suburbs, affluent cul-de-sacs & estates) so walking
    /// across town crosses visibly different neighborhoods and income levels.
    pub fn neighborhood_bias(&self, i: usize) -> u32 {
        let lot = &self.lots[i];
        let sector = (
            (lot.at.x / 75.0).floor() as i32,
            (lot.at.y / 75.0).floor() as i32,
        );
        let h = tile_hash(self.seed, sector, TOWN_SALT + 0x91);
        let district_tier = (h % 4) as u32; // 0 = modest, 1 = working, 2 = middle, 3 = affluent
        let part_bonus = match lot.part {
            Part::CulDeSac => 1,
            _ => 0,
        };
        district_tier + part_bonus
    }

    /// Every lot in town as a deeded parcel with exact world property-line
    /// bounds, neighborhood district name, income tier (`1..infinity`), and
    /// house vs commercial storefront kind (`modforge::property`).
    pub fn parcels(
        &self,
    ) -> Vec<(
        String,
        String,
        crate::property::PropertyKind,
        crate::property::ParcelBounds,
        u32,
    )> {
        let half_w = self.lot.x * 0.5;
        let half_d = self.lot.y * 0.5;
        self.lots
            .iter()
            .enumerate()
            .map(|(i, lot)| {
                let tier = self.tier_of(i);
                let front_x_dominant = lot.front.x.abs() >= lot.front.y.abs();
                let (hx, hz) = if front_x_dominant {
                    (half_d, half_w)
                } else {
                    (half_w, half_d)
                };
                let bounds = crate::property::ParcelBounds {
                    min_x: lot.at.x - hx,
                    min_z: lot.at.y - hz,
                    max_x: lot.at.x + hx,
                    max_z: lot.at.y + hz,
                };
                let district = match lot.part {
                    Part::Plaza => "central_plaza".to_string(),
                    Part::MainStreet => "main_street".to_string(),
                    Part::CulDeSac => format!("culdesac_t{}", self.neighborhood_bias(i) + 1),
                    Part::Edge => "town_edge".to_string(),
                    Part::Residential => format!("neighborhood_t{}", self.neighborhood_bias(i) + 1),
                };
                let (name, kind) = if lot.house {
                    (
                        format!("Lot #{} Residence", i + 1),
                        crate::property::PropertyKind::House,
                    )
                } else {
                    let place_name = self
                        .places
                        .iter()
                        .find(|(idx, _)| *idx == i)
                        .map_or("Commercial Lot", |(_, p)| p.name.as_str());
                    (
                        format!("Lot #{} ({})", i + 1, place_name),
                        crate::property::PropertyKind::Storefront,
                    )
                };
                (name, district, kind, bounds, tier)
            })
            .collect()
    }

    /// The tier of what stands on lot `i` (topside-town "Tiers"), rolled
    /// once from its kind's usual tier + its neighborhood's wealth bias +
    /// radial distance: the same every time for a seed, and another in another world.
    pub fn tier_of(&self, i: usize) -> u32 {
        let name = if self.lots[i].house {
            "house"
        } else {
            self.places
                .iter()
                .find(|(lot, _)| *lot == i)
                .map_or("", |(_, p)| p.name.as_str())
        };
        let usual = self
            .usual_tiers
            .iter()
            .find(|(n, _)| n == name)
            .map_or(1, |(_, t)| *t);
        let out = if self.tier_every > 0.0 {
            (self.lots[i].at.length() / self.tier_every) as u32
        } else {
            0
        };
        let neighborhood = if self.lots[i].house {
            self.neighborhood_bias(i)
        } else {
            0
        };
        crate::tier::roll(
            usual + out + neighborhood,
            self.tiers.max(6),
            tile_hash(self.seed, (i as i32, 2), TOWN_SALT + 0x71),
        )
    }

    /// Who holds the house on lot `i` when it is boarded up (`boarded`):
    /// a house at or above the boarded tier, not over a bunker.
    pub fn boarded_by(&self, i: usize) -> Option<&str> {
        let b = self.boarded.as_ref()?;
        (self.lots[i].house && !self.over.contains(&i) && self.tier_of(i) >= b.tier)
            .then_some(b.who.as_str())
    }

    /// The modifiers on what stands on lot `i` (topside-town "Tiers":
    /// "per building, per monument, per area"): its own, one building in
    /// six, and its area's, one part of the town in four (the parts:
    /// main street, the residential streets, the cul-de-sacs, the edge),
    /// so a whole area can be guarded. The odds are Claude's.
    pub fn modifiers_of(&self, i: usize) -> Vec<crate::tier::Modifier> {
        let part = self.lots[i].part as i32;
        let own = crate::tier::modifier(tile_hash(self.seed, (i as i32, 3), TOWN_SALT + 0x72), 6);
        let area = crate::tier::modifier(tile_hash(self.seed, (part, 4), TOWN_SALT + 0x73), 4);
        own.into_iter().chain(area).collect()
    }

    /// Where every place's things stand in 3D (x, height, z), each with its
    /// place's name. The laid out houses' things (`layout`), from their
    /// pieces (including upstairs rooms at their storey height), are among
    /// them, by the name "house".
    pub fn place_things(&self) -> Vec<(&str, String, glam::Vec3)> {
        let places = self.places.iter().flat_map(|(i, plan)| {
            let lot = &self.lots[*i];
            crate::plan::things_of(plan, lot.front)
                .into_iter()
                .map(move |(thing, at)| {
                    (
                        plan.name.as_str(),
                        thing.to_string(),
                        glam::Vec3::new(lot.at.x + at.x, at.y, lot.at.y + at.z),
                    )
                })
        });
        let houses = (0..self.lots.len())
            .filter_map(|i| self.rolled(i).map(|plan| (i, plan)))
            .flat_map(|(i, plan)| {
                let lot = &self.lots[i];
                crate::plan::things_of(&plan, lot.front)
                    .into_iter()
                    .map(|(thing, at)| {
                        (
                            "house",
                            thing.to_string(),
                            glam::Vec3::new(lot.at.x + at.x, at.y, lot.at.y + at.z),
                        )
                    })
                    .collect::<Vec<_>>()
            });
        places.chain(houses).collect()
    }

    /// Every tile whose middle lies on a street or a turning circle.
    fn lay_streets(&self) -> BTreeSet<Cell> {
        let mut out = BTreeSet::new();
        for st in &self.streets {
            let half = st.width / 2.0;
            let (lo, hi) = (
                cell_of(st.from.min(st.to) - half),
                cell_of(st.from.max(st.to) + half),
            );
            for y in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    let p = centre((x, y));
                    let along = st.to - st.from;
                    let t = ((p - st.from).dot(along) / along.length_squared().max(f32::EPSILON))
                        .clamp(0.0, 1.0);
                    if (st.from + along * t).distance(p) <= half {
                        out.insert((x, y));
                    }
                }
            }
        }
        for (at, radius) in &self.turnarounds {
            let (lo, hi) = (cell_of(*at - *radius), cell_of(*at + *radius));
            for y in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    if centre((x, y)).distance(*at) <= *radius {
                        out.insert((x, y));
                    }
                }
            }
        }
        out
    }

    /// Every tile inside the car-free central cobblestone Plaza and its 4
    /// car-free pedestrian corner portals (`Plaza Town 1`).
    fn lay_plaza(&self) -> BTreeSet<Cell> {
        let mut out = BTreeSet::new();
        let half = self.plaza_half;
        let (lo, hi) = (
            cell_of(self.plaza_center - half),
            cell_of(self.plaza_center + half),
        );
        for y in lo.1..=hi.1 {
            for x in lo.0..=hi.0 {
                let p = centre((x, y)) - self.plaza_center;
                if p.x.abs() <= half && p.y.abs() <= half {
                    out.insert((x, y));
                }
            }
        }
        // Car-free cobblestone portals connecting Plaza corners (20..44m) to converging avenues
        for &(portal_pos, inward_dir) in &self.plaza_portals {
            let outward = -inward_dir.normalize_or_zero();
            let from = portal_pos;
            let to = portal_pos + outward * 24.0;
            let half_w = 4.0;
            let (plo, phi) = (
                cell_of(from.min(to) - half_w),
                cell_of(from.max(to) + half_w),
            );
            for y in plo.1..=phi.1 {
                for x in plo.0..=phi.0 {
                    let p = centre((x, y));
                    let along = to - from;
                    let t = ((p - from).dot(along) / along.length_squared().max(f32::EPSILON))
                        .clamp(0.0, 1.0);
                    if (from + along * t).distance(p) <= half_w {
                        out.insert((x, y));
                    }
                }
            }
        }
        out
    }

    /// Every tile belonging to a dedicated terracotta bicycle lane (`Plaza Town 2`).
    fn lay_bike_lanes(&self) -> BTreeSet<Cell> {
        let mut out = BTreeSet::new();
        for bl in &self.bike_lanes {
            let half = bl.width * 0.5;
            let (lo, hi) = (
                cell_of(bl.from.min(bl.to) - half),
                cell_of(bl.from.max(bl.to) + half),
            );
            for y in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    let p = centre((x, y));
                    if bl.nearest(p).distance(p) <= half {
                        out.insert((x, y));
                    }
                }
            }
        }
        out
    }

    /// World center of the car-free cobblestone Plaza (`Plaza Town 1`).
    pub fn plaza_center(&self) -> Vec2 {
        self.plaza_center
    }

    /// Half-width of the square central Plaza (`20.0 m` -> `40 m x 40 m`).
    pub fn plaza_half(&self) -> f32 {
        self.plaza_half
    }

    /// The 4 converging Plaza corner entrances `(world_pos, inward_unit_dir)`.
    pub fn plaza_portals(&self) -> &[(Vec2, Vec2)] {
        &self.plaza_portals
    }

    /// Dedicated terracotta bike lane corridors radiating into the Plaza.
    pub fn bike_lanes(&self) -> &[Street] {
        &self.bike_lanes
    }

    /// Whether tile `t` is paved cobblestone inside the car-free central Plaza.
    pub fn is_plaza(&self, t: Cell) -> bool {
        self.plaza_tiles.contains(&t)
    }

    /// Whether tile `t` is part of a dedicated terracotta bicycle lane.
    pub fn is_bike_lane(&self, t: Cell) -> bool {
        self.bike_lane_tiles.contains(&t)
    }

    /// Whether a street lies on tile `t`.
    pub fn is_street(&self, t: Cell) -> bool {
        self.street_tiles.contains(&t)
    }

    /// Town Streets 1: Whether tile `t` is a concrete sidewalk immediately flanking
    /// a town street or turnaround (skipping street asphalt, Plaza, and bike lanes).
    pub fn is_sidewalk(&self, t: Cell) -> bool {
        if self.is_street(t) || self.is_plaza(t) || self.is_bike_lane(t) {
            return false;
        }
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                if dx.abs() + dy.abs() <= 2 && self.street_tiles.contains(&(t.0 + dx, t.1 + dy)) {
                    return true;
                }
            }
        }
        false
    }

    /// Town Streets 1: Snap a pedestrian coordinate near a street onto the adjacent curb
    /// sidewalk so calm townspeople walk logically along sidewalks instead of asphalt lanes.
    pub fn snap_to_sidewalk(&self, p: Vec2) -> Option<Vec2> {
        let mut best: Option<(f32, Vec2)> = None;
        for s in &self.streets {
            let ab = s.to - s.from;
            let len_sq = ab.length_squared();
            if len_sq < 1e-4 {
                continue;
            }
            let t = ((p - s.from).dot(ab) / len_sq).clamp(0.05, 0.95);
            let nearest = s.from + ab * t;
            let dist = p.distance(nearest);
            if dist <= s.width * 0.5 + 3.5 {
                let along = ab.normalize_or_zero();
                let side_dir = along.perp();
                let sign = if (p - nearest).dot(side_dir) >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let curb = nearest + side_dir * sign * (s.width * 0.5 + 1.1);
                if !self.on_any_street(curb, 0.15) {
                    if best.is_none_or(|(bd, _)| dist < bd) {
                        best = Some((dist, curb));
                    }
                }
            }
        }
        best.map(|(_, pos)| pos)
    }

    /// Town Streets 1: Right-hand vehicle lane segments `(start, end)` along every street
    /// (both directions) for logical autonomous NPC road traffic.
    pub fn vehicle_lane_waypoints(&self) -> Vec<(Vec2, Vec2)> {
        let mut lanes = Vec::new();
        for s in &self.streets {
            let ab = s.to - s.from;
            let len = ab.length();
            if len < 8.0 {
                continue;
            }
            let along = ab / len;
            let right = Vec2::new(-along.y, along.x);
            let offset = (s.width * 0.25).clamp(1.2, 2.6);
            lanes.push((s.from + right * offset, s.to + right * offset));
            lanes.push((s.to - right * offset, s.from - right * offset));
        }
        lanes
    }

    /// Real ground-floor exterior doorways across every built lot (houses and places).
    pub fn exterior_doorways(&self) -> Vec<ExteriorDoorway> {
        let mut out: Vec<ExteriorDoorway> = Vec::new();
        for (i, lot) in self.lots.iter().enumerate() {
            let def = if lot.house {
                Some(self.house_on(i))
            } else {
                self.place_on(i)
            };
            let Some(def) = def else {
                continue;
            };
            let ground_rooms: Vec<&crate::structure::RoomDef> = def
                .rooms
                .iter()
                .filter(|r| r.origin.y.abs() < 0.5)
                .collect();
            for room in &ground_rooms {
                for opening in room.openings.iter().filter(|o| o.door) {
                    let tiles = crate::structure::opening_tiles(room, opening);
                    let (Some(&(x0, z0)), Some(&(x1, z1))) = (tiles.first(), tiles.last()) else {
                        continue;
                    };
                    let door_local = Vec2::new((x0 + x1 + 1) as f32, (z0 + z1 + 1) as f32) * 0.5;
                    let out3 = opening.side.outward();
                    let out_2d = Vec2::new(out3.x, out3.z);
                    let probe = door_local + out_2d * 0.6;
                    let inside_any_room = ground_rooms.iter().any(|r| {
                        let hx = r.interior.x * 0.5 + 0.15;
                        let hz = r.interior.z * 0.5 + 0.15;
                        (probe.x - r.origin.x).abs() <= hx && (probe.y - r.origin.z).abs() <= hz
                    });
                    if inside_any_room {
                        continue;
                    }
                    let pos = lot.at + door_local;
                    if out
                        .iter()
                        .any(|e| e.lot_idx == i && e.pos.distance_squared(pos) < 0.25)
                    {
                        continue;
                    }
                    out.push(ExteriorDoorway {
                        lot_idx: i,
                        pos,
                        outward: out_2d,
                        width: opening.width,
                    });
                }
            }
        }
        out
    }

    /// Wealth-tiered residential driveways from every house lot to its street,
    /// coupled to the house's real ground-floor garage door opening when present.
    pub fn driveways(&self) -> Vec<DrivewaySpec> {
        let mut out = Vec::new();
        for (i, lot) in self.lots.iter().enumerate() {
            if !lot.house {
                continue;
            }
            let tier = self.tier_of(i);
            let front = lot.front.normalize_or_zero();
            if front.length_squared() < 0.5 {
                continue;
            }
            let side = front.perp();
            let def = self.house_on(i);
            let (min_s, _max_s, _min_f, max_f) = def
                .local_footprint(lot.front)
                .unwrap_or((-9.0, 9.0, -9.5, 9.5));

            // Inspect real ground-floor exterior openings for a wide garage door.
            let ground_rooms: Vec<&crate::structure::RoomDef> = def
                .rooms
                .iter()
                .filter(|r| r.origin.y.abs() < 0.5)
                .collect();
            let mut garage_opening: Option<(f32, f32, bool)> = None;
            for room in &ground_rooms {
                for opening in room.openings.iter().filter(|o| o.door && o.width >= 2.2) {
                    let tiles = crate::structure::opening_tiles(room, opening);
                    let (Some(&(x0, z0)), Some(&(x1, z1))) = (tiles.first(), tiles.last()) else {
                        continue;
                    };
                    let door_local = Vec2::new((x0 + x1 + 1) as f32, (z0 + z1 + 1) as f32) * 0.5;
                    let out3 = opening.side.outward();
                    let out_2d = Vec2::new(out3.x, out3.z);
                    let probe = door_local + out_2d * 0.6;
                    let inside_any_room = ground_rooms.iter().any(|r| {
                        let hx = r.interior.x * 0.5 + 0.15;
                        let hz = r.interior.z * 0.5 + 0.15;
                        (probe.x - r.origin.x).abs() <= hx && (probe.y - r.origin.z).abs() <= hz
                    });
                    if inside_any_room {
                        continue;
                    }
                    let faces_front = out_2d.dot(front) > 0.5;
                    let door_lat = door_local.dot(side);
                    let better = match garage_opening {
                        None => true,
                        Some((_, prev_w, prev_front)) => {
                            (faces_front && !prev_front)
                                || (faces_front == prev_front && opening.width > prev_w)
                        }
                    };
                    if better {
                        garage_opening = Some((door_lat, opening.width, faces_front));
                    }
                }
            }

            let (surface, width, lat) = if let Some((garage_lat, _, _)) = garage_opening {
                let (surf, w) = driveway_tier_style(tier);
                (surf, w, garage_lat)
            } else {
                // Tier 0 modest cottage (no wide garage door): side-yard gravel/dirt driveway
                // clear of windows and the front door, extending straight to the street curb.
                let w = 3.2_f32;
                let side_yard_lat = (min_s - w * 0.5 - 0.6).max(-lot.size.x * 0.5 + w * 0.5);
                (crate::ground::Ground::Dirt, w, side_yard_lat)
            };

            let start_f = max_f;
            let start_pt = lot.at + side * lat + front * start_f;

            let mut sidewalk_dist = None;
            let mut street_dist = None;
            let mut step = 0.5_f32;
            while step <= 24.0 {
                let p = start_pt + front * step;
                let c = cell_of(p);
                if sidewalk_dist.is_none() && self.is_sidewalk(c) {
                    sidewalk_dist = Some(step);
                }
                if self.is_street(c) {
                    street_dist = Some(step);
                    break;
                }
                step += 0.5;
            }
            let length = street_dist.unwrap_or(10.0).clamp(8.0, 22.0);
            let center = lot.at + side * lat + front * (start_f + length * 0.5);

            let min_park_f = max_f + 2.4;
            let curb_f = sidewalk_dist
                .map(|d| start_f + d)
                .unwrap_or(start_f + length);
            let max_park_f = curb_f - 2.8;
            let desired_park_f = max_f + 4.8;
            let park_f = if min_park_f <= max_park_f {
                desired_park_f.clamp(min_park_f, max_park_f)
            } else {
                ((min_park_f + max_park_f) * 0.5).clamp(start_f + 0.5, start_f + length - 0.5)
            };
            let parking_spot = lot.at + side * lat + front * park_f;

            out.push(DrivewaySpec {
                lot_idx: i,
                tier,
                center,
                front,
                width,
                length,
                surface,
                parking_spot,
            });
        }
        out
    }

    fn lay_driveways(&self) -> rustc_hash::FxHashMap<Cell, crate::ground::Ground> {
        let mut out = rustc_hash::FxHashMap::default();
        for d in self.driveways() {
            let front = d.front.normalize_or_zero();
            let side = front.perp();
            let hw = d.width * 0.5;
            let hl = d.length * 0.5;
            let extent = hw.max(hl) + 1.0;
            let (lo, hi) = (cell_of(d.center - extent), cell_of(d.center + extent));
            for y in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    let c = (x, y);
                    if self.is_street(c) || self.is_plaza(c) || self.is_bike_lane(c) {
                        continue;
                    }
                    let rel = centre(c) - d.center;
                    if rel.dot(side).abs() <= hw && rel.dot(front).abs() <= hl {
                        out.insert(c, d.surface);
                    }
                }
            }
        }
        out
    }

    fn lay_walkways(&self) -> rustc_hash::FxHashSet<Cell> {
        let mut out = rustc_hash::FxHashSet::default();
        for door in self.exterior_doorways() {
            let lot = &self.lots[door.lot_idx];
            let lot_front = lot.front.normalize_or_zero();
            if door.outward.dot(lot_front) < 0.5 {
                continue;
            }
            if lot.house && door.width >= 2.4 {
                continue;
            }
            let outward = door.outward.normalize_or_zero();
            let side = outward.perp();
            let mut dist = None;
            let mut step = 0.5_f32;
            while step <= 16.0 {
                let c = cell_of(door.pos + outward * step);
                if self.is_sidewalk(c) || self.is_street(c) || self.is_plaza(c) {
                    dist = Some(step);
                    break;
                }
                step += 0.5;
            }
            let walk_len = dist.unwrap_or(6.0).clamp(1.0, 14.0);
            let half_w = 0.7_f32;
            let end = door.pos + outward * walk_len;
            let (lo, hi) = (
                cell_of(door.pos.min(end) - (half_w + 1.0)),
                cell_of(door.pos.max(end) + (half_w + 1.0)),
            );
            for y in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    let c = (x, y);
                    if self.is_street(c)
                        || self.is_plaza(c)
                        || self.is_bike_lane(c)
                        || self.driveway_tiles.contains_key(&c)
                    {
                        continue;
                    }
                    let rel = centre(c) - door.pos;
                    let along = rel.dot(outward);
                    if along >= -0.2 && along <= walk_len + 0.2 && rel.dot(side).abs() <= half_w {
                        out.insert(c);
                    }
                }
            }
        }
        out
    }

    /// O(1) lookup for a residential driveway surface at tile `t`.
    pub fn driveway_surface_at(&self, t: Cell) -> Option<crate::ground::Ground> {
        self.driveway_tiles.get(&t).copied()
    }

    /// O(1) lookup for a front-door pedestrian walkway strip at tile `t`.
    pub fn is_walkway(&self, t: Cell) -> bool {
        self.walkway_tiles.contains(&t)
    }

    /// Whether `p` is in the town: on a street, plaza, bike lane, sidewalk, driveway, walkway, or lot.
    pub fn covers(&self, p: Vec2) -> bool {
        let c = cell_of(p);
        self.is_street(c)
            || self.is_plaza(c)
            || self.is_bike_lane(c)
            || self.is_sidewalk(c)
            || self.driveway_surface_at(c).is_some()
            || self.is_walkway(c)
            || self.lots.iter().any(|l| l.covers(p))
    }

    /// Whether wild forest flora should be cleared at `p`: anywhere covered by
    /// town surfaces/lots plus a canopy buffer around every building lot and shell.
    pub fn clears_flora(&self, p: Vec2) -> bool {
        self.covers(p) || !self.right_of_way_clear(p, p, 2.5) || self.inside_any_building(p, 5.5)
    }

    /// Ground-floor building shell footprint `(min_side, max_side, min_front, max_front)`
    /// on lot `i` in lot-local `(lot.front.perp(), lot.front)` coordinates.
    /// Returns `None` for empty pocket parks or unbuilt lots (`Coherence-14`).
    pub fn building_footprint(&self, i: usize) -> Option<(f32, f32, f32, f32)> {
        let lot = self.lots.get(i)?;
        let def = if lot.house {
            Some(self.house_on(i))
        } else {
            self.place_on(i)
        }?;
        def.local_footprint(lot.front)
    }

    /// Whether world XZ point `p` lies inside (or within `margin` m of) any actual
    /// ground-floor building shell in the town (`Coherence-14`).
    pub fn inside_any_building(&self, p: Vec2, margin: f32) -> bool {
        for (i, lot) in self.lots.iter().enumerate() {
            let bound = lot.size.length() * 0.65 + margin.max(0.0) + 4.0;
            if lot.at.distance_squared(p) > bound * bound {
                continue;
            }
            let Some((min_s, max_s, min_f, max_f)) = self.building_footprint(i) else {
                continue;
            };
            let f = lot.front.normalize_or_zero();
            let s = f.perp();
            let d = p - lot.at;
            let ps = d.dot(s);
            let pf = d.dot(f);
            if ps >= min_s - margin
                && ps <= max_s + margin
                && pf >= min_f - margin
                && pf <= max_f + margin
            {
                return true;
            }
        }
        false
    }

    /// Place an exterior lot or facade prop cleanly outside the actual building shell
    /// on lot `lot_idx`, rejecting empty lots, building interiors, and street asphalt (`Coherence-14`).
    pub fn place_exterior_prop(
        &self,
        lot_idx: usize,
        side_frac: f32,
        out_from_front: f32,
        margin: f32,
    ) -> Option<Vec2> {
        let lot = self.lots.get(lot_idx)?;
        let (min_s, max_s, _min_f, max_f) = self.building_footprint(lot_idx)?;
        let front = lot.front.normalize_or_zero();
        let side = front.perp();
        let s_center = (min_s + max_s) * 0.5;
        let s_half = (max_s - min_s) * 0.5;
        let p = lot.at + side * (s_center + side_frac * s_half) + front * (max_f + out_from_front);
        let c = cell_of(p);
        if self.is_street(c) || self.is_bike_lane(c) {
            return None;
        }
        if margin > 0.0 && self.inside_any_building(p, margin) {
            return None;
        }
        Some(p)
    }

    /// Single DRY placement coherence audit for ANY 3D model in the world (`Coherence-14`).
    /// Returns `Some(reason)` when the model violates its `PlacementZone`.
    pub fn audit_placement(&self, model: &str, p: Vec2, y: f32) -> Option<&'static str> {
        use crate::structure::{PlacementZone, placement_zone_for};
        let c = cell_of(p);
        match placement_zone_for(model) {
            PlacementZone::Interior => {
                if y >= -0.5 && self.covers(p) && !self.inside_any_building(p, 0.45) {
                    return Some("interior prop outside building");
                }
                None
            }
            PlacementZone::ExteriorLot => {
                if y < -0.5 {
                    return None;
                }
                if self.inside_any_building(p, 0.05) {
                    return Some("exterior prop inside building");
                }
                if self.is_street(c) {
                    return Some("exterior prop on street asphalt");
                }
                None
            }
            PlacementZone::WallFacade => {
                if y < -0.5 {
                    return None;
                }
                if self.inside_any_building(p, -0.35) {
                    return Some("wall facade prop deep inside building");
                }
                if self.is_street(c) {
                    return Some("wall facade prop on street asphalt");
                }
                None
            }
            PlacementZone::Wilderness => {
                if self.clears_flora(p) {
                    return Some("wilderness prop in cleared town zone");
                }
                None
            }
            PlacementZone::Structural | PlacementZone::Dynamic => None,
        }
    }

    /// The houses' lots.
    pub fn houses(&self) -> impl Iterator<Item = &Lot> {
        self.lots.iter().filter(|l| l.house)
    }

    /// Every laid out house's hidden doors, each with its lot (topside
    /// todo Secrets 1): the lot's hidden switch opens them.
    pub fn hidden_doors(&self) -> Vec<(usize, Vec2)> {
        (0..self.lots.len())
            .filter_map(|i| self.rolled(i).map(|plan| (i, plan)))
            .flat_map(|(i, plan)| {
                let lot = &self.lots[i];
                crate::plan::hidden_doors(&plan, lot.front)
                    .into_iter()
                    .map(move |at| (i, lot.at + at))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The house nearest `at`, none over a bunker: where an episode's
    /// thing stands in the town (topside todo Town 5, "The first episode
    /// is in the town").
    pub fn house_nearest(&self, at: Vec2) -> Option<usize> {
        (0..self.lots.len())
            .filter(|i| self.lots[*i].house && !self.over.contains(i))
            .min_by(|&a, &b| {
                self.lots[a]
                    .at
                    .distance(at)
                    .total_cmp(&self.lots[b].at.distance(at))
            })
    }

    /// The brief the house on lot `i` is laid out from: the house brief of
    /// the highest tier at or below its own, none over a bunker (the
    /// bunker's top room stands in the fixed house's garage).
    fn brief_for(&self, i: usize) -> Option<&Brief> {
        if !self.lots[i].house || self.over.contains(&i) {
            return None;
        }
        let tier = self.tier_of(i);
        self.briefs
            .iter()
            .filter(|b| b.place == "house" && b.tier <= tier)
            .max_by_key(|b| b.tier)
    }

    /// The house on lot `i` laid out from the pieces, if it is (`layout`):
    /// the same every time for a seed and a lot, another on another lot.
    pub fn rolled(&self, i: usize) -> Option<PlanDef> {
        // Kept a few metres in from the lot's sides and back (Claude's).
        let tier = self.tier_of(i);
        let mut brief = self.brief_for(i)?.scale_for_tier(tier);
        // Affluent higher-tier estates use more of their lot; modest cottages stay compact.
        let lot_scale = if tier <= 1 {
            0.78
        } else if tier == 2 {
            0.90
        } else {
            1.0
        };
        brief.lot = brief.lot.or(Some([
            (self.lot.x - 2.0) * lot_scale,
            (self.lot.y - 4.0) * lot_scale,
        ]));
        Some(crate::layout::roll(
            &brief,
            &self.pieces,
            tile_hash(self.seed, (i as i32, 5), TOWN_SALT + 0x42),
        ))
    }

    /// Whether lot `i` holds the fixed house (`house`), whose furniture,
    /// fixtures and wiring stand where `house` says.
    fn fixed(&self, i: usize) -> bool {
        self.lots[i].house && self.brief_for(i).is_none()
    }

    /// The lots holding the fixed house, with their index.
    pub fn fixed_houses(&self) -> impl Iterator<Item = (usize, &Lot)> {
        self.lots.iter().enumerate().filter(|(i, _)| self.fixed(*i))
    }

    /// Every rolled (laid-out) house's wiring, front door, driveway, safe,
    /// mailbox, and optional living-room couch, in 3D world coordinates.
    pub fn rolled_houses(&self) -> Vec<RolledHouse> {
        let shift = |lot: &Lot, p: glam::Vec3| glam::Vec3::new(lot.at.x + p.x, p.y, lot.at.y + p.z);
        (0..self.lots.len())
            .filter_map(|i| self.rolled(i).map(|plan| (i, plan)))
            .map(|(i, plan)| {
                let lot = &self.lots[i];
                let (breaker, rooms, safe, couch) = crate::plan::house_extras(&plan, lot.front);
                let front_door =
                    lot.at + crate::plan::front_door(&plan, lot.front).unwrap_or(Vec2::ZERO);
                let driveway = lot.at + crate::house::driveway(lot.front);
                let mailbox = lot.at
                    + crate::house::den(lot.front)
                        .into_iter()
                        .find(|(k, _)| *k == "mailbox")
                        .map(|(_, p)| p)
                        .unwrap_or(Vec2::ZERO);
                RolledHouse {
                    lot: i,
                    front_door,
                    driveway,
                    breaker: shift(lot, breaker),
                    rooms: rooms
                        .into_iter()
                        .map(|(s, l)| (shift(lot, s), shift(lot, l)))
                        .collect(),
                    safe: shift(lot, safe),
                    mailbox,
                    couch: couch.map(|c| shift(lot, c)),
                }
            })
            .collect()
    }

    /// Where the people living on lot `i` stand when it is made, from the
    /// lot's middle: the fixed house's bedrooms and living room, else
    /// the laid out house's (any room when it has none of those).
    pub fn home_spots(&self, i: usize) -> Vec<Vec2> {
        let front = self.lots[i].front;
        let Some(plan) = self.rolled(i) else {
            return home_spots(front);
        };
        let rooms = crate::plan::room_spots(&plan, front);
        let homely: Vec<Vec2> = rooms
            .iter()
            .filter(|(name, _)| name.starts_with("bedroom") || name.starts_with("living room"))
            .map(|(_, p)| *p)
            .collect();
        if homely.is_empty() {
            rooms.into_iter().map(|(_, p)| p).collect()
        } else {
            homely
        }
    }

    /// Deterministic NPC-authored architectural & interior style for lot `i` (`Living-Arch 1`).
    pub fn owner_style_of(&self, i: usize) -> crate::structure::OwnerBuildingStyle {
        let seed = tile_hash(self.seed, (i as i32, 0x1A), TOWN_SALT + 0x77);
        let tier = self.tier_of(i);
        let occ = if let Some((_, plan)) = self.places.iter().find(|(li, _)| *li == i) {
            plan.name.as_str()
        } else {
            const RESIDENT_OCCS: [&str; 8] = [
                "gardener",
                "baker",
                "mechanic",
                "medic",
                "police",
                "merchant",
                "artist",
                "carpenter",
            ];
            RESIDENT_OCCS[(seed as usize) % RESIDENT_OCCS.len()]
        };
        let courage = ((seed >> 8) & 0xFF) as f32 / 255.0;
        let diligence = ((seed >> 16) & 0xFF) as f32 / 255.0;
        let hoarding = ((seed >> 24) & 0xFF) as f32 / 255.0;
        crate::structure::OwnerBuildingStyle::derive(seed, tier, occ, courage, diligence, hoarding)
    }

    /// The house standing on lot `i`, facing its street, its middle at
    /// the lot's: the same every time for a seed and a lot.
    pub fn house_on(&self, i: usize) -> StructureDef {
        let seed = tile_hash(self.seed, (i as i32, 0), TOWN_SALT + 0x40);
        let mut def = match self.rolled(i) {
            Some(plan) => crate::plan::build(&plan, self.lots[i].front, seed),
            None => house(
                &self.house,
                self.lots[i].front,
                seed,
                self.over.contains(&i),
            ),
        };
        // Living-Arch 1: Tint every house's walls and floors from its owner NPC's style.
        let style = self.owner_style_of(i);
        def.wall_color = style.wall_rgb;
        def.floor_color = style.floor_rgb;
        def
    }

    /// Where each bunker is, under its house's garage, the home one first.
    pub fn bunkers(&self) -> Vec<Vec2> {
        let turn = |l: &Lot| {
            // The offset is for a house facing +y; turned as its house is.
            (0..quarters_for(l.front)).fold(bunker_offset(), |p, _| Vec2::new(-p.y, p.x))
        };
        self.over
            .iter()
            .map(|&i| self.lots[i].at + turn(&self.lots[i]))
            .collect()
    }

    /// Every house's water fixtures (`house::fixtures`): each its kind and
    /// where it stands.
    pub fn fixtures(&self) -> Vec<(&'static str, Vec2)> {
        self.fixed_houses()
            .map(|(_, l)| l)
            .flat_map(|l| {
                fixtures(l.front)
                    .into_iter()
                    .map(move |(kind, at)| (kind, l.at + at))
            })
            .collect()
    }

    /// Every house's wiring (`house::wiring`): its breaker box, and each
    /// room's switch with its light, where they stand.
    pub fn wiring(&self) -> Vec<(Vec2, Vec<(Vec2, Vec2)>)> {
        self.fixed_houses()
            .map(|(i, l)| {
                let (breaker, rooms) = wiring(l.front, self.over.contains(&i));
                (
                    l.at + breaker,
                    rooms
                        .into_iter()
                        .map(|(s, light)| (l.at + s, l.at + light))
                        .collect(),
                )
            })
            .collect()
    }

    /// Every house's heating and cooling (`house::heating`), in the same
    /// order as `wiring`, each its kind and where it stands.
    pub fn heating(&self) -> Vec<Vec<(&'static str, Vec2)>> {
        self.fixed_houses()
            .map(|(_, l)| {
                heating(l.front)
                    .into_iter()
                    .map(|(kind, at)| (kind, l.at + at))
                    .collect()
            })
            .collect()
    }

    /// Every house's kitchen (`house::kitchen`), in the same order as
    /// `wiring`, each its kind and where it stands.
    pub fn kitchens(&self) -> Vec<Vec<(&'static str, Vec2)>> {
        self.fixed_houses()
            .map(|(_, l)| {
                kitchen(l.front)
                    .into_iter()
                    .map(|(kind, at)| (kind, l.at + at))
                    .collect()
            })
            .collect()
    }

    /// Every house's clothing (`house::clothing`), in the same order as
    /// `wiring`, each its kind and where it stands.
    pub fn clothing(&self) -> Vec<Vec<(&'static str, Vec2)>> {
        self.fixed_houses()
            .map(|(_, l)| {
                clothing(l.front)
                    .into_iter()
                    .map(|(kind, at)| (kind, l.at + at))
                    .collect()
            })
            .collect()
    }

    /// Every house's storage (`house::storage`), in the same order as
    /// `wiring`, each its kind and where it stands.
    pub fn storage(&self) -> Vec<Vec<(&'static str, Vec2)>> {
        self.fixed_houses()
            .map(|(i, l)| {
                storage(l.front, self.over.contains(&i))
                    .into_iter()
                    .map(|(kind, at)| (kind, l.at + at))
                    .collect()
            })
            .collect()
    }

    /// Whether a transit corridor or outdoor path segment `a..=b` stays strictly
    /// clear of every building lot AABB by at least `margin` metres (Coherence-3).
    pub fn right_of_way_clear(&self, a: Vec2, b: Vec2, margin: f32) -> bool {
        let len = a.distance(b);
        let steps = (len.ceil() as usize).max(1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let p = a.lerp(b, t);
            for lot in &self.lots {
                let d = p - lot.at;
                let hx = lot.size.x * 0.5 + margin;
                let hy = lot.size.y * 0.5 + margin;
                if d.dot(lot.front.perp()).abs() < hx && d.dot(lot.front).abs() < hy {
                    return false;
                }
            }
        }
        true
    }

    /// Whether `p` falls inside the paved corridor of any street (plus `pad` m).
    fn on_any_street(&self, p: Vec2, pad: f32) -> bool {
        self.streets.iter().any(|s| {
            let ab = s.to - s.from;
            let len_sq = ab.length_squared();
            if len_sq < 1e-6 {
                return false;
            }
            let t = ((p - s.from).dot(ab) / len_sq).clamp(0.0, 1.0);
            let nearest = s.from + ab * t;
            p.distance(nearest) < s.width / 2.0 + pad
        })
    }

    /// Streetlights along every street, set back onto the curb with their
    /// inward unit vector pointing back over the road, skipping intersections.
    pub fn streetlights_oriented(&self, apart: f32) -> Vec<(Vec2, Vec2)> {
        let mut out = Vec::new();
        for s in &self.streets {
            let length = s.from.distance(s.to);
            let along = (s.to - s.from).normalize_or_zero();
            if along == Vec2::ZERO {
                continue;
            }
            let outward = along.perp();
            let curb = outward * (s.width / 2.0 + 0.65);
            let inward = -outward;
            let count = (length / apart) as u32;
            for k in 0..=count {
                let d = (k as f32 * apart).min(length);
                let pos = s.from + along * d + curb;
                if !self.on_any_street(pos, 0.25) {
                    out.push((pos, inward));
                }
            }
        }
        out
    }

    /// Fire hydrants along every street, set back on the curb a short step
    /// along the sidewalk from streetlight posts, skipping intersections.
    pub fn hydrants(&self, apart: f32) -> Vec<(Vec2, Vec2)> {
        let mut out = Vec::new();
        for s in &self.streets {
            let length = s.from.distance(s.to);
            let along = (s.to - s.from).normalize_or_zero();
            if along == Vec2::ZERO {
                continue;
            }
            let outward = along.perp();
            let curb = outward * (s.width / 2.0 + 0.75);
            let inward = -outward;
            let count = (length / apart) as u32;
            for k in 0..=count {
                let d = (k as f32 * apart + 2.2).min(length);
                let pos = s.from + along * d + curb;
                if !self.on_any_street(pos, 0.25) {
                    out.push((pos, inward));
                }
            }
        }
        out
    }

    /// Where the streetlights stand (topside-town "Everything works"):
    /// along every street, at its edge, one each `apart` metres.
    pub fn streetlights(&self, apart: f32) -> Vec<Vec2> {
        self.streetlights_oriented(apart)
            .into_iter()
            .map(|(p, _)| p)
            .collect()
    }

    /// Where the substation stands: the town's south east corner, until it
    /// is a building of its own (Claude's).
    pub fn substation(&self) -> Vec2 {
        self.bounds().1
    }

    /// Where the water tower stands: the town's north west corner, until
    /// the tower is a building of its own (Claude's).
    pub fn water_tower(&self) -> Vec2 {
        self.bounds().0
    }

    /// The people living in the town (topside-town "The houses": up to 4
    /// a house, in the houses with no bunker): each house's count rolled
    /// from the def's range, each person standing in a room of their
    /// house. Who each is and how many are rolled per house from its
    /// brief's people (`Brief::person`), else the town's residents. The same
    /// every time for a seed.
    pub fn residents(&self) -> Vec<(String, Vec2)> {
        let mut out = Vec::new();
        for (i, lot) in self.lots.iter().enumerate() {
            if !lot.house || self.over.contains(&i) {
                continue;
            }
            let brief = self.brief_for(i);
            let (lo, hi) = brief.and_then(|b| b.living).unwrap_or(self.residents.1);
            let count = lo
                + (tile_hash(self.seed, (i as i32, 1), TOWN_SALT + 0x50)
                    % u64::from(hi.saturating_sub(lo) + 1)) as u32;
            let spots = self.home_spots(i);
            let seed = tile_hash(self.seed, (i as i32, 2), TOWN_SALT + 0x51);
            for k in 0..count as usize {
                if let Some(spot) = spots.get(k % spots.len().max(1)) {
                    // Two in a room stand a metre apart.
                    let apart = Vec2::new((k / spots.len().max(1)) as f32, 0.0);
                    let who = brief
                        .and_then(|b| b.person(seed, k as u64))
                        .unwrap_or(&self.residents.0);
                    out.push((who.to_string(), lot.at + *spot + apart));
                }
            }
        }
        out
    }

    /// The square the town lies in, its lowest corner and its highest.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let lots = self.lots.iter().flat_map(|l| {
            let half = l.size.length() / 2.0;
            [l.at - half, l.at + half]
        });
        let streets = self.streets.iter().flat_map(|s| {
            [
                s.from - s.width / 2.0,
                s.from + s.width / 2.0,
                s.to - s.width / 2.0,
                s.to + s.width / 2.0,
            ]
        });
        lots.chain(streets).fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
    }

    /// Town Neighborhoods 1: Classify any world coordinate into its logical town district.
    pub fn zone_of(&self, p: Vec2) -> TownZone {
        if p.distance(self.plaza_center) <= self.plaza_half + 12.0 {
            TownZone::ParkSquare
        } else if p.distance(self.plaza_center) <= 68.0 {
            TownZone::Downtown
        } else if p.distance(self.plaza_center) >= 134.0 {
            TownZone::Industrial
        } else if self.covers(p) {
            TownZone::Suburbs
        } else {
            TownZone::Outskirts
        }
    }
}

/// Town Neighborhoods 1: Distinct zoned districts of a living town.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TownZone {
    Downtown,
    Suburbs,
    Industrial,
    ParkSquare,
    Outskirts,
}

/// Town Infrastructure 1: Live town power & water utility grid state (sabotageable & repairable).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TownUtilityGrid {
    pub power_online: bool,
    pub water_online: bool,
    pub blackout_ticks: u64,
    pub water_outage_ticks: u64,
}

impl Default for TownUtilityGrid {
    fn default() -> Self {
        Self {
            power_online: true,
            water_online: true,
            blackout_ticks: 0,
            water_outage_ticks: 0,
        }
    }
}

impl TownUtilityGrid {
    pub fn sabotage_power(&mut self) {
        self.power_online = false;
    }
    pub fn repair_power(&mut self) {
        self.power_online = true;
    }
    pub fn sabotage_water(&mut self) {
        self.water_online = false;
    }
    pub fn repair_water(&mut self) {
        self.water_online = true;
    }
    pub fn step_tick(&mut self) {
        if !self.power_online {
            self.blackout_ticks += 1;
        }
        if !self.water_online {
            self.water_outage_ticks += 1;
        }
    }
}

#[cfg(test)]
mod town_zone_tests {
    use super::*;

    #[test]
    fn utility_grid_sabotage_and_repair_track_outages() {
        let mut grid = TownUtilityGrid::default();
        assert!(grid.power_online && grid.water_online);
        grid.sabotage_power();
        grid.step_tick();
        grid.step_tick();
        assert!(!grid.power_online);
        assert_eq!(grid.blackout_ticks, 2);
        grid.repair_power();
        assert!(grid.power_online);
        grid.sabotage_water();
        grid.step_tick();
        assert_eq!(grid.water_outage_ticks, 1);
        grid.repair_water();
        assert!(grid.water_online);
    }

    #[test]
    fn plaza_town_has_zero_lot_or_street_overlaps_across_all_four_rotations() {
        let def = TownDef {
            houses: 50,
            lot: Vec2::new(20.0, 30.0),
            street: 8.0,
            main_lots: 8,
            main_lot: Vec2::new(24.0, 22.0),
            cul_de_sacs: (2, 4),
            cul_de_sac_lots: 3,
            edge_lots: 4,
            edge_lot: Vec2::new(40.0, 60.0),
            house: crate::house::HouseDef {
                walls: vec![[0.8, 0.8, 0.8]],
                floors: vec![[0.5, 0.4, 0.3]],
                furniture: vec![[0.4, 0.3, 0.2]],
                extras: 0,
                back_windows: 500,
                height: 2.8,
            },
            residents: ("wanderer".into(), (1, 3)),
            places: Vec::new(),
            tiers: 6,
            usual_tiers: Vec::new(),
            pieces: Vec::new(),
            briefs: Vec::new(),
            boarded: None,
            tier_every: 50.0,
        };
        let mut seen_rotations = std::collections::BTreeSet::new();
        for seed in 1u64..=32 {
            let town = Town::around(&def, Vec2::ZERO, seed, 5);
            let plaza_lots: Vec<&Lot> =
                town.lots.iter().filter(|l| l.part == Part::Plaza).collect();
            assert_eq!(
                plaza_lots.len(),
                8,
                "seed {seed}: expected 8 inward-facing Plaza lots"
            );
            assert_eq!(
                town.plaza_portals().len(),
                4,
                "seed {seed}: expected 4 pinwheel portals"
            );
            assert!(
                town.bike_lanes().len() >= 8,
                "seed {seed}: expected continuous bike lanes"
            );
            assert_eq!(
                town.over.len(),
                5,
                "seed {seed}: expected 5 bunker houses on every rotation"
            );

            let dir = town.plaza_portals()[0].1;
            let q = if dir.y < -0.5 {
                0
            } else if dir.x > 0.5 {
                1
            } else if dir.y > 0.5 {
                2
            } else {
                3
            };
            seen_rotations.insert(q);

            for l in &plaza_lots {
                let to_center = (town.plaza_center() - l.at).normalize();
                assert!(
                    l.front.dot(to_center) > 0.5,
                    "seed {seed}: Plaza lot at {:?} must face inward",
                    l.at
                );
            }

            let lot_aabb = |l: &Lot| {
                let fx = l.front.x.abs() >= l.front.y.abs();
                let (hx, hy) = if fx {
                    (l.size.y * 0.5 - 0.25, l.size.x * 0.5 - 0.25)
                } else {
                    (l.size.x * 0.5 - 0.25, l.size.y * 0.5 - 0.25)
                };
                (l.at.x - hx, l.at.x + hx, l.at.y - hy, l.at.y + hy)
            };
            for i in 0..town.lots.len() {
                let a = lot_aabb(&town.lots[i]);
                for j in (i + 1)..town.lots.len() {
                    let b = lot_aabb(&town.lots[j]);
                    let overlap = a.0 < b.1 && a.1 > b.0 && a.2 < b.3 && a.3 > b.2;
                    assert!(
                        !overlap,
                        "seed {seed}: lots {i} and {j} overlap: {:?} vs {:?}",
                        town.lots[i], town.lots[j]
                    );
                }
                assert!(
                    !town.is_street(cell_of(town.lots[i].at)),
                    "seed {seed}: lot {i} center {:?} sits on street asphalt",
                    town.lots[i].at
                );
            }
            // Coherence-3: Plaza promenade ring at +-14.5m is strictly clear of all building lots,
            // whereas the old hardcoded +-28.0m diamond sliced straight through Plaza storefronts.
            let c = town.plaza_center();
            let ring = [
                c + Vec2::new(-14.5, -14.5),
                c + Vec2::new(14.5, -14.5),
                c + Vec2::new(14.5, 14.5),
                c + Vec2::new(-14.5, 14.5),
            ];
            for k in 0..4 {
                assert!(
                    town.right_of_way_clear(ring[k], ring[(k + 1) % 4], 1.5),
                    "seed {seed}: Plaza promenade tram segment {k} must stay clear of all building lots"
                );
            }
            assert!(
                !town.right_of_way_clear(c + Vec2::new(0.0, -28.0), c + Vec2::new(28.0, 0.0), 1.0),
                "seed {seed}: old +-28m diamond must be flagged as intersecting Plaza lots"
            );
            // Coherence-8: Plaza center and 2.0m building-lot buffers clear wild flora.
            assert!(
                town.covers(c),
                "seed {seed}: plaza center must be covered by town"
            );
            assert!(
                town.clears_flora(c),
                "seed {seed}: plaza center must clear wild flora"
            );
            if let Some(lot) = town.lots.first() {
                let half_x = (lot.size.x * 0.5).max(1.0);
                let edge_buf = lot.at + lot.front.perp() * (half_x + 1.5);
                assert!(
                    town.clears_flora(edge_buf),
                    "seed {seed}: 1.5m outside lot must clear wild flora"
                );
            }
            // Coherence-14: Every exterior prop placed via `place_exterior_prop` must pass
            // `audit_placement` across all lots and rotations (never inside a building or on asphalt).
            for (idx, lot) in town.lots.iter().enumerate() {
                if lot.house {
                    for s in [-0.82f32, 0.82] {
                        if let Some(p) = town.place_exterior_prop(idx, s, 1.6, 0.45) {
                            assert_eq!(
                                town.audit_placement("yard fence", p, 0.0),
                                None,
                                "seed {seed} lot {idx}: yard fence violated placement at {p:?}"
                            );
                        }
                    }
                    if let Some(p) = town.place_exterior_prop(idx, 0.42, 1.3, 0.25) {
                        assert_eq!(
                            town.audit_placement("for sale sign", p, 0.0),
                            None,
                            "seed {seed} lot {idx}: for sale sign violated placement at {p:?}"
                        );
                    }
                    assert!(
                        town.audit_placement("yard fence", lot.at, 0.0).is_some(),
                        "seed {seed} lot {idx}: yard fence at house center must be flagged"
                    );
                } else if town.place_on(idx).is_some() {
                    if let Some(p) = town.place_exterior_prop(idx, 0.0, 0.75, 0.0) {
                        assert_eq!(
                            town.audit_placement("store awning", p, 0.0),
                            None,
                            "seed {seed} lot {idx}: store awning violated placement at {p:?}"
                        );
                    }
                    if let Some(p) = town.place_exterior_prop(idx, 0.58, 1.9, 0.55) {
                        assert_eq!(
                            town.audit_placement("park bench", p, 0.0),
                            None,
                            "seed {seed} lot {idx}: park bench violated placement at {p:?}"
                        );
                    }
                } else {
                    assert!(
                        town.place_exterior_prop(idx, 0.0, 0.75, 0.0).is_none(),
                        "seed {seed} lot {idx}: empty unbuilt lot must not accept storefront awning"
                    );
                }
            }
        }
        assert_eq!(
            seen_rotations.len(),
            4,
            "must test all 4 90-degree town rotations"
        );
    }

    #[test]
    fn driveways_and_exterior_doorways_cover_houses_tiers_and_shops() {
        let shop: PlanDef = serde_json::from_str(
            r#"{
                "name": "cafe",
                "columns": [8.0, 4.0],
                "rows": [6.0, 4.0],
                "rooms": [
                    {"at": [0, 0], "name": "floor"}, {"at": [1, 0], "name": "office"},
                    {"at": [0, 1], "name": "stockroom"}, {"at": [1, 1], "name": "restroom"}
                ],
                "ways": [
                    {"from": [0, 0], "side": "east", "door": true},
                    {"from": [0, 0], "side": "north", "door": true}
                ],
                "exits": [{"from": [0, 0], "side": "south", "width": 2.0}],
                "walls": [[0.8, 0.8, 0.7]],
                "floor": [0.5, 0.5, 0.5],
                "furniture colour": [0.4, 0.3, 0.2],
                "height": 3.0
            }"#,
        )
        .expect("valid shop plan");

        let def = TownDef {
            houses: 16,
            lot: Vec2::new(20.0, 30.0),
            street: 8.0,
            main_lots: 8,
            main_lot: Vec2::new(24.0, 22.0),
            cul_de_sacs: (2, 4),
            cul_de_sac_lots: 3,
            edge_lots: 4,
            edge_lot: Vec2::new(40.0, 60.0),
            house: crate::house::HouseDef {
                walls: vec![[0.8, 0.8, 0.8]],
                floors: vec![[0.5, 0.4, 0.3]],
                furniture: vec![[0.4, 0.3, 0.2]],
                extras: 0,
                back_windows: 500,
                height: 2.8,
            },
            residents: ("wanderer".into(), (1, 3)),
            places: vec![shop],
            tiers: 6,
            usual_tiers: Vec::new(),
            pieces: Vec::new(),
            briefs: Vec::new(),
            boarded: None,
            tier_every: 50.0,
        };

        // Wealth tiers map to distinct surfaces and widths.
        assert_eq!(driveway_tier_style(0), (crate::ground::Ground::Dirt, 3.2));
        assert_eq!(driveway_tier_style(1), (crate::ground::Ground::Road, 3.6));
        assert_eq!(
            driveway_tier_style(2),
            (crate::ground::Ground::Sidewalk, 4.2)
        );
        assert_eq!(driveway_tier_style(3), (crate::ground::Ground::Plaza, 5.4));
        assert_eq!(driveway_tier_style(6), (crate::ground::Ground::Plaza, 5.4));

        let town = Town::around(&def, Vec2::ZERO, 7, 2);
        let driveways = town.driveways();
        assert_eq!(
            driveways.len(),
            town.lots.iter().filter(|l| l.house).count()
        );
        for d in &driveways {
            let surface = town.driveway_surface_at(cell_of(d.parking_spot));
            assert_eq!(
                surface,
                Some(d.surface),
                "lot {} parking_spot {:?} must sit on its driveway surface",
                d.lot_idx,
                d.parking_spot
            );
            assert_ne!(d.surface, crate::ground::Ground::Grass);
            assert!(town.covers(d.parking_spot));
        }

        let doors = town.exterior_doorways();
        // Fixed house has 3 exterior doors: front door, garage door (width 3.0), back door.
        let first_house_idx = town
            .lots
            .iter()
            .position(|l| l.house)
            .expect("at least one house");
        let house_doors: Vec<&ExteriorDoorway> = doors
            .iter()
            .filter(|d| d.lot_idx == first_house_idx)
            .collect();
        assert_eq!(
            house_doors.len(),
            3,
            "fixed house should expose front, garage, and back doors"
        );
        assert!(
            house_doors.iter().any(|d| d.width >= 2.5),
            "expected garage door"
        );

        // Shop place exposes its exterior exit door and excludes interior room-to-room doors.
        let shop_lot = town.places().first().expect("cafe placed").0;
        let shop_doors: Vec<&ExteriorDoorway> =
            doors.iter().filter(|d| d.lot_idx == shop_lot).collect();
        assert_eq!(
            shop_doors.len(),
            1,
            "cafe should expose only its 1 exterior exit door"
        );
    }

    #[test]
    fn suburban_driveways_are_at_least_8m_and_park_clear_of_building_and_sidewalk() {
        let def = TownDef {
            houses: 44,
            lot: Vec2::new(20.0, 30.0),
            street: 8.0,
            main_lots: 8,
            main_lot: Vec2::new(24.0, 22.0),
            cul_de_sacs: (2, 4),
            cul_de_sac_lots: 3,
            edge_lots: 4,
            edge_lot: Vec2::new(40.0, 60.0),
            house: crate::house::HouseDef {
                walls: vec![[0.8, 0.8, 0.8]],
                floors: vec![[0.5, 0.4, 0.3]],
                furniture: vec![[0.4, 0.3, 0.2]],
                extras: 0,
                back_windows: 500,
                height: 2.8,
            },
            residents: ("wanderer".into(), (1, 3)),
            places: Vec::new(),
            tiers: 6,
            usual_tiers: Vec::new(),
            pieces: Vec::new(),
            briefs: Vec::new(),
            boarded: None,
            tier_every: 50.0,
        };
        let town = Town::around(&def, Vec2::ZERO, 13, 3);
        let driveways = town.driveways();
        assert!(!driveways.is_empty());
        for d in &driveways {
            assert!(
                d.length >= 8.0,
                "lot {} driveway length {} must be >= 8.0m",
                d.lot_idx,
                d.length
            );
            let cell = cell_of(d.parking_spot);
            assert_eq!(
                town.driveway_surface_at(cell),
                Some(d.surface),
                "lot {} parking_spot {:?} must be on driveway_surface_at",
                d.lot_idx,
                d.parking_spot
            );
            assert!(
                !town.inside_any_building(d.parking_spot, 0.5),
                "lot {} parking_spot {:?} must stay clear of the building",
                d.lot_idx,
                d.parking_spot
            );
            assert!(
                !town.is_sidewalk(cell) && !town.is_street(cell),
                "lot {} parking_spot {:?} must stay clear of the sidewalk and street",
                d.lot_idx,
                d.parking_spot
            );
        }
    }
}

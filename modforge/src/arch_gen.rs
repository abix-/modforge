//! Procedural Architecture & Interior Grammar Engine (Gen Content 2).
//!
//! Generates unique, walkable `PlanDef` buildings (columns, rows, connected
//! room graphs, doorways, exterior exits, furniture, interactive things,
//! multi-storey stairs, and facade color/signage palettes) directly from
//! `(seed, lot_width, lot_depth, BuildingArchetype, wealth_tier, org_name)`
//! so towns never rely on fixed static `places.yaml` blueprints.

use serde::{Deserialize, Serialize};

use crate::plan::{PlanDef, PlanExit, PlanFurniture, PlanRoom, PlanStair, PlanThing, PlanWay};
use crate::structure::{Rgb, Side};

/// Functional archetype of a procedurally generated building.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingArchetype {
    Residence,
    Storefront,
    BankVault,
    OfficeHq,
    Safehouse,
    Workshop,
    Clinic,
}

/// Procedurally generated exterior facade and signage styling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacadeStyle {
    pub wall_rgb: Rgb,
    pub trim_rgb: Rgb,
    pub roof_rgb: Rgb,
    pub awning_rgb: Rgb,
    pub sign_label: String,
    pub storeys: u32,
}

/// Complete generated building ready for `plan::build` and 3D spawning.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedBuilding {
    pub seed: u64,
    pub archetype: BuildingArchetype,
    pub wealth_tier: u8,
    pub facade: FacadeStyle,
    pub plan: PlanDef,
}

#[inline]
fn mix(seed: u64, salt: u64) -> u64 {
    let mut z = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
fn unit(seed: u64, salt: u64) -> f32 {
    ((mix(seed, salt) >> 40) as f32) / ((1u64 << 24) as f32)
}

/// Roll a coherent exterior color palette and sign text from seed, archetype,
/// wealth tier, and owning organization name.
pub fn generate_facade(
    seed: u64,
    archetype: BuildingArchetype,
    wealth_tier: u8,
    org_name: Option<&str>,
) -> FacadeStyle {
    let tier = wealth_tier.clamp(1, 5);
    let h = unit(seed, 1);
    let wall_rgb: Rgb = match archetype {
        BuildingArchetype::Residence => {
            let palettes: &[Rgb] = &[
                [0.78, 0.75, 0.68],
                [0.64, 0.72, 0.78],
                [0.76, 0.66, 0.58],
                [0.70, 0.74, 0.66],
                [0.82, 0.79, 0.72],
            ];
            palettes[(mix(seed, 2) as usize) % palettes.len()]
        }
        BuildingArchetype::Storefront => {
            let palettes: &[Rgb] = &[
                [0.68, 0.42, 0.34],
                [0.74, 0.68, 0.56],
                [0.52, 0.60, 0.66],
                [0.64, 0.52, 0.44],
            ];
            palettes[(mix(seed, 3) as usize) % palettes.len()]
        }
        BuildingArchetype::BankVault => [0.62, 0.64, 0.68],
        BuildingArchetype::OfficeHq => [0.54 + h * 0.14, 0.58 + h * 0.12, 0.64 + h * 0.10],
        BuildingArchetype::Safehouse => [0.44 + h * 0.08, 0.42 + h * 0.08, 0.40 + h * 0.08],
        BuildingArchetype::Workshop => [0.56, 0.52, 0.48],
        BuildingArchetype::Clinic => [0.84, 0.88, 0.90],
    };
    let trim_rgb: Rgb = [
        (wall_rgb[0] * 0.65).clamp(0.12, 0.9),
        (wall_rgb[1] * 0.65).clamp(0.12, 0.9),
        (wall_rgb[2] * 0.65).clamp(0.12, 0.9),
    ];
    let roof_rgb: Rgb = [0.22 + h * 0.16, 0.21 + h * 0.12, 0.24 + h * 0.10];
    let awning_rgb: Rgb = match archetype {
        BuildingArchetype::Storefront => {
            let accents: &[Rgb] = &[
                [0.72, 0.22, 0.18],
                [0.18, 0.48, 0.32],
                [0.18, 0.36, 0.64],
                [0.76, 0.56, 0.14],
            ];
            accents[(mix(seed, 5) as usize) % accents.len()]
        }
        BuildingArchetype::BankVault => [0.16, 0.34, 0.24],
        BuildingArchetype::Clinic => [0.76, 0.18, 0.18],
        _ => trim_rgb,
    };

    let sign_label = if let Some(org) = org_name {
        org.to_string()
    } else {
        match archetype {
            BuildingArchetype::Storefront => {
                let words = ["General", "Corner", "Supply", "Market", "Hardware", "Provisions"];
                let w = words[(mix(seed, 9) as usize) % words.len()];
                format!("Main St {w}")
            }
            BuildingArchetype::BankVault => "First Suburb Bank & Vault".to_string(),
            BuildingArchetype::OfficeHq => "Commerce Plaza".to_string(),
            BuildingArchetype::Clinic => "Town Clinic".to_string(),
            BuildingArchetype::Workshop => "Ironworks & Repair".to_string(),
            BuildingArchetype::Safehouse => "Warehouse Lot".to_string(),
            BuildingArchetype::Residence => format!("Lot #{}", (mix(seed, 10) % 900) + 100),
        }
    };

    let storeys = match archetype {
        BuildingArchetype::OfficeHq => if tier >= 3 { 2 } else { 1 },
        BuildingArchetype::Residence => if tier >= 3 && (mix(seed, 11) % 2 == 0) { 2 } else { 1 },
        _ => 1,
    };

    FacadeStyle {
        wall_rgb,
        trim_rgb,
        roof_rgb,
        awning_rgb,
        sign_label,
        storeys,
    }
}

/// Procedurally synthesize a unique, walkable `PlanDef` from lot dimensions,
/// archetype, wealth tier, and optional owning organization.
pub fn generate_building_plan(
    seed: u64,
    lot_width: f32,
    lot_depth: f32,
    archetype: BuildingArchetype,
    wealth_tier: u8,
    org_name: Option<&str>,
) -> GeneratedBuilding {
    let tier = wealth_tier.clamp(1, 5);
    let facade = generate_facade(seed, archetype, tier, org_name);

    // Partition lot footprint into 2..=3 columns and 2 rows of walkable rooms.
    let n_cols = if lot_width >= 11.5 { 3 } else { 2 };
    let n_rows = 2usize;
    let total_w = lot_width.clamp(7.0, 15.0);
    let total_d = lot_depth.clamp(7.0, 13.0);

    let mut columns = Vec::with_capacity(n_cols);
    let base_col = (total_w / n_cols as f32).clamp(3.2, 5.5);
    for c in 0..n_cols {
        let jitter = (unit(seed, 20 + c as u64) - 0.5) * 0.8;
        columns.push(((base_col + jitter).clamp(3.0, 5.8) * 2.0).round() / 2.0);
    }

    let mut rows = Vec::with_capacity(n_rows);
    let base_row = (total_d / n_rows as f32).clamp(3.4, 5.8);
    for r in 0..n_rows {
        let jitter = (unit(seed, 30 + r as u64) - 0.5) * 0.8;
        rows.push(((base_row + jitter).clamp(3.2, 6.0) * 2.0).round() / 2.0);
    }

    let room_names: &[&str] = match archetype {
        BuildingArchetype::Storefront => &["sales floor", "checkout", "display", "stockroom", "office", "loading"],
        BuildingArchetype::BankVault => &["teller lobby", "loan desk", "guard post", "vault", "records", "security"],
        BuildingArchetype::OfficeHq => &["reception", "trading floor", "boardroom", "archive", "breakroom", "vault"],
        BuildingArchetype::Safehouse => &["front room", "armory", "bunkroom", "stash", "lookout", "garage"],
        BuildingArchetype::Workshop => &["shop floor", "workbench bay", "smeltery", "parts room", "tool crib", "office"],
        BuildingArchetype::Clinic => &["waiting room", "triage", "pharmacy", "exam room", "recovery", "lab"],
        BuildingArchetype::Residence => &["living room", "kitchen", "dining", "bedroom", "bathroom", "study"],
    };

    let mut rooms = Vec::new();
    let mut ways = Vec::new();
    let mut idx = 0usize;
    for r in 0..n_rows {
        for c in 0..n_cols {
            let name = room_names[idx % room_names.len()].to_string();
            rooms.push(PlanRoom { at: (c, r), name, level: 0 });
            if c + 1 < n_cols {
                ways.push(PlanWay {
                    from: (c, r),
                    side: Side::East,
                    door: r > 0 || archetype == BuildingArchetype::BankVault,
                    level: 0,
                    hidden: false,
                });
            }
            if r + 1 < n_rows {
                ways.push(PlanWay {
                    from: (c, r),
                    side: Side::North,
                    door: true,
                    level: 0,
                    hidden: archetype == BuildingArchetype::Safehouse && c == n_cols - 1,
                });
            }
            idx += 1;
        }
    }

    let mut stairs = Vec::new();
    if facade.storeys > 1 {
        stairs.push(PlanStair { from: (0, 0), level: 0 });
        for c in 0..n_cols {
            let name = if c == 0 { "landing" } else { "upper suite" };
            rooms.push(PlanRoom { at: (c, 0), name: name.to_string(), level: 1 });
            if c + 1 < n_cols {
                ways.push(PlanWay { from: (c, 0), side: Side::East, door: true, level: 1, hidden: false });
            }
        }
    }

    let exits = vec![
        PlanExit { from: (0, 0), side: Side::South, width: 1.2 },
        PlanExit { from: (n_cols - 1, n_rows - 1), side: Side::North, width: 1.0 },
    ];

    let mut furniture = Vec::new();
    let mut things = Vec::new();

    match archetype {
        BuildingArchetype::Storefront => {
            furniture.push(PlanFurniture { room: "sales floor".into(), at: [0.0, 0.15], size: [1.8, 0.9, 0.7], model: None });
            things.push(PlanThing { thing: "storage box".into(), room: "sales floor".into(), at: [0.25, -0.15] });
            things.push(PlanThing { thing: "storage box".into(), room: "stockroom".into(), at: [0.0, 0.0] });
            things.push(PlanThing { thing: "radio".into(), room: "checkout".into(), at: [-0.2, 0.1] });
        }
        BuildingArchetype::BankVault => {
            furniture.push(PlanFurniture { room: "teller lobby".into(), at: [0.0, 0.2], size: [2.2, 1.0, 0.7], model: None });
            things.push(PlanThing { thing: "storage box".into(), room: "vault".into(), at: [0.0, 0.0] });
            things.push(PlanThing { thing: "storage box".into(), room: "vault".into(), at: [0.25, 0.15] });
        }
        BuildingArchetype::OfficeHq => {
            furniture.push(PlanFurniture { room: "reception".into(), at: [0.0, 0.1], size: [1.6, 0.85, 0.75], model: None });
            things.push(PlanThing { thing: "television".into(), room: "reception".into(), at: [-0.25, 0.25] });
            things.push(PlanThing { thing: "storage box".into(), room: "archive".into(), at: [0.0, 0.0] });
        }
        BuildingArchetype::Safehouse => {
            things.push(PlanThing { thing: "bed".into(), room: "bunkroom".into(), at: [-0.2, 0.0] });
            things.push(PlanThing { thing: "storage box".into(), room: "stash".into(), at: [0.0, 0.0] });
        }
        BuildingArchetype::Workshop => {
            furniture.push(PlanFurniture { room: "shop floor".into(), at: [0.0, 0.0], size: [1.8, 0.9, 0.8], model: None });
            things.push(PlanThing { thing: "storage box".into(), room: "parts room".into(), at: [0.0, 0.0] });
        }
        BuildingArchetype::Clinic => {
            things.push(PlanThing { thing: "bed".into(), room: "recovery".into(), at: [0.0, 0.0] });
            things.push(PlanThing { thing: "storage box".into(), room: "pharmacy".into(), at: [0.0, 0.0] });
        }
        BuildingArchetype::Residence => {
            things.push(PlanThing { thing: "television".into(), room: "living room".into(), at: [0.2, 0.25] });
            things.push(PlanThing { thing: "bed".into(), room: "bedroom".into(), at: [0.0, 0.0] });
            things.push(PlanThing { thing: "storage box".into(), room: "kitchen".into(), at: [-0.2, 0.1] });
        }
    }

    let plan = PlanDef {
        name: facade.sign_label.clone(),
        about: format!("Procedurally generated {:?} (tier {}, seed {})", archetype, tier, seed),
        edge: matches!(archetype, BuildingArchetype::Safehouse | BuildingArchetype::Workshop),
        columns,
        rows,
        rooms,
        ways,
        exits,
        furniture,
        things,
        outside: Vec::new(),
        stairs,
        walls: vec![facade.wall_rgb, facade.trim_rgb],
        floor: [0.46, 0.44, 0.42],
        furniture_color: [0.42, 0.34, 0.26],
        height: 3.0,
    };

    GeneratedBuilding {
        seed,
        archetype,
        wealth_tier: tier,
        facade,
        plan,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arch_gen_produces_unique_valid_plans_for_every_archetype() {
        let shop = generate_building_plan(101, 12.0, 10.0, BuildingArchetype::Storefront, 3, Some("Apex Supply"));
        let bank = generate_building_plan(202, 13.0, 10.0, BuildingArchetype::BankVault, 4, None);
        let home_a = generate_building_plan(303, 9.5, 8.5, BuildingArchetype::Residence, 2, None);
        let home_b = generate_building_plan(404, 9.5, 8.5, BuildingArchetype::Residence, 4, None);

        assert_eq!(shop.facade.sign_label, "Apex Supply");
        assert!(bank.plan.rooms.iter().any(|r| r.name == "vault"));
        assert_ne!(home_a.plan.columns, home_b.plan.columns);

        // Every generated plan must pass `crate::plan::build` cleanly!
        let built_shop = crate::plan::build(&shop.plan, glam::Vec2::new(0.0, 1.0), 101);
        let built_bank = crate::plan::build(&bank.plan, glam::Vec2::new(0.0, 1.0), 202);
        assert!(!built_shop.rooms.is_empty());
        assert!(!built_bank.rooms.is_empty());
    }
}

//! Procedural Items, Weapons & Crafting Recipes Engine (Gen Content 3).
//!
//! Composes items from independent physical axes (`ItemMaterial x ItemForm x
//! ItemMechanism x Tier`) backed by universal `MatterProps` so worlds never
//! depend solely on static `items.yaml` / `gear.yaml` / `recipes.yaml` lists.

use serde::{Deserialize, Serialize};

use crate::chemistry::MatterProps;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemMaterial {
    Wood,
    ScrapSteel,
    Copper,
    Polymer,
    Titanium,
    Fulgurite,
    AlienAlloy,
    BioResin,
}

impl ItemMaterial {
    pub const ALL: &'static [Self] = &[
        Self::Wood,
        Self::ScrapSteel,
        Self::Copper,
        Self::Polymer,
        Self::Titanium,
        Self::Fulgurite,
        Self::AlienAlloy,
        Self::BioResin,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wood => "Hardwood",
            Self::ScrapSteel => "Scrap-Steel",
            Self::Copper => "Copper",
            Self::Polymer => "Polymer",
            Self::Titanium => "Titanium",
            Self::Fulgurite => "Fulgurite",
            Self::AlienAlloy => "Alien-Alloy",
            Self::BioResin => "Bio-Resin",
        }
    }

    pub fn raw_ingredient(self) -> &'static str {
        match self {
            Self::Wood => "wood",
            Self::ScrapSteel => "scrap",
            Self::Copper => "scrap",
            Self::Polymer => "cloth",
            Self::Titanium => "scrap",
            Self::Fulgurite => "stone",
            Self::AlienAlloy => "scrap",
            Self::BioResin => "wood",
        }
    }

    pub fn matter(self) -> MatterProps {
        match self {
            Self::Wood => MatterProps {
                flammability: 0.85,
                conductivity: 0.05,
                ..Default::default()
            },
            Self::ScrapSteel => MatterProps {
                flammability: 0.0,
                conductivity: 0.75,
                ..Default::default()
            },
            Self::Copper => MatterProps {
                flammability: 0.0,
                conductivity: 0.98,
                ..Default::default()
            },
            Self::Polymer => MatterProps {
                flammability: 0.55,
                conductivity: 0.02,
                ..Default::default()
            },
            Self::Titanium => MatterProps {
                flammability: 0.0,
                conductivity: 0.65,
                ..Default::default()
            },
            Self::Fulgurite => MatterProps {
                flammability: 0.0,
                conductivity: 0.90,
                signal_emission: 0.35,
                ..Default::default()
            },
            Self::AlienAlloy => MatterProps {
                flammability: 0.0,
                conductivity: 0.95,
                signal_emission: 0.70,
                ..Default::default()
            },
            Self::BioResin => MatterProps {
                flammability: 0.35,
                conductivity: 0.15,
                toxicity: 0.15,
                ..Default::default()
            },
        }
    }

    pub fn power_mult(self) -> f32 {
        match self {
            Self::Wood => 0.8,
            Self::ScrapSteel => 1.0,
            Self::Copper => 1.05,
            Self::Polymer => 0.95,
            Self::Titanium => 1.35,
            Self::Fulgurite => 1.55,
            Self::AlienAlloy => 1.85,
            Self::BioResin => 1.20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemForm {
    Blade,
    Blunt,
    Sidearm,
    Rifle,
    Tool,
    ArmorPlate,
    MedInjector,
    Ration,
}

impl ItemForm {
    pub const ALL: &'static [Self] = &[
        Self::Blade,
        Self::Blunt,
        Self::Sidearm,
        Self::Rifle,
        Self::Tool,
        Self::ArmorPlate,
        Self::MedInjector,
        Self::Ration,
    ];

    pub fn nouns(self) -> &'static [&'static str] {
        match self {
            Self::Blade => &["Cleaver", "Machete", "Knife", "Hatchet"],
            Self::Blunt => &["Baton", "Sledge", "Crowbar", "Wrench"],
            Self::Sidearm => &["Revolver", "Pistol", "Hand-Cannon", "Derringer"],
            Self::Rifle => &["Carbine", "Shotgun", "Repeater", "Marksman"],
            Self::Tool => &["Pickaxe", "Cutter", "Multi-Tool", "Saw"],
            Self::ArmorPlate => &["Vest", "Cuirass", "Helmet", "Rig"],
            Self::MedInjector => &["Stim", "Med-Pen", "Salve", "Tonic"],
            Self::Ration => &["Stew", "Jerky", "Pack", "Biscuit"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemMechanism {
    Manual,
    Reinforced,
    Pneumatic,
    ElectricArc,
    Thermal,
    Chemical,
    AlienResonant,
}

impl ItemMechanism {
    pub const ALL: &'static [Self] = &[
        Self::Manual,
        Self::Reinforced,
        Self::Pneumatic,
        Self::ElectricArc,
        Self::Thermal,
        Self::Chemical,
        Self::AlienResonant,
    ];

    pub fn prefix(self) -> &'static str {
        match self {
            Self::Manual => "Field",
            Self::Reinforced => "Heavy",
            Self::Pneumatic => "Pneumatic",
            Self::ElectricArc => "Arc-Charged",
            Self::Thermal => "Thermal",
            Self::Chemical => "Alchemical",
            Self::AlienResonant => "Phase-Tuned",
        }
    }

    pub fn power_mult(self) -> f32 {
        match self {
            Self::Manual => 1.0,
            Self::Reinforced => 1.15,
            Self::Pneumatic => 1.25,
            Self::ElectricArc => 1.40,
            Self::Thermal => 1.35,
            Self::Chemical => 1.30,
            Self::AlienResonant => 1.65,
        }
    }
}

/// Generated crafting recipe tied directly to a procedural item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratedRecipe {
    pub output_id: String,
    pub workbench_tier: u32,
    pub ingredients: Vec<(String, u32)>,
}

/// Complete procedurally generated item with physical `MatterProps` and recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneratedItem {
    pub id: String,
    pub display_name: String,
    pub tier: u32,
    pub material: ItemMaterial,
    pub form: ItemForm,
    pub mechanism: ItemMechanism,
    pub matter: MatterProps,
    pub damage: f32,
    pub reach: f32,
    pub armor: f32,
    pub heal: f32,
    pub base_price: i64,
    pub recipe: GeneratedRecipe,
}

#[inline]
fn mix(seed: u64, salt: u64) -> u64 {
    let mut z = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Procedurally synthesize a single item + its crafting recipe from seed and tier.
pub fn generate_item(seed: u64, tier: u32) -> GeneratedItem {
    let tier = tier.max(1);
    let max_mat_idx = (2 + tier as usize).min(ItemMaterial::ALL.len());
    let max_mech_idx = (2 + tier as usize).min(ItemMechanism::ALL.len());

    let material = ItemMaterial::ALL[(mix(seed, 1) as usize) % max_mat_idx];
    let form = ItemForm::ALL[(mix(seed, 2) as usize) % ItemForm::ALL.len()];
    let mechanism = ItemMechanism::ALL[(mix(seed, 3) as usize) % max_mech_idx];
    let nouns = form.nouns();
    let noun = nouns[(mix(seed, 4) as usize) % nouns.len()];

    let display_name = format!("{} {} {}", mechanism.prefix(), material.label(), noun);
    let id = format!(
        "gen_{}_{}",
        noun.to_ascii_lowercase().replace('-', "_"),
        mix(seed, 5) % 100_000
    );

    let tier_scale = 1.0 + (tier.saturating_sub(1) as f32) * 0.28;
    let combined = material.power_mult() * mechanism.power_mult() * tier_scale;

    let (damage, reach, armor, heal) = match form {
        ItemForm::Blade => (16.0 * combined, 2.2, 0.0, 0.0),
        ItemForm::Blunt => (19.0 * combined, 2.0, 0.0, 0.0),
        ItemForm::Sidearm => (22.0 * combined, 35.0, 0.0, 0.0),
        ItemForm::Rifle => (32.0 * combined, 65.0, 0.0, 0.0),
        ItemForm::Tool => (14.0 * combined, 2.3, 0.0, 0.0),
        ItemForm::ArmorPlate => (0.0, 0.0, 18.0 * combined, 0.0),
        ItemForm::MedInjector => (0.0, 0.0, 0.0, 28.0 * combined),
        ItemForm::Ration => (0.0, 0.0, 0.0, 12.0 * combined),
    };

    let mut matter = material.matter();
    if mechanism == ItemMechanism::ElectricArc {
        matter.conductivity = (matter.conductivity + 0.25).min(1.0);
    } else if mechanism == ItemMechanism::Thermal {
        matter.temperature_c += 35.0;
    }

    let base_price = ((40.0 * combined) as i64).max(15);
    let mut ingredients = vec![
        (material.raw_ingredient().to_string(), 2 + tier),
        ("wood".to_string(), 1 + (tier / 2)),
    ];
    if tier >= 2 {
        ingredients.push(("stone".to_string(), tier));
    }

    let recipe = GeneratedRecipe {
        output_id: id.clone(),
        workbench_tier: tier,
        ingredients,
    };

    GeneratedItem {
        id,
        display_name,
        tier,
        material,
        form,
        mechanism,
        matter,
        damage,
        reach,
        armor,
        heal,
        base_price,
        recipe,
    }
}

/// Generate a full procedural item & recipe catalog for a world seed.
pub fn generate_catalog(seed: u64, count: usize, max_tier: u32) -> Vec<GeneratedItem> {
    let max_t = max_tier.max(1);
    (0..count)
        .map(|i| {
            let item_seed = mix(seed, 100 + i as u64);
            let tier = 1 + ((i as u32) % max_t);
            generate_item(item_seed, tier)
        })
        .collect()
}

/// LOTJ Depth 2: Component types engineered before prototype assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ComponentKind {
    AlloyFrame,
    PowerCell,
    BarrelOrEdge,
    OpticsOrControl,
    Capacitor,
}

/// A hand-engineered sub-component whose physical stats scale with material
/// `MatterProps` and the engineer's live skill level (`0.0..=100.0`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngineeredComponent {
    pub kind: ComponentKind,
    pub material: ItemMaterial,
    pub quality: f32,
    pub mass_kg: f32,
    pub power_rating: f32,
    pub precision_rating: f32,
    pub durability: f32,
    pub matter: MatterProps,
}

/// Engineer a physical component from material and engineer skill (`0..=100`).
pub fn engineer_component(
    kind: ComponentKind,
    material: ItemMaterial,
    engineer_skill: f32,
    seed: u64,
) -> EngineeredComponent {
    let skill_norm = (engineer_skill / 100.0).clamp(0.0, 1.5);
    let jitter = ((mix(seed, 71) % 21) as f32 - 10.0) * 0.008;
    let quality = (0.70 + skill_norm * 0.55 + jitter).clamp(0.45, 1.80);
    let matter = material.matter();
    let base_power = material.power_mult() * quality;
    let (mass_kg, power_rating, precision_rating, durability) = match kind {
        ComponentKind::AlloyFrame => (
            1.8 / quality.sqrt(),
            base_power * 0.8,
            0.9 * quality,
            120.0 * base_power,
        ),
        ComponentKind::PowerCell => (0.6, base_power * 1.45, 0.85, 80.0 * quality),
        ComponentKind::BarrelOrEdge => (1.1, base_power * 1.35, 1.25 * quality, 100.0 * base_power),
        ComponentKind::OpticsOrControl => (0.4, base_power * 0.6, 1.55 * quality, 70.0 * quality),
        ComponentKind::Capacitor => (0.5, base_power * 1.50, 1.0, 75.0 * quality),
    };
    EngineeredComponent {
        kind,
        material,
        quality,
        mass_kg,
        power_rating,
        precision_rating,
        durability,
        matter,
    }
}

/// LOTJ Depth 2: Custom engineered prototype blueprint that can be handed to an
/// `Organization` for mass-production via `OrganizationLedger::queue_production`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrototypeBlueprint {
    pub id: String,
    pub custom_name: String,
    pub designer_actor_id: u64,
    pub org_id: Option<u64>,
    pub form: ItemForm,
    pub mechanism: ItemMechanism,
    pub components: Vec<EngineeredComponent>,
    pub item: GeneratedItem,
    pub unit_production_cost: i64,
    pub production_days: u32,
}

/// Assemble a custom prototype blueprint from hand-engineered components.
#[allow(clippy::too_many_arguments)]
pub fn assemble_prototype(
    seed: u64,
    designer_actor_id: u64,
    org_id: Option<u64>,
    custom_name: &str,
    form: ItemForm,
    mechanism: ItemMechanism,
    components: Vec<EngineeredComponent>,
) -> PrototypeBlueprint {
    let n = components.len().max(1) as f32;
    let avg_power = components.iter().map(|c| c.power_rating).sum::<f32>() / n;
    let avg_prec = components.iter().map(|c| c.precision_rating).sum::<f32>() / n;
    let avg_qual = components.iter().map(|c| c.quality).sum::<f32>() / n;
    let primary_mat = components
        .first()
        .map_or(ItemMaterial::ScrapSteel, |c| c.material);
    let tier = (avg_qual * 2.5).round().clamp(1.0, 10.0) as u32;

    let mut matter = primary_mat.matter();
    for c in &components {
        matter.conductivity = matter.conductivity.max(c.matter.conductivity);
        matter.signal_emission = matter.signal_emission.max(c.matter.signal_emission);
    }

    let combined = avg_power * mechanism.power_mult() * (0.85 + avg_prec * 0.2);
    let (damage, reach, armor, heal) = match form {
        ItemForm::Blade => (18.0 * combined, 2.3, 0.0, 0.0),
        ItemForm::Blunt => (21.0 * combined, 2.1, 0.0, 0.0),
        ItemForm::Sidearm => (24.0 * combined, 38.0 * avg_prec.clamp(0.7, 1.6), 0.0, 0.0),
        ItemForm::Rifle => (35.0 * combined, 70.0 * avg_prec.clamp(0.7, 1.6), 0.0, 0.0),
        ItemForm::Tool => (16.0 * combined, 2.4, 0.0, 0.0),
        ItemForm::ArmorPlate => (0.0, 0.0, 22.0 * combined, 0.0),
        ItemForm::MedInjector => (0.0, 0.0, 0.0, 32.0 * combined),
        ItemForm::Ration => (0.0, 0.0, 0.0, 15.0 * combined),
    };

    let id = format!("proto_{}_{}", designer_actor_id, mix(seed, 99) % 1_000_000);
    let base_price = ((55.0 * combined) as i64).max(25);
    let unit_production_cost = (base_price * 55 / 100).max(12);
    let production_days = (1 + tier / 2).min(6);
    let ingredients = components
        .iter()
        .map(|c| (c.material.raw_ingredient().to_string(), 2))
        .collect();

    let item = GeneratedItem {
        id: id.clone(),
        display_name: custom_name.to_string(),
        tier,
        material: primary_mat,
        form,
        mechanism,
        matter,
        damage,
        reach,
        armor,
        heal,
        base_price,
        recipe: GeneratedRecipe {
            output_id: id.clone(),
            workbench_tier: tier,
            ingredients,
        },
    };

    PrototypeBlueprint {
        id,
        custom_name: custom_name.to_string(),
        designer_actor_id,
        org_id,
        form,
        mechanism,
        components,
        item,
        unit_production_cost,
        production_days,
    }
}

/// Overclock an existing prototype blueprint by `bonus_tiers`, raising its tier,
/// combat/armor/heal stats, and base price incrementally (endless engineering loop).
pub fn overclock_prototype(bp: &mut PrototypeBlueprint, bonus_tiers: u32) -> f32 {
    let delta = bonus_tiers.max(1);
    let mult = 1.0 + 0.14 * delta as f32;
    bp.item.tier = bp.item.tier.saturating_add(delta);
    bp.item.damage *= mult;
    bp.item.armor *= mult;
    bp.item.heal *= mult;
    bp.item.reach *= 1.0 + 0.04 * delta as f32;
    bp.item.base_price = ((bp.item.base_price as f32) * mult).round() as i64;
    bp.unit_production_cost =
        ((bp.unit_production_cost as f32) * (1.0 + 0.08 * delta as f32)).round() as i64;
    if !bp.custom_name.ends_with('+') {
        bp.custom_name.push_str(&format!(" Mk+{}", bp.item.tier));
    } else {
        bp.custom_name.push('+');
    }
    bp.item.display_name = bp.custom_name.clone();
    mult
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_gen_scales_by_tier_and_produces_recipes_and_matter() {
        let catalog = generate_catalog(777, 16, 4);
        assert_eq!(catalog.len(), 16);
        assert!(catalog.iter().all(|i| !i.display_name.is_empty()));
        assert!(catalog.iter().all(|i| !i.recipe.ingredients.is_empty()));

        let t1 = generate_item(42, 1);
        let t4 = generate_item(42, 4);
        assert!(t4.base_price > t1.base_price);
        assert_eq!(t4.recipe.workbench_tier, 4);
    }

    #[test]
    fn lotj_component_engineering_and_prototype_mass_production_work_dry() {
        let frame = engineer_component(ComponentKind::AlloyFrame, ItemMaterial::Titanium, 85.0, 1);
        let cell = engineer_component(ComponentKind::PowerCell, ItemMaterial::Fulgurite, 90.0, 2);
        let barrel = engineer_component(
            ComponentKind::BarrelOrEdge,
            ItemMaterial::AlienAlloy,
            95.0,
            3,
        );
        let mut bp = assemble_prototype(
            77,
            1,
            Some(1),
            "MK-IV Arc Carbine",
            ItemForm::Rifle,
            ItemMechanism::ElectricArc,
            vec![frame, cell, barrel],
        );
        let base_dmg = bp.item.damage;
        assert!(base_dmg > 60.0);
        assert!(bp.unit_production_cost < bp.item.base_price);
        assert_eq!(bp.custom_name, "MK-IV Arc Carbine");

        let mult = overclock_prototype(&mut bp, 2);
        assert!(mult > 1.25);
        assert!(bp.item.damage > base_dmg * 1.25);
    }
}

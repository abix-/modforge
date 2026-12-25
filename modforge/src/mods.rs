//! Deterministic mod discovery, `mod.yaml` manifest parsing, ordered YAML/asset
//! overlays, and multiplayer mod-set hashing (Steam EA 3).
//!
//! Pure engine-agnostic Rust: no Bevy or Steamworks dependencies. Both local
//! `mods/` folders and Steam Workshop item folders (`<workshop>/<appid>/<id>/`)
//! feed into [`ModRegistry::discover`].

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Compute a deterministic 64-bit FNV-1a hash of `bytes`.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    fnv1a64_extend(FNV1A_OFFSET_BASIS, bytes)
}

/// Extend an existing 64-bit FNV-1a hash state with `bytes`.
pub fn fnv1a64_extend(mut state: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        state ^= u64::from(b);
        state = state.wrapping_mul(FNV1A_PRIME);
    }
    state
}

fn default_enabled() -> bool {
    true
}

/// Metadata loaded from a mod's `mod.yaml` or `mod.json` (or synthesized for
/// minimal Workshop folders that omit a manifest).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub load_order: i32,
    #[serde(default)]
    pub workshop_id: Option<u64>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

/// Parse a flat `mod.yaml` manifest (`key: value` lines, `#` comments, optional
/// single or double quotes) without pulling `serde_yaml` into `modforge`.
pub fn parse_manifest_yaml(text: &str) -> Result<ModManifest, String> {
    let mut id: Option<String> = None;
    let mut name: Option<String> = None;
    let mut version = String::new();
    let mut author = String::new();
    let mut description = String::new();
    let mut load_order: i32 = 0;
    let mut workshop_id: Option<u64> = None;
    let mut enabled = true;

    for (line_idx, raw_line) in text.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once(':') else {
            return Err(format!("line {}: expected `key: value`", line_idx + 1));
        };
        let key = k.trim();
        let val = unquote(strip_inline_comment(v.trim()));
        match key {
            "id" => id = Some(val.to_string()),
            "name" => name = Some(val.to_string()),
            "version" => version = val.to_string(),
            "author" => author = val.to_string(),
            "description" => description = val.to_string(),
            "load_order" => {
                load_order = val.parse::<i32>().map_err(|e| {
                    format!("line {}: invalid load_order '{val}': {e}", line_idx + 1)
                })?;
            }
            "workshop_id" => {
                if !val.is_empty() && val != "null" && val != "~" {
                    workshop_id = Some(val.parse::<u64>().map_err(|e| {
                        format!("line {}: invalid workshop_id '{val}': {e}", line_idx + 1)
                    })?);
                }
            }
            "enabled" => {
                enabled = match val.to_ascii_lowercase().as_str() {
                    "true" | "yes" | "1" => true,
                    "false" | "no" | "0" => false,
                    _ => return Err(format!("line {}: invalid enabled '{val}'", line_idx + 1)),
                };
            }
            _ => {}
        }
    }

    let id = id
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "mod.yaml missing required `id` field".to_string())?;
    let name = name.filter(|s| !s.is_empty()).unwrap_or_else(|| id.clone());
    Ok(ModManifest {
        id,
        name,
        version,
        author,
        description,
        load_order,
        workshop_id,
        enabled,
    })
}

fn strip_inline_comment(s: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    for (i, ch) in s.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double => return s[..i].trim_end(),
            _ => {}
        }
    }
    s
}

fn unquote(s: &str) -> &str {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

/// A discovered, enabled mod with its resolved disk root and deterministic content hash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadedMod {
    pub manifest: ModManifest,
    pub root: PathBuf,
    pub content_hash: u64,
}

/// Deterministically hash every non-hidden file under `dir` by sorted forward-slash
/// relative path and file contents.
pub fn hash_directory(dir: &Path) -> u64 {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    collect_files(dir, dir, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hash = FNV1A_OFFSET_BASIS;
    for (rel, full) in files {
        hash = fnv1a64_extend(hash, rel.as_bytes());
        hash = fnv1a64_extend(hash, &[0u8]);
        if let Ok(bytes) = fs::read(&full) {
            hash = fnv1a64_extend(hash, &bytes);
        }
        hash = fnv1a64_extend(hash, &[0xffu8]);
    }
    hash
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out);
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, path));
        }
    }
}

fn looks_like_mod_dir(dir: &Path) -> bool {
    if dir.join("mod.yaml").is_file() || dir.join("mod.json").is_file() {
        return true;
    }
    if dir.join("episodes").is_dir() || dir.join("content").is_dir() {
        return true;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml")
                })
            {
                return true;
            }
        }
    }
    false
}

fn load_mod_from_dir(dir: &Path) -> Option<LoadedMod> {
    let yaml_path = dir.join("mod.yaml");
    let json_path = dir.join("mod.json");
    let folder_name = dir.file_name()?.to_string_lossy().into_owned();
    let inferred_workshop_id = folder_name.parse::<u64>().ok();

    let mut manifest = if yaml_path.is_file() {
        let text = fs::read_to_string(&yaml_path).ok()?;
        parse_manifest_yaml(&text).ok()?
    } else if json_path.is_file() {
        let text = fs::read_to_string(&json_path).ok()?;
        serde_json::from_str::<ModManifest>(&text).ok()?
    } else if looks_like_mod_dir(dir) {
        ModManifest {
            id: folder_name.clone(),
            name: folder_name,
            version: "0.0.0".to_string(),
            author: String::new(),
            description: String::new(),
            load_order: 0,
            workshop_id: inferred_workshop_id,
            enabled: true,
        }
    } else {
        return None;
    };

    if manifest.workshop_id.is_none() {
        manifest.workshop_id = inferred_workshop_id;
    }

    let content_hash = hash_directory(dir);
    Some(LoadedMod {
        manifest,
        root: dir.to_path_buf(),
        content_hash,
    })
}

/// Ordered registry of enabled mods and their combined multiplayer compatibility hash.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModRegistry {
    pub mods: Vec<LoadedMod>,
    /// `0` when no mods are enabled (vanilla); deterministic FNV-1a over enabled
    /// mods' `(id, version, content_hash)` in load order otherwise.
    pub mod_set_hash: u64,
}

impl ModRegistry {
    /// Discover mods across `roots`. Each root may be either:
    /// - A single mod directory (Steam Workshop layout: `<workshop>/<appid>/<id>/`)
    /// - A container directory whose immediate subdirectories are mods (`mods/`)
    ///
    /// Deduplicates by `manifest.id` (first root wins so local `mods/` can override
    /// a Workshop copy), filters `enabled == true`, sorts by `(load_order, id)`,
    /// and computes `mod_set_hash`.
    pub fn discover(roots: &[PathBuf]) -> Self {
        let mut by_id: BTreeMap<String, LoadedMod> = BTreeMap::new();

        for root in roots {
            if !root.is_dir() {
                continue;
            }
            if looks_like_mod_dir(root) {
                if let Some(m) = load_mod_from_dir(root) {
                    by_id.entry(m.manifest.id.clone()).or_insert(m);
                }
                continue;
            }
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            let mut subdirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_dir()
                        && p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| !n.starts_with('.'))
                })
                .collect();
            subdirs.sort();
            for sub in subdirs {
                if let Some(m) = load_mod_from_dir(&sub) {
                    by_id.entry(m.manifest.id.clone()).or_insert(m);
                }
            }
        }

        let mut mods: Vec<LoadedMod> = by_id.into_values().filter(|m| m.manifest.enabled).collect();
        mods.sort_by(|a, b| {
            a.manifest
                .load_order
                .cmp(&b.manifest.load_order)
                .then_with(|| a.manifest.id.cmp(&b.manifest.id))
        });

        let mod_set_hash = if mods.is_empty() {
            0
        } else {
            let mut h = FNV1A_OFFSET_BASIS;
            for m in &mods {
                h = fnv1a64_extend(h, m.manifest.id.as_bytes());
                h = fnv1a64_extend(h, &[0u8]);
                h = fnv1a64_extend(h, m.manifest.version.as_bytes());
                h = fnv1a64_extend(h, &[0u8]);
                h = fnv1a64_extend(h, &m.content_hash.to_le_bytes());
            }
            h
        };

        Self { mods, mod_set_hash }
    }

    /// Return every enabled mod's file matching `rel_path` in load order.
    /// Checks both `<mod_root>/<rel_path>` and `<mod_root>/content/<rel_path>`.
    pub fn files_for(&self, rel_path: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for m in &self.mods {
            let direct = m.root.join(rel_path);
            if direct.is_file() {
                out.push(direct);
            }
            let nested = m.root.join("content").join(rel_path);
            if nested.is_file() {
                out.push(nested);
            }
        }
        out
    }

    /// Return sorted unique Steam Workshop `PublishedFileId`s across enabled mods.
    pub fn active_workshop_ids(&self) -> Vec<u64> {
        let ids: BTreeSet<u64> = self
            .mods
            .iter()
            .filter_map(|m| m.manifest.workshop_id)
            .collect();
        ids.into_iter().collect()
    }

    /// Verify that a remote peer's `mod_set_hash` matches this registry.
    pub fn verify_compatible(&self, remote_hash: u64) -> Result<(), String> {
        if self.mod_set_hash == remote_hash {
            Ok(())
        } else {
            Err(format!(
                "mod mismatch: expected {:016x}, got {:016x}",
                self.mod_set_hash, remote_hash
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("modforge_mods_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_flat_mod_yaml() {
        let text = r#"
# Example mod manifest
id: extra-gear
name: "Extra Gear Pack"
version: 1.2.0
author: Abix
load_order: -5
workshop_id: 3456789012
enabled: true
"#;
        let m = parse_manifest_yaml(text).unwrap();
        assert_eq!(m.id, "extra-gear");
        assert_eq!(m.name, "Extra Gear Pack");
        assert_eq!(m.version, "1.2.0");
        assert_eq!(m.load_order, -5);
        assert_eq!(m.workshop_id, Some(3_456_789_012));
        assert!(m.enabled);
    }

    #[test]
    fn discovers_sorts_filters_and_hashes_deterministically() {
        let base = temp_root("discover");
        let mods_dir = base.join("mods");
        let mod_b = mods_dir.join("zeta");
        let mod_a = mods_dir.join("alpha");
        let mod_off = mods_dir.join("disabled_mod");
        let workshop_item = base.join("3000001234");
        for d in [&mod_b, &mod_a, &mod_off, &workshop_item] {
            fs::create_dir_all(d).unwrap();
        }

        fs::write(
            mod_b.join("mod.yaml"),
            "id: zeta\nname: Zeta\nload_order: 10\n",
        )
        .unwrap();
        fs::write(mod_b.join("items.yaml"), "items: []\n").unwrap();

        fs::write(
            mod_a.join("mod.yaml"),
            "id: alpha\nname: Alpha\nload_order: -1\n",
        )
        .unwrap();
        fs::write(mod_a.join("items.yaml"), "items: []\n").unwrap();

        fs::write(mod_off.join("mod.yaml"), "id: off\nenabled: false\n").unwrap();
        fs::write(workshop_item.join("recipes.yaml"), "recipes: []\n").unwrap();

        let reg1 = ModRegistry::discover(&[mods_dir.clone(), workshop_item.clone()]);
        let reg2 = ModRegistry::discover(&[mods_dir.clone(), workshop_item.clone()]);

        assert_eq!(reg1.mod_set_hash, reg2.mod_set_hash);
        assert_ne!(reg1.mod_set_hash, 0);
        let ids: Vec<&str> = reg1.mods.iter().map(|m| m.manifest.id.as_str()).collect();
        assert_eq!(ids, ["alpha", "3000001234", "zeta"]);
        assert_eq!(reg1.active_workshop_ids(), vec![3_000_001_234]);
        assert_eq!(reg1.files_for("items.yaml").len(), 2);
        assert_eq!(reg1.files_for("recipes.yaml").len(), 1);
        assert!(reg1.verify_compatible(reg2.mod_set_hash).is_ok());
        assert!(reg1.verify_compatible(0).is_err());

        // Mutating any mod file changes the mod_set_hash.
        fs::write(mod_a.join("items.yaml"), "items:\n  - name: railgun\n").unwrap();
        let reg3 = ModRegistry::discover(&[mods_dir, workshop_item]);
        assert_ne!(reg3.mod_set_hash, reg1.mod_set_hash);

        let empty = ModRegistry::discover(&[]);
        assert_eq!(empty.mod_set_hash, 0);
        assert!(empty.verify_compatible(0).is_ok());

        let _ = fs::remove_dir_all(&base);
    }
}

//! Powered 3D Nano-Fabricator & Blueprint Duplicator (`Printer 1`).
//!
//! Takes any unlocked item from `BlueprintTable` (`SalvageBP 1`) plus raw
//! feedstock and prints exact copies inside your bunker while powered by
//! `BaseCircuit`, scaling print speed & material efficiency endlessly via
//! `printer_tier` (`1..infinity`).

use serde::{Deserialize, Serialize};

use crate::salvage_blueprint::BlueprintTable;

/// Active 3D print job.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrintJob {
    pub item_id: String,
    pub total_secs: f32,
    pub progress_secs: f32,
    pub quality_mult: f32,
}

/// Powered bunker 3D fabricator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NanoPrinter {
    pub id: String,
    pub printer_tier: u32,
    pub feedstock_units: u32,
    pub current_job: Option<PrintJob>,
    pub completed_prints: Vec<(String, f32)>,
}

impl NanoPrinter {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            printer_tier: 1,
            feedstock_units: 0,
            current_job: None,
            completed_prints: Vec::new(),
        }
    }

    pub fn upgrade_incremental(&mut self, tiers: u32) {
        self.printer_tier = self.printer_tier.saturating_add(tiers);
    }

    pub fn speed_mult(&self) -> f32 {
        1.0 + (self.printer_tier.saturating_sub(1) as f32) * 0.25
    }

    /// Queue a print job for `item_id` if unlocked in `BlueprintTable` and feedstock suffices.
    pub fn start_print(&mut self, item_id: &str, base_cost: u32, base_secs: f32, table: &BlueprintTable) -> bool {
        if self.current_job.is_some() {
            return false;
        }
        let unlocked = table.entries.get(item_id).is_some_and(|e| e.unlocked);
        if !unlocked || self.feedstock_units < base_cost {
            return false;
        }
        self.feedstock_units -= base_cost;
        let q = table.stat_mult(item_id) * (1.0 + (self.printer_tier.saturating_sub(1) as f32) * 0.03);
        self.current_job = Some(PrintJob {
            item_id: item_id.to_string(),
            total_secs: base_secs.max(1.0),
            progress_secs: 0.0,
            quality_mult: q,
        });
        true
    }

    /// Advance printing by `dt_secs` when grid-powered. Returns `Some((item_id, quality_mult))` on finish.
    pub fn tick(&mut self, dt_secs: f32, grid_powered: bool) -> Option<(String, f32)> {
        if !grid_powered {
            return None;
        }
        let speed = self.speed_mult();
        let done = if let Some(job) = self.current_job.as_mut() {
            job.progress_secs += dt_secs * speed;
            job.progress_secs >= job.total_secs
        } else {
            false
        };
        if done
            && let Some(job) = self.current_job.take()
        {
            let res = (job.item_id, job.quality_mult);
            self.completed_prints.push(res.clone());
            Some(res)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nano_printer_requires_unlocked_blueprint_and_scales_endlessly() {
        let mut table = BlueprintTable::default();
        let mut printer = NanoPrinter::new("print-1");
        printer.feedstock_units = 50;

        // Cannot print locked item.
        assert!(!printer.start_print("xeno_rifle", 10, 20.0, &table));

        // Unlock blueprint via dismantle, upgrade printer, then print!
        for _ in 0..4 {
            table.dismantle("xeno_rifle", 2, 2);
        }
        printer.upgrade_incremental(4);
        assert!(printer.start_print("xeno_rifle", 10, 20.0, &table));
        assert!(printer.tick(25.0, false).is_none());

        let (id, q) = printer.tick(10.0, true).expect("upgraded printer should finish in 10s");
        assert_eq!(id, "xeno_rifle");
        assert!(q > 1.10);
    }
}

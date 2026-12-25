//! Receiver settings survive outages. Playback and audio handles belong to the host.
use crate::power::{MunicipalGrid, UtilityKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub trait Station {
    fn id(&self) -> &str;
    fn needs_tower(&self) -> bool;
}

#[derive(Clone, Copy, Debug)]
pub struct Receiver {
    pub key: &'static str,
    pub preset: Option<usize>,
    pub mains: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub station: Option<String>,
    pub citizen: u64,
    pub name: String,
    pub tick: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Receivers(BTreeMap<String, Setting>);

impl Receivers {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Reconstruct switch counts from the restored devices, including circuits
    /// with no remaining sets. Never save a second copy of live power demand.
    pub fn restore_power(
        &self,
        grid: &mut MunicipalGrid,
        definition: &crate::power::MunicipalGridDef,
        dials: &[Receiver],
        circuits: &[Receiver],
        active: impl IntoIterator<Item = Receiver>,
    ) {
        for &receiver in dials.iter().chain(circuits) {
            if receiver.mains
                && !grid.loads.contains_key(receiver.key)
                && let Some(&kw) = definition.loads.get(receiver.key)
            {
                grid.loads.insert(receiver.key.to_owned(), kw);
            }
        }
        for &receiver in dials {
            receiver.sync_dial(grid, self);
        }
        for circuit in circuits.iter().filter(|r| r.mains) {
            grid.set_units(circuit.key, 0);
        }
        for receiver in active {
            if receiver.mains && circuits.iter().any(|c| c.key == receiver.key) {
                grid.set_units(receiver.key, grid.units(receiver.key).saturating_add(1));
            }
        }
    }
}

impl super::CitizenHistory for Receivers {
    fn relocate(&mut self, change: super::CitizenMove) {
        for saved in self.0.values_mut() {
            change.remap(&mut saved.citizen);
        }
    }
}

pub struct Listener<'a> {
    pub citizen: u64,
    pub name: &'a str,
}

#[derive(Clone, Copy)]
pub enum Tune {
    Cycle,
    NextPlaying,
    Select(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    Off,
    Power,
    Tower,
    Missing,
    Busy,
}

impl Receiver {
    pub fn signal(self, grid: &MunicipalGrid, needs_tower: bool) -> Result<(), Unavailable> {
        self.check_supply(grid, 1, needs_tower)
    }

    fn check_supply(
        self,
        grid: &MunicipalGrid,
        units: u32,
        needs_tower: bool,
    ) -> Result<(), Unavailable> {
        if self.mains && !grid.can_supply(self.key, units) {
            return Err(Unavailable::Power);
        }
        if needs_tower && !grid.is_utility_online(UtilityKind::Cell) {
            return Err(Unavailable::Tower);
        }
        Ok(())
    }

    /// Fixed-programme sets share a circuit. Each physical switch contributes
    /// one unit. Listening again does not add another unit.
    pub fn switch(
        self,
        grid: &mut MunicipalGrid,
        on: bool,
        want_on: bool,
        needs_tower: bool,
    ) -> Result<(), Unavailable> {
        let units = grid.units(self.key);
        let next = match (on, want_on) {
            (false, true) => units.saturating_add(1),
            (true, false) => units.saturating_sub(1),
            _ => units,
        };
        if want_on {
            self.check_supply(grid, next, needs_tower)?;
        }
        if self.mains && on != want_on {
            grid.set_units(self.key, next);
        }
        Ok(())
    }

    pub fn sync_dial(self, grid: &mut MunicipalGrid, saved: &Receivers) {
        if !self.mains {
            return;
        }
        let on = self
            .setting(saved)
            .map_or(self.preset.is_some(), |s| s.station.is_some());
        grid.set_units(self.key, u32::from(on));
    }

    pub fn setting<'a>(self, saved: &'a Receivers) -> Option<&'a Setting> {
        saved.0.get(self.key)
    }

    fn selected(self, saved: &Receivers, stations: &[impl Station]) -> Result<usize, Unavailable> {
        let Some(setting) = self.setting(saved) else {
            return self.preset.ok_or(Unavailable::Off);
        };
        let id = setting.station.as_deref().ok_or(Unavailable::Off)?;
        stations
            .iter()
            .position(|s| s.id() == id)
            .ok_or(Unavailable::Missing)
    }

    pub fn reception(
        self,
        saved: &Receivers,
        grid: &MunicipalGrid,
        stations: &[impl Station],
    ) -> Result<usize, Unavailable> {
        let index = self.selected(saved, stations)?;
        self.signal(
            grid,
            stations
                .get(index)
                .ok_or(Unavailable::Missing)?
                .needs_tower(),
        )?;
        Ok(index)
    }

    /// Route planning and the physical switch use the same saved dial.
    /// An outage cannot erase it or turn a failed visit into a retune.
    pub fn next_playing(
        self,
        saved: &Receivers,
        grid: &MunicipalGrid,
        stations: &[impl Station],
    ) -> Result<usize, Unavailable> {
        self.signal(grid, false)?;
        if stations.is_empty() {
            return Err(Unavailable::Missing);
        }
        let start = self
            .selected(saved, stations)
            .ok()
            .filter(|&i| i < stations.len())
            .map_or(0, |i| i + 1);
        (start..stations.len())
            .chain(0..start)
            .find(|&i| self.signal(grid, stations[i].needs_tower()).is_ok())
            .ok_or(Unavailable::Tower)
    }

    /// Only a valid change consumes this receiver's turn. A vanished mod
    /// station stays silent until the user chooses another station.
    pub fn tune(
        self,
        saved: &mut Receivers,
        grid: &mut MunicipalGrid,
        stations: &[impl Station],
        listener: Listener<'_>,
        tick: u64,
        action: Tune,
    ) -> Result<(), Unavailable> {
        self.signal(grid, false)?;
        if stations.is_empty() {
            return Err(Unavailable::Missing);
        }
        if self.setting(saved).is_some_and(|s| s.tick == tick) {
            return Err(Unavailable::Busy);
        }
        let current = self
            .selected(saved, stations)
            .ok()
            .filter(|&i| i < stations.len());
        let start = current.map_or(0, |i| i + 1);
        let next = match action {
            Tune::Select(i) => Some(i),
            Tune::Cycle => (start..stations.len())
                .find(|&i| self.signal(grid, stations[i].needs_tower()).is_ok()),
            Tune::NextPlaying => Some(self.next_playing(saved, grid, stations)?),
        };
        // Only cycle a working station to OFF. A failed attempt while
        // the tower is down must leave the saved selection intact.
        if next.is_none()
            && current.is_none_or(|i| self.signal(grid, stations[i].needs_tower()).is_err())
        {
            return Err(Unavailable::Tower);
        }
        let station = if let Some(i) = next {
            let s = stations.get(i).ok_or(Unavailable::Missing)?;
            self.signal(grid, s.needs_tower())?;
            if Some(i) == current {
                return Ok(());
            }
            Some(s.id().to_owned())
        } else {
            None
        };
        saved.0.insert(
            self.key.to_owned(),
            Setting {
                station,
                citizen: listener.citizen,
                name: listener.name.to_owned(),
                tick,
            },
        );
        self.sync_dial(grid, saved);
        Ok(())
    }
}

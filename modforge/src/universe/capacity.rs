//! Rebuild availability from saved occupants and intentions. The host applies
//! body changes after the decision, so accepted claims count immediately.
use crate::actor::ActorId;
use glam::Vec2;

/// Lower cost wins. Stable keys keep a tie independent of query order on reload.
pub fn best_available<T, K: Ord>(
    options: impl IntoIterator<Item = T>,
    mut rank: impl FnMut(&T) -> Option<(f32, K)>,
) -> Option<T> {
    options
        .into_iter()
        .filter_map(|option| {
            let (cost, key) = rank(&option)?;
            cost.is_finite().then_some((cost, key, option))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)))
        .map(|(_, _, option)| option)
}

/// Preserve numeric coordinate order, including negative coordinates.
pub fn position_key<const N: usize>(at: [f32; N]) -> [u32; N] {
    at.map(|v| {
        if v.is_sign_negative() {
            !v.to_bits()
        } else {
            v.to_bits() ^ (1 << 31)
        }
    })
}

/// Choose from physical spaces using the latest committed positions.
/// The caller moves the existing object before processing the next request.
pub fn nearest_space(
    from: Vec2,
    spaces: impl IntoIterator<Item = Vec2>,
    clearance: f32,
    mut clear: impl FnMut(Vec2, f32) -> bool,
) -> Option<Vec2> {
    best_available(spaces, |&p| {
        clear(p, clearance).then(|| (p.distance_squared(from), position_key(p.to_array())))
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Seat([f32; 3]),
    Vehicle(ActorId),
}

#[derive(Clone, Copy)]
struct Claim {
    place: Place,
    owner: ActorId,
    occupied: bool,
}

#[derive(Default)]
pub struct Capacity {
    claims: Vec<Claim>,
}

impl Capacity {
    /// Choose and hold one destination for this planning pass. The persisted
    /// visit restores it as pending until the actor actually arrives.
    pub fn reserve_best<T, K: Ord>(
        &mut self,
        owner: ActorId,
        options: impl IntoIterator<Item = (Place, T)>,
        mut rank: impl FnMut(&T) -> Option<(f32, K)>,
    ) -> Option<T> {
        let (place, choice) = best_available(options, |(place, option)| {
            if !self.available(*place, owner, 1) {
                return None;
            }
            rank(option)
        })?;
        self.claim(place, owner, 1).then_some(choice)
    }

    pub fn clear(&mut self) {
        self.claims.clear();
    }

    /// Load physical occupants before reservations. Never evict a rider for
    /// a pending request, including when restoring an older save.
    pub fn occupant(&mut self, place: Place, owner: ActorId) {
        self.claims.push(Claim {
            place,
            owner,
            occupied: true,
        });
    }

    /// Pending visits only reserve single-user places. Resolve competing
    /// restored requests by stable actor ID, independent of entity order.
    pub fn pending(&mut self, place: Place, owner: ActorId, until: u64, now: u64) {
        if now >= until || self.claims.iter().any(|c| c.occupied && c.owner == owner) {
            return;
        }
        if let Some(other) = self.claims.iter_mut().find(|c| c.place == place) {
            if !other.occupied && owner < other.owner {
                other.owner = owner;
            }
        } else {
            self.claims.push(Claim {
                place,
                owner,
                occupied: false,
            });
        }
    }

    pub fn available(&self, place: Place, owner: ActorId, capacity: u32) -> bool {
        let mut left = capacity;
        for claim in &self.claims {
            if claim.owner == owner {
                if claim.occupied || claim.place != place {
                    return false;
                }
            } else if claim.place == place {
                left = left.saturating_sub(1);
            }
        }
        left > 0
    }

    pub fn claim(&mut self, place: Place, owner: ActorId, capacity: u32) -> bool {
        self.claim_with(place, owner, capacity, || Ok(())).is_ok()
    }

    /// A service can refuse before the reservation becomes an occupied seat.
    pub fn claim_with<T>(
        &mut self,
        place: Place,
        owner: ActorId,
        capacity: u32,
        accept: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        if !self.available(place, owner, capacity) {
            return Err("This place is taken.".into());
        }
        let receipt = accept()?;
        self.release(owner);
        self.occupant(place, owner);
        Ok(receipt)
    }

    pub fn release(&mut self, owner: ActorId) {
        self.claims.retain(|c| c.owner != owner);
    }
}

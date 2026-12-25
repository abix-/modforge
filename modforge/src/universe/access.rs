//! Interaction geometry and selection shared by planners and actual users.
//! Only the host knows which scene surfaces obstruct a hand.
use glam::{Vec3, Vec3Swizzles};

pub trait Scene {
    fn body(&self, feet: Vec3) -> Vec3;
    fn can_use(&self, body: Vec3, at: Vec3) -> bool;
}

#[derive(Clone, Copy)]
pub struct Reach {
    pub at: Vec3,
    radius: f32,
    height: f32,
    body_offset: f32,
    below: Option<f32>,
}

impl Reach {
    pub fn new(at: Vec3, radius: f32) -> Self {
        Self {
            at,
            radius,
            height: radius,
            body_offset: 0.0,
            below: None,
        }
    }

    /// Horizontal reach with separate limits for objects below and above the feet.
    pub fn shelf(at: Vec3, radius: f32, below: f32, above: f32) -> Self {
        Self {
            below: Some(below),
            height: above,
            ..Self::new(at, radius)
        }
    }

    /// A follower tracks the moving leader until the leader can actually
    /// reach the final meeting point. Both must then reach that same place.
    pub fn meeting(at: Vec3) -> Self {
        Self::new(at, crate::brain::LEAD_DONE)
    }

    pub fn follow(leader: Vec3, destination: Option<Vec3>, scene: &dyn Scene) -> Self {
        destination
            .map(Self::meeting)
            .filter(|site| site.serves(leader, scene))
            .unwrap_or_else(|| Self::new(leader, crate::brain::FOLLOW_NEAR))
    }

    pub fn station(
        at: Vec3,
        radius: f32,
        body_offset: f32,
        used: bool,
        cooldown: f32,
    ) -> Option<Self> {
        (!used && cooldown <= 0.0).then(|| Self {
            body_offset,
            ..Self::new(at, radius)
        })
    }

    pub fn contains_feet(self, feet: Vec3) -> bool {
        self.contains(feet + Vec3::Y * self.body_offset)
    }

    pub fn inset(mut self, margin: f32) -> Self {
        self.radius = (self.radius - margin).max(0.0);
        self
    }

    pub fn radius(self) -> f32 {
        self.radius
    }

    pub fn on_level(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn contains(self, from: Vec3) -> bool {
        if !self.radius.is_finite() || self.radius < 0.0 {
            return false;
        }
        let delta = self.at - from;
        let limit = self.radius * self.radius;
        match self.below {
            Some(below) => {
                delta.y >= -below && delta.y <= self.height && delta.xz().length_squared() <= limit
            }
            None => delta.y.abs() <= self.height && delta.length_squared() <= limit,
        }
    }

    pub fn visible(self, body: Vec3, scene: &impl Scene) -> bool {
        self.contains(body) && scene.can_use(body, self.at)
    }

    pub fn serves(self, feet: Vec3, scene: &dyn Scene) -> bool {
        self.contains_feet(feet) && scene.can_use(scene.body(feet), self.at)
    }
}

/// A stop already in reach wins. Retain a prior stop only while it still
/// serves this need and every leg remains passable. The host samples its mesh.
pub fn service_stop(
    here: Vec3,
    previous: Option<Vec3>,
    sites: impl Iterator<Item = Reach>,
    scene: &impl Scene,
    margin: f32,
    keep: impl Fn(Vec3) -> bool,
    approach: impl Fn(Reach, f32) -> Option<(Vec3, f32)>,
) -> Option<Vec3> {
    let mut stops = smallvec::SmallVec::<[(f32, Reach); 32]>::new();
    let mut retained = None;
    for site in sites {
        if site.serves(here, scene) && keep(here) {
            return Some(here);
        }
        let landing = site.inset(margin);
        if retained.is_none() {
            retained = previous.filter(|&p| landing.serves(p, scene));
        }
        let bound = (here.xz().distance(landing.at.xz()) - landing.radius()).max(0.0);
        stops.push((bound, landing));
    }
    if let Some(at) = retained.filter(|&at| keep(at)) {
        return Some(at);
    }
    stops.sort_unstable_by(|(a, left), (b, right)| {
        a.total_cmp(b)
            .then_with(|| left.at.x.total_cmp(&right.at.x))
            .then_with(|| left.at.z.total_cmp(&right.at.z))
            .then_with(|| left.at.y.total_cmp(&right.at.y))
    });
    let mut best = None;
    let mut cost = f32::INFINITY;
    for (bound, landing) in stops {
        if bound >= cost {
            break;
        }
        if let Some((spot, measured)) = approach(landing, cost)
            && measured >= 0.0
            && measured < cost
        {
            best = Some(spot);
            cost = measured;
        }
    }
    best
}

pub fn select_reachable<T>(
    from: Vec3,
    candidates: impl Iterator<Item = (T, Reach, u8)>,
    accessible: impl Fn(Vec3) -> bool,
) -> Option<T> {
    select_by(from, candidates, |at| from.distance_squared(at), accessible)
}

/// Keep the original target and its terms together. Occluded candidates
/// never mask a usable one, even if the first has higher priority.
pub fn select_by<T>(
    from: Vec3,
    candidates: impl Iterator<Item = (T, Reach, u8)>,
    distance: impl Fn(Vec3) -> f32,
    accessible: impl Fn(Vec3) -> bool,
) -> Option<T> {
    let mut best = None;
    for (target, reach, priority) in candidates {
        if !reach.contains(from) {
            continue;
        }
        let at = reach.at;
        let d = distance(at);
        if !d.is_finite() {
            continue;
        }
        let rank = (std::cmp::Reverse(priority), d, at.x, at.z, at.y);
        if best.as_ref().is_none_or(|(old, _)| rank < *old) && accessible(at) {
            best = Some((rank, target));
        }
    }
    best.map(|(_, target)| target)
}

/// Crosshair look ray and acceptance cone for focused interaction queries.
#[derive(Clone, Copy, Debug)]
pub struct LookRay {
    pub origin: Vec3,
    pub dir: Vec3,
    pub min_cos: f32,
    pub max_distance: f32,
}

impl LookRay {
    pub fn new(origin: Vec3, dir: Vec3, max_angle_deg: f32) -> Self {
        let dir = if dir.is_finite() && dir.length_squared() > 1e-8 {
            dir.normalize()
        } else {
            Vec3::NEG_Z
        };
        let angle = if max_angle_deg.is_finite() {
            max_angle_deg.clamp(0.0, 180.0)
        } else {
            0.0
        };
        Self {
            origin,
            dir,
            min_cos: angle.to_radians().cos(),
            max_distance: f32::INFINITY,
        }
    }

    pub fn with_max_distance(mut self, max_distance: f32) -> Self {
        self.max_distance = if max_distance.is_finite() && max_distance >= 0.0 {
            max_distance
        } else {
            f32::INFINITY
        };
        self
    }
}

/// True when `ray` intersects an oriented box at `center` rotated by `yaw`
/// (inverse of `Quat::from_rotation_y(-yaw)` so local `+X` matches `Facing(yaw)`),
/// expanded on each axis by `pad`.
pub fn ray_hits_oriented_box(
    ray: LookRay,
    center: glam::Vec3,
    yaw: f32,
    half_extents: glam::Vec3,
    pad: f32,
) -> bool {
    if !ray.origin.is_finite()
        || !ray.dir.is_finite()
        || !center.is_finite()
        || !yaw.is_finite()
        || !half_extents.is_finite()
        || !pad.is_finite()
        || ray.max_distance.is_nan()
        || ray.max_distance < 0.0
    {
        return false;
    }
    let dir = if ray.dir.length_squared() > 1e-8 {
        ray.dir.normalize()
    } else {
        return false;
    };
    let inv_rot = glam::Quat::from_rotation_y(yaw);
    let local_origin = inv_rot * (ray.origin - center);
    let local_dir = inv_rot * dir;
    let p = pad.max(0.0);
    let extents = Vec3::new(
        half_extents.x.abs() + p,
        half_extents.y.abs() + p,
        half_extents.z.abs() + p,
    );

    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;
    let o_arr = local_origin.to_array();
    let d_arr = local_dir.to_array();
    let e_arr = extents.to_array();
    for i in 0..3 {
        let o = o_arr[i];
        let d = d_arr[i];
        let e = e_arr[i];
        if d.abs() < 1e-8 {
            if o < -e || o > e {
                return false;
            }
        } else {
            let inv_d = 1.0 / d;
            let mut t1 = (-e - o) * inv_d;
            let mut t2 = (e - o) * inv_d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return false;
            }
        }
    }
    t_min <= t_max && t_max >= 0.0 && t_min <= ray.max_distance
}

/// True when `target` (expanded by `target_radius`) lies within the forward
/// look cone of `ray`.
pub fn is_looked_at(ray: LookRay, target: Vec3, target_radius: f32) -> bool {
    if !ray.origin.is_finite()
        || !ray.dir.is_finite()
        || !ray.min_cos.is_finite()
        || !target.is_finite()
        || !target_radius.is_finite()
    {
        return false;
    }
    let r = target_radius.max(0.0);
    let to = target - ray.origin;
    let dist_sq = to.length_squared();
    if dist_sq <= r * r {
        return true;
    }
    let dist = dist_sq.sqrt();
    if dist <= 1e-6 {
        return true;
    }
    let dir = if ray.dir.length_squared() > 1e-8 {
        ray.dir.normalize()
    } else {
        Vec3::NEG_Z
    };
    if dir.dot(to) <= 0.0 {
        return false;
    }
    let cos_angle = dir.dot(to / dist);
    let threshold = (ray.min_cos - (r / dist).min(0.45)).clamp(-1.0, 1.0);
    cos_angle >= threshold
}

/// Crosshair-first deterministic candidate selection.
///
/// Tuple fields: `(target, reach, direct_hit, requires_look, target_radius, priority)`.
/// Rejects candidates outside `reach.contains(from)` or failing `requires_look && !is_looked_at(...)`,
/// and ranks deterministically by `(Reverse(direct_hit), Reverse(looked_at), Reverse(priority),
/// angular_err, dist_sq, at.x, at.z, at.y)`.
pub fn select_focused<T>(
    from: Vec3,
    ray: LookRay,
    candidates: impl Iterator<Item = (T, Reach, bool, bool, f32, u8)>,
    accessible: impl Fn(Vec3) -> bool,
) -> Option<T> {
    let ray_dir = if ray.dir.is_finite() && ray.dir.length_squared() > 1e-8 {
        ray.dir.normalize()
    } else {
        Vec3::NEG_Z
    };
    let mut best = None;
    for (target, reach, direct_hit, requires_look, target_radius, priority) in candidates {
        if !reach.contains(from) {
            continue;
        }
        let at = reach.at;
        if !at.is_finite() {
            continue;
        }
        let looked_at = is_looked_at(ray, at, target_radius);
        if requires_look && !looked_at {
            continue;
        }
        let dist_sq = from.distance_squared(at);
        if !dist_sq.is_finite() {
            continue;
        }
        let to = at - ray.origin;
        let angular_err = if to.length_squared() <= 1e-12 {
            0.0
        } else {
            1.0 - ray_dir.dot(to.normalize()).clamp(-1.0, 1.0)
        };
        if !angular_err.is_finite() {
            continue;
        }
        let rank = (
            std::cmp::Reverse(direct_hit),
            std::cmp::Reverse(looked_at),
            std::cmp::Reverse(priority),
            angular_err,
            dist_sq,
            at.x,
            at.z,
            at.y,
        );
        if best.as_ref().is_none_or(|(old, _)| rank < *old) && accessible(at) {
            best = Some((rank, target));
        }
    }
    best.map(|(_, target)| target)
}

/// Strict crosshair-first deterministic candidate selection.
///
/// When `ray` is `Some(look_ray)`, ONLY returns an accessible item that passes
/// `is_looked_at` (never falls back to an unseen target outside the look cone).
/// When `ray` is `None` (headless tests), falls back to the best reachable and
/// accessible item without requiring a look ray.
pub fn select_focused_strict<T>(
    from: Vec3,
    ray: Option<LookRay>,
    candidates: impl Iterator<Item = (T, Reach, bool, bool, f32, u8)>,
    accessible: impl Fn(Vec3) -> bool,
) -> Option<T> {
    if let Some(look_ray) = ray {
        return select_focused(
            from,
            look_ray,
            candidates.map(
                |(target, reach, direct_hit, _requires_look, target_radius, priority)| {
                    (target, reach, direct_hit, true, target_radius, priority)
                },
            ),
            accessible,
        );
    }

    let mut best = None;
    for (target, reach, direct_hit, _requires_look, _target_radius, priority) in candidates {
        if !reach.contains(from) {
            continue;
        }
        let at = reach.at;
        if !at.is_finite() {
            continue;
        }
        let dist_sq = from.distance_squared(at);
        if !dist_sq.is_finite() {
            continue;
        }
        let rank = (
            std::cmp::Reverse(direct_hit),
            std::cmp::Reverse(priority),
            dist_sq,
            at.x,
            at.z,
            at.y,
        );
        if best.as_ref().is_none_or(|(old, _)| rank < *old) && accessible(at) {
            best = Some((rank, target));
        }
    }
    best.map(|(_, target)| target)
}

/// One candidate submitted to the single-owner `InteractionPipeline`.
#[derive(Clone, Debug, PartialEq)]
pub struct InteractionCandidate<T> {
    pub id: u64,
    pub payload: T,
    pub priority: u8,
    pub requires_look: bool,
    pub look_dot: f32,
    pub dist_sq: f32,
    pub label: String,
}

/// Single-owner interaction pipeline that collects candidates across subsystems
/// and resolves one deterministic winner per frame.
#[derive(Clone, Debug)]
pub struct InteractionPipeline<T> {
    candidates: Vec<InteractionCandidate<T>>,
}

impl<T> Default for InteractionPipeline<T> {
    fn default() -> Self {
        Self {
            candidates: Vec::new(),
        }
    }
}

impl<T> InteractionPipeline<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.candidates.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.candidates.is_empty()
    }

    pub fn len(&self) -> usize {
        self.candidates.len()
    }

    pub fn offer(&mut self, candidate: InteractionCandidate<T>) {
        self.candidates.push(candidate);
    }

    /// Offer a candidate evaluated against `ray` and `target`.
    /// Rejects non-finite inputs, candidates beyond `max_dist`, and
    /// `requires_look` candidates with `look_dot < min_dot` or `look_dot < 0.0`.
    #[allow(clippy::too_many_arguments)]
    pub fn offer_with_ray(
        &mut self,
        id: u64,
        payload: T,
        priority: u8,
        requires_look: bool,
        ray: &LookRay,
        target: [f32; 3],
        max_dist: f32,
        min_dot: f32,
        label: impl Into<String>,
    ) {
        let target_pos = Vec3::from_array(target);
        if !ray.origin.is_finite()
            || !ray.dir.is_finite()
            || !target_pos.is_finite()
            || !max_dist.is_finite()
            || max_dist < 0.0
            || !min_dot.is_finite()
        {
            return;
        }
        let to = target_pos - ray.origin;
        let dist_sq = to.length_squared();
        if !dist_sq.is_finite() || dist_sq > max_dist * max_dist {
            return;
        }
        let ray_dir = if ray.dir.length_squared() > 1e-8 {
            ray.dir.normalize()
        } else {
            Vec3::NEG_Z
        };
        let look_dot = if dist_sq <= 1e-12 {
            1.0
        } else {
            ray_dir.dot(to / dist_sq.sqrt()).clamp(-1.0, 1.0)
        };
        if !look_dot.is_finite() {
            return;
        }
        if requires_look && (look_dot < min_dot || look_dot < 0.0) {
            return;
        }
        self.candidates.push(InteractionCandidate {
            id,
            payload,
            priority,
            requires_look,
            look_dot,
            dist_sq,
            label: label.into(),
        });
    }

    /// Resolve the single deterministic winner:
    /// higher `priority`, then looked-at (`look_dot > 0.0`) before fallback,
    /// then higher `look_dot`, then smaller `dist_sq`, then smaller `id`.
    /// Never returns a `requires_look` candidate with `look_dot < 0.0`.
    pub fn resolve(self) -> Option<InteractionCandidate<T>> {
        self.candidates
            .into_iter()
            .filter(is_valid_candidate)
            .min_by(cmp_candidates)
    }
}

fn is_valid_candidate<T>(c: &InteractionCandidate<T>) -> bool {
    c.look_dot.is_finite()
        && c.dist_sq.is_finite()
        && c.dist_sq >= 0.0
        && (!c.requires_look || c.look_dot >= 0.0)
}

fn cmp_candidates<T>(
    a: &InteractionCandidate<T>,
    b: &InteractionCandidate<T>,
) -> std::cmp::Ordering {
    let a_looked = a.look_dot > 0.0;
    let b_looked = b.look_dot > 0.0;
    b.priority
        .cmp(&a.priority)
        .then_with(|| b_looked.cmp(&a_looked))
        .then_with(|| b.look_dot.total_cmp(&a.look_dot))
        .then_with(|| a.dist_sq.total_cmp(&b.dist_sq))
        .then_with(|| a.id.cmp(&b.id))
}

/// Persistent per-producer interaction pipeline that stores one deterministic slot
/// per `u8` producer id and resolves the winner non-destructively via `resolve_peek`.
#[derive(Clone, Debug)]
pub struct SlottedInteractionPipeline<T> {
    slots: std::collections::BTreeMap<u8, InteractionCandidate<T>>,
}

impl<T> Default for SlottedInteractionPipeline<T> {
    fn default() -> Self {
        Self {
            slots: std::collections::BTreeMap::new(),
        }
    }
}

impl<T> SlottedInteractionPipeline<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_slot(&mut self, slot: u8, candidate: Option<InteractionCandidate<T>>) {
        match candidate {
            Some(c) => {
                self.slots.insert(slot, c);
            }
            None => {
                self.slots.remove(&slot);
            }
        }
    }

    pub fn clear_slot(&mut self, slot: u8) {
        self.slots.remove(&slot);
    }

    pub fn clear_all(&mut self) {
        self.slots.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Non-draining deterministic winner across all occupied slots using the
    /// exact same ranking as `InteractionPipeline::resolve`, breaking final ties
    /// by smaller `slot`.
    pub fn resolve_peek(&self) -> Option<&InteractionCandidate<T>> {
        self.slots
            .iter()
            .filter(|(_, c)| is_valid_candidate(*c))
            .min_by(|(slot_a, a), (slot_b, b)| {
                cmp_candidates(*a, *b).then_with(|| slot_a.cmp(slot_b))
            })
            .map(|(_, c)| c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_looked_at_rejects_tram_behind_camera_and_accepts_ahead() {
        let ray = LookRay::new(Vec3::new(0.0, 1.6, 0.0), Vec3::NEG_Z, 30.0);
        let tram_behind = Vec3::new(0.0, 1.6, 4.0);
        let tram_ahead = Vec3::new(0.4, 1.6, -5.0);

        assert!(!is_looked_at(ray, tram_behind, 1.2));
        assert!(is_looked_at(ray, tram_ahead, 1.2));
    }

    #[test]
    fn select_focused_picks_looked_at_coffee_cart_ahead_over_closer_tram_behind() {
        let player_pos = Vec3::new(0.0, 1.6, 0.0);
        let ray = LookRay::new(player_pos, Vec3::NEG_Z, 28.0);

        let tram_pos = Vec3::new(0.0, 1.6, 1.8); // Closer, but behind the player
        let coffee_cart_pos = Vec3::new(0.0, 1.6, -3.5); // Farther, but directly ahead

        let candidates = [
            ("tram", Reach::new(tram_pos, 5.0), false, false, 1.0, 10),
            (
                "coffee_cart",
                Reach::new(coffee_cart_pos, 5.0),
                false,
                true,
                0.8,
                5,
            ),
        ];

        let chosen = select_focused(player_pos, ray, candidates.into_iter(), |_| true);
        assert_eq!(chosen, Some("coffee_cart"));
    }

    #[test]
    fn interaction_pipeline_ranks_priority_look_dist_and_id_deterministically() {
        let ray = LookRay::new(Vec3::new(0.0, 1.6, 0.0), Vec3::NEG_Z, 30.0);
        let mut pipe = InteractionPipeline::new();
        assert!(pipe.is_empty());

        // Fallback behind player, same priority as looked-at target ahead.
        pipe.offer_with_ray(
            10,
            "behind_bench",
            5,
            false,
            &ray,
            [0.0, 1.6, 1.5],
            5.0,
            0.7,
            "Sit",
        );
        // Looked-at target ahead.
        pipe.offer_with_ray(
            20,
            "coffee_cart",
            5,
            true,
            &ray,
            [0.0, 1.6, -3.0],
            5.0,
            0.7,
            "Order Coffee",
        );
        // Out of range: rejected.
        pipe.offer_with_ray(
            30,
            "far_door",
            9,
            true,
            &ray,
            [0.0, 1.6, -12.0],
            5.0,
            0.7,
            "Open",
        );
        // Requires look but behind camera: rejected.
        pipe.offer_with_ray(
            40,
            "rear_radio",
            9,
            true,
            &ray,
            [0.0, 1.6, 2.0],
            5.0,
            0.7,
            "Tune",
        );
        assert_eq!(pipe.len(), 2);

        let winner = pipe.resolve().expect("expected coffee_cart winner");
        assert_eq!(winner.id, 20);
        assert_eq!(winner.payload, "coffee_cart");
        assert_eq!(winner.label, "Order Coffee");
    }

    #[test]
    fn interaction_pipeline_never_returns_requires_look_with_negative_dot_and_breaks_ties_by_id() {
        let mut pipe = InteractionPipeline::new();
        pipe.offer(InteractionCandidate {
            id: 1,
            payload: "invalid_look",
            priority: 20,
            requires_look: true,
            look_dot: -0.25,
            dist_sq: 1.0,
            label: "Bad".into(),
        });
        pipe.offer(InteractionCandidate {
            id: 5,
            payload: "tie_high_id",
            priority: 10,
            requires_look: true,
            look_dot: 0.95,
            dist_sq: 4.0,
            label: "Five".into(),
        });
        pipe.offer(InteractionCandidate {
            id: 2,
            payload: "tie_low_id",
            priority: 10,
            requires_look: true,
            look_dot: 0.95,
            dist_sq: 4.0,
            label: "Two".into(),
        });

        let winner = pipe.resolve().expect("expected tie_low_id winner");
        assert_eq!(winner.id, 2);
        assert_eq!(winner.payload, "tie_low_id");
    }

    #[test]
    fn select_focused_strict_returns_none_when_only_unseen_target_behind_player() {
        let player_pos = Vec3::new(0.0, 1.6, 0.0);
        let ray = LookRay::new(player_pos, Vec3::NEG_Z, 28.0);
        let behind_station = Vec3::new(0.0, 1.6, 1.5);

        let candidates = [(
            "behind_station",
            Reach::new(behind_station, 5.0),
            true,
            false,
            1.0,
            20,
        )];

        let chosen = select_focused_strict(player_pos, Some(ray), candidates.into_iter(), |_| true);
        assert_eq!(chosen, None);
    }

    #[test]
    fn select_focused_strict_selects_accessible_looked_at_target_ahead() {
        let player_pos = Vec3::new(0.0, 1.6, 0.0);
        let ray = LookRay::new(player_pos, Vec3::NEG_Z, 28.0);
        let blocked_ahead = Vec3::new(0.0, 1.6, -2.0);
        let open_ahead = Vec3::new(0.0, 1.6, -3.5);
        let behind = Vec3::new(0.0, 1.6, 1.0);

        let candidates = [
            ("behind", Reach::new(behind, 5.0), false, false, 1.0, 20),
            (
                "blocked_ahead",
                Reach::new(blocked_ahead, 5.0),
                false,
                false,
                0.8,
                15,
            ),
            (
                "open_ahead",
                Reach::new(open_ahead, 5.0),
                false,
                true,
                0.8,
                5,
            ),
        ];

        let chosen = select_focused_strict(player_pos, Some(ray), candidates.into_iter(), |at| {
            at.z < -2.5
        });
        assert_eq!(chosen, Some("open_ahead"));
    }

    #[test]
    fn select_focused_strict_none_ray_falls_back_to_nearest_accessible() {
        let player_pos = Vec3::new(0.0, 1.6, 0.0);
        let near_behind = Vec3::new(0.0, 1.6, 1.5);
        let far_ahead = Vec3::new(0.0, 1.6, -3.5);

        let candidates = [
            ("far_ahead", Reach::new(far_ahead, 5.0), false, true, 0.8, 5),
            (
                "near_behind",
                Reach::new(near_behind, 5.0),
                false,
                true,
                0.8,
                5,
            ),
        ];

        let chosen = select_focused_strict(player_pos, None, candidates.into_iter(), |_| true);
        assert_eq!(chosen, Some("near_behind"));
    }

    #[test]
    fn slotted_pipeline_crud_and_non_draining_resolve_peek() {
        let mut pipe = SlottedInteractionPipeline::new();
        assert!(pipe.is_empty());
        assert_eq!(pipe.len(), 0);
        assert_eq!(pipe.resolve_peek(), None);

        pipe.set_slot(
            2,
            Some(InteractionCandidate {
                id: 10,
                payload: "fallback",
                priority: 5,
                requires_look: false,
                look_dot: -0.5,
                dist_sq: 1.0,
                label: "Fallback".into(),
            }),
        );
        pipe.set_slot(
            1,
            Some(InteractionCandidate {
                id: 20,
                payload: "looked_at",
                priority: 5,
                requires_look: true,
                look_dot: 0.9,
                dist_sq: 4.0,
                label: "LookedAt".into(),
            }),
        );
        assert!(!pipe.is_empty());
        assert_eq!(pipe.len(), 2);

        // Non-draining: repeated peeks return the same winner without clearing slots.
        let first = pipe.resolve_peek().expect("expected looked_at winner");
        assert_eq!(first.payload, "looked_at");
        let second = pipe
            .resolve_peek()
            .expect("expected same winner on second peek");
        assert_eq!(second.payload, "looked_at");
        assert_eq!(pipe.len(), 2);

        // Removing winning slot falls through to remaining slot.
        pipe.set_slot(1, None);
        assert_eq!(pipe.len(), 1);
        assert_eq!(pipe.resolve_peek().map(|c| c.payload), Some("fallback"));

        pipe.clear_slot(2);
        assert!(pipe.is_empty());
        assert_eq!(pipe.resolve_peek(), None);

        pipe.set_slot(
            4,
            Some(InteractionCandidate {
                id: 1,
                payload: "temp",
                priority: 1,
                requires_look: false,
                look_dot: 0.5,
                dist_sq: 1.0,
                label: "Temp".into(),
            }),
        );
        pipe.clear_all();
        assert!(pipe.is_empty());
        assert_eq!(pipe.len(), 0);
    }

    #[test]
    fn slotted_pipeline_skips_invalid_look_and_breaks_ties_by_id_then_slot() {
        let mut pipe = SlottedInteractionPipeline::default();
        // Invalid requires_look with negative look_dot: skipped despite high priority.
        pipe.set_slot(
            0,
            Some(InteractionCandidate {
                id: 1,
                payload: "invalid_look",
                priority: 50,
                requires_look: true,
                look_dot: -0.1,
                dist_sq: 0.5,
                label: "Bad".into(),
            }),
        );
        // Same priority, look_dot, dist_sq, and id: smaller slot wins.
        pipe.set_slot(
            7,
            Some(InteractionCandidate {
                id: 10,
                payload: "slot_7",
                priority: 10,
                requires_look: true,
                look_dot: 0.95,
                dist_sq: 2.0,
                label: "Seven".into(),
            }),
        );
        pipe.set_slot(
            3,
            Some(InteractionCandidate {
                id: 10,
                payload: "slot_3",
                priority: 10,
                requires_look: true,
                look_dot: 0.95,
                dist_sq: 2.0,
                label: "Three".into(),
            }),
        );

        let winner = pipe.resolve_peek().expect("expected slot_3 winner");
        assert_eq!(winner.payload, "slot_3");

        // Smaller id beats smaller slot when priority/look_dot/dist_sq tie.
        pipe.set_slot(
            9,
            Some(InteractionCandidate {
                id: 5,
                payload: "slot_9_lower_id",
                priority: 10,
                requires_look: true,
                look_dot: 0.95,
                dist_sq: 2.0,
                label: "Nine".into(),
            }),
        );
        let winner = pipe
            .resolve_peek()
            .expect("expected slot_9_lower_id winner");
        assert_eq!(winner.payload, "slot_9_lower_id");
    }

    #[test]
    fn ray_hits_oriented_box_direct_hit_side_miss_and_rotated_yaw() {
        let bike_center = Vec3::new(0.0, 0.7, -3.0);
        let bike_half = Vec3::new(0.9, 0.55, 0.35);

        // Direct hit aiming straight at the bicycle center.
        let direct =
            LookRay::new(Vec3::new(0.0, 0.7, 0.0), Vec3::NEG_Z, 30.0).with_max_distance(5.0);
        assert!(ray_hits_oriented_box(
            direct,
            bike_center,
            0.0,
            bike_half,
            0.25
        ));

        // Side miss: aiming at an adjacent bike rack 1.8m to the right.
        let rack_dir = (Vec3::new(1.8, 0.7, -3.0) - Vec3::new(0.0, 0.7, 0.0)).normalize();
        let side_miss =
            LookRay::new(Vec3::new(0.0, 0.7, 0.0), rack_dir, 30.0).with_max_distance(5.0);
        assert!(!ray_hits_oriented_box(
            side_miss,
            bike_center,
            0.0,
            bike_half,
            0.25
        ));

        // Distance cap: beyond max_distance should miss.
        let short_ray =
            LookRay::new(Vec3::new(0.0, 0.7, 0.0), Vec3::NEG_Z, 30.0).with_max_distance(1.5);
        assert!(!ray_hits_oriented_box(
            short_ray,
            bike_center,
            0.0,
            bike_half,
            0.25
        ));

        // Rotated yaw: long car (half_x = 2.2, half_z = 0.9) rotated 90 deg so length runs along +Z.
        let car_center = Vec3::new(4.0, 0.8, 0.0);
        let car_half = Vec3::new(2.2, 0.7, 0.9);
        let yaw = std::f32::consts::FRAC_PI_2;
        // Aiming at (4.0, 0.8, 1.8) hits the rotated car's extended +Z hood,
        // but would have missed an unrotated car (whose Z extent is only 0.9 + 0.1 = 1.0).
        let aim_hood = (Vec3::new(4.0, 0.8, 1.8) - Vec3::new(0.0, 0.8, 1.8)).normalize();
        let ray_hood =
            LookRay::new(Vec3::new(0.0, 0.8, 1.8), aim_hood, 30.0).with_max_distance(6.0);
        assert!(ray_hits_oriented_box(
            ray_hood, car_center, yaw, car_half, 0.1
        ));
        assert!(!ray_hits_oriented_box(
            ray_hood, car_center, 0.0, car_half, 0.1
        ));
    }
}

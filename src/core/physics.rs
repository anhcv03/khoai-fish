use super::types::*;
use rand::Rng;
pub const FOOD_LIFETIME: f32 = 120.;
const SINK_SPEED: f32 = 24.;
const FOOD_DAMPING: f32 = 4.5;
const FORAGE_SPEED_MULTIPLIER: f32 = 6.;
const CHASE_TURN_RATE: f32 = 10.;
const CHASE_ACCELERATION: f32 = 48.;
const MAX_TURN_RATE: f32 = 3.2;
#[derive(Clone, Copy, Debug)]
pub struct PosteriorEvidence {
    pub visit_score: f32,
    pub recency_rank: Option<usize>,
    pub current_fish: usize,
    pub max_capacity: usize,
    pub distance: f32,
}

pub fn normalized_posteriors(candidates: &[PosteriorEvidence]) -> Vec<f32> {
    let prior_total: f32 = candidates
        .iter()
        .map(|item| item.visit_score.max(0.0) + 1.0)
        .sum();
    if prior_total <= 0.0 {
        return vec![0.0; candidates.len()];
    }
    let weights: Vec<f32> = candidates
        .iter()
        .map(|item| {
            let prior = (item.visit_score.max(0.0) + 1.0) / prior_total;
            let recency = item
                .recency_rank
                .map_or(0.12, |rank| (0.60 - rank as f32 * 0.05).max(0.15));
            let capacity = if item.max_capacity == 0 {
                0.0
            } else {
                (1.0 - item.current_fish as f32 / item.max_capacity as f32).max(0.0)
            };
            let proximity = (-item.distance.max(0.0) / 450.0).exp();
            prior * recency * capacity * proximity
        })
        .collect();
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        return vec![0.0; candidates.len()];
    }
    weights.into_iter().map(|weight| weight / total).collect()
}

pub fn habitat_posteriors(candidates: &[PosteriorEvidence], active: bool) -> Vec<f32> {
    let conditional = normalized_posteriors(candidates);
    if conditional.iter().all(|probability| *probability == 0.0) {
        return std::iter::once(1.0)
            .chain(std::iter::repeat_n(0.0, candidates.len()))
            .collect();
    }
    const DESKTOP_PRIOR: f32 = 0.5;
    let desktop_time = if active { 0.90 } else { 0.10 };
    let container_time = 1.0 - desktop_time;
    let desktop_weight = DESKTOP_PRIOR * desktop_time;
    let container_weight = (1.0 - DESKTOP_PRIOR) * container_time;
    let normalizer = desktop_weight + container_weight;
    std::iter::once(desktop_weight / normalizer)
        .chain(
            conditional
                .into_iter()
                .map(|probability| probability * container_weight / normalizer),
        )
        .collect()
}

pub fn local_folder_posteriors(children: &[PosteriorEvidence]) -> Vec<f32> {
    let weights: Vec<f32> = children
        .iter()
        .map(|child| {
            let capacity = if child.max_capacity == 0 {
                0.0
            } else {
                (1.0 - child.current_fish as f32 / child.max_capacity as f32).max(0.0)
            };
            let recency = child
                .recency_rank
                .map_or(0.25, |rank| (0.60 - rank as f32 * 0.05).max(0.25));
            capacity * recency
        })
        .collect();
    let child_total: f32 = weights.iter().sum();
    let normalizer = if child_total > 0.0 { 1.0 } else { 0.70 };
    std::iter::once(0.45 / normalizer)
        .chain(std::iter::once(0.25 / normalizer))
        .chain(weights.into_iter().map(|weight| {
            if child_total > 0.0 {
                0.30 * weight / child_total
            } else {
                0.0
            }
        }))
        .collect()
}

pub fn weighted_index(weights: &[f32], roll: f32) -> Option<usize> {
    let total: f32 = weights
        .iter()
        .copied()
        .filter(|weight| weight.is_finite() && *weight > 0.0)
        .sum();
    if total <= 0.0 {
        return None;
    }
    let mut draw = roll.clamp(0.0, 1.0 - f32::EPSILON) * total;
    for (index, &weight) in weights.iter().enumerate() {
        if weight.is_finite() && weight > 0.0 {
            if draw < weight {
                return Some(index);
            }
            draw -= weight;
        }
    }
    weights
        .iter()
        .rposition(|weight| weight.is_finite() && *weight > 0.0)
}

#[derive(Clone, Copy)]
pub struct BehaviorProfile {
    pub cohesion: f32,
    pub alignment: f32,
    pub turning: f32,
    pub cursor_radius: f32,
    pub cursor_force: f32,
    pub preferred_weight: f32,
}

pub fn behavior_profile(behavior: BehaviorArchetype) -> BehaviorProfile {
    match behavior {
        BehaviorArchetype::Schooling => BehaviorProfile {
            cohesion: 2.2,
            alignment: 1.8,
            turning: 1.4,
            cursor_radius: 1.3,
            cursor_force: 12.,
            preferred_weight: 1.,
        },
        BehaviorArchetype::GracefulCruiser => BehaviorProfile {
            cohesion: 0.5,
            alignment: 0.5,
            turning: 0.38,
            cursor_radius: 0.75,
            cursor_force: 4.,
            preferred_weight: 2.,
        },
        BehaviorArchetype::Territorial => BehaviorProfile {
            cohesion: 0.,
            alignment: 0.,
            turning: 1.,
            cursor_radius: 1.,
            cursor_force: 7.,
            preferred_weight: 1.,
        },
        BehaviorArchetype::BottomDweller => BehaviorProfile {
            cohesion: 0.35,
            alignment: 0.5,
            turning: 0.75,
            cursor_radius: 0.9,
            cursor_force: 5.,
            preferred_weight: 1.,
        },
        BehaviorArchetype::PatrolPredator => BehaviorProfile {
            cohesion: 0.1,
            alignment: 0.2,
            turning: 0.3,
            cursor_radius: 0.6,
            cursor_force: 3.,
            preferred_weight: 1.,
        },
    }
}

pub fn update_facing(fish: &mut Fish) {
    if fish.vx > 12. {
        fish.facing_left = false;
    }
    if fish.vx < -12. {
        fish.facing_left = true;
    }
}

pub fn portal_capture(from: (f32, f32), to: (f32, f32), bounds: Rect) -> bool {
    let center = bounds.center();
    let radius = (bounds.w as f32 * 0.5)
        .hypot(bounds.h as f32 * 0.5)
        .max(24.0);
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let length_sq = dx * dx + dy * dy;
    let t = if length_sq > 0.0 {
        ((center.0 - from.0) * dx + (center.1 - from.1) * dy) / length_sq
    } else {
        0.0
    }
    .clamp(0.0, 1.0);
    bounds.contains(to.0, to.1)
        || (from.0 + t * dx - center.0).hypot(from.1 + t * dy - center.1) <= radius
}

pub struct Neighbors<'a> {
    pub fish: &'a [Fish],
    pub species: &'a [Species],
    pub food: &'a [Food],
    pub tanks: &'a [u64],
    pub pools: &'a [WindowPool],
}

pub fn food_bounds(food: &Food, pools: &[WindowPool]) -> Option<Rect> {
    match food.owner_window_id {
        None => pools
            .first()
            .filter(|pool| pool.window_id == 0 && pool.target_path == food.container_path),
        Some(id) => pools.iter().find(|pool| {
            pool.window_id == id && pool.target_path == food.container_path && !pool.is_minimized
        }),
    }
    .map(|pool| pool.bounds)
}

pub fn can_access_food(fish: &Fish, food: &Food, connected: &[u64]) -> bool {
    let owner = (fish.owner_window_id != 0).then_some(fish.owner_window_id);
    (fish.current_container == food.container_path && owner == food.owner_window_id)
        || (fish.owner_window_id != 0
            && food
                .owner_window_id
                .is_some_and(|id| id != fish.owner_window_id && connected.contains(&id)))
}

// Floor animals move horizontally. Include the space between the belly
// and the floor, including the seahorse's maximum hover clearance.
fn floor_distance(f: &Fish, food: &Food, (id, width, height): (usize, f32, f32)) -> (f32, f32) {
    let hover = if id == super::sprite::natural::SEAHORSE {
        23.
    } else {
        0.
    };
    let dy = food.y - f.screen_y;
    let vertical = dy - dy.clamp(0., height * 0.5 + hover);
    let horizontal = ((food.x - f.screen_x).abs() - width * 0.5).max(0.);
    (horizontal, vertical)
}

pub fn consume(f: &mut Fish, food: &Food) {
    f.eat_pellet();
    // One pending dropping per full fish. Recycling never schedules another.
    if !food.dropping && f.appetite() == 0. && f.digestion.is_none() {
        f.digestion = Some(11. + 6. * sample(f.id, food.id as u32));
    }
}

pub fn digest(f: &mut Fish, dt: f32, food: &mut Vec<Food>, next_id: &mut u64, limit: usize) {
    let Some(left) = f.digestion else {
        return;
    };
    if f.appetite() > 0. {
        f.digestion = None;
        return;
    }
    if left > dt {
        f.digestion = Some(left - dt);
        return;
    }
    f.digestion = None;
    if f.dormant || food.len() >= limit {
        return;
    }
    food.push(Food {
        dropping: true,
        id: *next_id,
        x: f.screen_x,
        y: f.screen_y + 6.,
        vx: -f.vx * 0.1,
        vy: 0.,
        age: 0.,
        owner_window_id: (f.owner_window_id != 0).then_some(f.owner_window_id),
        container_path: f.current_container.clone(),
    });
    *next_id = next_id.wrapping_add(1);
}

fn edible(s: &Species, food: &Food) -> bool {
    !food.dropping || s.behavior == BehaviorArchetype::BottomDweller
}

pub fn can_eat(f: &Fish, s: &Species, food: &Food, radius: f32) -> bool {
    if f.appetite() == 0. || !edible(s, food) {
        return false;
    }
    if let Some((id, w, h)) = super::sprite::natural::floor_size(s) {
        let g = f.growth.factor();
        let (x, y) = floor_distance(f, food, (id, w * g, h * g));
        return x <= 3. && y.abs() <= 11.;
    }
    (food.x - f.screen_x).hypot(food.y - f.screen_y) <= radius
}

pub fn food_remaining_time(food: &Food, _bounds: Rect) -> f32 {
    (FOOD_LIFETIME - food.age).max(0.)
}

pub fn food_intercept(
    fish: &Fish,
    food: &Food,
    bounds: Rect,
    base_speed: f32,
) -> Option<((f32, f32), f32)> {
    if !bounds.contains(food.x, food.y) || base_speed <= 0. {
        return None;
    }
    let available = food_remaining_time(food, bounds);
    if available <= 0. {
        return None;
    }
    let distance = (food.x - fish.screen_x).hypot(food.y - fish.screen_y);
    let travel = distance / (base_speed * FORAGE_SPEED_MULTIPLIER);
    if travel > available * 0.9 {
        return None;
    }
    let lead = (travel * 0.6).min(0.5);
    let drift = (1. - (-FOOD_DAMPING * lead).exp()) / FOOD_DAMPING;
    let target = (
        (food.x + food.vx * drift).clamp(bounds.x as f32, (bounds.x + bounds.w - 1) as f32),
        (food.y + food.vy * drift + SINK_SPEED * lead)
            .clamp(bounds.y as f32, (bounds.y + bounds.h - 1) as f32),
    );
    Some((target, travel))
}

pub fn food_burst_velocity(rng: &mut impl Rng) -> (f32, f32) {
    let theta = rng.gen_range(0.0..std::f32::consts::TAU);
    let speed = rng.gen_range(35.0..=185.0);
    (theta.cos() * speed, theta.sin() * speed)
}

fn scent_sample(id: usize, phase: f32) -> f32 {
    sample(id, (phase.max(0.0) * 4.0).floor() as u32)
}

fn sample(id: usize, tick: u32) -> f32 {
    let mut value = (id as u32).wrapping_mul(0x9e3779b9) ^ tick.wrapping_mul(0x85ebca6b);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846ca68b);
    value ^= value >> 16;
    value as f32 / u32::MAX as f32 * 2.0 - 1.0
}

fn scent_direction(dx: f32, dy: f32, radius: f32, sample: f32) -> ((f32, f32), f32) {
    let distance = dx.hypot(dy);
    let ratio = (distance / radius).clamp(0.0, 1.0);
    let angle = dy.atan2(dx) + sample.clamp(-1.0, 1.0) * 0.65 * ratio;
    ((angle.cos(), angle.sin()), ratio)
}

fn forage_speed(max_speed: f32, ratio: f32) -> f32 {
    max_speed * FORAGE_SPEED_MULTIPLIER * (1.0 - 0.25 * ratio)
}

fn integrate_steering(f: &mut Fish, desired: (f32, f32), max_accel: f32, dt: f32) {
    if dt <= 0.0 {
        return;
    }
    let current_speed = f.vx.hypot(f.vy);
    let desired_speed = desired.0.hypot(desired.1);
    let mut target = desired;
    if current_speed > 0.001 && desired_speed > 0.001 {
        let heading = f.vy.atan2(f.vx);
        let desired_heading = desired.1.atan2(desired.0);
        let delta = (desired_heading - heading + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let rate = if f.state == FishState::SeekFood {
            CHASE_TURN_RATE
        } else if matches!(f.state, FishState::Chasing | FishState::Evading) {
            7.
        } else {
            MAX_TURN_RATE
        };
        let next = heading + delta.clamp(-rate * dt, rate * dt);
        target = (next.cos() * desired_speed, next.sin() * desired_speed);
    }
    let change = (target.0 - f.vx, target.1 - f.vy);
    let change_length = change.0.hypot(change.1);
    let scale = if change_length > max_accel * dt {
        max_accel * dt / change_length
    } else {
        1.0
    };
    f.vx += change.0 * scale;
    f.vy += change.1 * scale;
}

pub fn connected_windows(owner: u64, pools: &[WindowPool]) -> Vec<u64> {
    let mut connected = vec![owner];
    if owner == 0 {
        return connected;
    }
    let mut index = 0;
    while index < connected.len() {
        if let Some(current) = pools
            .iter()
            .find(|p| p.window_id == connected[index] && !p.is_minimized)
        {
            for pool in pools.iter().filter(|p| p.window_id != 0 && !p.is_minimized) {
                if current.bounds.overlaps(&pool.bounds) && !connected.contains(&pool.window_id) {
                    connected.push(pool.window_id);
                }
            }
        }
        index += 1;
    }
    connected
}

// Randomized initial phases and per-animal intervals keep schools out of sync.
// Hold each pace for a while. Steering limits acceleration between bouts.
fn cruise(f: &Fish) -> f32 {
    let interval = 2.6 + sample(f.id, 71) * 1.1;
    let roll = sample(f.id, (f.visual_phase / interval) as u32);
    if roll.abs() < 0.32 {
        1.
    } else if roll < 0. {
        1. + 0.65 * roll
    } else {
        1. + 0.70 * roll
    }
}

pub fn startle(f: &mut Fish, s: &Species, area: Rect, x: f32, y: f32) {
    if f.dormant || f.state == FishState::Evacuate {
        return;
    }
    let (cx, cy) = display_center(f, s, area);
    let (mut dx, mut dy) = (cx - x, cy - y);
    if dx.hypot(dy) > 120. {
        return;
    }
    if super::sprite::natural::floor_size(s).is_some() {
        dy = 0.;
    }
    if dx.hypot(dy) < 0.01 {
        dx = if f.facing_left { -1. } else { 1. };
    }
    let burst = s.base_speed * 25. * 3.2 / dx.hypot(dy);
    f.vx = dx * burst;
    f.vy = dy * burst;
    f.target_food_id = None;
    end_hunt(f);
    f.startle_remaining = 0.32;
    f.state = FishState::Startled;
    update_facing(f);
}

// Bias the desired velocity inward before contact. A reflected fish keeps
// moving away even if a nearby cursor or flock continues pushing outward.
fn wall_turn(pos: f32, lo: i32, span: i32, velocity: f32, speed: f32) -> f32 {
    if span <= 0 {
        return 0.;
    }
    let margin = (speed * 0.55 + 10.).min(span as f32 * 0.45);
    let near = pos - lo as f32;
    let far = span as f32 - near;
    let push = (1. - near.min(far) / margin).clamp(0., 1.) * speed * 0.8;
    if push == 0. {
        velocity
    } else if near < far {
        velocity.max(push)
    } else {
        velocity.min(-push)
    }
}

fn body_scale(f: &Fish, s: &Species) -> f32 {
    s.visual_scale.clamp(0.5, 2.) * f.growth.factor()
}

fn end_hunt(f: &mut Fish) {
    if matches!(f.hunt, Hunt::Pursuing { .. }) {
        f.hunt = Hunt::Resting(9. + 3. * sample(f.id, f.visual_phase as u32));
    }
}

// Read the same pre-step snapshot as flocking. A school shares a local
// alarm, but only a predator can initiate a chase.
fn social_velocity(
    f: &mut Fish,
    bounds: Rect,
    s: &Species,
    neighbors: &Neighbors<'_>,
    speed: f32,
    dt: f32,
) -> Option<(f32, f32)> {
    let local = |p: &Fish| {
        !p.dormant
            && (f.depth > 0 || bounds.contains(p.screen_x, p.screen_y))
            && p.id != f.id
            && p.owner_window_id == f.owner_window_id
            && p.current_container == f.current_container
    };
    let peers = neighbors.fish.iter();
    for hunter in peers.clone() {
        let Hunt::Pursuing { prey, .. } = hunter.hunt else {
            continue;
        };
        let dx = f.screen_x - hunter.screen_x;
        let dy = f.screen_y - hunter.screen_y;
        if !local(hunter) || dx.hypot(dy) > 350. {
            continue;
        }
        if prey != f.id
            && !(s.behavior == BehaviorArchetype::Schooling
                && peers.clone().any(|p| {
                    p.id == prey
                        && local(p)
                        && p.species_id == f.species_id
                        && (p.screen_x - f.screen_x).hypot(p.screen_y - f.screen_y) < 85.
                }))
        {
            continue;
        }
        // Neighbors break to different sides, then regroup through flocking.
        let side = if f.id % 2 == 0 { 0.38 } else { -0.38 };
        let escape = (dx - side * dy, dy + side * dx);
        let length = escape.0.hypot(escape.1);
        if length <= 0.01 {
            continue;
        }
        end_hunt(f);
        f.state = FishState::Evading;
        return Some((
            escape.0 / length * speed * 3.6,
            escape.1 / length * speed * 3.6,
        ));
    }
    if s.behavior != BehaviorArchetype::PatrolPredator {
        end_hunt(f);
        return None;
    }
    let (locked, remaining) = match f.hunt {
        Hunt::Resting(_) => return None,
        Hunt::Ready => (None, 2.4),
        Hunt::Pursuing { prey, remaining } => (Some(prey), remaining - dt),
    };
    let size = body_scale(f, s);
    let range = if locked.is_some() { 340. } else { 250. };
    let candidate = peers
        .filter_map(|p| {
            if p.species_id == f.species_id
                || locked.is_some_and(|id| id != p.id)
                || p.habitat_goal != HabitatGoal::Stay
                || p.state == FishState::Evacuate
            {
                return None;
            }
            let distance = (p.screen_x - f.screen_x).hypot(p.screen_y - f.screen_y);
            if distance > range || !local(p) {
                return None;
            }
            let kind = neighbors.species.iter().find(|k| k.id == p.species_id)?;
            let small = body_scale(p, kind);
            if size < 1.25 * small
                || super::sprite::natural::floor_size(kind).is_some()
                || distance < 32. * (size + small)
            {
                return None;
            }
            Some((p, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((p, distance)) = candidate.filter(|_| remaining > 0.) else {
        end_hunt(f);
        return None;
    };
    f.hunt = Hunt::Pursuing {
        prey: p.id,
        remaining,
    };
    f.state = FishState::Chasing;
    // Lead a moving target, easing off as the gap closes.
    let lead = (distance / 650.).min(0.28);
    let dx = p.screen_x + p.vx * lead - f.screen_x;
    let dy = p.screen_y + p.vy * lead - f.screen_y;
    let factor = (speed * 4.6).min(distance * 1.6) / dx.hypot(dy).max(1.);
    Some((dx * factor, dy * factor))
}

pub fn steer(
    f: &mut Fish,
    species: &Species,
    neighbors: &Neighbors<'_>,
    bounds: Rect,
    cursor: Option<(f32, f32)>,
    radius: f32,
    food_smell_radius: f32,
    speed: f32,
    attraction: Option<(f32, f32, f32)>,
    dt: f32,
) {
    let profile = behavior_profile(species.behavior);
    if let Hunt::Resting(left) = f.hunt {
        f.hunt = if left <= dt {
            Hunt::Ready
        } else {
            Hunt::Resting(left - dt)
        };
    }
    if f.state == FishState::Evacuate || f.habitat_goal != HabitatGoal::Stay {
        end_hunt(f);
    }
    // Faster tail beats during the sprint, without changing the food timer.
    f.visual_phase += dt.max(0.)
        * if matches!(
            f.state,
            FishState::SeekFood | FishState::Startled | FishState::Chasing | FishState::Evading
        ) {
            2.2
        } else {
            1.
        };
    f.flare_timer = (f.flare_timer - dt.max(0.)).max(0.);
    let growth = f.growth.factor();
    let floor =
        super::sprite::natural::floor_size(species).map(|(id, w, h)| (id, w * growth, h * growth));
    if let Some((id, _, height)) = floor {
        let clearance = if id == super::sprite::natural::SEAHORSE {
            16. + 7. * (f.visual_phase * 1.65).sin()
        } else {
            0.
        };
        let h = bounds.h.max(0) as f32;
        let half = (height * 0.5).min(h * 0.5);
        f.screen_y = bounds.y as f32 + (h - half - clearance).max(half);
        f.vy = 0.;
    }
    if f.startle_remaining > 0. {
        f.startle_remaining = (f.startle_remaining - dt.max(0.)).max(0.);
        f.screen_x += f.vx * dt;
        f.screen_y += f.vy * dt;
        let decay = (-1.45 * dt).exp();
        f.vx *= decay;
        f.vy *= decay;
        update_facing(f);
        return;
    }
    if f.state == FishState::Evacuate && floor.is_none() {
        f.target_food_id = None;
        f.screen_x += f.vx * dt;
        f.screen_y += f.vy * dt;
        let decay = (-0.6 * dt).exp();
        f.vx *= decay;
        f.vy *= decay;
        update_facing(f);
        return;
    }
    let (mut ax, mut ay, mut cx, mut cy, mut vx, mut vy, mut n) = (0., 0., 0., 0., 0., 0., 0.);
    let mut intruder = false;
    for p in neighbors
        .fish
        .iter()
        .filter(|p| !p.dormant && p.id != f.id && neighbors.tanks.contains(&p.owner_window_id))
    {
        let dx = f.screen_x - p.screen_x;
        let dy = f.screen_y - p.screen_y;
        let d2 = dx * dx + dy * dy;
        if d2 < 10000. {
            intruder |= d2 < 3600.;
            cx += p.screen_x;
            cy += p.screen_y;
            vx += p.vx;
            vy += p.vy;
            n += 1.;
            if d2 < 900. {
                ax += dx / d2.max(1.) * 900.;
                ay += dy / d2.max(1.) * 900.;
            }
        }
    }
    if n > 0. {
        ax += (cx / n - f.screen_x) * 0.15 * profile.cohesion
            + (vx / n - f.vx) * 0.5 * profile.alignment;
        ay += (cy / n - f.screen_y) * 0.15 * profile.cohesion
            + (vy / n - f.vy) * 0.5 * profile.alignment;
    }
    if species.behavior == BehaviorArchetype::Territorial {
        if intruder {
            f.flare_timer = 0.8;
        }
        let zone_x = bounds.x as f32 + bounds.w as f32 * (0.25 + (f.id % 4) as f32 * 0.16);
        let zone_y = bounds.y as f32 + bounds.h as f32 * (0.3 + (f.id % 3) as f32 * 0.16);
        ax += (zone_x - f.screen_x) * 0.35;
        ay += (zone_y - f.screen_y) * 0.35;
    }
    if species.behavior == BehaviorArchetype::BottomDweller {
        ay += ((bounds.y + bounds.h - 24) as f32 - f.screen_y) * 0.85;
    }
    if let Some((x, y, weight)) = attraction {
        let dx = x - f.screen_x;
        let dy = y - f.screen_y;
        let distance = dx.hypot(dy).max(1.);
        ax += dx / distance * speed * 1.5 * weight;
        ay += dy / distance * speed * 1.5 * weight;
    }
    let (dx, dy, fleeing) = if let Some((cursor_x, cursor_y)) = cursor {
        let dx = f.screen_x - cursor_x;
        let dy = f.screen_y - cursor_y;
        (
            dx,
            dy,
            dx * dx + dy * dy < (radius * profile.cursor_radius).powi(2),
        )
    } else {
        (0., 0., false)
    };
    let appetite = f.appetite();
    let food_smell_radius = food_smell_radius * appetite;
    let pursuit_speed = speed * appetite;
    let target = (appetite > 0. && f.habitat_goal == HabitatGoal::Stay)
        .then(|| {
            neighbors
                .food
                .iter()
                .filter_map(|food| {
                    if !edible(species, food) || !can_access_food(f, food, neighbors.tanks) {
                        return None;
                    }
                    if f.depth == 0 && !bounds.contains(food.x, food.y) {
                        return None;
                    }
                    let bounds = food_bounds(food, neighbors.pools)?;
                    let distance = if let Some(body) = floor {
                        let (x, y) = floor_distance(f, food, body);
                        if y.abs() > 11. {
                            return None;
                        }
                        x.hypot(y)
                    } else {
                        (food.x - f.screen_x).hypot(food.y - f.screen_y)
                    };
                    if distance > food_smell_radius {
                        return None;
                    }
                    let (aim, _) = food_intercept(f, food, bounds, pursuit_speed)?;
                    Some((food, distance, aim))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
        })
        .flatten();
    // The click already triggered a brief escape. A parked pointer must
    // not continually repel the fish from the pellet it just detected.
    let fleeing = fleeing && target.is_none();
    f.target_food_id = target.map(|(food, _, _)| food.id);
    if f.state != FishState::Evacuate || floor.is_some() {
        f.state = if fleeing {
            FishState::FleeCursor
        } else if target.is_some() {
            FishState::SeekFood
        } else {
            FishState::SwimIdle
        };
    }
    let social =
        if f.state == FishState::SwimIdle && floor.is_none() && f.habitat_goal == HabitatGoal::Stay
        {
            social_velocity(f, bounds, species, neighbors, speed, dt)
        } else {
            end_hunt(f);
            None
        };
    if let Some((id, width, _)) = floor {
        let direction = if f.facing_left { -1. } else { 1. };
        let pace = if id == super::sprite::natural::HERMIT {
            (0.7 + 0.6 * (f.visual_phase * 1.2).sin()).max(0.12)
        } else {
            0.72 + 0.25 * (f.visual_phase * 1.65).cos()
        };
        let desired = if fleeing {
            dx.signum() * speed * 1.8
        } else if let Some((food, _, _)) = target {
            (food.x - f.screen_x).clamp(-1., 1.) * pursuit_speed * 3.5
        } else {
            direction * pace * speed * 1.5 * cruise(f)
        };
        let limit = speed * (if target.is_some() { 22. } else { 6. }) * dt.max(0.);
        f.vx += (desired - f.vx).clamp(-limit, limit);
        f.screen_x += f.vx * dt;
        let w = bounds.w.max(0) as f32;
        let margin = (width * 0.5).min(w * 0.5);
        let left = bounds.x as f32 + margin;
        let right = bounds.x as f32 + w - margin;
        if f.screen_x <= left {
            f.screen_x = left;
            f.vx = f.vx.abs();
        } else if f.screen_x >= right {
            f.screen_x = right;
            f.vx = -f.vx.abs();
        }
        if f.vx.abs() > 0.01 {
            f.facing_left = f.vx < 0.;
        }
        return;
    }
    if fleeing {
        ax += if dx.abs() + dy.abs() < 0.1 {
            speed * profile.cursor_force
        } else {
            dx * profile.cursor_force
        };
        ay += dy * profile.cursor_force;
    }
    let dash = species.behavior == BehaviorArchetype::PatrolPredator
        && (f.visual_phase + f.id as f32 * 1.7).rem_euclid(8.) < 0.45;
    if dash {
        let length = f.vx.hypot(f.vy).max(1.);
        ax += f.vx / length * speed * 5.;
        ay += f.vy / length * speed * 5.;
    }
    let desired = if !fleeing {
        target.map(|(_, distance, aim)| {
            let dx = aim.0 - f.screen_x;
            let dy = aim.1 - f.screen_y;
            let ((ux, uy), ratio) = scent_direction(
                dx,
                dy,
                food_smell_radius,
                scent_sample(f.id, f.visual_phase) * 0.45,
            );
            let heading = if dx.hypot(dy) < 0.001 {
                let length = f.vx.hypot(f.vy).max(0.001);
                (f.vx / length, f.vy / length)
            } else {
                (ux, uy)
            };
            // Brake on approach so the minimum turn radius stays smaller
            // than the remaining distance, even for fast fish near walls.
            let sprint =
                forage_speed(pursuit_speed, ratio).min(distance.max(10.) * CHASE_TURN_RATE * 0.65);
            (heading.0 * sprint, heading.1 * sprint)
        })
    } else {
        None
    };
    let mut desired = desired.or(social).unwrap_or_else(|| {
        let mut heading = (
            f.vx + ax * dt * profile.turning,
            f.vy + ay * dt * profile.turning,
        );
        if !fleeing {
            if let Some((x, y, weight)) = attraction {
                heading.0 += (x - f.screen_x) * weight;
                heading.1 += (y - f.screen_y) * weight;
            }
        }
        let length = heading.0.hypot(heading.1);
        let unit = if length > 0.001 {
            (heading.0 / length, heading.1 / length)
        } else {
            (1.0, 0.0)
        };
        let target_speed = if dash {
            speed * 2.3
        } else if fleeing {
            speed * 2.0
        } else if f.habitat_goal != HabitatGoal::Stay {
            speed
        } else {
            speed * 1.5 * cruise(f)
        };
        (unit.0 * target_speed, unit.1 * target_speed)
    });
    if f.depth == 0 && f.habitat_goal == HabitatGoal::Stay && f.target_food_id.is_none() {
        let r = swim_bounds(f, species, bounds);
        let pace = desired.0.hypot(desired.1);
        desired.0 = wall_turn(f.screen_x, r.x, r.w, desired.0, pace);
        desired.1 = wall_turn(f.screen_y, r.y, r.h, desired.1, pace);
        // At corners both components can be tiny just inside the turn zone.
        // Change direction without accidentally bringing the fish to a stop.
        let length = desired.0.hypot(desired.1);
        if length > 0. {
            desired.0 *= pace / length;
            desired.1 *= pace / length;
        }
    }
    let acceleration = if target.is_some() {
        CHASE_ACCELERATION
    } else if social.is_some() {
        30.
    } else {
        12.
    };
    integrate_steering(f, desired, speed * acceleration, dt);
    f.screen_x += f.vx * dt;
    f.screen_y += f.vy * dt;
    update_facing(f);
}
// Convert a pixel area to inclusive center limits. A body larger than an
// axis stays centered on that axis, even during a resize.
fn swim_bounds(f: &Fish, s: &Species, area: Rect) -> Rect {
    use super::sprite::{
        natural::{stock_id, Portrait},
        visual_heading,
    };
    let heading = visual_heading(f.vx, f.vy, f.facing_left);
    let scale = s.visual_scale.clamp(0.5, 2.) * f.growth.factor();
    let (w, h) = if let Some(id) = stock_id(s) {
        Portrait {
            id,
            length: 92. * scale,
            phase: f.visual_phase * 9.,
            flare: f.flare_timer > 0.,
        }
        .half_extents(heading)
    } else {
        let main = if f.flare_timer > 0. {
            s.flare_sprite.as_ref().unwrap_or(&s.sprite)
        } else {
            &s.sprite
        };
        let mut cols = main.chars().count();
        let mut rows = 0;
        for row in &s.extra_rows {
            cols = cols.max(row.glyphs.chars().count());
            rows = rows.max(row.offset.unsigned_abs());
        }
        let along = (cols.saturating_sub(1) as f32 * 7. + 4.) * scale;
        let across = rows as f32 * 10. * scale + 3.;
        let radius = 14. * scale;
        let (x, y) = (heading.0.abs(), heading.1.abs());
        (
            (along * x + across * y + radius).ceil() as i32,
            (along * y + across * x + radius).ceil() as i32,
        )
    };
    let axis = |start: i32, size: i32, pad: i32| {
        let span = (size - 1).max(0);
        (start + pad.min(span / 2), (span - 2 * pad).max(0))
    };
    let (x, w) = axis(area.x, area.w, w);
    let (y, h) = axis(area.y, area.h, h);
    Rect { x, y, w, h }
}

// Keep feeding and portal hit tests at the simulation anchor even when
// the visible body must stay farther in from the edge.
pub fn display_center(f: &Fish, s: &Species, area: Rect) -> (f32, f32) {
    let r = swim_bounds(f, s, area);
    (
        f.screen_x.clamp(r.x as f32, (r.x + r.w) as f32),
        f.screen_y.clamp(r.y as f32, (r.y + r.h) as f32),
    )
}

pub fn contain_swimmer(f: &mut Fish, s: &Species, area: Rect) {
    // Keep edge food and icon portals reachable by the simulation anchor.
    let limits = if f.target_food_id.is_some() || f.habitat_goal == HabitatGoal::DiveToChild {
        area
    } else {
        swim_bounds(f, s, area)
    };
    contain(f, limits);
    update_facing(f);
}

pub fn contain(f: &mut Fish, r: Rect) {
    // Tank boundaries use screen-space anchors so overlapping pools stay connected.
    let left = r.x as f32;
    let right = (r.x + r.w).max(r.x) as f32;
    let top = r.y as f32;
    let bottom = (r.y + r.h).max(r.y) as f32;
    if f.screen_x < left {
        f.screen_x = left;
        f.vx = f.vx.abs();
    }
    if f.screen_x > right {
        f.screen_x = right;
        f.vx = -f.vx.abs();
    }
    if f.screen_y < top {
        f.screen_y = top;
        f.vy = f.vy.abs();
    }
    if f.screen_y > bottom {
        f.screen_y = bottom;
        f.vy = -f.vy.abs();
    }
}

pub fn reflect_if_inside(f: &mut Fish, bounds: Rect, previous: (f32, f32)) -> bool {
    if !bounds.contains(previous.0, previous.1) {
        return false;
    }
    contain(f, bounds);
    true
}

pub fn overflow_impulse(f: &mut Fish, bounds: Rect) {
    let nearest_x = f
        .screen_x
        .clamp(bounds.x as f32, (bounds.x + bounds.w) as f32);
    let nearest_y = f
        .screen_y
        .clamp(bounds.y as f32, (bounds.y + bounds.h) as f32);
    let dx = f.screen_x - nearest_x;
    let dy = f.screen_y - nearest_y;
    let distance = dx.hypot(dy).max(0.001);
    f.vx = dx / distance * 70. + f.vx * 0.2;
    f.vy = dy / distance * 70. + f.vy * 0.2;
}

pub fn place_inside(f: &mut Fish, r: Rect) {
    let seed = (f.id as u64).wrapping_mul(2654435761);
    let fx = 0.2 + (seed % 601) as f32 / 1000.;
    let fy = 0.2 + ((seed / 601) % 601) as f32 / 1000.;
    f.screen_x = r.x as f32 + (r.w - 60).max(0) as f32 * fx;
    f.screen_y = r.y as f32 + 13_f32.min(r.h as f32) + (r.h - 17).max(0) as f32 * fy;
}

pub fn exit_target(_f: &Fish, r: Rect) -> (f32, f32) {
    (
        (r.x + 12).min(r.x + r.w - 1) as f32,
        (r.y + 12).min(r.y + r.h - 1) as f32,
    )
}

pub fn steer_to_exit(f: &mut Fish, bounds: Rect, dt: f32) {
    let (x, y) = exit_target(f, bounds);
    let length = (x - f.screen_x).hypot(y - f.screen_y).max(1.);
    f.vx += (x - f.screen_x) / length * 40. * dt;
    f.vy += (y - f.screen_y) / length * 40. * dt;
}

pub fn update_food(food: &mut Food, dt: f32) {
    if dt <= 0. {
        return;
    }
    let damping = (-FOOD_DAMPING * dt).exp();
    let drift = (1. - damping) / FOOD_DAMPING;
    food.x += food.vx * drift;
    // Velocity stores only the initial burst. Settling continues after it fades.
    food.y += food.vy * drift + SINK_SPEED * dt;
    food.vx *= damping;
    food.vy *= damping;
    if food.vx.hypot(food.vy) < 0.05 {
        food.vx = 0.;
        food.vy = 0.;
    }
    food.age += dt;
}

pub fn at_exit(f: &Fish, r: Rect) -> bool {
    let (x, y) = exit_target(f, r);
    (f.screen_x - x).hypot(f.screen_y - y) <= 18.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posterior_normalizes_and_full_containers_have_zero_probability() {
        let evidence = [
            PosteriorEvidence {
                visit_score: 0.0,
                recency_rank: None,
                current_fish: 0,
                max_capacity: 10,
                distance: 50.0,
            },
            PosteriorEvidence {
                visit_score: 8.0,
                recency_rank: Some(0),
                current_fish: 0,
                max_capacity: 10,
                distance: 100.0,
            },
            PosteriorEvidence {
                visit_score: 20.0,
                recency_rank: Some(1),
                current_fish: 10,
                max_capacity: 10,
                distance: 10.0,
            },
        ];
        let posterior = normalized_posteriors(&evidence);
        assert!((posterior.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert_eq!(posterior[2], 0.0);
        assert!(posterior[1] > posterior[0]);
        assert_eq!(weighted_index(&posterior, 0.0), Some(0));
        assert_eq!(weighted_index(&posterior, 0.9), Some(1));
    }

    #[test]
    fn desktop_share_follows_active_hours() {
        let folders = [PosteriorEvidence {
            visit_score: 30.0,
            recency_rank: Some(0),
            current_fish: 0,
            max_capacity: 64,
            distance: 300.0,
        }];
        let active = habitat_posteriors(&folders, true);
        let inactive = habitat_posteriors(&folders, false);
        assert!((active.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!((inactive.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!((active[0] - 0.90).abs() < 1e-6);
        assert!((inactive[0] - 0.10).abs() < 1e-6);
        assert_eq!(habitat_posteriors(&[], false), vec![1.0]);
    }

    #[test]
    fn local_folder_posterior_reserves_thirty_percent_for_available_children() {
        let children = [
            PosteriorEvidence {
                visit_score: 0.0,
                recency_rank: None,
                current_fish: 0,
                max_capacity: 10,
                distance: 900.0,
            },
            PosteriorEvidence {
                visit_score: 0.0,
                recency_rank: Some(0),
                current_fish: 10,
                max_capacity: 10,
                distance: 10.0,
            },
        ];
        let posterior = local_folder_posteriors(&children);
        assert!((posterior.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert_eq!(posterior[0], 0.45);
        assert_eq!(posterior[1], 0.25);
        assert!((posterior[2] - 0.30).abs() < 1e-6);
        assert_eq!(posterior[3], 0.0);
        let entries = (0..10_000)
            .filter(|index| {
                weighted_index(&posterior, (*index as f32 + 0.5) / 10_000.0)
                    .is_some_and(|choice| choice >= 2)
            })
            .count();
        assert!((2_500..=3_500).contains(&entries));
    }

    #[test]
    fn portal_capture_accepts_icon_area_and_crossing_at_physical_pixels() {
        let icon = Rect {
            x: 100,
            y: 100,
            w: 40,
            h: 40,
        };
        assert!(portal_capture((150.0, 120.0), (140.0, 120.0), icon));
        assert!(portal_capture((80.0, 120.0), (160.0, 120.0), icon));
        assert!(!portal_capture((80.0, 165.0), (160.0, 165.0), icon));
        let wide_icon = Rect {
            x: 100,
            y: 100,
            w: 84,
            h: 84,
        };
        assert!(portal_capture((220.0, 142.0), (200.0, 142.0), wide_icon));
    }
    fn fish_at(id: usize, x: f32, y: f32, owner: u64, path: &str) -> Fish {
        Fish {
            id,
            species_id: 1,
            screen_x: x,
            screen_y: y,
            vx: 0.,
            vy: 0.,
            state: FishState::SwimIdle,
            owner_window_id: owner,
            current_container: path.into(),
            depth: u32::from(owner != 0),
            dormant: false,
            transition_cooldown: 0.,
            last_portal: None,
            decision_timer: 0.,
            dwell_timer: 300.,
            facing_left: false,
            visual_phase: 0.,
            digestion: None,
            hunt: Default::default(),
            startle_remaining: 0.,
            flare_timer: 0.,
            bubble_timer: 0.,
            habitat_goal: HabitatGoal::Stay,
            target_food_id: None,
            was_active: false,
            decision_delay: None,
            growth: Default::default(),
            hunger: 100.,
        }
    }

    #[test]
    fn species_archetypes_change_motion_and_facing_holds_through_deadzone() {
        let species: Vec<Species> =
            serde_json::from_str(include_str!("../../assets/species.json")).unwrap();
        let schooling = behavior_profile(BehaviorArchetype::Schooling);
        let graceful = behavior_profile(BehaviorArchetype::GracefulCruiser);
        let territorial = behavior_profile(BehaviorArchetype::Territorial);
        let bottom = behavior_profile(BehaviorArchetype::BottomDweller);
        let predator = behavior_profile(BehaviorArchetype::PatrolPredator);
        assert!(schooling.cohesion > graceful.cohesion && schooling.turning > graceful.turning);
        assert_eq!(territorial.cohesion, 0.);
        assert!(graceful.preferred_weight > schooling.preferred_weight);
        assert!(bottom.turning > predator.turning);
        let mut fish = fish_at(0, 100., 100., 0, "/Desktop");
        fish.vx = -13.;
        update_facing(&mut fish);
        assert!(fish.facing_left);
        fish.vx = 0.;
        update_facing(&mut fish);
        assert!(fish.facing_left);
        fish.vx = 13.;
        update_facing(&mut fish);
        assert!(!fish.facing_left);
        let betta = species
            .iter()
            .find(|species| species.behavior == BehaviorArchetype::Territorial)
            .unwrap();
        let peer = fish_at(1, 105., 100., 0, "/Desktop");
        steer(
            &mut fish,
            betta,
            &Neighbors {
                fish: &[peer],
                species: &species,
                food: &[],
                tanks: &[0],
                pools: &[],
            },
            Rect {
                x: 0,
                y: 0,
                w: 500,
                h: 500,
            },
            None,
            50.,
            260.,
            30.,
            None,
            0.05,
        );
        assert!(fish.flare_timer > 0.);
    }

    #[test]
    fn wall_reflection_requires_a_previous_position_inside_the_tank() {
        let bounds = Rect {
            x: 100,
            y: 100,
            w: 300,
            h: 300,
        };
        let mut fish = fish_at(0, 410., 200., 10, "/Desktop/folder");
        fish.vx = 30.;
        assert!(reflect_if_inside(&mut fish, bounds, (390., 200.)));
        assert_eq!(fish.screen_x, 400.);
        assert_eq!(fish.vx, -30.);
        fish.screen_x = 410.;
        fish.vx = 30.;
        assert!(!reflect_if_inside(&mut fish, bounds, (410., 200.)));
        assert_eq!(fish.screen_x, 410.);
        assert_eq!(fish.vx, 30.);
    }

    fn pellet(id: u64, x: f32, y: f32, owner: Option<u64>, path: &str) -> Food {
        Food {
            dropping: false,
            id,
            x,
            y,
            vx: 20.,
            vy: 0.,
            container_path: path.into(),
            owner_window_id: owner,
            age: 0.,
        }
    }

    #[test]
    fn cruise_has_steady_slow_and_fast_bouts() {
        let mut f = fish_at(4, 100., 100., 0, "/Desktop");
        let first = cruise(&f);
        f.visual_phase = 1.;
        assert_eq!(cruise(&f), first);
        let paces: Vec<_> = (0..120)
            .map(|i| {
                f.visual_phase = i as f32;
                cruise(&f)
            })
            .collect();
        assert!(
            paces.contains(&1.)
                && paces.iter().any(|&p| p < 0.65)
                && paces.iter().any(|&p| p > 1.4)
        );
    }

    #[test]
    fn only_predators_hunt_and_growth_changes_eligibility() {
        let species: Vec<Species> =
            serde_json::from_str(include_str!("../../assets/species.json")).unwrap();
        let mut prey = fish_at(1, 450., 300., 0, "/Desktop");
        let can_chase = |s: &Species, p: &Fish| {
            let mut f = fish_at(0, 300., 300., 0, "/Desktop");
            f.species_id = s.id;
            let n = Neighbors {
                fish: std::slice::from_ref(p),
                species: &species,
                food: &[],
                tanks: &[0],
                pools: &[],
            };
            social_velocity(
                &mut f,
                Rect {
                    x: 0,
                    y: 0,
                    w: 1000,
                    h: 700,
                },
                s,
                &n,
                30.,
                0.05,
            )
            .is_some()
        };
        for s in &species {
            let mut big = s.clone();
            big.visual_scale = 2.;
            assert_eq!(
                can_chase(&big, &prey),
                s.behavior == BehaviorArchetype::PatrolPredator,
                "{}",
                s.name
            );
        }
        let shark = &species[10];
        prey.species_id = 6;
        assert!(can_chase(shark, &prey));
        for _ in 0..10 {
            prey.growth.eat();
        }
        prey.growth.advance(20.);
        assert!(!can_chase(shark, &prey));
        for id in [23, 24] {
            prey.species_id = id;
            prey.growth = Default::default();
            assert!(!can_chase(shark, &prey));
        }
        prey.species_id = 1;
        prey.owner_window_id = 55;
        assert!(!can_chase(shark, &prey));
        prey.owner_window_id = 0;
        prey.dormant = true;
        assert!(!can_chase(shark, &prey));
    }

    #[test]
    fn grown_fish_reflect_with_every_pixel_inside_the_desktop() {
        use crate::core::sprite::{
            natural::{stock_id, Portrait},
            visual_heading,
        };
        let area = Rect {
            x: -900,
            y: 30,
            w: 900,
            h: 650,
        };
        let species: Vec<Species> =
            serde_json::from_str(include_str!("../../assets/species.json")).unwrap();
        for s in &species {
            for (vx, vy) in [
                (3., 4.),
                (-3., 4.),
                (-3., -4.),
                (3., -4.),
                (1., 0.),
                (0., -1.),
            ] {
                let mut f = fish_at(
                    0,
                    if vx < 0. { -900. } else { 0. },
                    if vy < 0. { 30. } else { 680. },
                    0,
                    "/Desktop",
                );
                for _ in 0..10 {
                    f.growth.eat();
                }
                f.growth.advance(20.);
                f.flare_timer = 1.;
                f.vx = vx;
                f.vy = vy;
                contain_swimmer(&mut f, s, area);
                assert_eq!((f.vx, f.vy), (-vx, -vy));
                let p = Portrait {
                    id: stock_id(s).unwrap(),
                    length: 92. * s.visual_scale.clamp(0.5, 2.) * f.growth.factor(),
                    phase: 1.3,
                    flare: true,
                };
                let mut pixels = 0;
                p.draw(
                    visual_heading(f.vx, f.vy, f.vx < 0.),
                    f.vx < 0.,
                    |dx, dy, _| {
                        pixels += 1;
                        assert!((-900..0).contains(&(f.screen_x.round() as i32 + dx)));
                        assert!((30..680).contains(&(f.screen_y.round() as i32 + dy)));
                    },
                );
                assert!(pixels > 0);
            }
        }
    }

    #[test]
    fn edge_feeding_keeps_target_reachable_and_body_visible() {
        let s = &crate::core::sprite::natural::reef_species()[0];
        let mut f = fish_at(0, 800., 600., 0, "/Desktop");
        f.target_food_id = Some(1);
        let area = Rect {
            x: 0,
            y: 0,
            w: 800,
            h: 600,
        };
        contain_swimmer(&mut f, s, area);
        assert_eq!((f.screen_x, f.screen_y), (800., 600.));
        let (x, y) = display_center(&f, s, area);
        assert!(x <= 799. - 46. * s.visual_scale && y < 599.);
        assert_eq!(display_center(&f, s, Rect { w: 7, h: 5, ..area }), (3., 2.));
    }

    #[test]
    fn seafloor_animals_follow_resized_floor_and_ignore_high_pellets() {
        use crate::core::sprite::natural::{floor_size, reef_species, HERMIT};
        for stock in reef_species().iter().filter(|s| floor_size(s).is_some()) {
            let (id, width, height) = floor_size(stock).unwrap();
            // Existing tanks can add either animal at an arbitrary runtime index.
            let species = crate::core::config::SpeciesConfig::from(stock).to_runtime(1);
            let mut fish = fish_at(0, 100., 10., 0, "/Desktop");
            fish.vy = -90.;
            let mut min_gap = f32::MAX;
            let mut max_gap = 0_f32;
            for frame in 0..300 {
                if frame % 30 == 0 {
                    fish.growth.eat();
                }
                fish.growth.advance(0.05);
                let height = height * fish.growth.factor();
                let width = width * fish.growth.factor();
                let bounds = Rect {
                    x: 25,
                    y: 50,
                    w: 400,
                    h: if frame < 150 { 400 } else { 250 },
                };
                let pool = WindowPool {
                    window_id: 0,
                    target_path: "/Desktop".into(),
                    bounds,
                    is_minimized: false,
                };
                let food = [pellet(1, 100., 120., None, "/Desktop")];
                steer(
                    &mut fish,
                    &species,
                    &Neighbors {
                        fish: &[],
                        species: std::slice::from_ref(&species),
                        food: &food,
                        tanks: &[0],
                        pools: &[pool],
                    },
                    bounds,
                    None,
                    0.,
                    900.,
                    species.base_speed * 25.,
                    None,
                    0.05,
                );
                let gap = (bounds.y + bounds.h) as f32 - fish.screen_y - height / 2.;
                min_gap = min_gap.min(gap);
                max_gap = max_gap.max(gap);
                assert!(fish.target_food_id.is_none());
                assert_eq!(fish.vy, 0.);
                assert!((25. + width / 2. ..=425. - width / 2.).contains(&fish.screen_x));
            }
            assert!(fish.screen_x > 110.);
            if id == HERMIT {
                assert!(min_gap.abs() < 0.001 && max_gap.abs() < 0.001);
            } else {
                assert!(min_gap >= 8.99 && max_gap <= 23.01 && max_gap - min_gap > 12.);
            }
        }
    }

    #[test]
    fn food_access_requires_exact_container_or_connected_windows() {
        let fish = fish_at(0, 100., 100., 10, "/Desktop/a");
        assert!(can_access_food(
            &fish,
            &pellet(1, 120., 100., Some(10), "/Desktop/a"),
            &[10]
        ));
        assert!(!can_access_food(
            &fish,
            &pellet(2, 120., 100., Some(10), "/Desktop/b"),
            &[10]
        ));
        assert!(!can_access_food(
            &fish,
            &pellet(3, 120., 100., Some(11), "/Desktop/b"),
            &[10]
        ));
        assert!(can_access_food(
            &fish,
            &pellet(3, 120., 100., Some(11), "/Desktop/b"),
            &[10, 11]
        ));
        assert!(!can_access_food(
            &fish,
            &pellet(4, 120., 100., None, "/Desktop"),
            &[10, 11]
        ));
        let desktop = fish_at(1, 100., 100., 0, "/Desktop");
        assert!(can_access_food(
            &desktop,
            &pellet(4, 120., 100., None, "/Desktop"),
            &[0]
        ));
        assert!(!can_access_food(
            &desktop,
            &pellet(1, 120., 100., Some(10), "/Desktop/a"),
            &[0]
        ));
    }

    #[test]
    fn unreachable_food_is_ignored_and_reachable_food_is_led() {
        let bounds = Rect {
            x: 0,
            y: 0,
            w: 500,
            h: 500,
        };
        let fish = fish_at(0, 100., 100., 0, "/Desktop");
        let mut food = pellet(1, 130., 130., None, "/Desktop");
        food.vy = -100.;
        let ((target_x, target_y), travel) = food_intercept(&fish, &food, bounds, 30.).unwrap();
        let lead = (travel * 0.6).min(0.5);
        let drift = (1. - (-FOOD_DAMPING * lead).exp()) / FOOD_DAMPING;
        assert!((target_x - (food.x + food.vx * drift)).abs() < 1e-5);
        assert!((target_y - (food.y + food.vy * drift + SINK_SPEED * lead)).abs() < 1e-5);
        food.x = 510.;
        assert!(food_intercept(&fish, &food, bounds, 30.).is_none());
        food.age = 119.95;
        food.x = 130.;
        food.y = 130.;
        assert!(food_remaining_time(&food, bounds) < 0.1);
        assert!(food_intercept(&fish, &food, bounds, 30.).is_none());
    }

    #[test]
    fn nearest_pellet_wins_even_when_other_fish_chase_it() {
        let pool = WindowPool {
            window_id: 0,
            target_path: "/Desktop".into(),
            bounds: Rect {
                x: 0,
                y: 0,
                w: 500,
                h: 500,
            },
            is_minimized: false,
        };
        let mut fish = fish_at(0, 50., 100., 0, "/Desktop");
        let pursuers: Vec<_> = (0..3)
            .map(|index| {
                let mut peer = fish_at(index + 1, 110. + index as f32, 100., 0, "/Desktop");
                peer.state = FishState::SeekFood;
                peer.target_food_id = Some(1);
                peer
            })
            .collect();
        let food = [
            pellet(1, 120., 100., None, "/Desktop"),
            pellet(2, 140., 100., None, "/Desktop"),
        ];
        let species: Vec<Species> =
            serde_json::from_str(include_str!("../../assets/species.json")).unwrap();
        steer(
            &mut fish,
            &species[0],
            &Neighbors {
                fish: &pursuers,
                species: &species,
                food: &food,
                tanks: &[0],
                pools: &[pool],
            },
            Rect {
                x: 0,
                y: 0,
                w: 500,
                h: 500,
            },
            Some((-1000., -1000.)),
            50.,
            260.,
            30.,
            None,
            0.1,
        );
        assert_eq!(fish.target_food_id, Some(1));
        assert_eq!(fish.state, FishState::SeekFood);
    }

    #[test]
    fn smell_radius_includes_boundary_and_ignores_pellets_beyond_it() {
        let pool = WindowPool {
            window_id: 0,
            target_path: "/Desktop".into(),
            bounds: Rect {
                x: 0,
                y: 0,
                w: 1000,
                h: 1000,
            },
            is_minimized: false,
        };
        let species: Vec<Species> =
            serde_json::from_str(include_str!("../../assets/species.json")).unwrap();
        let mut fish = fish_at(0, 100., 100., 0, "/Desktop");
        let far = pellet(1, 361., 100., None, "/Desktop");
        let boundary = pellet(2, 360., 100., None, "/Desktop");
        let far_only = [far.clone()];
        let both = [far, boundary];
        for (food, expected) in [(&far_only[..], None), (&both[..], Some(2))] {
            steer(
                &mut fish,
                &species[0],
                &Neighbors {
                    fish: &[],
                    species: &species,
                    food,
                    tanks: &[0],
                    pools: std::slice::from_ref(&pool),
                },
                pool.bounds,
                None,
                50.,
                260.,
                30.,
                None,
                0.0,
            );
            assert_eq!(fish.target_food_id, expected);
        }
    }

    #[test]
    fn scent_noise_scales_with_distance_and_refreshes_quarterly() {
        let (far, far_ratio) = scent_direction(260., 0., 260., 1.);
        let (near, near_ratio) = scent_direction(26., 0., 260., 1.);
        let (at_food, zero_ratio) = scent_direction(0., 0., 260., 1.);
        assert_eq!((far_ratio, near_ratio, zero_ratio), (1., 0.1, 0.));
        assert!((far.1.atan2(far.0) - 0.65).abs() < 1e-6);
        assert!((near.1.atan2(near.0) - 0.065).abs() < 1e-6);
        assert!(at_food.1.abs() < 1e-6);
        assert_eq!(scent_sample(7, 0.01), scent_sample(7, 0.24));
        assert_ne!(scent_sample(7, 0.24), scent_sample(7, 0.25));
        assert!((-1.0..=1.0).contains(&scent_sample(7, 0.25)));
    }

    #[test]
    fn forage_sprint_speed_rises_as_fish_gets_close() {
        assert!((forage_speed(30., 1.) - 135.).abs() < 1e-5);
        assert!((forage_speed(30., 0.) - 180.).abs() < 1e-5);

        let pool = WindowPool {
            window_id: 0,
            target_path: "/Desktop".into(),
            bounds: Rect {
                x: 0,
                y: 0,
                w: 1000,
                h: 1000,
            },
            is_minimized: false,
        };
        let species: Vec<Species> =
            serde_json::from_str(include_str!("../../assets/species.json")).unwrap();
        let food = [pellet(1, 350., 100., None, "/Desktop")];
        let mut fish = fish_at(0, 100., 100., 0, "/Desktop");
        for _ in 0..5 {
            let before = fish.vx.hypot(fish.vy);
            steer(
                &mut fish,
                &species[0],
                &Neighbors {
                    fish: &[],
                    species: &species,
                    food: &food,
                    tanks: &[0],
                    pools: std::slice::from_ref(&pool),
                },
                pool.bounds,
                None,
                50.,
                260.,
                30.,
                None,
                0.1,
            );
            assert!(fish.vx.hypot(fish.vy) - before <= 30. * CHASE_ACCELERATION * 0.1 + 0.01);
        }
        assert_eq!(fish.state, FishState::SeekFood);
        assert!(fish.vx.hypot(fish.vy) > 130.);
    }

    #[test]
    fn turn_limit_carries_momentum_through_a_curved_overshoot() {
        let mut fish = fish_at(0, 100., 100., 0, "/Desktop");
        fish.vx = 54.;
        let mut previous_heading = 0.0_f32;
        let mut saw_sideways_motion = false;
        for tick in 0..12 {
            integrate_steering(&mut fish, (-54., 0.), 240., 0.1);
            let heading = fish.vy.atan2(fish.vx);
            let delta = (heading - previous_heading + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            assert!(delta.abs() <= MAX_TURN_RATE * 0.1 + 1e-5);
            if tick == 0 {
                assert!(fish.vx > 0.);
            }
            fish.screen_x += fish.vx * 0.1;
            fish.screen_y += fish.vy * 0.1;
            saw_sideways_motion |= fish.screen_y < 99.;
            previous_heading = heading;
        }
        assert!(saw_sideways_motion);
        assert!(fish.vx < 0.);
    }
    #[test]
    fn radial_burst_fades_while_food_keeps_sinking() {
        use rand::{rngs::StdRng, SeedableRng};
        let mut rng = StdRng::seed_from_u64(42);
        let velocities: Vec<_> = (0..100).map(|_| food_burst_velocity(&mut rng)).collect();
        assert!(velocities
            .iter()
            .all(|(vx, vy)| { (35.0..=185.0).contains(&vx.hypot(*vy)) }));
        assert!(velocities.iter().any(|(vx, vy)| *vx > 0. && *vy > 0.));
        assert!(velocities.iter().any(|(vx, vy)| *vx < 0. && *vy < 0.));
        let speeds: Vec<_> = velocities.iter().map(|(vx, vy)| vx.hypot(*vy)).collect();
        assert!(speeds.iter().copied().fold(f32::INFINITY, f32::min) < 80.);
        assert!(speeds.iter().copied().fold(0., f32::max) > 140.);
        let mut food = Food {
            dropping: false,
            id: 1,
            x: 100.,
            y: 100.,
            vx: 180.,
            vy: 0.,
            container_path: "/Desktop".into(),
            owner_window_id: None,
            age: 0.,
        };
        update_food(&mut food, 0.1);
        assert!((food.vx - 180. * (-0.45_f32).exp()).abs() < 1e-4);
        assert_eq!(food.y, 102.4);
        assert!(food.x > 100.);
        for _ in 0..30 {
            update_food(&mut food, 0.1);
        }
        assert_eq!(food.vx, 0.);
        assert_eq!(food.vy, 0.);
        assert!((food.x - 140.).abs() < 0.1);
        assert!((food.y - 174.4).abs() < 0.01);
    }
    #[test]
    fn connections_are_transitive_but_desktop_is_not_a_bridge() {
        let pool = |id, x| WindowPool {
            window_id: id,
            target_path: "/Desktop".into(),
            bounds: Rect {
                x,
                y: 0,
                w: 100,
                h: 100,
            },
            is_minimized: false,
        };
        let pools = vec![
            pool(0, 0),
            pool(1, 0),
            pool(2, 80),
            pool(3, 160),
            pool(4, 500),
        ];
        assert_eq!(connected_windows(1, &pools), vec![1, 2, 3]);
        assert_eq!(connected_windows(0, &pools), vec![0]);
        assert_eq!(connected_windows(4, &pools), vec![4]);
    }
}

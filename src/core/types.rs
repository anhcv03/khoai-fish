use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BehaviorArchetype {
    Schooling,
    GracefulCruiser,
    Territorial,
    BottomDweller,
    PatrolPredator,
}

impl Default for BehaviorArchetype {
    fn default() -> Self {
        Self::Schooling
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpriteRow {
    pub offset: i8,
    pub glyphs: String,
    #[serde(default)]
    pub roles: String,
}

impl Default for SpriteRow {
    fn default() -> Self {
        Self {
            offset: 0,
            glyphs: String::new(),
            roles: String::new(),
        }
    }
}

fn default_visual_scale() -> f32 {
    1.
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FishState {
    SwimIdle,
    SeekFood,
    FleeCursor,
    Startled,
    Chasing,
    Evading,
    Evacuate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HabitatGoal {
    Stay,
    AscendToDesktop,
    ExitToParent,
    DiveToChild,
}

impl HabitatGoal {
    pub fn is_exit(self) -> bool {
        matches!(self, Self::AscendToDesktop | Self::ExitToParent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x as f32
            && x <= (self.x + self.w) as f32
            && y >= self.y as f32
            && y <= (self.y + self.h) as f32
    }
    pub fn overlaps(&self, b: &Self) -> bool {
        self.x < b.x + b.w && b.x < self.x + self.w && self.y < b.y + b.h && b.y < self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (
            self.x as f32 + self.w as f32 / 2.,
            self.y as f32 + self.h as f32 / 2.,
        )
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Species {
    pub id: usize,
    pub name: String,
    pub sprite: String,
    #[serde(default)]
    pub roles: String,
    #[serde(default)]
    pub extra_rows: Vec<SpriteRow>,
    #[serde(default)]
    pub flare_sprite: Option<String>,
    #[serde(default)]
    pub behavior: BehaviorArchetype,
    #[serde(default = "default_visual_scale")]
    pub visual_scale: f32,
    #[serde(default)]
    pub accent_color: Option<u32>,
    #[serde(default)]
    pub eye_color: Option<u32>,
    pub base_speed: f32,
    #[serde(default)]
    pub food_smell_radius: Option<f32>,
    pub active_start_hour: u32,
    pub active_end_hour: u32,
    pub color: u32,
    #[serde(default)]
    pub head_rgba: Option<[u8; 4]>,
    #[serde(default)]
    pub body_rgba: Option<[u8; 4]>,
    #[serde(default)]
    pub tail_rgba: Option<[u8; 4]>,
    #[serde(default)]
    pub accent_rgba: Option<[u8; 4]>,
}
/// Growth is measured in pellets, independent of the species' configured size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Growth {
    meals: u8,
    applied: f32,
}

impl Growth {
    const MAX_MEALS: u8 = 10;
    const SECONDS_PER_MEAL: f32 = 2.0;

    pub fn eat(&mut self) {
        self.meals = self.meals.saturating_add(1).min(Self::MAX_MEALS);
    }

    pub fn advance(&mut self, dt: f32) {
        self.applied = (self.applied + dt.max(0.) / Self::SECONDS_PER_MEAL)
            .clamp(0., self.meals.min(Self::MAX_MEALS) as f32);
    }

    pub fn factor(self) -> f32 {
        1. + 0.05
            * self
                .applied
                .clamp(0., self.meals.min(Self::MAX_MEALS) as f32)
    }
}

// Transient, like steering velocity. Never restore peer IDs across sessions.
#[derive(Debug, Clone, Copy, Default)]
pub enum Hunt {
    #[default]
    Ready,
    Pursuing {
        prey: usize,
        remaining: f32,
    },
    Resting(f32),
}

#[derive(Debug, Clone)]
pub struct Fish {
    pub hunt: Hunt,
    pub growth: Growth,
    pub hunger: f32,
    pub digestion: Option<f32>,
    pub id: usize,
    pub species_id: usize,
    pub screen_x: f32,
    pub screen_y: f32,
    pub vx: f32,
    pub vy: f32,
    pub state: FishState,
    pub owner_window_id: u64,
    pub current_container: PathBuf,
    pub depth: u32,
    pub dormant: bool,
    pub transition_cooldown: f32,
    pub last_portal: Option<PathBuf>,
    pub decision_timer: f32,
    pub dwell_timer: f32,
    pub facing_left: bool,
    pub visual_phase: f32,
    pub startle_remaining: f32,
    pub flare_timer: f32,
    pub bubble_timer: f32,
    pub habitat_goal: HabitatGoal,
    pub target_food_id: Option<u64>,
    pub was_active: bool,
    pub decision_delay: Option<f32>,
}
impl Fish {
    // Stagger appetites without consuming the simulation's random stream.
    pub fn initial_hunger(id: usize) -> f32 {
        100. - (id.wrapping_mul(37) % 81) as f32
    }

    pub fn advance_metabolism(&mut self, dt: f32) {
        self.growth.advance(dt);
        self.hunger = (self.hunger + dt.max(0.) * 0.5).clamp(0., 100.);
    }

    // Zero means full. At 75 points the fish uses its entire scent range
    // and normal sprint speed. Interest rises smoothly in between.
    pub fn appetite(&self) -> f32 {
        if self.hunger < 30. {
            0.
        } else {
            0.35 + 0.65 * ((self.hunger - 30.) / 45.).min(1.)
        }
    }

    pub fn eat_pellet(&mut self) {
        self.hunger = (self.hunger - 50.).max(0.);
        self.growth.eat();
        self.target_food_id = None;
    }
}

#[derive(Debug, Clone)]
pub struct Food {
    pub dropping: bool,
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub container_path: PathBuf,
    pub owner_window_id: Option<u64>,
    pub age: f32,
}

#[derive(Debug, Clone)]
pub struct Bubble {
    pub screen_x: f32,
    pub screen_y: f32,
    pub age: f32,
    pub owner_window_id: u64,
    pub current_container: PathBuf,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPool {
    pub window_id: u64,
    pub target_path: PathBuf,
    pub bounds: Rect,
    pub is_minimized: bool,
}
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    pub fps: u32,
    pub total_fish: usize,
    pub cursor_flee_radius: f32,
    #[serde(default = "super::config::default_food_smell_radius")]
    pub food_smell_radius: f32,
    pub base_dive_probability: f32,
    pub desktop_path: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            fps: 30,
            total_fish: 75,
            cursor_flee_radius: 90.0,
            food_smell_radius: super::config::default_food_smell_radius(),
            base_dive_probability: 0.4,
            desktop_path: "~/Desktop".into(),
        }
    }
}
impl Config {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=120).contains(&self.fps)
            || !(1..=1000).contains(&self.total_fish)
            || !self.cursor_flee_radius.is_finite()
            || self.cursor_flee_radius < 0.
            || !self.food_smell_radius.is_finite()
            || self.food_smell_radius <= 0.
            || !(0.0..=1.0).contains(&self.base_dive_probability)
            || self.desktop_path.is_empty()
        {
            return Err("Invalid configuration: fps 1..120, fish 1..1000, nonnegative radius, probability 0..1 required");
        }
        Ok(())
    }
}

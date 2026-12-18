//! Shared photographic artwork and swimming poses for the previews and Windows overlay.
use crate::core::types::Species;
use std::sync::LazyLock;

static STOCK: LazyLock<Vec<Species>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../assets/species.json")).unwrap());

pub fn stock_id(s: &Species) -> Option<usize> {
    STOCK
        .iter()
        .find(|a| {
            a.name == s.name
                && a.sprite == s.sprite
                && a.extra_rows == s.extra_rows
                && a.flare_sprite == s.flare_sprite
        })
        .map(|a| a.id)
}

use image::{imageops, RgbaImage};

// Bounds of each specimen in species order. Leave transparent space around fins.
const BOUNDS: [(u32, u32, u32, u32); 12] = [
    (0, 75, 415, 259),
    (416, 70, 837, 278),
    (839, 75, 1254, 270),
    (0, 345, 411, 584),
    (414, 390, 836, 549),
    (836, 323, 1254, 609),
    (0, 621, 412, 936),
    (414, 660, 837, 911),
    (837, 620, 1254, 927),
    (0, 980, 417, 1210),
    (417, 979, 824, 1210),
    (828, 1004, 1254, 1185),
];
const REEF_BOUNDS: [(u32, u32, u32, u32); 10] = [
    (12, 9, 492, 282),
    (518, 7, 1013, 273),
    (16, 316, 480, 585),
    (496, 278, 1011, 621),
    (4, 617, 511, 862),
    (529, 624, 1016, 872),
    (4, 874, 479, 1183),
    (492, 881, 1018, 1178),
    (6, 1196, 499, 1536),
    (516, 1184, 978, 1457),
];

pub const SEAHORSE: usize = 23;
pub const HERMIT: usize = 24;
const FLOOR_BOUNDS: [(u32, u32, u32, u32); 2] = [(0, 0, 448, 887), (551, 172, 1774, 790)];

// Use the atlas proportions without decoding the artwork in the simulation.
pub fn floor_size(species: &Species) -> Option<(usize, f32, f32)> {
    if species.behavior != crate::core::types::BehaviorArchetype::BottomDweller {
        return None;
    }
    let id = stock_id(species)?;
    let &(x, y, right, bottom) = FLOOR_BOUNDS.get(id.checked_sub(SEAHORSE)?)?;
    let width = 92. * species.visual_scale;
    Some((id, width, width * (bottom - y) as f32 / (right - x) as f32))
}

pub fn reef_species() -> &'static [Species] {
    &STOCK[BOUNDS.len()..]
}

fn decode_sheet(bytes: &[u8], bounds: &[(u32, u32, u32, u32)]) -> Vec<RgbaImage> {
    let atlas = image::load_from_memory(bytes).unwrap().into_rgba8();
    bounds
        .iter()
        .map(|&(x, y, right, bottom)| {
            let mut img = imageops::crop_imm(&atlas, x, y, right - x, bottom - y).to_image();
            // Premultiply before filtering to avoid dark fringes on translucent fins.
            for pixel in img.pixels_mut() {
                let a = pixel[3] as u16;
                for c in &mut pixel.0[..3] {
                    *c = ((*c as u16 * a + 127) / 255) as u8;
                }
            }
            img
        })
        .collect()
}

static ART: LazyLock<Vec<RgbaImage>> = LazyLock::new(|| {
    let mut art = decode_sheet(include_bytes!("../../../assets/picture/fish.png"), &BOUNDS);
    art.extend(decode_sheet(
        include_bytes!("../../../assets/picture/reef.png"),
        &REEF_BOUNDS,
    ));
    art.extend(decode_sheet(
        include_bytes!("../../../assets/picture/seafloor.png"),
        &FLOOR_BOUNDS,
    ));
    art
});

pub fn artwork(id: usize) -> &'static RgbaImage {
    &ART[id - 1]
}

static SMALL: LazyLock<Vec<RgbaImage>> = LazyLock::new(|| {
    ART.iter()
        .map(|img| {
            imageops::resize(
                img,
                112,
                112 * img.height() / img.width(),
                imageops::FilterType::Triangle,
            )
        })
        .collect()
});

pub struct Portrait {
    pub id: usize,
    pub length: f32,
    pub phase: f32,
    pub flare: bool,
}

impl Portrait {
    pub fn height(&self) -> f32 {
        // Physics needs dimensions before the renderer loads any textures.
        let &(x, y, right, bottom) = BOUNDS
            .iter()
            .chain(&REEF_BOUNDS)
            .chain(&FLOOR_BOUNDS)
            .nth(self.id - 1)
            .unwrap();
        self.length * (bottom - y) as f32 / (right - x) as f32
    }

    pub fn half_extents(&self, (hx, hy): (f32, f32)) -> (i32, i32) {
        let l = self.length;
        let h = self.height();
        // Bound the entire tail beat so animation alone never moves the center.
        let half = match self.id {
            SEAHORSE => h * 0.5 + l * 0.028,
            HERMIT => h * 0.5,
            _ => h * (if self.flare { 0.58 } else { 0.523 }) + l * 0.081,
        };
        (
            (l * hx.abs() * 0.5 + half * hy.abs()).ceil() as i32,
            (l * hy.abs() * 0.5 + half * hx.abs()).ceil() as i32,
        )
    }

    // Progress from tail tip (0) to nose (1). Hold the skull steady.
    pub fn spine(&self, u: f32) -> (f32, f32) {
        if self.id == SEAHORSE {
            // A gentle rock around the belly keeps the curled tail below the head.
            return (
                (u - 0.5) * self.length * 0.055 * (self.phase * 0.22).sin(),
                1.,
            );
        }
        if self.id == HERMIT {
            // Alternate foot lifts along the underside. Keep the shell steady.
            let lift = ((self.phase * 1.5 + u * 31.).sin()).max(0.)
                * (1. - ((u - 0.51) * 2.1).abs()).max(0.)
                * 0.045;
            return (-lift * self.height() * 0.5, 1. - lift);
        }
        let flex = (1. - u / 0.74).max(0.);
        // Boxfish steer with a small tail flick. Lionfish glide with slower sweeps.
        let (beat, amplitude) = match self.id {
            15 => (1.35, 0.30),
            16 => (0.55, 0.58),
            13 | 18 => (1.22, 0.94),
            14 | 19 => (0.95, 1.12),
            _ => (1., 1.),
        };
        let bend = amplitude * flex * flex * (self.phase * beat + u * 4.).sin();
        (
            self.length * 0.072 * bend,
            1. + flex * (if self.flare { 0.16 } else { 0.045 }) * self.phase.cos(),
        )
    }

    pub fn draw(&self, (hx, hy): (f32, f32), left: bool, mut plot: impl FnMut(i32, i32, [u8; 4])) {
        let img = &SMALL[self.id - 1];
        let h = self.height();
        let l = self.length;
        let side = if left { -1. } else { 1. };
        let (w, rows) = self.half_extents((hx, hy));
        // Cache each spine sample once, even when swimming at a steep pitch.
        let mut spine = [(0., 1.); 112];
        for (i, s) in spine.iter_mut().enumerate() {
            *s = self.spine(i as f32 / 111.);
        }
        for y in -rows..=rows {
            for x in -w..=w {
                let u = (hx * x as f32 + hy * y as f32) / l + 0.5;
                if !(0.0..1.0).contains(&u) {
                    continue;
                }
                let col = (u * 112.) as u32;
                let (bend, scale) = spine[col as usize];
                let v = (side * (hx * y as f32 - hy * x as f32) - bend) / (h * scale) + 0.5;
                if !(0.0..1.0).contains(&v) {
                    continue;
                }
                let mut c = img.get_pixel(col, (v * img.height() as f32) as u32).0;
                let a = c[3] as u32;
                if a < 4 {
                    continue;
                }
                for channel in &mut c[..3] {
                    *channel = ((*channel as u32 * 255 + a / 2) / a).min(255) as u8;
                }
                plot(x, y, c);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn customs_keep_their_glyphs() {
        for s in STOCK.iter() {
            assert_eq!(stock_id(s), Some(s.id));
            let mut custom = s.clone();
            custom.sprite.push('!');
            assert_eq!(stock_id(&custom), None);
        }
    }
    #[test]
    fn stock_fish_mirror_and_swim() {
        for s in STOCK.iter() {
            let render = |left: bool, phase| {
                let p = Portrait {
                    id: s.id,
                    length: 64.,
                    phase,
                    flare: false,
                };
                let sign = if left { -1 } else { 1 };
                let mut pixels = std::collections::BTreeMap::new();
                p.draw((sign as f32, 0.), left, |x, y, c| {
                    pixels.insert((sign * x, y), c);
                });
                pixels
            };
            let frame = render(false, 0.);
            assert!(frame.len() > 300 && frame.values().any(|c| c[3] < 255));
            assert_eq!(frame, render(true, 0.));
            assert_ne!(frame, render(false, 1.5));
        }
    }
}

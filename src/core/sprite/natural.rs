//! Procedural side views for the stock Windows aquarium.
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

type Color = [u8; 4];

fn tint(mut c: Color, light: f32, pearl: f32) -> Color {
    for v in &mut c[..3] {
        *v = (*v as f32 * light + pearl) as u8;
    }
    c
}

fn edge(mut c: Color, distance: f32) -> Color {
    c[3] = (c[3] as f32 * (distance + 0.5).clamp(0., 1.)) as u8;
    c
}

pub struct Portrait {
    pub id: usize,
    pub body: Color,
    pub accent: Color,
    pub tail: Color,
    pub eye: Color,
    pub length: f32,
    pub phase: f32,
    pub flare: bool,
}

impl Portrait {
    // Inverse map each destination pixel into a head-right coordinate system.
    // The wave grows toward the caudal fin, leaving the skull rigid.
    pub fn draw(&self, heading: (f32, f32), left: bool, mut plot: impl FnMut(i32, i32, Color)) {
        let (hx, hy) = heading;
        let side = if left { -1. } else { 1. };
        let l = self.length;
        let w = ((hx.abs() * 0.52 + hy.abs() * 0.36) * l).ceil() as i32;
        let h = ((hy.abs() * 0.52 + hx.abs() * 0.36) * l).ceil() as i32;
        let (sin, cos) = self.phase.sin_cos();
        for dy in -h..=h {
            for dx in -w..=w {
                let x = (hx * dx as f32 + hy * dy as f32) / l + 0.5;
                if !(0.0..=1.0).contains(&x) {
                    continue;
                }
                let bend = (0.8 - x).max(0.);
                let y = side * (hx * dy as f32 - hy * dx as f32) / l
                    - bend * bend * (0.105 * sin + 0.16 * x * cos);
                if let Some(c) = self.sample(x, y) {
                    if c[3] > 0 {
                        plot(dx, dy, c);
                    }
                }
            }
        }
    }

    fn sample(&self, x: f32, y: f32) -> Option<Color> {
        let fan = matches!(self.id, 6..=8);
        let root = if fan { 0.32 } else { 0.24 };
        let l = self.length;
        if x < root {
            let t = 1. - x / root;
            let spread = if self.flare {
                0.245
            } else if fan {
                0.205
            } else {
                0.155
            };
            let width = 0.037 + spread * t * t.sqrt();
            let ray = y / width;
            let notch = if fan {
                0.16 * ray * ray
            } else {
                0.42 * (1. - ray.abs())
            };
            let d = (width - y.abs()).min(x - root * notch);
            if d * l < -0.5 {
                return None;
            }
            let ribs = (ray * 28. + t * 2.).cos();
            return Some(edge(tint(self.tail, 0.96 + 0.18 * ribs, 27. * t), d * l));
        }
        let u = (x - root) / (1. - root);
        let depth = match self.id {
            2 | 6 | 7 | 9 => 0.155,
            5 | 12 => 0.085,
            _ => 0.115,
        };
        // Taper from the shoulder into the narrow tail wrist.
        let radius = depth * (4. * u * (1. - u)).sqrt() * (0.45 + u) + 0.037 * (1. - u).powi(3);
        let d = (radius - y.abs()) * l;
        if d < -0.5 {
            let dorsal = y < 0.;
            let start = if dorsal { 0.19 } else { 0.11 };
            let t = (u - start) / if dorsal { 0.47 } else { 0.29 };
            if !(0.0..=1.0).contains(&t) {
                return None;
            }
            let height = if dorsal {
                if self.id == 11 {
                    0.17
                } else {
                    0.095
                }
            } else {
                0.064
            };
            let fin = height * 6.75 * t * (1. - t) * (1. - t);
            let rib = (t * 43. + y * 27.).cos();
            return Some(edge(tint(self.tail, 0.82 + 0.2 * rib, 18.), d + fin * l));
        }
        let v = y / radius.max(0.001);
        let r = (1. - v * v).max(0.).sqrt();
        let mut pigment = self.body;
        match self.id {
            2 => {
                let patch = (u * 21. + v * 1.7).sin() + (u * 9. - v * 4.).cos();
                if patch > 0.55 {
                    pigment = self.accent
                } else if patch < -0.45 {
                    pigment = [245, 233, 206, self.body[3]]
                }
            }
            3 | 9 if v.abs() < 0.17 || (v > 0.25 && u < 0.54) => pigment = self.accent,
            4 | 5 | 10 if (u * 36. + v * 2.).sin() > 0.45 => pigment = self.accent,
            _ if v < -0.76 => pigment = self.accent,
            _ => {}
        }
        let scales = if u < 0.72 {
            (u * 94. + (v * 12.).sin()).cos() * (v * 12.).cos() * 0.075
        } else {
            0.
        };
        let shine = (1. - (v + 0.34).abs() * 4.).max(0.).powi(2);
        let mut c = tint(
            pigment,
            0.38 + 0.58 * r - 0.13 * v + scales,
            62. * shine + 48. * v.max(0.),
        );
        // Operculum, swept pectoral fin and mouth.
        let gill = u - 0.72 - 0.075 * v * v;
        if gill.abs() * l < 0.65 && v.abs() < 0.83 {
            c = tint(c, 0.59, 0.)
        }
        let fin = ((u - 0.59) / 0.122).powi(2) + ((v - 0.37 + 2.6 * (u - 0.59)) / 0.23).powi(2);
        if fin < 1. {
            c = tint(self.accent, 0.64 + 0.18 * (fin * 14.).cos(), 34.);
            c[3] = self.body[3]
        }
        if u > 0.928 && (y - 0.012 + (u - 0.94) * 0.18).abs() * l < 0.58 {
            c = tint(c, 0.35, 0.)
        }
        let eye_radius = (0.037 * l).max(1.45);
        let a = (u - 0.846) * (1. - root) * l / eye_radius;
        let b = (y + depth * 0.23) * l / eye_radius;
        let dist = a * a + b * b;
        if dist < 1.4 {
            c = if (a + 0.23).powi(2) + (b + 0.31).powi(2) < 0.09 {
                [255, 255, 248, self.eye[3]]
            } else if !(0.44..1.).contains(&dist) {
                [10, 18, 25, self.eye[3]]
            } else {
                tint(self.eye, 0.65, 85.)
            };
        }
        Some(edge(c, d))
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
                    body: [160, 120, 50, 255],
                    accent: [30, 120, 180, 255],
                    tail: [220, 100, 70, 152],
                    eye: [255; 4],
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

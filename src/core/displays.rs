use super::types::Rect;

pub fn envelope(areas: &[Rect]) -> Option<Rect> {
    areas.iter().copied().reduce(|a, b| {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        Rect {
            x,
            y,
            w: (a.x + a.w).max(b.x + b.w) - x,
            h: (a.y + a.h).max(b.y + b.h) - y,
        }
    })
}

pub fn contains(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x as f32 && x < (r.x + r.w) as f32 && y >= r.y as f32 && y < (r.y + r.h) as f32
}

// Work areas are disjoint. Extend a wall only across a shared edge with
// room for the body at this position. Never bridge a gap or a taskbar.
pub fn corridor(areas: &[Rect], x: f32, y: f32, pad: f32, floor: bool) -> Rect {
    let base = areas
        .iter()
        .copied()
        .find(|&r| contains(r, x, y))
        .unwrap_or_else(|| {
            areas
                .iter()
                .copied()
                .min_by_key(|r| {
                    let dx = x - x.clamp(r.x as f32, (r.x + r.w - 1) as f32);
                    let dy = y - y.clamp(r.y as f32, (r.y + r.h - 1) as f32);
                    (dx * dx + dy * dy) as i64
                })
                .expect("at least one active work area")
        });
    let mut r = base;
    for &b in areas {
        let shared_y = (base.y == b.y || y - pad >= b.y as f32)
            && (base.y + base.h == b.y + b.h || y + pad < (b.y + b.h) as f32);
        let shared_x = (base.x == b.x || x - pad >= b.x as f32)
            && (base.x + base.w == b.x + b.w || x + pad < (b.x + b.w) as f32);
        if shared_y && (!floor || base.y + base.h == b.y + b.h) {
            if b.x + b.w == base.x {
                r.x = b.x;
                r.w += b.w;
            }
            if base.x + base.w == b.x {
                r.w += b.w;
            }
        }
        if shared_x && !floor {
            if b.y + b.h == base.y {
                r.y = b.y;
                r.h += b.h;
            }
            if base.y + base.h == b.y {
                r.h += b.h;
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_origins_gaps_and_partial_seams() {
        let left = Rect {
            x: -1280,
            y: 200,
            w: 1280,
            h: 800,
        };
        let main = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040,
        };
        let above = Rect {
            x: 0,
            y: -900,
            w: 1920,
            h: 900,
        };
        let isolated = Rect { x: 2600, ..main };
        let a = [left, main, above, isolated];
        assert_eq!(
            envelope(&a),
            Some(Rect {
                x: -1280,
                y: -900,
                w: 5800,
                h: 1940
            })
        );
        assert_eq!(corridor(&a, 10., 500., 65., false).x, -1280);
        assert_eq!(corridor(&a, 10., 210., 65., false).x, 0);
        assert_eq!(corridor(&a, 10., 500., 65., true), main);
        assert_eq!(corridor(&a, 900., 20., 65., false).y, -900);
        let lane = corridor(&a, 1900., 500., 65., false);
        assert_eq!(lane.x + lane.w, 1920);
        assert_eq!(corridor(&a, 2550., 500., 65., false), isolated);
    }
}

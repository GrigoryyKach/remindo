//! The Lucide `clock` icon for the native Win32 quick input, which draws with GDI (no anti-aliasing, no round caps).
//!
//! The icon is rasterised here from the original elements of `lucide-static` 1.88.0 (`icons/clock.svg`, 24x24 grid,
//! stroke 2, round caps and joins): `<circle cx="12" cy="12" r="10"/>` and `<path d="M12 6v6l4 2"/>`. Coverage comes from
//! the distance to each shape (so the caps and joins are round by construction), sampled 4x4 per pixel, then blended
//! against the flat background the icon sits on. The result is a plain BGRA buffer the window blits onto its DC.

/// The SVG grid and stroke width.
const GRID: f32 = 24.0;
const STROKE: f32 = 2.0;
/// `<circle cx="12" cy="12" r="10"/>`.
const CIRCLE: (f32, f32, f32) = (12.0, 12.0, 10.0);
/// `<path d="M12 6v6l4 2"/>` as absolute points.
const PATH: [(f32, f32); 3] = [(12.0, 6.0), (12.0, 12.0), (16.0, 14.0)];
/// Sub-samples per pixel side.
const SS: usize = 4;

/// A rendered icon: `size` x `size` pixels, top-down BGRA (alpha 255), ready for `SetDIBitsToDevice`.
pub struct Raster {
    #[cfg_attr(not(test), allow(dead_code))]
    pub size: usize,
    pub bgra: Vec<u8>,
}

fn dist_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let t = if len2 == 0.0 { 0.0 } else { (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / len2).clamp(0.0, 1.0) };
    let (qx, qy) = (a.0 + abx * t, a.1 + aby * t);
    ((p.0 - qx).powi(2) + (p.1 - qy).powi(2)).sqrt()
}

/// Is the point (in SVG grid units) inside the stroked icon?
fn covered(x: f32, y: f32) -> bool {
    let half = STROKE / 2.0;
    let ring = (((x - CIRCLE.0).powi(2) + (y - CIRCLE.1).powi(2)).sqrt() - CIRCLE.2).abs() <= half;
    ring || PATH.windows(2).any(|s| dist_to_segment((x, y), s[0], s[1]) <= half)
}

/// Rasterises the icon scaled so the 24-unit grid spans `size_px` pixels, `fg` over `bg` (both `0xRRGGBB`).
pub fn render(size_px: usize, fg: u32, bg: u32) -> Raster {
    let k = size_px as f32 / GRID;
    let (fr, fgc, fb) = ((fg >> 16 & 255) as f32, (fg >> 8 & 255) as f32, (fg & 255) as f32);
    let (br, bgc, bb) = ((bg >> 16 & 255) as f32, (bg >> 8 & 255) as f32, (bg & 255) as f32);
    let mut bgra = Vec::with_capacity(size_px * size_px * 4);
    for py in 0..size_px {
        for px in 0..size_px {
            let mut hit = 0;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / k;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / k;
                    if covered(x, y) {
                        hit += 1;
                    }
                }
            }
            let a = hit as f32 / (SS * SS) as f32;
            let mix = |f: f32, b: f32| (b + (f - b) * a).round() as u8;
            bgra.extend_from_slice(&[mix(fb, bb), mix(fgc, bgc), mix(fr, br), 255]);
        }
    }
    Raster { size: size_px, bgra }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(r: &Raster, x: usize, y: usize) -> [u8; 4] {
        let i = (y * r.size + x) * 4;
        [r.bgra[i], r.bgra[i + 1], r.bgra[i + 2], r.bgra[i + 3]]
    }

    #[test]
    fn matches_the_lucide_clock_elements() {
        // The geometry is the one in lucide-static 1.88.0 icons/clock.svg.
        assert_eq!(CIRCLE, (12.0, 12.0, 10.0));
        assert_eq!(PATH, [(12.0, 6.0), (12.0, 12.0), (16.0, 14.0)]);
        assert_eq!(STROKE, 2.0);
    }

    #[test]
    fn draws_ring_and_hands_on_the_background() {
        let r = render(96, 0xff0000, 0x000000);
        // On the ring, on the minute hand, in the middle of the hour hand's join: foreground.
        assert_eq!(px(&r, 4 + 4, 48), [0, 0, 255, 255]); // x = 2.0 (ring centre line at 12 - 10 = 2), y = 12
        assert_eq!(px(&r, 48, 36), [0, 0, 255, 255]); // (12, 9) on the vertical hand
        // Between the ring and the hands, and the outside corner: background.
        assert_eq!(px(&r, 30, 30), [0, 0, 0, 255]);
        assert_eq!(px(&r, 0, 0), [0, 0, 0, 255]);
    }

    #[test]
    fn edges_are_anti_aliased() {
        let r = render(18, 0xffffff, 0x000000);
        assert!(r.bgra.chunks(4).any(|p| p[0] > 10 && p[0] < 245), "no partially covered pixel");
        assert!(r.bgra.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn caps_are_round() {
        // The long hand ends at (16, 14), direction (1, 2) normalised.
        let n = 5.0f32.sqrt();
        let (dx, dy) = (1.0 / n, 2.0 / n);
        let (px_, py_) = (-dy, dx);
        let end = (16.0f32, 14.0f32);
        // Inside the round cap, just past the end.
        assert!(covered(end.0 + dx * 0.9, end.1 + dy * 0.9));
        // Beyond the cap radius.
        assert!(!covered(end.0 + dx * 1.1, end.1 + dy * 1.1));
        // The corner a square cap would reach is outside a round one.
        assert!(!covered(end.0 + dx * 0.9 + px_ * 0.9, end.1 + dy * 0.9 + py_ * 0.9));
    }
}

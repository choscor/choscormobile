use super::{Canvas, Ink, RoundedRect, mix, sides};
use crate::color::Rgba;
use crate::geometry::{PixelRect, Point};
use crate::paint::{Blend, Pattern, Spread};
use alloc::vec;
use alloc::vec::Vec;

const WHOLE: PixelRect = PixelRect {
    left: 0,
    top: 0,
    right: 40,
    bottom: 30,
};

fn areas() -> Vec<PixelRect> {
    let area = |left, top, right, bottom| PixelRect {
        left,
        top,
        right,
        bottom,
    };
    vec![
        WHOLE,
        area(3, 4, 30, 22),
        area(-10, -6, 20, 50),
        area(7, 7, 8, 29),
        area(12, 9, 12, 9),
        area(50, 2, 60, 9),
    ]
}

#[test]
fn a_fast_fill_matches_every_single_pixel() {
    for area in areas() {
        for clip in areas() {
            for corner in [0, 1, 6, 100] {
                let shape = RoundedRect::new(area, corner);
                let bound = RoundedRect::new(clip, 5);
                for alpha in [0, 1, 90, 255] {
                    let ink = Ink {
                        color: Rgba::from_hex(0x0020_90F0 | alpha << 24),
                        pattern: None,
                        clip: (corner != 1).then_some(&bound),
                    };
                    let [mut fast, mut slow] = [Canvas::new(40, 30), Canvas::new(40, 30)];
                    let room = clip.intersect(WHOLE);
                    fast.fill(&ink, room, &shape);
                    slow.cover(&ink, room, |x, y| shape.coverage(x, y));
                    assert!(fast.pixels == slow.pixels, "{area:?} {clip:?} {corner}");
                }
            }
        }
    }
}

#[test]
fn a_fast_gradient_matches_every_single_pixel() {
    let stops = vec![
        (0.0, Rgba::from_hex(0xFF10_2030)),
        (0.6, Rgba::from_hex(0x80F0_9010)),
        (1.0, Rgba::from_hex(0xFF00_FF80)),
    ];
    let end = |x, y| Point { x, y };
    for (from, to) in [
        (end(4.5, 2.0), end(4.5, 27.3)),
        (end(4.5, 28.0), end(4.5, 1.0)),
        (end(1.0, 2.0), end(38.0, 2.0)),
        (end(1.0, 2.0), end(38.0, 27.0)),
    ] {
        let stops = stops.clone();
        let spread = Spread::Linear { from, to };
        let pattern = Pattern::Blend(Blend { spread, stops });
        let ink = Ink {
            color: Rgba::from_hex(0xC0FF_FFFF),
            pattern: Some(&pattern),
            clip: None,
        };
        let shape = RoundedRect::new(WHOLE, 7);
        let [mut fast, mut slow] = [Canvas::new(40, 30), Canvas::new(40, 30)];
        fast.fill(&ink, WHOLE, &shape);
        slow.cover(&ink, WHOLE, |x, y| shape.coverage(x, y));
        assert!(fast.pixels == slow.pixels, "{from:?} {to:?}");
    }
}

#[test]
fn a_border_is_painted_once_and_whole() {
    for area in areas() {
        for (corner, width) in [(0, 1), (0, 9), (7, 2), (3, 8), (100, 4), (2, 12)] {
            let outer = RoundedRect::new(area, corner);
            let inner = RoundedRect::new(area.shrink(width), corner - width);
            let sides = sides(area, outer.corner.max(width));
            for y in WHOLE.top..WHOLE.bottom {
                for x in WHOLE.left..WHOLE.right {
                    let coverage = mix(0, outer.coverage(x, y), u8::MAX - inner.coverage(x, y));
                    let times = sides
                        .iter()
                        .filter(|side| x >= side.left && x < side.right)
                        .filter(|side| y >= side.top && y < side.bottom)
                        .count();
                    assert!(
                        times <= 1 && (times == 1 || coverage == 0),
                        "{area:?} {x} {y}"
                    );
                }
            }
        }
    }
}

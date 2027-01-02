use crate::drawing::Stroke;
use crate::geometry::Point;
use crate::path::Path;

const GRID: f32 = 24.0;
const HALF_STROKE: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Icon(usize);

const ICONS: [(&str, &str); 53] = [
    ("add", "M12 5 L12 19 M5 12 L19 12"),
    (
        "archive",
        "M3 5 L21 5 L21 9 L3 9 Z M5 9 L5 20 L19 20 L19 9 M10 13 L14 13",
    ),
    ("back", "M15 5 L8 12 L15 19"),
    (
        "battery",
        "M3 8 L18 8 L18 16 L3 16 Z M21 11 L21 13 M6 11 L6 13 M10 11 L10 13",
    ),
    (
        "bell",
        "M5 17 Q7 15 7 10 Q7 5 12 5 Q17 5 17 10 Q17 15 19 17 Z M10 20 Q12 21.5 14 20 M12 3 L12 5",
    ),
    ("bluetooth", "M7 8 L17 16 L12 20 L12 4 L17 8 L7 16"),
    (
        "calculator",
        "M4 3 L20 3 L20 21 L4 21 Z M8 7.5 L16 7.5 O8 12.5 0.2 O12 12.5 0.2 O16 12.5 0.2 O8 17 0.2 O12 17 0.2 O16 17 0.2",
    ),
    (
        "calendar",
        "M4 6 L20 6 L20 20 L4 20 Z M4 11 L20 11 M8 3 L8 7 M16 3 L16 7",
    ),
    (
        "camera",
        "M3 8 L7 8 L9 5 L15 5 L17 8 L21 8 L21 19 L3 19 Z O12 13 3.5",
    ),
    ("check", "M5 12.5 L10 17.5 L19 7"),
    ("clock", "O12 12 9 M12 7 L12 12 L15.5 14"),
    ("close", "M6 6 L18 18 M18 6 L6 18"),
    (
        "copy",
        "M9 9 L20 9 L20 20 L9 20 Z M15 5 L15 4 L4 4 L4 15 L5 15",
    ),
    (
        "delete",
        "M4 7 L20 7 M9 7 L9 4 L15 4 L15 7 M6 7 L7 20 L17 20 L18 7 M10 11 L10 16 M14 11 L14 16",
    ),
    ("down", "M5 9 L12 16 L19 9"),
    (
        "download",
        "M12 4 L12 15 M7 10.5 L12 15.5 L17 10.5 M5 20 L19 20",
    ),
    (
        "edit",
        "M4 20 L5 15.5 L16 4.5 L19.5 8 L8.5 19 Z M13.5 7 L17 10.5",
    ),
    (
        "erase",
        "M9 6 L21 6 L21 18 L9 18 L3 12 Z M12 9.5 L17 14.5 M17 9.5 L12 14.5",
    ),
    ("file", "M6 3 L14 3 L19 8 L19 21 L6 21 Z M14 3 L14 8 L19 8"),
    ("folder", "M3 6 L9 6 L11 8 L21 8 L21 19 L3 19 Z"),
    ("forward", "M9 5 L16 12 L9 19"),
    (
        "globe",
        "O12 12 8.5 M3.5 12 L20.5 12 M12 3.5 Q4.5 12 12 20.5 M12 3.5 Q19.5 12 12 20.5",
    ),
    (
        "heart",
        "M12 20 L4.5 12.5 Q2 9.5 4 7 Q6.5 4 10 6 L12 8 L14 6 Q17.5 4 20 7 Q22 9.5 19.5 12.5 Z",
    ),
    (
        "home",
        "M4 11 L12 4 L20 11 M6 9.5 L6 20 L18 20 L18 9.5 M10 20 L10 14 L14 14 L14 20",
    ),
    ("info", "O12 12 9 M12 11 L12 16.5 M12 7.5 L12 7.6"),
    (
        "link",
        "M10 14 L14 10 M11 7 L13.5 4.5 Q16.5 3 19 5 Q21 7.5 19.5 10.5 L17 13 M13 17 L10.5 19.5 Q7.5 21 5 19 Q3 16.5 4.5 13.5 L7 11",
    ),
    (
        "location",
        "M12 21 Q5 14 5 10 Q5 3 12 3 Q19 3 19 10 Q19 14 12 21 Z O12 10 2.5",
    ),
    (
        "lock",
        "M5 11 L19 11 L19 20 L5 20 Z M8 11 L8 8 Q8 4 12 4 Q16 4 16 8 L16 11",
    ),
    ("mail", "M3 6 L21 6 L21 18 L3 18 Z M3 7 L12 13.5 L21 7"),
    ("menu", "M4 7 L20 7 M4 12 L20 12 M4 17 L20 17"),
    ("message", "M4 5 L20 5 L20 16 L11 16 L7 20 L7 16 L4 16 Z"),
    ("more", "O6 12 0.6 O12 12 0.6 O18 12 0.6"),
    (
        "mute",
        "M4 9.5 L8 9.5 L12 6 L12 18 L8 14.5 L4 14.5 Z M16 9.5 L21 14.5 M21 9.5 L16 14.5",
    ),
    ("pause", "M8 5 L8 19 M16 5 L16 19"),
    (
        "people",
        "O9 8 3.5 M3 20 Q3 14 9 14 Q15 14 15 20 M15.5 5 Q18.5 5.5 18.5 8.5 Q18.5 11 16 11.5 M18 14.5 Q21 16 21 20",
    ),
    ("person", "O12 8 4 M5 20 Q5 14.5 12 14.5 Q19 14.5 19 20"),
    (
        "phone",
        "M5 4 L9 4 L10.5 8.5 L8.5 10.5 Q10 14 13.5 15.5 L15.5 13.5 L20 15 L20 19 Q20 20 19 20 Q4 19 4 5 Q4 4 5 4 Z",
    ),
    (
        "picture",
        "M3 5 L21 5 L21 19 L3 19 Z M3 16 L9 11 L14 16 L17 13.5 L21 17 O16 9 1",
    ),
    (
        "pin",
        "M8 4 L16 4 M9.5 4 L9.5 10 L6.5 14 L17.5 14 L14.5 10 L14.5 4 M12 14 L12 21",
    ),
    ("play", "M7 4.5 L19 12 L7 19.5 Z"),
    (
        "refresh",
        "M19 12 Q19 19 12 19 Q5 19 5 12 Q5 5 12 5 Q16 5 18.5 9 M19 4 L19 9.5 L13.5 9.5",
    ),
    ("remove", "M5 12 L19 12"),
    ("search", "O10.5 10.5 6.5 M15.5 15.5 L20.5 20.5"),
    ("send", "M12 20 L12 5 M5.5 11 L12 4.5 L18.5 11"),
    (
        "settings",
        "M4 7 L13 7 M19 7 L20 7 O16 7 2.5 M4 17 L5 17 M11 17 L20 17 O8 17 2.5",
    ),
    (
        "share",
        "M12 3.5 L12 14 M8 7 L12 3 L16 7 M7 10 L5 10 L5 20 L19 20 L19 10 L17 10",
    ),
    (
        "shift",
        "M12 4 L4 12.5 L8.5 12.5 L8.5 19 L15.5 19 L15.5 12.5 L20 12.5 Z",
    ),
    (
        "star",
        "M12 3.5 L14.6 9 L20.6 9.8 L16.2 14 L17.3 20 L12 17.1 L6.7 20 L7.8 14 L3.4 9.8 L9.4 9 Z",
    ),
    (
        "stopwatch",
        "O12 14 7.5 M12 14 L12 9.5 M10 3 L14 3 M12 3 L12 6.5 M18 7.5 L19.5 6",
    ),
    (
        "timer",
        "M6 3 L18 3 M6 21 L18 21 M7.5 3 L7.5 6.5 L12 12 L16.5 6.5 L16.5 3 M7.5 21 L7.5 17.5 L12 12 L16.5 17.5 L16.5 21",
    ),
    ("up", "M5 15 L12 8 L19 15"),
    (
        "warning",
        "M12 4 L21.5 20 L2.5 20 Z M12 10 L12 14.5 M12 17 L12 17.1",
    ),
    (
        "wifi",
        "M3 9.5 Q12 2 21 9.5 M6.5 13.5 Q12 9 17.5 13.5 M10 17 Q12 15.5 14 17 M12 20 L12 20.1",
    ),
];

impl Icon {
    #[must_use]
    pub fn facing(self, is_mirrored: bool) -> Self {
        let other = match self.name() {
            "back" => "forward",
            "forward" => "back",
            _ => return self,
        };
        Self::named(other).filter(|_| is_mirrored).unwrap_or(self)
    }

    pub fn named(name: &str) -> Option<Self> {
        ICONS
            .binary_search_by_key(&name, |(name, _)| name)
            .ok()
            .map(Self)
    }

    pub fn names() -> impl Iterator<Item = &'static str> {
        ICONS.iter().map(|(name, _)| *name)
    }

    pub fn name(self) -> &'static str {
        ICONS.get(self.0).map_or("", |(name, _)| name)
    }

    pub fn outline(self) -> Path {
        let drawing = ICONS.get(self.0).map_or("", |(_, drawing)| drawing);
        let mut lines = Path::default();
        let mut words = drawing.split(' ');
        let mut start = Point::default();
        while let Some(word) = words.next() {
            let (command, first) = word.split_at_checked(1).unwrap_or_default();
            let x = number(first);
            let mut next = || number(words.next().unwrap_or_default());
            match command {
                "M" => {
                    start = Point { x, y: next() };
                    lines.move_to(start);
                }
                "L" => lines.line_to(Point { x, y: next() }),
                "Q" => {
                    let control = Point { x, y: next() };
                    lines.quad_to(
                        control,
                        Point {
                            x: next(),
                            y: next(),
                        },
                    );
                }
                "O" => lines.circle(Point { x, y: next() }, next()),
                _ => lines.line_to(start),
            }
        }
        let mut upright = Path::default();
        upright.append(&lines.stroke(&Stroke::round(HALF_STROKE * 2.0)), |point| {
            Point {
                x: point.x / GRID,
                y: point.y / GRID,
            }
        });
        upright
    }
}

fn number(text: &str) -> f32 {
    text.parse().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{ICONS, Icon};

    #[test]
    fn every_icon_can_be_found_and_drawn() {
        for (name, _) in ICONS {
            let icon = Icon::named(name).expect(name);
            let mask = icon.outline().rasterize(|point| crate::Point {
                x: point.x * 48.0,
                y: point.y * 48.0,
            });
            assert!(mask.coverage.contains(&u8::MAX), "{name}");
        }
        assert_eq!(Icon::named("teapot"), None);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Edges {
    pub screen: Area,
    pub window: Area,
}

const CARDS_ACROSS: i32 = 3;

impl Edges {
    #[must_use]
    pub const fn new(width: i32, height: i32, bar: i32, strip: i32) -> Self {
        assert!(width > 0 && bar > 0 && strip > 0 && height > bar + strip);
        Self {
            screen: Area {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            window: Area {
                left: 0,
                top: bar,
                right: width,
                bottom: height - strip,
            },
        }
    }

    #[must_use]
    pub const fn strip(&self) -> Area {
        Area {
            top: self.window.bottom,
            ..self.screen
        }
    }

    #[must_use]
    pub const fn card(&self, place: usize, most: usize) -> Area {
        #[expect(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
        let (place, most) = (place as i32, most as i32);
        let window = self.window;
        let rows = (most + CARDS_ACROSS - 1) / CARDS_ACROSS;
        let cell_width = window.width() / CARDS_ACROSS;
        let cell_height = window.height() / rows;
        let title = (window.top - self.screen.top) * 5 / 4;
        let room = cell_height - title;
        let wide = room * window.width() / window.height();
        let (width, height) = if wide <= cell_width * 9 / 10 {
            (wide, room)
        } else {
            let width = cell_width * 9 / 10;
            (width, width * window.height() / window.width())
        };
        let left = window.left + place % CARDS_ACROSS * cell_width + (cell_width - width) / 2;
        let pitch = height + title + (room - height) / 4;
        let first = window.top + (window.height() - pitch * rows) / 2 + title;
        let top = first + place / CARDS_ACROSS * pitch;
        Area {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }
}

impl Area {
    #[must_use]
    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    #[must_use]
    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    #[must_use]
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    #[must_use]
    pub fn intersect(&self, other: &Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    #[must_use]
    pub(crate) const fn toward(&self, x: i32, y: i32, percent: i32) -> Self {
        Self {
            left: x + (self.left - x) * percent / 100,
            top: y + (self.top - y) * percent / 100,
            right: x + (self.right - x) * percent / 100,
            bottom: y + (self.bottom - y) * percent / 100,
        }
    }

    #[must_use]
    pub(crate) const fn between(&self, to: &Self, share: i32, whole: i32) -> Self {
        const fn at(from: i32, to: i32, share: i32, whole: i32) -> i32 {
            from + (to - from) * share / whole
        }
        Self {
            left: at(self.left, to.left, share, whole),
            top: at(self.top, to.top, share, whole),
            right: at(self.right, to.right, share, whole),
            bottom: at(self.bottom, to.bottom, share, whole),
        }
    }
}

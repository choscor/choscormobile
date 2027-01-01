use crate::num::{round, to_f32};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub trailing: f32,
    pub bottom: f32,
    pub leading: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Point {
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }

    #[must_use]
    pub fn minus(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }
}

impl Insets {
    #[must_use]
    pub const fn all(amount: f32) -> Self {
        Self {
            top: amount,
            trailing: amount,
            bottom: amount,
            leading: amount,
        }
    }

    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            top: self.top + other.top,
            trailing: self.trailing + other.trailing,
            bottom: self.bottom + other.bottom,
            leading: self.leading + other.leading,
        }
    }

    #[must_use]
    pub fn across(self) -> f32 {
        self.leading + self.trailing
    }

    #[must_use]
    pub fn down(self) -> f32 {
        self.top + self.bottom
    }
}

impl Size {
    #[must_use]
    pub fn shrink(self, by: Insets) -> Self {
        Self {
            width: (self.width - by.across()).max(0.0),
            height: (self.height - by.down()).max(0.0),
        }
    }

    #[must_use]
    pub fn expand(self, by: Insets) -> Self {
        Self {
            width: self.width + by.across(),
            height: self.height + by.down(),
        }
    }
}

impl Rect {
    #[must_use]
    pub fn expand(self, by: Insets) -> Self {
        Self {
            origin: Point {
                x: self.origin.x - by.leading,
                y: self.origin.y - by.top,
            },
            size: self.size.expand(by),
        }
    }

    #[must_use]
    pub fn shrink(self, by: Insets) -> Self {
        Self {
            origin: Point {
                x: self.origin.x + by.leading,
                y: self.origin.y + by.top,
            },
            size: self.size.shrink(by),
        }
    }

    #[must_use]
    pub fn intersect(self, other: Self) -> Self {
        let left = self.origin.x.max(other.origin.x);
        let top = self.origin.y.max(other.origin.y);
        let right = (self.origin.x + self.size.width).min(other.origin.x + other.size.width);
        let bottom = (self.origin.y + self.size.height).min(other.origin.y + other.size.height);
        Self {
            origin: Point { x: left, y: top },
            size: Size {
                width: (right - left).max(0.0),
                height: (bottom - top).max(0.0),
            },
        }
    }

    pub fn is_empty(self) -> bool {
        self.size.width <= 0.0 || self.size.height <= 0.0
    }

    pub fn contains(self, point: Point) -> bool {
        point.x >= self.origin.x
            && point.y >= self.origin.y
            && point.x < self.origin.x + self.size.width
            && point.y < self.origin.y + self.size.height
    }

    #[must_use]
    pub fn to_pixels(self, scale: f32) -> PixelRect {
        PixelRect {
            left: round(self.origin.x * scale),
            top: round(self.origin.y * scale),
            right: round((self.origin.x + self.size.width) * scale),
            bottom: round((self.origin.y + self.size.height) * scale),
        }
    }
}

impl PixelRect {
    #[must_use]
    pub fn to_rect(self) -> Rect {
        Rect {
            origin: Point {
                x: to_f32(self.left),
                y: to_f32(self.top),
            },
            size: Size {
                width: to_f32(self.width()),
                height: to_f32(self.height()),
            },
        }
    }

    #[must_use]
    pub fn width(self) -> i32 {
        self.right.saturating_sub(self.left).max(0)
    }

    #[must_use]
    pub fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top).max(0)
    }

    #[must_use]
    pub const fn translate(self, across: i32, down: i32) -> Self {
        Self {
            left: self.left.saturating_add(across),
            top: self.top.saturating_add(down),
            right: self.right.saturating_add(across),
            bottom: self.bottom.saturating_add(down),
        }
    }

    #[must_use]
    pub const fn shrink(self, by: i32) -> Self {
        Self {
            left: self.left.saturating_add(by),
            top: self.top.saturating_add(by),
            right: self.right.saturating_sub(by),
            bottom: self.bottom.saturating_sub(by),
        }
    }

    pub fn is_empty(self) -> bool {
        self.width() == 0 || self.height() == 0
    }

    #[must_use]
    pub fn intersect(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    #[must_use]
    pub fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

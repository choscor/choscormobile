use crate::geometry::{Point, Rect, Size};
use crate::num::{cosine, sine, square_root};

const LEAST_DEPTH: f32 = 0.01;
const LEAST_SPREAD: f32 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix(pub [[f32; 3]; 3]);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tilt {
    pub degrees: f32,
    pub axis: [f32; 3],
    pub anchor: Point,
    pub depth: f32,
    pub perspective: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub tilt: Tilt,
    pub matrix: Matrix,
}

fn across(first: [f32; 3], second: [f32; 3]) -> [f32; 3] {
    let part = |one: usize, other: usize| first[one] * second[other] - first[other] * second[one];
    [part(1, 2), part(2, 0), part(0, 1)]
}

fn turn([x, y, z]: [f32; 3], degrees: f32) -> [[f32; 3]; 3] {
    let (along, across) = (cosine(degrees), sine(degrees));
    let rest = 1.0 - along;
    [
        [
            x * x * rest + along,
            x * y * rest - z * across,
            x * z * rest + y * across,
        ],
        [
            x * y * rest + z * across,
            y * y * rest + along,
            y * z * rest - x * across,
        ],
        [
            x * z * rest - y * across,
            y * z * rest + x * across,
            z * z * rest + along,
        ],
    ]
}

impl Matrix {
    pub const SAME: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    pub const fn shift(by: Point) -> Self {
        Self([[1.0, 0.0, by.x], [0.0, 1.0, by.y], [0.0, 0.0, 1.0]])
    }

    pub const fn zoom(by: f32) -> Self {
        Self([[by, 0.0, 0.0], [0.0, by, 0.0], [0.0, 0.0, 1.0]])
    }

    #[must_use]
    pub fn after(&self, first: &Self) -> Self {
        let Self([top, middle, bottom]) = first;
        Self(self.0.map(|[x, y, w]| {
            let cell = |column: usize| x * top[column] + y * middle[column] + w * bottom[column];
            [cell(0), cell(1), cell(2)]
        }))
    }

    #[must_use]
    pub fn seen_from(&self, outer: &Self) -> Option<Self> {
        Some(outer.after(self).after(&outer.inverse()?))
    }

    pub fn inverse(&self) -> Option<Self> {
        let [top, middle, bottom] = self.0;
        let columns = [
            across(middle, bottom),
            across(bottom, top),
            across(top, middle),
        ];
        let spread = top[0] * columns[0][0] + top[1] * columns[0][1] + top[2] * columns[0][2];
        let row = |place: usize| columns.map(|column| column[place] / spread);
        (spread.abs() > LEAST_SPREAD).then(|| Self([row(0), row(1), row(2)]))
    }

    pub fn point(&self, Point { x, y }: Point) -> Option<Point> {
        let [across, down, depth] = self.0.map(|[a, b, c]| a * x + b * y + c);
        (depth > LEAST_DEPTH).then(|| Point {
            x: across / depth,
            y: down / depth,
        })
    }

    pub fn bounds(&self, Rect { origin, size }: Rect) -> Option<Rect> {
        let Size { width, height } = size;
        let mut least = Point {
            x: f32::MAX,
            y: f32::MAX,
        };
        let mut most = Point {
            x: f32::MIN,
            y: f32::MIN,
        };
        for (x, y) in [(0.0, 0.0), (width, 0.0), (0.0, height), (width, height)] {
            let corner = self.point(origin.plus(Point { x, y }))?;
            least = Point {
                x: least.x.min(corner.x),
                y: least.y.min(corner.y),
            };
            most = Point {
                x: most.x.max(corner.x),
                y: most.y.max(corner.y),
            };
        }
        let far = most.minus(least);
        Some(Rect {
            origin: least,
            size: Size {
                width: far.x,
                height: far.y,
            },
        })
    }
}

impl Tilt {
    pub const NONE: Self = Self {
        degrees: 0.0,
        axis: [0.0; 3],
        anchor: Point { x: 0.5, y: 0.5 },
        depth: 0.0,
        perspective: 1.0,
    };

    fn matrix(&self, size: Size) -> Matrix {
        let [x, y, z] = self.axis;
        let length = square_root(x * x + y * y + z * z);
        if self.degrees.abs() <= 0.0 || length <= 0.0 {
            return Matrix::SAME;
        }
        let turned = turn([x / length, y / length, z / length], self.degrees);
        let [right, down, near] = turned.map(|row| -self.depth * row[2]);
        let far = self.perspective / size.width.max(size.height).max(1.0);
        let tilted = Matrix([
            [turned[0][0], turned[0][1], right],
            [turned[1][0], turned[1][1], down],
            [
                -far * turned[2][0],
                -far * turned[2][1],
                1.0 - far * (near + self.depth),
            ],
        ]);
        let anchor = Point {
            x: self.anchor.x * size.width,
            y: self.anchor.y * size.height,
        };
        Matrix::shift(anchor)
            .after(&tilted)
            .after(&Matrix::shift(Point::default().minus(anchor)))
    }
}

impl Bend {
    pub const NONE: Self = Self {
        tilt: Tilt::NONE,
        matrix: Matrix::SAME,
    };

    pub fn matrix(&self, size: Size) -> Matrix {
        self.matrix.after(&self.tilt.matrix(size))
    }
}

#[cfg(test)]
mod tests {
    use super::{Bend, Matrix, Tilt};
    use crate::geometry::{Point, Rect, Size};

    const SIZE: Size = Size {
        width: 200.0,
        height: 100.0,
    };

    fn tilted(degrees: f32, axis: [f32; 3]) -> Bend {
        Bend {
            tilt: Tilt {
                degrees,
                axis,
                ..Tilt::NONE
            },
            ..Bend::NONE
        }
    }

    fn place(matrix: &Matrix, x: f32, y: f32) -> (f32, f32) {
        matrix
            .point(Point { x, y })
            .map_or((f32::NAN, f32::NAN), |point| (point.x, point.y))
    }

    fn is_near(found: (f32, f32), wanted: (f32, f32)) {
        let apart = (found.0 - wanted.0).abs() + (found.1 - wanted.1).abs();
        assert!(apart < 0.01, "{found:?} {wanted:?}");
    }

    #[test]
    fn a_tilt_keeps_its_anchor_and_shrinks_the_far_side() {
        let matrix = tilted(60.0, [0.0, 1.0, 0.0]).matrix(SIZE);
        is_near(place(&matrix, 100.0, 50.0), (100.0, 50.0));
        let depth = 100.0 * 60.0_f32.to_radians().sin() / 200.0;
        let right = place(&matrix, 200.0, 0.0);
        is_near(
            right,
            (100.0 + 50.0 / (1.0 + depth), 50.0 - 50.0 / (1.0 + depth)),
        );
        let left = place(&matrix, 0.0, 0.0);
        is_near(
            left,
            (100.0 - 50.0 / (1.0 - depth), 50.0 - 50.0 / (1.0 - depth)),
        );
    }

    #[test]
    fn a_tilt_around_the_line_of_sight_is_a_rotation() {
        let matrix = tilted(90.0, [0.0, 0.0, 3.0]).matrix(SIZE);
        is_near(place(&matrix, 200.0, 50.0), (100.0, 150.0));
        is_near(place(&matrix, 100.0, 0.0), (150.0, 50.0));
    }

    #[test]
    fn a_tilt_around_a_point_behind_moves_the_view() {
        let mut bend = tilted(180.0, [0.0, 1.0, 0.0]);
        bend.tilt.depth = 50.0;
        let (x, y) = place(&bend.matrix(SIZE), 100.0, 50.0);
        is_near((x, y), (100.0, 50.0));
        let (x, _) = place(&bend.matrix(SIZE), 150.0, 50.0);
        is_near((x, 0.0), (0.0, 0.0));
    }

    #[test]
    fn an_inverse_undoes() {
        let bend = Bend {
            matrix: Matrix([[1.0, 0.3, 20.0], [0.1, 0.8, -7.0], [0.0005, 0.0, 1.0]]),
            ..tilted(-35.0, [1.0, 2.0, 0.5])
        };
        let outer = Matrix::shift(Point {
            x: 900.0,
            y: 2000.0,
        })
        .after(&Matrix::zoom(3.0));
        let matrix = bend.matrix(SIZE);
        let seen = matrix.seen_from(&outer).unwrap_or(Matrix::SAME);
        let back = matrix
            .inverse()
            .and_then(|matrix| matrix.seen_from(&outer))
            .unwrap_or(Matrix::SAME);
        for (x, y) in [(900.0, 2000.0), (1500.0, 2300.0), (1200.0, 2100.0)] {
            let (there, down) = place(&seen, x, y);
            let found = place(&back, there, down);
            assert!(
                (found.0 - x).abs() + (found.1 - y).abs() < 0.05,
                "{found:?}"
            );
        }
    }

    #[test]
    fn a_view_seen_from_its_edge_has_no_inverse() {
        let flat = Matrix([[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        assert_eq!(flat.inverse(), None);
        let behind = Matrix([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]]);
        assert_eq!(behind.point(Point::default()), None);
        let whole = Rect {
            origin: Point::default(),
            size: SIZE,
        };
        assert_eq!(behind.bounds(whole), None);
        assert_eq!(Matrix::SAME.bounds(whole), Some(whole));
    }
}

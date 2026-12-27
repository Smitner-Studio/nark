use std::ops::{Add, Mul, Sub};

/// A place on the picture in points: from the top left corner, y down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub const fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

impl Add for Point {
    type Output = Point;
    fn add(self, o: Point) -> Point {
        point(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, o: Point) -> Point {
        point(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Point {
    type Output = Point;
    fn mul(self, k: f32) -> Point {
        point(self.x * k, self.y * k)
    }
}

impl Point {
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    pub fn distance(self, other: Point) -> f32 {
        (self - other).length()
    }

    pub(crate) fn unit(self) -> Option<Point> {
        let length = self.length();
        (length > 1e-3).then(|| self * (1.0 / length))
    }

    pub(crate) fn turned(self, degrees: f32) -> Point {
        let (s, c) = degrees.to_radians().sin_cos();
        point(self.x * c - self.y * s, self.x * s + self.y * c)
    }

    fn dot(self, o: Point) -> f32 {
        self.x * o.x + self.y * o.y
    }

    fn cross(self, o: Point) -> f32 {
        self.x * o.y - self.y * o.x
    }
}

/// How far along `a` to `b` the place nearest to `p` lies (0 to 1), and how far `p` is from it.
pub(crate) fn nearest_on_line(p: Point, a: Point, b: Point) -> (f32, f32) {
    let line = b - a;
    let t = ((p - a).dot(line) / line.dot(line).max(1e-6)).clamp(0.0, 1.0);
    (t, p.distance(a + line * t))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn between(a: Point, b: Point) -> Rect {
        Rect {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
            width: (a.x - b.x).abs(),
            height: (a.y - b.y).abs(),
        }
    }

    /// The smallest rectangle around all `points`.
    pub(crate) fn around(mut points: impl Iterator<Item = Point>) -> Option<Rect> {
        let first = points.next()?;
        let (low, high) = points.fold((first, first), |(low, high), p| {
            (point(low.x.min(p.x), low.y.min(p.y)), point(high.x.max(p.x), high.y.max(p.y)))
        });
        Some(Rect::between(low, high))
    }

    /// Clockwise from the top left.
    pub(crate) fn corners(&self) -> [Point; 4] {
        let (right, bottom) = (self.x + self.width, self.y + self.height);
        [point(self.x, self.y), point(right, self.y), point(right, bottom), point(self.x, bottom)]
    }

    pub(crate) fn middle(&self) -> Point {
        point(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub(crate) fn grown(&self, by: f32) -> Rect {
        Rect {
            x: self.x - by,
            y: self.y - by,
            width: (self.width + 2.0 * by).max(0.0),
            height: (self.height + 2.0 * by).max(0.0),
        }
    }

    pub fn contains(&self, p: Point) -> bool {
        self.distance(p) == 0.0
    }

    /// From a point to the nearest place of it; 0 inside.
    pub fn distance(&self, p: Point) -> f32 {
        p.distance(self.nearest(p))
    }

    pub(crate) fn nearest(&self, p: Point) -> Point {
        point(p.x.clamp(self.x, self.x + self.width), p.y.clamp(self.y, self.y + self.height))
    }
}

/// The size of a picture, and the only place where points and pixels meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub width_px: u32,
    pub height_px: u32,
    /// Pixels in one point: 2 on a Retina screen.
    pub scale: f32,
}

impl Frame {
    pub fn width(&self) -> f32 {
        self.width_px as f32 / self.scale
    }

    pub fn height(&self) -> f32 {
        self.height_px as f32 / self.scale
    }

    pub fn from_px(&self, x: f32, y: f32) -> Point {
        point(x / self.scale, y / self.scale)
    }

    pub fn bounds(&self) -> Rect {
        Rect { x: 0.0, y: 0.0, width: self.width(), height: self.height() }
    }

    /// The nearest place at least `margin` inside the picture, or its middle if it is too small.
    pub(crate) fn inside(&self, p: Point, margin: f32) -> Point {
        let fit = |v: f32, size: f32| {
            let margin = margin.min(size / 2.0);
            v.clamp(margin, size - margin)
        };
        point(fit(p.x, self.width()), fit(p.y, self.height()))
    }

    /// The pixels of `crop`, at least one: left, top, right and bottom.
    pub(crate) fn cut(&self, crop: Rect) -> [usize; 4] {
        let [left, top, right, bottom] = self.pixels(&self.cover(crop));
        let (left, top) =
            (left.min(self.width_px as usize - 1), top.min(self.height_px as usize - 1));
        [left, top, right.max(left + 1), bottom.max(top + 1)]
    }

    /// Left, top, right and bottom of a rectangle that already lies on whole pixels.
    pub(crate) fn pixels(&self, rect: &Rect) -> [usize; 4] {
        [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height]
            .map(|v| (v * self.scale).round() as usize)
    }

    /// `rect` grown to whole pixels, so that no pixel is only partly covered. What an `f32` cannot say
    /// exactly, as 126 pixels at a scale of 1.25, still ends where it was meant to.
    pub(crate) fn cover(&self, rect: Rect) -> Rect {
        const NOISE: f64 = 0.01;
        let scale = f64::from(self.scale);
        let span = |start: f32, length: f32, limit: u32| {
            let from = (f64::from(start) * scale + NOISE).floor();
            let to = ((f64::from(start) + f64::from(length)) * scale - NOISE).ceil();
            let limit = f64::from(limit);
            let (from, to) = (from.clamp(0.0, limit), to.clamp(0.0, limit));
            ((from / scale) as f32, ((to - from) / scale) as f32)
        };
        let (x, width) = span(rect.x, rect.width, self.width_px);
        let (y, height) = span(rect.y, rect.height, self.height_px);
        Rect { x, y, width, height }
    }
}

pub(crate) fn circle(centre: Point, radius: f32) -> Vec<Point> {
    const SIDES: usize = 72;
    (0..SIDES)
        .map(|i| centre + point(radius, 0.0).turned(i as f32 * 360.0 / SIDES as f32))
        .collect()
}

/// A clockwise outline moved out by `by`, or in if negative. `round` softens the outer corners.
pub(crate) fn offset(outline: &[Point], by: f32, round: bool) -> Vec<Point> {
    let count = outline.len();
    let normal = |i: usize| {
        let along = outline[(i + 1) % count] - outline[i];
        point(along.y, -along.x).unit().unwrap_or_default()
    };
    let mut moved = Vec::new();
    for (i, &corner) in outline.iter().enumerate() {
        let (before, after) = (normal((i + count - 1) % count), normal(i));
        if round && before.cross(after) > 0.0 {
            let turn = before.cross(after).atan2(before.dot(after)).to_degrees();
            let steps = (turn / 15.0).ceil();
            for step in 0..=steps as usize {
                moved.push(corner + before.turned(turn * step as f32 / steps) * by);
            }
        } else {
            moved.push(corner + (before + after) * (by / (1.0 + before.dot(after))));
        }
    }
    moved
}

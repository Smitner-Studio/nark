//! A region as it is drawn on the picture: its outline and its number.

use crate::Part;
use crate::geometry::{Frame, Point, Rect, point};
use crate::look::{
    ACCENT, ACTIVE, CORNER, DARK_LINE, INK, NUMBER_INSIDE_FROM, PLATE, PLATE_EDGE, PLATE_INSIDE,
    PLATE_LETTERS, PLATE_OUTSIDE, Region,
};
use crate::shape::Shape;
use crate::text::{Weight, line_width};

/// The middle of the line: around the region, not on it, but never outside the picture.
fn line_of(rect: &Rect, look: &Region, frame: &Frame) -> Rect {
    let [low, _, high, _] = rect.grown(look.line / 2.0).corners();
    let margin = look.line / 2.0 + DARK_LINE;
    Rect::between(frame.inside(low, margin), frame.inside(high, margin))
}

pub(crate) fn outer(rect: &Rect, look: &Region, frame: &Frame) -> Rect {
    line_of(rect, look, frame).grown(look.line / 2.0 + DARK_LINE)
}

pub(crate) fn outline(list: &mut Vec<Shape>, rect: &Rect, look: &Region, frame: &Frame) {
    let rect = line_of(rect, look, frame);
    let radius = CORNER - look.line / 2.0;
    let half = DARK_LINE / 2.0;
    list.push(Shape::Frame {
        rect: rect.grown(half),
        radius: radius + half,
        width: look.line + DARK_LINE,
        color: INK,
    });
    list.push(Shape::Frame { rect, radius, width: look.line, color: look.color });
}

/// Where the plate of a number lies, and its corners: in the upper left corner of the region, or
/// left of a small one, or right of it where the picture ends.
pub(crate) fn plate(rect: &Rect, number: u32, frame: &Frame) -> (Rect, [f32; 4]) {
    let inner = line_of(rect, &ACTIVE, frame).grown(-ACTIVE.line / 2.0);
    let outer = outer(rect, &ACTIVE, frame);
    let letters = line_width(&number.to_string(), PLATE_LETTERS, Weight::SemiBold);
    let width = PLATE.max(letters + 2.0 * PLATE_EDGE);
    let plate = |x: f32, y: f32| Rect { x, y, width, height: PLATE };
    let (left, right) = (outer.x - width, outer.x + outer.width);
    let y = outer.y.min(frame.height() - PLATE).max(0.0);
    if rect.width.min(rect.height) >= NUMBER_INSIDE_FROM {
        (plate(inner.x, inner.y), PLATE_INSIDE)
    } else if left >= 0.0 {
        (plate(left, y), PLATE_OUTSIDE)
    } else if right + width <= frame.width() {
        (plate(right, y), PLATE_OUTSIDE)
    } else {
        (plate(inner.x, y), PLATE_INSIDE)
    }
}

pub(crate) fn number(list: &mut Vec<Shape>, rect: &Rect, number: u32, frame: &Frame) {
    let (plate, corners) = plate(rect, number, frame);
    list.push(Shape::Fill { outline: rounded(&plate, corners), color: ACCENT });
    list.push(Shape::Text {
        centre: plate.middle(),
        size: PLATE_LETTERS,
        text: number.to_string(),
        color: INK,
    });
}

pub(crate) fn edge_at(rect: &Rect, at: Point, tolerance: f32) -> Option<Part> {
    let side = |at: f32, start: f32, length: f32| {
        let inner = tolerance.min(length / 4.0);
        if (start - tolerance..=start + inner).contains(&at) {
            -1
        } else if (start + length - inner..=start + length + tolerance).contains(&at) {
            1
        } else {
            0
        }
    };
    let x = side(at.x, rect.x, rect.width);
    let y = side(at.y, rect.y, rect.height);
    let near = rect.distance(at) <= tolerance;
    (near && (x, y) != (0, 0)).then_some(Part::Edge { x, y })
}

/// `corners` as in [`crate::look::PLATE_INSIDE`].
pub(crate) fn rounded(rect: &Rect, corners: [f32; 4]) -> Vec<Point> {
    const INWARD: [Point; 4] =
        [point(1.0, 1.0), point(-1.0, 1.0), point(-1.0, -1.0), point(1.0, -1.0)];
    let most = rect.width.min(rect.height) / 2.0;
    let mut outline = Vec::new();
    for (i, corner) in rect.corners().into_iter().enumerate() {
        let radius = corners[i].min(most);
        if radius <= 0.0 {
            outline.push(corner);
            continue;
        }
        let centre = corner + INWARD[i] * radius;
        let turn = |step: usize| 180.0 + i as f32 * 90.0 + step as f32 * 15.0;
        outline.extend((0..=6).map(|step| centre + point(radius, 0.0).turned(turn(step))));
    }
    outline
}

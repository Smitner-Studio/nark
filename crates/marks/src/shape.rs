use crate::geometry::{Frame, Point, Rect, circle, nearest_on_line, offset, point};
use crate::look::{ACCENT, ACTIVE, INK, OTHER, RING};
use crate::{Mark, Part, Weight, region};

const DISC: f32 = 24.0;
const GAP: f32 = 3.0;
const SHORTEST_VISIBLE: f32 = 34.0;

/// One thing to paint, in points, its colour as 0xRRGGBB. Paint the list in order, each over the one before.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Fill {
        outline: Vec<Point>,
        color: u32,
    },
    /// A number, set bold around `centre`. [`text_outlines`] gives it as outlines.
    Text {
        centre: Point,
        size: f32,
        text: String,
        color: u32,
    },
    /// Words in our own font, already broken into lines, the first one's top left corner at `at`.
    /// No line is wider than `width`. [`lines_outlines`] gives them as outlines. Only the column
    /// of [`render_png`](crate::render_png) has any; the comments there are drawn by its
    /// [`Letters`](crate::Letters).
    ///
    /// [`lines_outlines`]: crate::lines_outlines
    Lines {
        at: Point,
        size: f32,
        line_height: f32,
        width: f32,
        lines: Vec<String>,
        weight: Weight,
        color: u32,
    },
    /// A line of `width` along the edge of `rect`, half of it on each side, with round corners.
    Frame {
        rect: Rect,
        radius: f32,
        width: f32,
        color: u32,
    },
    /// Whole pixels, without soft edges.
    Block {
        rect: Rect,
        color: u32,
    },
}

/// The marks for the picture that goes out: every region drawn as the active one.
pub fn shapes(marks: &[Mark], frame: &Frame) -> Vec<Shape> {
    drawn(marks, frame, |_| true, true)
}

/// The marks while they are worked on, the regions without their numbers: those stand on the edge
/// there, and whoever paints them knows more about them. The active region, a place in the list of
/// marks, lies over all others.
pub fn shapes_on_screen(marks: &[Mark], frame: &Frame, active: Option<usize>) -> Vec<Shape> {
    drawn(marks, frame, |index| active == Some(index), false)
}

fn regions(marks: &[Mark]) -> impl DoubleEndedIterator<Item = (usize, &Rect, u32)> {
    marks.iter().enumerate().filter_map(|(index, mark)| match mark {
        Mark::Region { rect, number, .. } => Some((index, rect, *number)),
        _ => None,
    })
}

fn drawn(
    marks: &[Mark],
    frame: &Frame,
    is_active: impl Fn(usize) -> bool,
    with_numbers: bool,
) -> Vec<Shape> {
    let mut list = Vec::new();
    for (_, mark) in paint_order(marks) {
        match *mark {
            Mark::Region { .. } => {}
            Mark::Hide { rect } => {
                list.push(Shape::Block { rect: frame.cover(rect), color: INK });
            }
            Mark::Number { at, number } => disc(&mut list, disc_centre(at, frame), number),
            Mark::Arrow { tail, head, number } => {
                let (centre, tip) = arrow_line(tail, head, frame);
                arrow(&mut list, centre, tip);
                disc(&mut list, centre, number);
            }
        }
    }
    for (lit, look) in [(false, OTHER), (true, ACTIVE)] {
        let some = || regions(marks).filter(|(index, ..)| is_active(*index) == lit);
        some().for_each(|(_, rect, _)| region::outline(&mut list, rect, &look, frame));
        if with_numbers {
            some().for_each(|(_, rect, n)| region::number(&mut list, rect, n, frame));
        }
    }
    list
}

/// The box around all regions with `margin` points on each side, inside the picture and on whole
/// pixels. It never cuts an outline or a number. Without regions it is the whole picture.
pub fn frame_of(marks: &[Mark], margin: f32, frame: &Frame) -> Rect {
    let boxes = regions(marks).flat_map(|(_, rect, number)| {
        let plate = region::plate(rect, number, frame).0;
        [rect.grown(margin), region::outer(rect, &ACTIVE, frame), plate]
    });
    let corners = boxes.flat_map(|rect| rect.corners());
    Rect::around(corners).map_or(frame.bounds(), |rect| frame.cover(rect))
}

/// The box around all regions, on whole pixels, for a picture on which nothing is drawn: no room around
/// them, for no outline or number needs any. None without regions.
pub fn bare_frame_of(marks: &[Mark], frame: &Frame) -> Option<Rect> {
    let corners = regions(marks).flat_map(|(_, rect, _)| rect.corners());
    Rect::around(corners).map(|rect| frame.cover(rect))
}

/// Blocks lie under the other marks, so that a number stays readable beside hidden text.
pub(crate) fn paint_order(marks: &[Mark]) -> impl DoubleEndedIterator<Item = (usize, &Mark)> {
    let hides = |mark: &Mark| matches!(mark, Mark::Hide { .. });
    let under = marks.iter().enumerate().filter(move |(_, mark)| hides(mark));
    let over = marks.iter().enumerate().filter(move |(_, mark)| !hides(mark));
    under.chain(over)
}

pub(crate) fn part_at(mark: &Mark, at: Point, tolerance: f32, frame: &Frame) -> Option<Part> {
    match *mark {
        Mark::Region { .. } => None,
        Mark::Hide { rect } => (rect.distance(at) <= tolerance).then_some(Part::Whole),
        Mark::Number { at: centre, .. } => {
            let away = at.distance(disc_centre(centre, frame));
            (away <= DISC + tolerance).then_some(Part::Whole)
        }
        Mark::Arrow { tail, head, .. } => {
            let (centre, tip) = arrow_line(tail, head, frame);
            let (along, away) = nearest_on_line(at, centre, tip);
            let length = centre.distance(tip);
            if at.distance(centre) <= DISC + GAP {
                Some(Part::Tail)
            } else if away > tolerance {
                (at.distance(centre) <= DISC + tolerance).then_some(Part::Tail)
            } else if (1.0 - along) * length <= head_length(length) {
                Some(Part::Head)
            } else {
                Some(Part::Whole)
            }
        }
    }
}

fn disc_centre(at: Point, frame: &Frame) -> Point {
    frame.inside(at, DISC + GAP)
}

/// Where an arrow is drawn: the middle of its disc, and its tip.
///
/// The tip is always the head itself. The disc sits on the tail, but moves away from the head as
/// far as it must to leave an arrow to see, and turns around the head where the edge is in its way.
pub(crate) fn arrow_line(tail: Point, head: Point, frame: &Frame) -> (Point, Point) {
    let room = DISC + GAP + SHORTEST_VISIBLE;
    let centre = disc_centre(tail, frame);
    if centre.distance(head) >= room {
        return (centre, head);
    }
    let back = (tail - head).unit().unwrap_or(point(-1.0, 0.0)) * room;
    let turned = (0..=36).map(|i| {
        let side = if i % 2 == 0 { 5.0 } else { -5.0 };
        head + back.turned(i as f32 * side)
    });
    let fits = |place: &Point| disc_centre(*place, frame).distance(*place) < 0.01;
    let place = turned.into_iter().find(fits).unwrap_or(centre);
    (place, head)
}

fn head_length(length: f32) -> f32 {
    ((length - DISC - GAP) * 0.42).clamp(17.0, 42.0)
}

fn arrow(list: &mut Vec<Shape>, centre: Point, tip: Point) {
    let Some(along) = (tip - centre).unit() else { return };
    let across = point(-along.y, along.x);
    let length = centre.distance(tip);
    let head = head_length(length);
    let (half, wing) = (head * 0.131, head * 0.62);
    let corner = |u: f32, v: f32| tip + along * u + across * v;
    let outline = [
        corner(DISC - length, -half * 0.8),
        corner(-head, -half),
        corner(-head * 1.12, -wing),
        tip,
        corner(-head * 1.12, wing),
        corner(-head, half),
        corner(DISC - length, half * 0.8),
    ];
    let soft = (head * 0.036).min(1.5);
    let core = offset(&outline, -soft, false);
    list.push(Shape::Fill { outline: offset(&core, soft + GAP, true), color: RING });
    list.push(Shape::Fill { outline: offset(&core, soft, true), color: ACCENT });
}

fn disc(list: &mut Vec<Shape>, centre: Point, number: u32) {
    let text = number.to_string();
    let size = match text.len() {
        1 => 26.0,
        2 => 23.0,
        _ => 17.0,
    };
    list.push(Shape::Fill { outline: circle(centre, DISC + GAP), color: RING });
    list.push(Shape::Fill { outline: circle(centre, DISC), color: ACCENT });
    list.push(Shape::Text { centre, size, text, color: INK });
}

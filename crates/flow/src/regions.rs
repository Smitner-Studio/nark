//! What a region is in the words of `marks`.

use marks::{Frame, Mark, Rect};

/// At the end of the screen the frame of a region stands inside, and so far in lies its middle. With
/// more than that bright, it would shine beside the round corners of the frame.
const AT_THE_END: f32 = 3.5;
/// The dimming ends under the frame of a region, this far outside it.
const UNDER_FRAME: f32 = 2.0;
/// So much of the menu bar lies below its letters.
const UNDER_LETTERS: f32 = 4.0;

pub fn comment(mark: &Mark) -> Option<&str> {
    match mark {
        Mark::Region { text, .. } => Some(text),
        _ => None,
    }
}

pub fn place(mark: &Mark) -> Option<Rect> {
    match mark {
        Mark::Region { rect, .. } => Some(*rect),
        _ => None,
    }
}

/// Whether this region is the whole screen. It is a region like any other, but nothing is outside
/// of it, and a press inside is meant for what lies there.
pub fn is_whole(r: Rect, frame: &Frame) -> bool {
    r.x < 1.0
        && r.y < 1.0
        && r.x + r.width > frame.width() - 1.0
        && r.y + r.height > frame.height() - 1.0
}

/// What goes along: the box around all regions with some room, or nothing without any.
pub fn around(marks: &[Mark], frame: &Frame) -> Option<Rect> {
    let any = marks.iter().any(|mark| comment(mark).is_some());
    any.then(|| marks::frame_of(marks, marks::MARGIN, frame))
}

/// Whether nobody has written a word on any of them.
pub fn are_wordless(marks: &[Mark]) -> bool {
    marks.iter().filter_map(comment).all(|text| text.trim().is_empty())
}

/// Whether a region lies on the menu bar, which ends at `bar`.
pub fn is_on_bar(marks: &[Mark], bar: f32) -> bool {
    marks.iter().filter_map(place).any(|region| region.y < bar)
}

/// `around` without the menu bar, but for what the regions themselves cover of it. The line around
/// one that begins right below it may lie on its last points, where no letter reaches.
pub fn without_bar(around: Rect, marks: &[Mark], bar: f32, frame: &Frame) -> Rect {
    let own = marks::frame_of(marks, 0.0, frame).y;
    let own = if is_on_bar(marks, bar) { own } else { own.max(bar - UNDER_LETTERS) };
    let top = around.y.max((bar.min(own) * frame.scale).ceil() / frame.scale);
    Rect { y: top, height: around.y + around.height - top, ..around }
}

/// `r` grown by `by`, inside the picture and on whole pixels.
fn on_pixels(r: Rect, by: f32, frame: &Frame) -> Rect {
    let snap = |v: f32, most: f32| ((v * frame.scale).round() / frame.scale).clamp(0.0, most);
    let (left, right) = (snap(r.x - by, frame.width()), snap(r.x + r.width + by, frame.width()));
    let (top, bottom) = (snap(r.y - by, frame.height()), snap(r.y + r.height + by, frame.height()));
    Rect { x: left, y: top, width: right - left, height: bottom - top }
}

/// What is darkened: all but the regions.
pub fn dimmed(marks: &[Mark], frame: &Frame) -> Vec<Rect> {
    let bright = |r: Rect| {
        if is_whole(r, frame) {
            return frame.bounds();
        }
        let r = on_pixels(r, UNDER_FRAME, frame);
        let within = |from: f32, long: f32, all: f32| {
            let start = from.max(AT_THE_END);
            (start, ((from + long).min(all - AT_THE_END) - start).max(0.0))
        };
        let (x, width) = within(r.x, r.width, frame.width());
        let (y, height) = within(r.y, r.height, frame.height());
        Rect { x, y, width, height }
    };
    without(marks.iter().filter_map(place).map(bright), frame)
}

/// The whole screen without `holes`, as boxes that touch but never overlap.
fn without(holes: impl Iterator<Item = Rect>, frame: &Frame) -> Vec<Rect> {
    let (wide, high) = (frame.width(), frame.height());
    let mut holes: Vec<_> = holes.collect();
    holes.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut rows: Vec<f32> = holes.iter().flat_map(|hole| [hole.y, hole.y + hole.height]).collect();
    rows.extend([0.0, high]);
    rows.sort_by(f32::total_cmp);
    rows.dedup();

    let mut boxes = Vec::new();
    for row in rows.windows(2) {
        let (top, bottom) = (row[0], row[1]);
        let mut keep = |left: f32, right: f32| {
            if right > left {
                boxes.push(Rect { x: left, y: top, width: right - left, height: bottom - top });
            }
        };
        let mut from = 0.0_f32;
        for hole in holes.iter().filter(|h| h.y <= top && h.y + h.height >= bottom) {
            keep(from, hole.x);
            from = from.max(hole.x + hole.width);
        }
        keep(from, wide);
    }
    boxes
}

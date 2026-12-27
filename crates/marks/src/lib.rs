//! The marks a person puts on a screenshot: regions with a comment, arrows,
//! numbers and solid blocks that hide text.
//!
//! A window turns the mouse into calls on [`Board`] and paints [`shapes`]; [`render_png`] draws
//! those same shapes at full size. Everything is in points of the picture; only [`Frame`] knows
//! how many pixels a point has.

mod column;
mod comment;
pub mod edges;
mod geometry;
mod letters;
pub mod look;
mod region;
mod render;
mod shape;
mod sign;
mod text;

pub use column::Origin;
pub use geometry::{Frame, Point, Rect, point};
pub use letters::{Canvas, INTER, Inter, Letters, Line, name};
pub use look::{ACCENT, INK, PAPER, RING};
pub use render::{Picture, render, render_png};
pub use shape::{Shape, bare_frame_of, frame_of, shapes, shapes_on_screen};
pub use text::{Weight, lines_outlines, text_outlines};

/// A press that moves less than this, in points, is a click.
pub const CLICK: f32 = 4.0;
/// No region has a side shorter than this, in points, and no arrow is.
pub const SMALLEST: f32 = 8.0;
/// How far from a mark, in points, a press still takes it.
pub const TOLERANCE: f32 = 12.0;
/// How much of the picture to keep around the regions, for [`frame_of`].
pub const MARGIN: f32 = 160.0;
const SMALLEST_HIDE: f32 = 2.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Region {
        rect: Rect,
        number: u32,
        text: String,
    },
    /// This one and the two after it can be drawn, but no window of Nark makes them yet.
    Arrow {
        tail: Point,
        head: Point,
        number: u32,
    },
    Number {
        at: Point,
        number: u32,
    },
    Hide {
        rect: Rect,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Whole,
    Tail,
    Head,
    /// A side of a region: -1 is left or top, 1 is right or bottom, 0 neither. Both set: a corner.
    Edge {
        x: i8,
        y: i8,
    },
}

/// What lies under the mouse: a place in [`Board::marks`] and the part of that mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub index: usize,
    pub part: Part,
}

#[derive(Clone, Copy, Debug)]
enum Gesture {
    Arrow,
    Hide,
    Region,
    Move(Pick),
}

#[derive(Clone, Debug)]
struct Drag {
    before: Vec<Mark>,
    from: Point,
    gesture: Gesture,
}

/// The marks on one picture, with the drag under way and the steps to undo and redo.
#[derive(Clone, Debug)]
pub struct Board {
    frame: Frame,
    /// No mark leaves this part of the picture.
    limits: Rect,
    marks: Vec<Mark>,
    past: Vec<Vec<Mark>>,
    future: Vec<Vec<Mark>>,
    drag: Option<Drag>,
    typing: Option<usize>,
}

impl Board {
    pub fn new(frame: Frame) -> Board {
        Board::within(frame.bounds(), frame)
    }

    /// For a picture of which only this part may be marked.
    pub fn within(limits: Rect, frame: Frame) -> Board {
        Board {
            frame,
            limits,
            marks: Vec::new(),
            past: Vec::new(),
            future: Vec::new(),
            drag: None,
            typing: None,
        }
    }

    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// Every mark, the one being dragged included.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// Starts an arrow from its tail. Until the mouse has moved [`SMALLEST`] points it is a number.
    pub fn begin_arrow(&mut self, at: Point) {
        self.begin(at, Gesture::Arrow);
    }

    /// Starts a region. Once it is kept, [`Board::set_text`] gives it its comment.
    pub fn begin_region(&mut self, at: Point) {
        self.begin(at, Gesture::Region);
    }

    /// Changes the comment of the region at `index` to as much of `new` as a comment holds. All
    /// typing in one comment is one step to undo, until another call changes the board or
    /// [`Board::end_text`] closes it.
    pub fn set_text(&mut self, index: usize, new: String) -> bool {
        self.cancel();
        let new = comment::kept(&new);
        let Some(Mark::Region { text, .. }) = self.marks.get(index) else { return false };
        if *text == new {
            return false;
        }
        let before = (self.typing != Some(index)).then(|| self.marks.clone());
        if let Mark::Region { text, .. } = &mut self.marks[index] {
            *text = new;
        }
        if let Some(before) = before {
            self.keep(before);
        }
        self.typing = Some(index);
        true
    }

    pub fn end_text(&mut self) {
        self.typing = None;
    }

    pub fn begin_hide(&mut self, at: Point) {
        self.begin(at, Gesture::Hide);
    }

    /// Starts moving what [`Board::pick`] found, whole or by one end.
    pub fn begin_move(&mut self, pick: Pick, at: Point) {
        self.cancel();
        if pick.index < self.marks.len() {
            self.begin(at, Gesture::Move(pick));
        }
    }

    pub fn drag(&mut self, to: Point) {
        let Some(drag) = &self.drag else { return };
        let to = self.limits.nearest(to);
        let mut marks = drag.before.clone();
        match drag.gesture {
            Gesture::Arrow => {
                let number = next_number(&marks);
                marks.push(if drag.from.distance(to) < SMALLEST {
                    Mark::Number { at: drag.from, number }
                } else {
                    Mark::Arrow { tail: drag.from, head: to, number }
                });
            }
            Gesture::Hide => marks.push(Mark::Hide { rect: Rect::between(drag.from, to) }),
            Gesture::Region => {
                let number = next_number(&marks);
                let rect = Rect::between(drag.from, to);
                marks.push(Mark::Region { rect, number, text: String::new() });
            }
            Gesture::Move(pick) => {
                let mark = &mut marks[pick.index];
                match moved(mark, pick.part, to - drag.from, &self.limits, &self.frame) {
                    Some(new) => *mark = new,
                    None => return,
                }
            }
        }
        self.marks = marks;
    }

    /// Ends the drag as one step to undo. A line, as one draws it under a word, becomes a region with
    /// room in it; what is short both ways was not meant. False if it changed nothing.
    pub fn end(&mut self) -> bool {
        let Some(drag) = self.drag.take() else { return false };
        let too_small = match (drag.gesture, self.marks.last_mut()) {
            (Gesture::Hide, Some(Mark::Hide { rect })) => too_thin(rect, SMALLEST_HIDE),
            (Gesture::Region, Some(Mark::Region { rect, .. })) => {
                let short = rect.width.max(rect.height) < SMALLEST;
                *rect = with_room(rect, &self.frame);
                short
            }
            _ => false,
        };

        if too_small {
            self.marks = drag.before;
            return false;
        }
        self.keep(drag.before)
    }

    /// Drops the drag and puts back what was there.
    pub fn cancel(&mut self) {
        if let Some(drag) = self.drag.take() {
            self.marks = drag.before;
        }
    }

    pub fn click_number(&mut self, at: Point) {
        self.begin(at, Gesture::Arrow);
        self.end();
    }

    /// The topmost mark within `tolerance` points; [`TOLERANCE`] suits a mouse.
    ///
    /// The edges of all regions come before the inside of any, and of the insides the smallest, so
    /// that a region in a region can be taken.
    pub fn pick(&self, at: Point, tolerance: f32) -> Option<Pick> {
        let regions = || {
            self.marks.iter().enumerate().filter_map(|(index, mark)| match mark {
                Mark::Region { rect, .. } => Some((index, rect)),
                _ => None,
            })
        };
        let edge = regions().rev().find_map(|(index, rect)| {
            Some(Pick { index, part: region::edge_at(rect, at, tolerance)? })
        });
        let inside = || {
            let area = |rect: &Rect| rect.width * rect.height;
            regions()
                .filter(|(_, rect)| rect.contains(at))
                .min_by(|a, b| area(a.1).total_cmp(&area(b.1)))
                .map(|(index, _)| Pick { index, part: Part::Whole })
        };
        if let Some(pick) = edge.or_else(inside) {
            return Some(pick);
        }

        shape::paint_order(&self.marks).rev().find_map(|(index, mark)| {
            let part = shape::part_at(mark, at, tolerance, &self.frame)?;
            Some(Pick { index, part })
        })
    }

    /// Takes a mark away. The numbers close up: they always run 1, 2, 3 in the order made.
    pub fn delete(&mut self, index: usize) -> bool {
        self.cancel();
        self.typing = None;
        if index >= self.marks.len() {
            return false;
        }

        let before = self.marks.clone();
        self.marks.remove(index);
        let mut next = 1;
        for mark in &mut self.marks {
            if let Mark::Region { number, .. }
            | Mark::Arrow { number, .. }
            | Mark::Number { number, .. } = mark
            {
                *number = next;
                next += 1;
            }
        }
        self.keep(before)
    }

    pub fn undo(&mut self) -> bool {
        self.cancel();
        self.typing = None;
        let Some(marks) = self.past.pop() else { return false };
        self.future.push(std::mem::replace(&mut self.marks, marks));
        true
    }

    pub fn redo(&mut self) -> bool {
        self.cancel();
        self.typing = None;
        let Some(marks) = self.future.pop() else { return false };
        self.past.push(std::mem::replace(&mut self.marks, marks));
        true
    }

    fn begin(&mut self, at: Point, gesture: Gesture) {
        self.cancel();
        self.typing = None;
        let from = self.limits.nearest(at);
        self.drag = Some(Drag { before: self.marks.clone(), from, gesture });
        self.drag(from);
    }

    fn keep(&mut self, before: Vec<Mark>) -> bool {
        if before == self.marks {
            return false;
        }
        self.past.push(before);
        self.future.clear();
        true
    }
}

fn next_number(marks: &[Mark]) -> u32 {
    let numbered = marks.iter().filter(|mark| !matches!(mark, Mark::Hide { .. }));
    numbered.count() as u32 + 1
}

/// `rect` with no side under [`SMALLEST`], around the same middle and still in the picture.
fn with_room(rect: &Rect, frame: &Frame) -> Rect {
    let side = |from: f32, long: f32, all: f32| {
        if long >= SMALLEST {
            return (from, long);
        }
        let from = from - (SMALLEST - long) / 2.0;
        (from.min(all - SMALLEST).max(0.0), SMALLEST)
    };
    let (x, width) = side(rect.x, rect.width, frame.width());
    let (y, height) = side(rect.y, rect.height, frame.height());
    Rect { x, y, width, height }
}

fn too_thin(rect: &Rect, least: f32) -> bool {
    rect.width.min(rect.height) < least
}

/// `rect` with the sides that `x` and `y` name moved by `by`.
fn pulled(rect: &Rect, x: i8, y: i8, by: Point, limits: &Rect) -> Rect {
    let [mut low, _, mut high, _] = rect.corners();
    match x {
        -1 => low.x += by.x,
        1 => high.x += by.x,
        _ => {}
    }
    match y {
        -1 => low.y += by.y,
        1 => high.y += by.y,
        _ => {}
    }
    Rect::between(limits.nearest(low), limits.nearest(high))
}

/// `mark` after a drag of `by`, or None where its two ends would meet.
fn moved(mark: &Mark, part: Part, by: Point, limits: &Rect, frame: &Frame) -> Option<Mark> {
    if by == Point::default() {
        return Some(mark.clone());
    }
    let shift = |low: Point, high: Point| {
        let (left, top) = (limits.x - low.x, limits.y - low.y);
        point(
            by.x.clamp(left, (limits.x + limits.width - high.x).max(left)),
            by.y.clamp(top, (limits.y + limits.height - high.y).max(top)),
        )
    };
    let whole = |rect: &Rect| {
        let [low, _, high, _] = rect.corners();
        let by = shift(low, high);
        Rect { x: rect.x + by.x, y: rect.y + by.y, ..*rect }
    };
    Some(match *mark {
        Mark::Number { at, number } => Mark::Number { at: at + shift(at, at), number },
        Mark::Hide { rect } => Mark::Hide { rect: whole(&rect) },
        Mark::Region { rect, number, ref text } => {
            let rect = match part {
                Part::Edge { x, y } => pulled(&rect, x, y, by, limits),
                _ => whole(&rect),
            };
            if too_thin(&rect, SMALLEST) {
                return None;
            }
            Mark::Region { rect, number, text: text.clone() }
        }

        Mark::Arrow { tail, head, number } => {
            let (tail, head) = match part {
                Part::Whole | Part::Edge { .. } => {
                    let ends = Rect::between(tail, head);
                    let low = point(ends.x, ends.y);
                    let by = shift(low, low + point(ends.width, ends.height));
                    (tail + by, head + by)
                }
                Part::Tail => {
                    let seen = shape::arrow_line(tail, head, frame).0;
                    (limits.nearest(seen + by), head)
                }
                Part::Head => (tail, limits.nearest(head + by)),
            };
            if tail.distance(head) < SMALLEST {
                return None;
            }
            Mark::Arrow { tail, head, number }
        }
    })
}

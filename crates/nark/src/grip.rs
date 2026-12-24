//! The mouse on something that lies over the picture: a click is for that, but a drag marks what
//! is under it. All places are on the picture.

use crate::layer::hear;
use flow::Input;
use marks::Point;
use std::cell::Cell;

/// A press that moves so far, in points, is a drag.
const A_DRAG: f32 = 4.0;

#[derive(Default)]
pub struct Grip {
    /// Where the mouse went down, until it is known what that becomes.
    pressed: Cell<Option<Point>>,
    drawing: Cell<bool>,
}

impl Grip {
    pub fn down(&self, at: Point) {
        self.pressed.set(Some(at));
    }

    pub fn dragged(&self, at: Point, free: bool) {
        if let Some(from) = self.pressed.get()
            && from.distance(at) >= A_DRAG
        {
            self.pressed.set(None);
            self.drawing.set(true);
            hear(Input::Draw(from));
        }
        if self.drawing.get() {
            hear(Input::Drag { at, free });
        }
    }

    /// Whether it was a click.
    pub fn up(&self, at: Point, free: bool) -> bool {
        if self.drawing.take() {
            hear(Input::Release { at, free });
            return false;
        }
        self.pressed.take().is_some()
    }
}

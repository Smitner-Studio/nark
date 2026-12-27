//! Who draws the letters of the comments. People write in every script and with emoji, and no font of
//! ours has all of that, so the system's own hand is asked, whichever system it is. [`Inter`] is
//! the hand for where there is no other: it writes the letters it lacks by their names.

use crate::Weight;
use crate::geometry::{Frame, Point};
use crate::render::bands;
use crate::text::{is_there, line_width, run, wrap};

/// Its plain face, for whoever else writes with it.
pub const INTER: &[u8] = crate::text::PLAIN;

/// Where a line is drawn: RGBA without holes, rows from the top.
pub struct Canvas<'a> {
    pub frame: Frame,
    pub rgba: &'a mut [u8],
}

pub trait Letters {
    /// `text` as lines, none wider than `width`, all in points. A line without letters is one, too;
    /// a text without any has none. A letter that no font has is written as its [`name`].
    fn set(&self, text: &str, size: f32, width: f32) -> Vec<Box<dyn Line>>;
}

/// One line of a text, ready to be drawn at any scale.
pub trait Line {
    /// How wide its letters are in points, without the spaces at its end.
    fn width(&self) -> f32;

    /// The left edge of the text meets the baseline of this line at `at`, in points.
    fn draw(&self, at: Point, color: u32, canvas: &mut Canvas);
}

/// What stands for a letter that no font has, so that it is not lost without a word.
pub fn name(letter: char) -> String {
    format!("‹U+{:04X}›", u32::from(letter))
}

/// Our own font, the same on every system.
pub struct Inter;

struct Row {
    text: String,
    size: f32,
}

impl Inter {
    /// Whether it has every letter of `text`.
    pub fn has(text: &str) -> bool {
        text.chars().all(is_there)
    }
}

impl Letters for Inter {
    fn set(&self, text: &str, size: f32, width: f32) -> Vec<Box<dyn Line>> {
        let named = |c| if is_there(c) { String::from(c) } else { name(c) };
        let text: String = text.chars().map(named).collect();
        let row = |text| Box::new(Row { text, size }) as Box<dyn Line>;
        wrap(&text, size, width).into_iter().map(row).collect()
    }
}

impl Line for Row {
    fn width(&self) -> f32 {
        line_width(&self.text, self.size, Weight::Regular)
    }

    fn draw(&self, at: Point, color: u32, canvas: &mut Canvas) {
        let letters = run(Weight::Regular, at, self.size, &self.text);
        bands(canvas.rgba, canvas.frame, [0, 0], |band| band.fill(&letters, color));
    }
}

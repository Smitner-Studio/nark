//! The comments, in a column of their own beside the picture, so that they cover nothing of it.

use crate::geometry::{Frame, Point, Rect, point};
use crate::look::sent::{
    BELOW_TITLE, FOOT, FOOT_LINE, GAP, PLATE, PLATE_CORNER, PLATE_LETTERS, ROW_EDGE, SIDE, SIGN,
    SIGN_GAP, TEXT, TEXT_LINE, THIN, TITLE, TITLE_LINE, TOP, WIDTH,
};
use crate::look::{ACCENT, INK, MUTED, PAPER, THIN_LINE};
use crate::region::rounded;
use crate::shape::Shape;
use crate::text::baseline;
use crate::{Canvas, Letters, Line, Mark, Weight, sign};

const INNER: f32 = WIDTH - 2.0 * SIDE;

/// Where the picture comes from, as far as the owner wants it said.
#[derive(Clone, Copy, Debug, Default)]
pub struct Origin<'a> {
    /// As the owner reads it, like "23 December, 17:42".
    pub when: Option<&'a str>,
    /// The program that was in front.
    pub program: Option<&'a str>,
}

impl Origin<'_> {
    fn said(&self) -> String {
        let program = self.program.map(|program| format!("In front: {program}"));
        let when = self.when.map(str::to_owned);
        [when, program].into_iter().flatten().collect::<Vec<_>>().join(". ")
    }
}

/// The column for all regions, in points: it is the same at every scale.
pub(crate) struct Column {
    height: f32,
    pub shapes: Vec<Shape>,
    pub words: Vec<Words>,
}

impl Column {
    pub fn frame(&self, scale: f32) -> Frame {
        let px = |points: f32| (points * scale).ceil() as u32;
        Frame { width_px: px(WIDTH), height_px: px(self.height), scale }
    }
}

/// A comment or the foot, its top left corner at `at`.
pub(crate) struct Words {
    at: Point,
    size: f32,
    line_height: f32,
    lines: Vec<Box<dyn Line>>,
    color: u32,
}

impl Words {
    pub fn draw(&self, canvas: &mut Canvas) {
        let first = self.at + point(0.0, baseline(Weight::Regular, self.size, self.line_height));
        for (i, line) in self.lines.iter().enumerate() {
            line.draw(first + point(0.0, i as f32 * self.line_height), self.color, canvas);
        }
    }
}

/// None if nobody wrote anything.
pub(crate) fn column(marks: &[Mark], origin: &Origin, letters: &dyn Letters) -> Option<Column> {
    let regions = marks.iter().filter_map(|mark| match mark {
        Mark::Region { number, text, .. } => Some((*number, text.trim())),
        _ => None,
    });
    if regions.clone().all(|(_, text)| text.is_empty()) {
        return None;
    }
    let (mut list, mut words) = (Vec::new(), Vec::new());
    head(&mut list, regions.clone().count());
    let mut y = TOP + SIGN + BELOW_TITLE;
    for (number, text) in regions {
        thin_line(&mut list, y);
        y += THIN + ROW_EDGE;
        plate(&mut list, point(SIDE, y), number);
        let left = SIDE + PLATE + GAP;
        let lines = letters.set(text, TEXT, WIDTH - SIDE - left);
        // One line stands beside the middle of its number.
        let top = y + (PLATE - TEXT_LINE) / 2.0;
        y = (top + lines.len() as f32 * TEXT_LINE).max(y + PLATE) + ROW_EDGE;
        let at = point(left, top);
        words.push(Words { at, size: TEXT, line_height: TEXT_LINE, lines, color: PAPER });
    }
    let lines = letters.set(&origin.said(), FOOT, INNER);
    if !lines.is_empty() {
        thin_line(&mut list, y);
        let top = y + THIN + ROW_EDGE;
        y = top + lines.len() as f32 * FOOT_LINE;
        let at = point(SIDE, top);
        words.push(Words { at, size: FOOT, line_height: FOOT_LINE, lines, color: MUTED });
    }
    Some(Column { height: y + TOP, shapes: list, words })
}

fn head(list: &mut Vec<Shape>, count: usize) {
    for (is_ground, contour) in sign::SIGN {
        let place = |&(x, y): &(i16, i16)| {
            point(SIDE, TOP) + point(f32::from(x), f32::from(y)) * (SIGN / 1800.0)
        };
        let color = if *is_ground { INK } else { PAPER };
        list.push(Shape::Fill { outline: contour.iter().map(place).collect(), color });
    }
    let left = SIDE + SIGN + SIGN_GAP;
    list.push(Shape::Lines {
        at: point(left, TOP + (SIGN - TITLE_LINE) / 2.0),
        size: TITLE,
        line_height: TITLE_LINE,
        width: WIDTH - SIDE - left,
        lines: vec![format!("{count} thing{} to tell", if count == 1 { "" } else { "s" })],
        weight: Weight::SemiBold,
        color: PAPER,
    });
}

fn thin_line(list: &mut Vec<Shape>, y: f32) {
    let rect = Rect { x: SIDE, y, width: INNER, height: THIN };
    list.push(Shape::Block { rect, color: THIN_LINE });
}

fn plate(list: &mut Vec<Shape>, at: Point, number: u32) {
    let rect = Rect { x: at.x, y: at.y, width: PLATE, height: PLATE };
    list.push(Shape::Fill { outline: rounded(&rect, [PLATE_CORNER; 4]), color: ACCENT });
    let text = number.to_string();
    let size = PLATE_LETTERS * if text.len() > 2 { 0.8 } else { 1.0 };
    list.push(Shape::Text { centre: rect.middle(), size, text, color: INK });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Inter;
    use crate::look::INK;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn region(number: u32, text: &str) -> Mark {
        let rect = Rect { x: 0.0, y: 0.0, width: 40.0, height: 40.0 };
        Mark::Region { rect, number, text: text.into() }
    }

    /// A hand that sets every word on a line of its own, and says where it was told to draw it.
    #[derive(Default)]
    struct Told(Rc<RefCell<Vec<(Point, String)>>>);

    struct Word(String, Rc<RefCell<Vec<(Point, String)>>>);

    impl Letters for Told {
        fn set(&self, text: &str, _: f32, _: f32) -> Vec<Box<dyn Line>> {
            let line = |word: &str| Box::new(Word(word.into(), self.0.clone())) as Box<dyn Line>;
            text.split_whitespace().map(line).collect()
        }
    }

    impl Line for Word {
        fn draw(&self, at: Point, _: u32, _: &mut Canvas) {
            self.1.borrow_mut().push((at, self.0.clone()));
        }
    }

    const FOOT_SAID: &str = "23 December, 17:42. In front: Browser";
    const ORIGIN: Origin = Origin { when: Some("23 December, 17:42"), program: Some("Browser") };

    fn draw(column: &Column, frame: Frame, rgba: &mut [u8]) {
        let mut canvas = Canvas { frame, rgba };
        column.words.iter().for_each(|words| words.draw(&mut canvas));
    }

    #[test]
    fn every_line_of_the_hand_that_writes_has_its_place_in_order() {
        let long = "This list should be sorted by price, the dearest first.\n".repeat(40);
        let texts = ["Bigger", "", &long, "Größe, façade, Łódź 日本 👍"];
        let marks: Vec<Mark> = (1..).zip(texts).map(|(n, text)| region(n, text)).collect();
        for scale in [1.0, 1.5, 2.0] {
            let hand = Told::default();
            let column = column(&marks, &ORIGIN, &hand).unwrap();
            let frame = column.frame(scale);
            draw(&column, frame, &mut []);
            let told = hand.0.take();
            let words = texts.iter().chain([&FOOT_SAID]).flat_map(|text| text.split_whitespace());
            assert!(told.iter().map(|(_, word)| word.as_str()).eq(words), "{told:?}");
            for two in told.windows(2) {
                let down = two[1].0.y - two[0].0.y;
                assert!(down >= FOOT_LINE - 0.01, "one line lies over the one before: {two:?}");
            }
            let last = told.last().unwrap().0.y;
            assert!(last + TOP <= frame.height(), "{last} of {}", frame.height());

            let mut numbers = Vec::new();
            for shape in &column.shapes {
                match shape {
                    Shape::Text { text, .. } => numbers.push(text.as_str()),
                    Shape::Lines { lines, .. } => assert_eq!(lines, &["4 things to tell"]),
                    _ => {}
                }
            }
            assert_eq!(numbers, ["1", "2", "3", "4"]);
        }
    }

    #[test]
    fn our_own_letters_stay_in_the_column() {
        let marks = [region(1, &"x".repeat(300)), region(2, &"WAVE Å jgq ".repeat(20))];
        for scale in [1.0, 2.0] {
            let column = column(&marks, &ORIGIN, &Inter).unwrap();
            let frame = column.frame(scale);
            let wide = frame.width_px as usize;
            let [_, r, g, b] = INK.to_be_bytes();
            let mut rgba = [r, g, b, 255].repeat(wide * frame.height_px as usize);
            draw(&column, frame, &mut rgba);
            let edge = ((SIDE - 1.0) * scale) as usize;
            let mut most = 0;
            for (i, _) in rgba.chunks_exact(4).enumerate().filter(|(_, p)| **p != [r, g, b, 255]) {
                assert!((edge..wide - edge).contains(&(i % wide)), "ink at {} of {wide}", i % wide);
                most = most.max(i % wide);
            }
            assert!(most > wide / 2, "there are hardly any letters");
        }
    }

    #[test]
    fn it_says_only_what_is_wanted() {
        let said = |when, program| Origin { when, program }.said();
        assert_eq!(said(None, None), "");
        assert_eq!(said(Some("Today"), None), "Today");
        assert_eq!(said(None, Some("Browser")), "In front: Browser");
        let none = Origin::default();
        assert!(column(&[], &none, &Inter).is_none());
        assert!(column(&[region(1, ""), region(2, " \n")], &none, &Inter).is_none());
        let with = column(&[region(1, "a")], &none, &Inter).unwrap();
        assert_eq!(with.words.len(), 1, "the comment, and nothing under it");
    }
}

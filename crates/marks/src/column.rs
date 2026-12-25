//! The comments, in a column of their own beside the picture, so that they cover nothing of it.

use crate::geometry::{Frame, Point, Rect, point};
use crate::look::sent::{
    BELOW_TITLE, CHAT, FOOT, FOOT_LINE, GAP, KEEPS, LONGEST_WORD, PLATE, PLATE_CORNER,
    PLATE_LETTERS, READABLE, ROW_EDGE, SHORTEST_LINE, SIDE, SIGN, SIGN_GAP, TEXT, TEXT_LINE, THIN,
    TITLE, TITLE_LINE, TOP, WIDEST,
};
use crate::look::{ACCENT, INK, MUTED, PAPER, THIN_LINE};
use crate::region::rounded;
use crate::shape::Shape;
use crate::text::{baseline, line_width};
use crate::{Canvas, Letters, Line, Mark, Weight, sign};

/// Where the comments begin.
const LEFT: f32 = SIDE + PLATE + GAP;
/// By how much the next width to be tried is less than the last one needed.
const STEP: f32 = 12.0;
/// More than any text needs in one line.
const ENDLESS: f32 = 1e5;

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
        [when, program].into_iter().flatten().collect::<Vec<_>>().join("\n")
    }
}

/// What stands beside a picture, in points, and how large it is there.
pub(crate) struct Column {
    pub frame: Frame,
    pub shapes: Vec<Shape>,
    pub words: Vec<Words>,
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

/// The column that goes beside a picture of the size `beside`. None if nobody wrote anything.
///
/// Every width that makes a difference is tried, and the one that shows best in a chat is taken.
pub(crate) fn column(
    marks: &[Mark],
    origin: &Origin,
    letters: &dyn Letters,
    beside: &Frame,
) -> Option<Column> {
    let regions = marks.iter().filter_map(|mark| match mark {
        Mark::Region { number, text, .. } => Some((*number, text.trim())),
        _ => None,
    });
    let comments: Vec<_> = regions.collect();
    if comments.iter().all(|(_, text)| text.is_empty()) {
        return None;
    }
    let count = comments.len();
    let title = format!("{count} thing{} to tell", if count == 1 { "" } else { "s" });
    let said = origin.said();
    let foot = broken(letters, &said, FOOT, WIDEST - 2.0 * SIDE);

    let whole = |text: &str| broken(letters, text, TEXT, ENDLESS).1;
    // Nine letters fit in the shortest line, too.
    let words = comments.iter().flat_map(|(_, text)| text.split_whitespace());
    let words = words.filter(|word| word.len() > 9).map(whole);
    let word = words.filter(|word| *word <= LONGEST_WORD).fold(0.0, f32::max);
    let longest = comments.iter().map(|(_, text)| whole(text)).fold(0.0, f32::max);
    let must = (SIDE + foot.1 + SIDE).max(head_width(&title));
    // One point more, or rounding could break a word that just fits.
    let least = (LEFT + word.max(longest.min(SHORTEST_LINE)) + SIDE + 1.0).max(must);

    let mut rows: Vec<_> = comments.iter().map(|_| (Vec::new(), ENDLESS)).collect();
    let mut best = ([0.0; 3], 1.0, WIDEST);
    let mut width = WIDEST;
    loop {
        for ((_, text), row) in comments.iter().zip(&mut rows) {
            // What still has room is broken as before.
            if LEFT + row.1 + SIDE > width {
                *row = broken(letters, text, TEXT, width - SIDE - LEFT);
            }
        }
        let needed = rows.iter().map(|(_, widest)| LEFT + widest + SIDE).fold(must, f32::max);
        let high = rows.iter().map(|(lines, _)| row_height(lines.len())).sum::<f32>();
        let size = point(needed, TOP + SIGN + BELOW_TITLE + high + foot_height(foot.0.len()) + TOP);
        let (zoom, worth) = in_a_chat(beside, size);
        if worth >= best.0 {
            best = (worth, zoom, needed);
        }
        if width <= least {
            break;
        }
        width = (needed.min(width) - STEP).max(least);
    }
    let (_, zoom, width) = best;
    Some(laid_out(&title, &comments, &said, letters, width, beside.scale * zoom))
}

/// How much larger a column of `size` is set beside a picture, and what that is worth in a chat,
/// the first number before the second and that before the third.
///
/// 1. The letters, up to the size that can be read. What is wanted for them is what the column has
///    room for in the full height of the chat, and in the width that the picture leaves when it
///    [`KEEPS`] its share.
/// 2. The picture.
/// 3. A low column: where the picture is as large in any case, nothing is broken without need.
fn in_a_chat(beside: &Frame, size: Point) -> (f32, [f32; 3]) {
    let (wide, high) = CHAT;
    let (width, height) = (beside.width(), beside.height());
    let shown = |width: f32, height: f32| beside.scale.min(wide / width).min(high / height);
    let room = wide - width * shown(width, height) * KEEPS;
    let letters = READABLE.min(TEXT * room / size.x).min(TEXT * high / size.y);
    // Solved for the zoom: letters = TEXT * zoom * shown(width + zoom * size.x, ...).
    let by_width = letters * width / (TEXT * wide - letters * size.x);
    let by_height = letters * height / (TEXT * high);
    let zoom = by_width.max(by_height).max(1.0);
    let picture = shown(width + zoom * size.x, height.max(zoom * size.y));
    (zoom, [letters, picture, -size.y])
}

/// The lines of a text in `width`, and how wide the widest of them is.
fn broken(letters: &dyn Letters, text: &str, size: f32, width: f32) -> (Vec<Box<dyn Line>>, f32) {
    let lines = letters.set(text, size, width);
    let widest = lines.iter().map(|line| line.width()).fold(0.0, f32::max);
    (lines, widest)
}

/// From one thin line to the next. One line stands beside the middle of its number.
fn row_height(lines: usize) -> f32 {
    let text = (PLATE - TEXT_LINE) / 2.0 + lines as f32 * TEXT_LINE;
    THIN + ROW_EDGE + text.max(PLATE) + ROW_EDGE
}

fn foot_height(lines: usize) -> f32 {
    if lines == 0 { 0.0 } else { THIN + ROW_EDGE + lines as f32 * FOOT_LINE }
}

fn laid_out(
    title: &str,
    comments: &[(u32, &str)],
    said: &str,
    letters: &dyn Letters,
    width: f32,
    scale: f32,
) -> Column {
    // Half a point more, or rounding could break a line that just fits.
    let set = |text: &str, at: Point, size: f32, line_height: f32, color: u32| Words {
        at,
        size,
        line_height,
        lines: letters.set(text, size, width - SIDE - at.x + 0.5),
        color,
    };
    let thin_line = |y: f32| {
        let rect = Rect { x: SIDE, y, width: width - 2.0 * SIDE, height: THIN };
        Shape::Block { rect, color: THIN_LINE }
    };
    let (mut list, mut words) = (Vec::new(), Vec::new());
    head(&mut list, title);
    let mut y = TOP + SIGN + BELOW_TITLE;
    for (number, text) in comments {
        list.push(thin_line(y));
        let top = y + THIN + ROW_EDGE;
        plate(&mut list, point(SIDE, top), *number);
        let at = point(LEFT, top + (PLATE - TEXT_LINE) / 2.0);
        let comment = set(text, at, TEXT, TEXT_LINE, PAPER);
        y += row_height(comment.lines.len());
        words.push(comment);
    }
    let foot = set(said, point(SIDE, y + THIN + ROW_EDGE), FOOT, FOOT_LINE, MUTED);
    if !foot.lines.is_empty() {
        list.push(thin_line(y));
        y += foot_height(foot.lines.len());
        words.push(foot);
    }
    let [width_px, height_px] = [width, y + TOP].map(|points| (points * scale).ceil() as u32);
    Column { frame: Frame { width_px, height_px, scale }, shapes: list, words }
}

fn head_width(title: &str) -> f32 {
    SIDE + SIGN + SIGN_GAP + line_width(title, TITLE, Weight::SemiBold) + SIDE
}

fn head(list: &mut Vec<Shape>, title: &str) {
    for (is_ground, contour) in sign::SIGN {
        let place = |&(x, y): &(i16, i16)| {
            point(SIDE, TOP) + point(f32::from(x), f32::from(y)) * (SIGN / 1800.0)
        };
        let color = if *is_ground { INK } else { PAPER };
        list.push(Shape::Fill { outline: contour.iter().map(place).collect(), color });
    }
    list.push(Shape::Lines {
        at: point(SIDE + SIGN + SIGN_GAP, TOP + (SIGN - TITLE_LINE) / 2.0),
        size: TITLE,
        line_height: TITLE_LINE,
        width: line_width(title, TITLE, Weight::SemiBold),
        lines: vec![title.to_owned()],
        weight: Weight::SemiBold,
        color: PAPER,
    });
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
        fn width(&self) -> f32 {
            self.0.len() as f32
        }

        fn draw(&self, at: Point, _: u32, _: &mut Canvas) {
            self.1.borrow_mut().push((at, self.0.clone()));
        }
    }

    const FOOT_SAID: &str = "23 December, 17:42\nIn front: Browser";
    const ORIGIN: Origin = Origin { when: Some("23 December, 17:42"), program: Some("Browser") };

    fn frame(width: f32, height: f32, scale: f32) -> Frame {
        let [width_px, height_px] = [width, height].map(|v| (v * scale) as u32);
        Frame { width_px, height_px, scale }
    }

    fn draw(column: &Column, rgba: &mut [u8]) {
        let mut canvas = Canvas { frame: column.frame, rgba };
        column.words.iter().for_each(|words| words.draw(&mut canvas));
    }

    /// In the box of a chat: how high the letters of a comment are, and how large the picture is of
    /// what it would be there alone.
    fn shown(beside: &Frame, column: &Frame) -> (f32, f32) {
        let fits =
            |width: u32, height: u32| (CHAT.0 / width as f32).min(CHAT.1 / height as f32).min(1.0);
        let all = fits(beside.width_px + column.width_px, beside.height_px.max(column.height_px));
        (TEXT * column.scale * all, all / fits(beside.width_px, beside.height_px))
    }

    #[test]
    fn a_few_words_take_little_room_and_can_be_read_in_a_chat() {
        let three = ["Make this button bigger", "It should be 54.00", "Saturday is meant"];
        let marks: Vec<Mark> = (1..).zip(three).map(|(n, text)| region(n, text)).collect();
        for (width, height) in [(757.0, 688.0), (1600.0, 1000.0), (1400.0, 90.0), (300.0, 900.0)] {
            for scale in [1.0, 2.0] {
                let beside = frame(width, height, scale);
                let column = column(&marks, &ORIGIN, &Inter, &beside).unwrap();
                let (letters, share) = shown(&beside, &column.frame);
                assert!(letters > 11.9, "{letters} beside {beside:?}");
                assert!(share > 0.66, "{share} beside {beside:?}");
            }
        }
    }

    #[test]
    fn with_more_words_it_grows_wider_and_the_picture_keeps_its_share() {
        for (width, height) in [(757.0, 688.0), (1600.0, 1000.0), (1400.0, 90.0)] {
            let beside = frame(width, height, 2.0);
            let mut wide = 0.0;
            for count in 1..60 {
                let marks = [region(1, &"The price is missing here. ".repeat(count))];
                let column = column(&marks, &ORIGIN, &Inter, &beside).unwrap();
                let (letters, share) = shown(&beside, &column.frame);
                assert!(share > 0.66, "only {share} beside {beside:?} at {count}");
                assert!(letters > 11.9 || share < 0.8, "{letters} with {share} at {count}");
                wide = column.frame.width();
            }
            assert!(wide > 500.0, "it is only {wide} wide");
        }
    }

    #[test]
    fn a_line_is_short_only_where_the_comment_is() {
        let one = |text: &str| {
            let marks = [region(1, text)];
            column(&marks, &Origin::default(), &Inter, &frame(757.0, 688.0, 2.0)).unwrap()
        };
        let word = one("Bigger").frame.width();
        assert!(word < head_width("1 thing to tell") + 2.0, "{word}");
        assert_eq!(one("This sum is wrong, it should be 54.00").words[0].lines.len(), 2);
        for word in ["Straßenbahnhaltestelle", "internationalization"] {
            assert_eq!(one(word).words[0].lines.len(), 1, "{word} is broken");
        }
    }

    #[test]
    fn every_line_of_the_hand_that_writes_has_its_place_in_order() {
        let long = "This list should be sorted by price, the dearest first.\n".repeat(40);
        let texts = ["Bigger", "", &long, "Größe, façade, Łódź 日本 👍"];
        let marks: Vec<Mark> = (1..).zip(texts).map(|(n, text)| region(n, text)).collect();
        for scale in [1.0, 1.5, 2.0] {
            let hand = Told::default();
            let column = column(&marks, &ORIGIN, &hand, &frame(600.0, 400.0, scale)).unwrap();
            draw(&column, &mut []);
            let told = hand.0.take();
            let words = texts.iter().chain([&FOOT_SAID]).flat_map(|text| text.split_whitespace());
            assert!(told.iter().map(|(_, word)| word.as_str()).eq(words), "{told:?}");
            for two in told.windows(2) {
                let down = two[1].0.y - two[0].0.y;
                assert!(down >= FOOT_LINE - 0.01, "one line lies over the one before: {two:?}");
            }
            let last = told.last().unwrap().0.y;
            let height = column.frame.height();
            assert!(last + TOP <= height, "{last} of {height}");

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
        for beside in [frame(240.0, 32.0, 1.0), frame(757.0, 688.0, 2.0)] {
            let column = column(&marks, &ORIGIN, &Inter, &beside).unwrap();
            let Frame { width_px, height_px, scale } = column.frame;
            let wide = width_px as usize;
            let [_, r, g, b] = INK.to_be_bytes();
            let mut rgba = [r, g, b, 255].repeat(wide * height_px as usize);
            draw(&column, &mut rgba);
            let edge = ((SIDE - 1.0) * scale) as usize;
            let mut most = 0;
            for (i, _) in
                rgba.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| **p != [r, g, b, 255])
            {
                assert!((edge..wide - edge).contains(&(i % wide)), "ink at {} of {wide}", i % wide);
                most = most.max(i % wide);
            }
            let empty = (wide - edge - most) as f32 / scale;
            assert!(empty < 6.0, "it is {empty} wider than its longest line");
        }
    }

    #[test]
    fn it_says_only_what_is_wanted() {
        let said = |when, program| Origin { when, program }.said();
        assert_eq!(said(None, None), "");
        assert_eq!(said(Some("Today"), None), "Today");
        assert_eq!(said(None, Some("Browser")), "In front: Browser");
        assert_eq!(said(Some("Today"), Some("Browser")), "Today\nIn front: Browser");
        let column =
            |marks: &[Mark]| column(marks, &Origin::default(), &Inter, &frame(600.0, 400.0, 2.0));
        assert!(column(&[]).is_none());
        assert!(column(&[region(1, ""), region(2, " \n")]).is_none());
        let with = column(&[region(1, "a")]).unwrap();
        assert_eq!(with.words.len(), 1, "the comment, and nothing under it");
    }
}

//! The letters of the comments as the desk sets them: what Inter lacks comes from the fonts of the desk,
//! emoji in colour and every script in its own order. GPUI writes on the layer with the same library.

use cosmic_text::{
    Attrs, Buffer, Color, Family, FontSystem, LayoutGlyph, LayoutRun, Metrics, Shaping, SwashCache,
    Wrap,
};
use marks::{Canvas, INTER, Inter, Letters, Line, Point, name};
use std::cell::{OnceCell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

/// The hand of the desk. To know its fonts takes a moment, so it is asked only for what Inter lacks.
#[derive(Default)]
pub struct System(OnceCell<Rc<RefCell<Hand>>>);

struct Hand {
    fonts: FontSystem,
    drawn: SwashCache,
}

struct Row {
    hand: Rc<RefCell<Hand>>,
    glyphs: Vec<LayoutGlyph>,
    width: f32,
}

impl Letters for System {
    fn set(&self, text: &str, size: f32, width: f32) -> Vec<Box<dyn Line>> {
        if Inter::has(text) {
            return Inter.set(text, size, width);
        }
        let hand = self.0.get_or_init(|| Rc::new(RefCell::new(Hand::new())));
        let row = |run: LayoutRun| {
            let (hand, glyphs) = (hand.clone(), run.glyphs.to_vec());
            Box::new(Row { hand, glyphs, width: width_of(&run) }) as Box<dyn Line>
        };
        let mut its = hand.borrow_mut();
        let text = its.named(text.trim_end(), size);
        its.broken(&text, size, width).layout_runs().map(row).collect()
    }
}

impl Hand {
    fn new() -> Hand {
        let mut fonts = FontSystem::new();
        fonts.db_mut().load_font_data(INTER.to_vec());
        Hand { fonts, drawn: SwashCache::new() }
    }

    fn broken(&mut self, text: &str, size: f32, width: f32) -> Buffer {
        let mut buffer = Buffer::new_empty(Metrics::new(size, size));
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(width), None);
        let inter = Attrs::new().family(Family::Name("Inter"));
        buffer.set_text(text, &inter, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    /// `text`, and each letter in it that no font of the desk has as its name.
    fn named(&mut self, text: &str, size: f32) -> String {
        let buffer = self.broken(text, size, f32::MAX);
        let mut lacks = HashSet::new();
        for run in buffer.layout_runs() {
            let boxes = run.glyphs.iter().filter(|glyph| glyph.glyph_id == 0);
            lacks.extend(boxes.flat_map(|glyph| glyph.start..glyph.end).map(|at| (run.line_i, at)));
        }
        let written = |line: usize, (at, letter): (usize, char)| {
            let is_box = lacks.contains(&(line, at)) && !letter.is_whitespace();
            if is_box { name(letter) } else { String::from(letter) }
        };
        let line = |(i, line): (usize, &str)| -> String {
            line.char_indices().map(|letter| written(i, letter)).collect()
        };
        let lines = buffer.lines.iter().map(|line| line.text()).enumerate();
        lines.map(line).collect::<Vec<_>>().join("\n")
    }
}

/// From the first letter of a line to its last, without the spaces around them.
fn width_of(run: &LayoutRun) -> f32 {
    let letters = run.glyphs.iter().filter(|g| !run.text[g.start..g.end].trim().is_empty());
    let ends = letters.map(|g| (g.x, g.x + g.w));
    let whole = ends.reduce(|all, one| (all.0.min(one.0), all.1.max(one.1)));
    whole.map_or(0.0, |(left, right)| right - left)
}

impl Line for Row {
    fn width(&self) -> f32 {
        self.width
    }

    fn draw(&self, at: Point, color: u32, canvas: &mut Canvas) {
        let Hand { fonts, drawn } = &mut *self.hand.borrow_mut();
        let Canvas { frame, rgba } = canvas;
        let (wide, high) = (frame.width_px as i32, frame.height_px as i32);
        let [_, r, g, b] = color.to_be_bytes();
        // Onto whole pixels up and down, so that all letters of a line stand on one of them.
        let start = (at.x * frame.scale, (at.y * frame.scale).round());
        for glyph in &self.glyphs {
            let place = glyph.physical(start, frame.scale);
            drawn.with_pixels(fonts, place.cache_key, Color::rgb(r, g, b), |x, y, color| {
                let (x, y) = (place.x + x, place.y + y);
                if (0..wide).contains(&x) && (0..high).contains(&y) {
                    let first = (y * wide + x) as usize * 4;
                    lay(&mut rgba[first..first + 3], color);
                }
            });
        }
    }
}

/// A point of a letter over the ground, which has no holes.
fn lay(ground: &mut [u8], color: Color) {
    let over = u32::from(color.a());
    for (under, part) in ground.iter_mut().zip([color.r(), color.g(), color.b()]) {
        let both = u32::from(part) * over + u32::from(*under) * (255 - over);
        *under = ((both + 127) / 255) as u8;
    }
}

/// On the desk of flake.nix, whose fonts have these letters.
#[cfg(test)]
mod tests {
    use super::*;
    use marks::{Frame, point};

    const FRAME: Frame = Frame { width_px: 1200, height_px: 120, scale: 2.0 };
    const GROUND: [u8; 4] = [29, 31, 30, 255];

    fn drawn(line: &dyn Line) -> Vec<[u8; 4]> {
        let mut rgba = GROUND.repeat((FRAME.width_px * FRAME.height_px) as usize);
        line.draw(point(10.0, 40.0), 0xF6F1D8, &mut Canvas { frame: FRAME, rgba: &mut rgba });
        rgba.as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn every_script_is_written_and_not_named() {
        let hand = System::default();
        for text in
            ["Привет, мир", "Γειά σου", "日本語の文", "The sum 日本 is wrong", "👩\u{200D}💻 👍🏽"]
        {
            let lines = hand.set(text, 16.0, 500.0);
            assert_eq!(lines.len(), 1, "{text}");
            let named: String = text.chars().map(name).collect();
            let named = Inter.set(&named, 16.0, 5000.0)[0].width();
            let width = lines[0].width();
            assert!(width > 10.0 && width < named / 3.0, "{text}: {width} of {named}");
            assert!(drawn(&*lines[0]).iter().any(|pixel| *pixel != GROUND), "{text} is not there");
        }
    }

    #[test]
    fn emoji_are_in_colour() {
        let line = System::default().set("🎉", 32.0, 500.0).remove(0);
        // The letters are pale, the ground is grey: neither has a strong colour.
        let strong =
            |p: &&[u8; 4]| p[..3].iter().max().unwrap() - p[..3].iter().min().unwrap() > 90;
        assert!(drawn(&*line).iter().filter(strong).count() > 50);
    }

    #[test]
    fn it_is_broken_like_the_letters_of_inter() {
        let hand = System::default();
        let count = |text: &str, width| hand.set(text, 16.0, width).len();
        assert_eq!(count("  \n ", 500.0), 0);
        assert_eq!(count("да\n\nнет", 500.0), 3, "an empty line is one, too");
        let long = hand.set("слово ".repeat(30).as_str(), 16.0, 200.0);
        assert!(long.len() > 3 && long.iter().all(|line| line.width() <= 200.0));
        let word = hand.set(&"ж".repeat(100), 16.0, 200.0);
        assert!(word.len() > 3 && word.iter().all(|line| line.width() <= 200.0));
        // What reads to the left stands at the right, and is no wider for it.
        let left = hand.set("שלום", 16.0, 500.0).remove(0);
        assert!(left.width() < 100.0);
        let first = drawn(&*left).iter().position(|pixel| *pixel != GROUND);
        assert!(first.is_some_and(|at| at % FRAME.width_px as usize > 900));
    }

    #[test]
    fn what_no_font_has_is_named() {
        // Of a place that is never given to a letter.
        let width = |text: &str| System::default().set(text, 16.0, 500.0)[0].width();
        let named = width(&format!("да {}", name('\u{10FFFD}')));
        assert!((width("да \u{10FFFD}") - named).abs() < 0.01);
    }
}

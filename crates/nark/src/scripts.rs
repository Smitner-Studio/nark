//! A part of the self-test: comments in scripts our own font does not have. What one sees while
//! writing must stand in the picture, and no letter as a box or not at all.

use crate::letters::{self, Row, System};
use crate::selftest::{Hand, Pixels, SEVEN, THREE, bench, through_layers, write};
use crate::{finish, look};
use flow::Input;
use marks::{
    Canvas, Frame, Inter, Letters, Line, MARGIN, Mark, Origin, Picture, Point, Rect, point,
};
use objc2_core_foundation::{CFRange, CGPoint, CGSize};
use objc2_core_text::CTRun;
use objc2_foundation::NSString;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Instant;

const SAID: [&str; 10] = [
    "Αυτό το κουμπί είναι πολύ μικρό. Το σύνολο πρέπει να είναι 54,00.",
    "Эта кнопка слишком маленькая. Сумма должна быть 54,00, а не 45,00.",
    "هذا الزر صغير جدًا، اجعله أكبر من فضلك. المجموع هو 54.00 وليس 45.00.",
    "הכפתור הזה קטן מדי, נא להגדיל אותו. הסכום הוא 54.00 ולא 45.00 (ראו למעלה).",
    "这个按钮太小了，请把它做大一点。总数应该是54.00，不是45.00。",
    "このボタンは小さすぎます。もう少し大きくしてください。合計は54.00です。",
    "👍 A family 👨‍👩‍👧‍👦, a wave 👋🏽, a flag 🇬🇷 and a heart ❤️, each of them one.",
    "All at once: Ελλάδα, Привет, שלום עולם, مرحبا بالعالم, 你好, こんにちは 👋🏽 and Łódź.",
    "שלום, press the button Print label כאן 👍 ואז 54.00.",
    "Cafe\u{301}, nin\u{303}o, A\u{30a}.\n\n   \n\tAfter a tab, and Donaudampfschifffahrtsgesellschaftskapitänsmütze.",
];
/// One picture for what looks like one: a thumb, a family, a hand, a flag, a heart; and two more.
const EMOJI: usize = 7;
const EMOJI_FONT: &str = "AppleColorEmoji";
/// No font has it, and none ever will.
const NOBODYS: &str = "\u{1FFFE}";

/// What the hand of the Mac did for one picture.
#[derive(Default)]
struct Seen {
    fonts: BTreeSet<String>,
    emoji: usize,
    /// How many letters of a text stand in the lines of it that were drawn.
    drawn: BTreeMap<Rc<str>, usize>,
    wrong: BTreeSet<String>,
}

/// The hand of the Mac, looked at while it draws.
#[derive(Clone, Default)]
struct Watched(Rc<RefCell<Seen>>);

struct WatchedRow {
    row: Row,
    text: Rc<str>,
    width: f32,
    /// So many letters of the text may still leave no ink: its spaces.
    blank: Rc<Cell<usize>>,
    seen: Watched,
}

impl Letters for Watched {
    fn set(&self, text: &str, size: f32, width: f32) -> Vec<Box<dyn Line>> {
        let blank = Rc::new(Cell::new(text.chars().filter(|c| c.is_whitespace()).count()));
        let text: Rc<str> = text.into();
        let watched = |row| {
            let (text, blank, seen) = (text.clone(), blank.clone(), self.clone());
            Box::new(WatchedRow { row, text, width, blank, seen }) as Box<dyn Line>
        };
        letters::rows(&text, size.into(), width.into()).into_iter().map(watched).collect()
    }
}

impl Line for WatchedRow {
    fn width(&self) -> f32 {
        self.row.width()
    }

    fn draw(&self, at: Point, color: u32, canvas: &mut Canvas) {
        let before = canvas.rgba.to_vec();
        self.row.draw(at, color, canvas);
        let wide = canvas.frame.width_px as usize;
        let mut inked = vec![false; wide];
        let (new, old) = (canvas.rgba.as_chunks::<4>().0, before.as_chunks::<4>().0);
        for (i, (new, old)) in new.iter().zip(old).enumerate() {
            inked[i % wide] |= new != old;
        }
        let Some(line) = &self.row.line else { return };

        let Seen { fonts, emoji, drawn, wrong } = &mut *self.seen.0.borrow_mut();
        // SAFETY: it only reads.
        let length = unsafe { line.string_range() }.length as usize;
        *drawn.entry(self.text.clone()).or_default() += length;
        let mut wrong = |what: &str| _ = wrong.insert(format!("{what} in {:?}", self.text));
        let scale = canvas.frame.scale;
        let px = |x: f32| ((x * scale).max(0.0) as usize).min(wide);
        let right = at.x + self.width;
        if inked[0] || inked[px(right + 3.0)..].contains(&true) {
            wrong("a line is too long");
        }
        let to_the_left = self.text.starts_with(|c: char| ('\u{590}'..'\u{700}').contains(&c));
        if to_the_left && !inked[px(right - 4.0)..].contains(&true) {
            wrong("a line does not begin at the right");
        }
        for run in letters::runs(line) {
            let font = letters::font_of(&run);
            for (x, advance) in glyphs(&run) {
                *emoji += usize::from(font == EMOJI_FONT);
                let left = at.x + (self.row.left + x) as f32;
                if inked[px(left)..px(left + advance as f32)].contains(&true) {
                    continue;
                }
                match self.blank.get() {
                    0 => wrong("a letter leaves no ink"),
                    blank => self.blank.set(blank - 1),
                }
            }
            if letters::is_last_resort(&run) {
                wrong("a letter is a box");
            }
            fonts.insert(font);
        }
    }
}

/// Where the letters of a run begin, and how wide they are, without those that stand on another.
fn glyphs(run: &CTRun) -> Vec<(f64, f64)> {
    let all = CFRange::new(0, 0);
    // SAFETY: there is room for every letter, and a range without a length means all of them.
    let (places, sizes) = unsafe {
        let count = run.glyph_count() as usize;
        let (mut places, mut sizes) = (vec![CGPoint::ZERO; count], vec![CGSize::ZERO; count]);
        run.positions(all, NonNull::from(&mut places[..]).cast());
        run.advances(all, NonNull::from(&mut sizes[..]).cast());
        (places, sizes)
    };
    let both = places.iter().zip(&sizes).map(|(place, size)| (place.x, size.width));
    both.filter(|(_, width)| *width > 0.5).collect()
}

/// Gives back what it found, in words.
pub fn check(hand: &Hand, out: &Path) -> Result<String, String> {
    lines()?;
    pasted(hand)?;
    columns()?;
    hand.key_down();
    hand.picture_comes();
    let mut fields = Vec::new();
    for (i, text) in SAID.iter().enumerate() {
        let (x, y) = ((i % 2) as f32 * 760.0 + 40.0, (i / 2) as f32 * 180.0 + 30.0);
        hand.mark(&(Rect { x, y, width: 300.0, height: 80.0 }, text))?;
        bench(|b| b.layer.stop_for(&Input::Escape));
        let stage = bench(|b| b.layer.stage.clone());
        fields.push(through_layers(stage.note(), 2)?);
        hand.enter()?;
    }
    let marks = bench(|b| b.flow().marks().to_vec());
    hand.leave()?;
    write(&out.join("16-written-and-drawn.png"), &beside_each_other(&fields)?)?;

    let began = Instant::now();
    let (marked, seen) = finished(&marks)?;
    write(&out.join("17-every-script.png"), &marked)?;
    let took = began.elapsed().as_millis();
    if seen.emoji != EMOJI {
        return Err(format!("{EMOJI} emoji are written, but {} are drawn", seen.emoji));
    }
    for mark in &marks {
        let Mark::Region { text, .. } = mark else { continue };
        let written = text.trim().encode_utf16().filter(|letter| *letter != u16::from(b'\n'));
        let (written, drawn) = (written.count(), seen.drawn.get(text.trim()).copied());
        if drawn != Some(written) {
            return Err(format!("{drawn:?} of the {written} letters are drawn of {text:?}"));
        }
    }
    let one = |text: &str| {
        let rect = Rect { x: 40.0, y: 30.0, width: 300.0, height: 80.0 };
        finished(&[Mark::Region { rect, number: 1, text: text.into() }]).map(|(marked, _)| marked)
    };
    let nobodys = NOBODYS.chars().map(marks::name).collect::<String>();
    if one(&format!("What is {NOBODYS}?"))? != one(&format!("What is {nobodys}?"))? {
        return Err("a letter that no font has is not written by its name".into());
    }
    let fonts = seen.fonts.len();
    Ok(format!("{} comments in {fonts} fonts, drawn twice in {took} ms", SAID.len()))
}

/// The picture as the app makes it. It must be the one that is drawn while we look, to the byte.
fn finished(marks: &[Mark]) -> Result<(Vec<u8>, Seen), String> {
    let origin = Origin { when: None, program: Some("Проводник") };
    let (done, crop) = bench(|b| {
        let crop = marks::frame_of(marks, MARGIN, &b.layer.frame);
        (finish::render(&b.image, b.layer.frame, marks, crop, &origin), crop)
    });
    let done = done.ok_or("no picture made")?;
    let watched = Watched::default();
    if marks::render_png(&done.raw, marks, crop, &origin, &watched) != done.marked {
        return Err("the comments are not drawn by the hand of the Mac".into());
    }
    let seen = watched.0.take();
    if !seen.wrong.is_empty() {
        return Err(seen.wrong.into_iter().collect::<Vec<_>>().join("\n"));
    }
    Ok((done.marked, seen))
}

/// What a paste brings: more than a comment has room for, letters nobody sees, and half an emoji.
fn pasted(hand: &Hand) -> Result<(), String> {
    hand.key_down();
    hand.picture_comes();
    let place = Rect { x: 40.0, y: 30.0, width: 300.0, height: 80.0 };
    hand.mark(&(place, "Look\u{E0041}\u{202E} here "))?;
    hand.brought(&NSString::from_str("now 👍").substringToIndex(5))?;
    let held =
        || bench(|b| b.flow().view().note.map(|note| note.text.to_owned())).unwrap_or_default();
    if held() != "Look here now \u{FFFD}" {
        return Err(format!("the comment holds {:?}", held()));
    }
    hand.typed(&"One line of a log.\n".repeat(9_000))?;
    let seen = hand.writer()?.string().to_string();
    if held() != seen || !seen.ends_with("room]") {
        return Err(format!("one sees {} letters of a comment of {}", seen.len(), held().len()));
    }
    hand.leave()
}

/// What a person types besides letters.
fn lines() -> Result<(), String> {
    for (text, wanted) in [("", 0), (" \n ", 0), ("a", 1), ("a\r\nb", 2), ("a\n\n \t \nb\n", 4)] {
        let count = letters::rows(text, 17.0, 234.0).len();
        if count != wanted {
            return Err(format!("{text:?} has {count} lines, not {wanted}"));
        }
    }
    Ok(())
}

/// Both hands write the same words, so the column has to come out alike.
fn columns() -> Result<(), String> {
    let (few, eight) = (THREE.map(|(_, text)| text), SEVEN.map(|(_, text)| text));
    let cases: [(u32, u32, &[&str]); 7] = [
        (757, 688, &few),
        (390, 362, &["Bigger"]),
        (390, 362, &eight[4..5]),
        (1600, 1000, &eight),
        (240, 32, &["Bigger"]),
        (1600, 1000, &few),
        (1400, 90, &few),
    ];
    for (width, height, texts) in cases {
        let white = vec![255; (width * height * 4) as usize];
        let picture = Picture::new(width, height, 1.0, white).ok_or("no page")?;
        let rect = Rect { x: 4.0, y: 4.0, width: 20.0, height: 20.0 };
        let region = |(number, text): (u32, &&str)| {
            let text = (*text).into();
            Mark::Region { rect, number, text }
        };
        let marks: Vec<Mark> = (1..).zip(texts).map(region).collect();
        let origin = Origin { when: Some("23 December, 17:08"), program: Some("Browser") };
        let size = |hand: &dyn Letters| {
            let png = marks::render_png(&picture, &marks, picture.frame().bounds(), &origin, hand);
            [16, 20].map(|at| {
                png[at..at + 4].iter().fold(0.0, |all, byte| all * 256.0 + f64::from(*byte))
            })
        };
        let (ours, theirs) = (size(&Inter), size(&System));
        if ours.iter().zip(theirs).any(|(a, b)| (a - b).abs() > a / 10.0) {
            return Err(format!("{texts:?} beside {width} by {height}: {ours:?}, but {theirs:?}"));
        }
    }
    Ok(())
}

/// At the left each comment in the field it was written in, at the right as it is drawn at the same
/// width.
fn beside_each_other(fields: &[Pixels]) -> Result<Vec<u8>, String> {
    const SIDE: f32 = 16.0;
    let wide = fields.iter().map(|field| field.wide()).max().ok_or("no field")?;
    let high = |field: &Pixels| field.bytes().len() / 4 / field.wide();
    let height = fields.iter().map(|field| high(field) + 8).sum::<usize>();
    let [_, r, g, b] = look::PAGE.to_be_bytes();
    let mut rgba = [r, g, b, 255].repeat(2 * wide * height);
    let (width_px, height_px) = (2 * wide as u32, height as u32);
    let frame = Frame { width_px, height_px, scale: 2.0 };
    let mut top = 0;
    for (field, text) in fields.iter().zip(SAID) {
        let rows = rgba.chunks_exact_mut(2 * wide * 4).skip(top);
        for (row, from) in rows.zip(field.bytes().chunks_exact(field.wide() * 4)) {
            row[..from.len()].copy_from_slice(from);
        }
        let mut canvas = Canvas { frame, rgba: &mut rgba };
        let width = wide as f32 / 2.0 - 2.0 * SIDE;
        let at = point(wide as f32 / 2.0 + SIDE, top as f32 / 2.0 + 29.0);
        for (i, row) in letters::rows(text, 17.0, width.into()).iter().enumerate() {
            row.draw(at + point(0.0, 25.0 * i as f32), look::HEAD, &mut canvas);
        }
        top += high(field) + 8;
    }
    Ok(Picture::new(width_px, height_px, 2.0, rgba).ok_or("no sheet")?.png())
}

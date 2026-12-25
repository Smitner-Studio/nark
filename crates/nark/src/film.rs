//! `nark --film SCENE FILE.png`: the app at work, as raw pictures on standard output, 50 for each
//! second, RGBA. SCENE is write, 1280 by 1088, or hover, 1280 by 800 (tell and told are for the
//! video, and say there what they are); each ends as it begins, so it can run in a circle. It is
//! made step by step with no window on the screen, so it shows every step, however busy the machine
//! is, and nobody is told anything. FILE.png is crates/nark/test/shop.png, and `task film` makes
//! the GIFs.

use crate::layer::{DARK, middle};
use crate::look::{self, Face, color, font};
use crate::paint::{area, flat, rect, round, wide, write};
use crate::selftest::{self, Hand, bench, bitmap_at, feed, grounded, through_layers};
use crate::{app, finish, motion, sign, teller};
use agents::Answer;
use flow::Input;
use flow::motion::{CLOSE_TIME, DIM, DIM_TIME, NUMBER_TIME, ease, number};
use flow::tell::{Pose, telling};
use marks::{Origin, Point, Rect, point};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSBezierPath, NSBitmapImageRep, NSGraphicsContext, NSLineJoinStyle};
use objc2_core_graphics::{CGContext, CGImage};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::io::Write;
use std::path::Path;

/// The finest a GIF can do.
const STEP: f64 = 1.0 / 50.0;
/// The part of the page that is filmed, in points.
const CUT: Rect = Rect { x: 960.0, y: 100.0, width: 640.0, height: 400.0 };
/// A low screen out of the same page, with room for a menu bar over what is on it: so the button of
/// the app is near enough to be filmed. It begins this far down the page.
const DOWN: f32 = 76.0;
const LOW: Rect = Rect { x: 0.0, y: DOWN, width: 1600.0, height: 544.0 };
const LOW_CUT: Rect = Rect { x: 960.0, y: 0.0, width: 640.0, height: 544.0 };
/// The menu bar, and where in the film the middle of the sign is.
const BAR: f64 = 28.0;
const HAT: f64 = 476.0;
/// When the words under the hat are there and when they go, in seconds after Enter: Robin is told, and
/// Robin has read it. How soon that is, is up to the agent.
const WORDS: [std::ops::Range<f64>; 2] = [0.4..2.1, 2.6..4.3];

/// Where the pointer clicks, beside the words there, and what is written.
const SUM: (Point, &str) = (point(1440.0, 334.0), "This sum is wrong, it should be 54.00");
const BUTTON: (Point, &str) = (point(1548.0, 405.0), "Make this button bigger");
const CUP: (Point, &str) = (point(1200.0, 200.0), "Add a photo here");
/// Nothing is marked there, nor on the way from there to the next number.
const BELOW: Point = point(1200.0, 440.0);
const LEFT: Point = point(986.0, 420.0);
const BETWEEN: Point = point(1200.0, 250.0);

/// A comment on its way into its number: from where, to where, which, and for how long.
type Flying = (NSRect, NSRect, usize, f64);

/// What is seen once the layer is gone: since when, the picture on its way, and the words.
struct Told {
    t: f64,
    picture: Retained<CGImage>,
    from: NSRect,
    words: [Retained<NSBitmapImageRep>; 2],
}

struct Camera<'a> {
    hand: &'a Hand,
    main: MainThreadMarker,
    cut: Rect,
    pointer: Point,
    /// The comment that is open, and since when.
    open: Option<(usize, f64)>,
    place: NSRect,
    flying: Option<Flying>,
    landing: Option<(usize, f64)>,
    films: bool,
    /// From one picture to the next, in seconds.
    step: f64,
    /// So many pixels to a point as the page has.
    scale: usize,
    shows_pointer: bool,
    /// The bare page, how long ago the key was pressed on it, and the end. Only on the low screen.
    page: Vec<u8>,
    up: f64,
    told: Option<Told>,
}

impl Camera<'_> {
    /// Let `seconds` go by, with the pointer on its way to `to`.
    fn go(&mut self, seconds: f64, to: Point) -> Result<(), String> {
        let (from, steps) = (self.pointer, (seconds / self.step).round().max(1.0));
        for step in 1..=steps as usize {
            let way = flow::motion::smooth(step as f64, steps) as f32;
            self.pointer = from + (to - from) * way;
            if from != to {
                feed(Input::Hover(Some(self.pointer)));
            }
            self.take()?;
        }
        Ok(())
    }

    fn rest(&mut self, seconds: f64) -> Result<(), String> {
        self.go(seconds, self.pointer)
    }

    /// The key is pressed, and the screen stands still.
    fn begin(&mut self) -> Result<(), String> {
        self.hand.key_down();
        if self.cut == LOW_CUT {
            // Without the keys that are named to a beginner: they would reach into the picture.
            bench(|b| b.layer.clear(false, false));
            bench(|b| b.layer.picture(Some(&b.image)));
            let stage = bench(|b| b.layer.stage.clone());
            self.page = self.cut_out(&through_layers(&stage, self.scale)?);
            (self.up, self.told) = (0.0, None);
        }
        self.hand.picture_comes();
        self.hand.edges_come().map(drop)
    }

    fn write(&mut self, (at, text): (Point, &str)) -> Result<(), String> {
        self.go(0.5, at)?;
        self.rest(0.16)?;
        self.hand.click(at)?;
        self.landing = Some((bench(|b| b.flow().marks().len()), 0.0));
        self.rest(0.3)?;
        for letter in text.chars() {
            self.hand.typed(&letter.to_string())?;
            self.rest(0.04)?;
        }
        Ok(())
    }

    /// One is written, and somebody is told. It begins when the words stand there, for whoever sees
    /// only that.
    fn one(&mut self) -> Result<(), String> {
        let sum = (SUM.0 - point(0.0, DOWN), SUM.1);
        self.write(sum)?;
        self.rest(1.0)?;
        self.films = true;
        self.rest(0.8)?;
        self.hand.enter()?;
        self.rest(1.6)?;
        self.send()?;
        self.rest(3.4)?;
        self.go(0.5, BELOW - point(0.0, DOWN))?;
        self.rest(0.4)?;
        self.begin()?;
        self.rest(0.3)?;
        self.write(sum)
    }

    /// Enter on "Tell Robin": the layer goes, and the picture sets off.
    fn send(&mut self) -> Result<(), String> {
        let (picture, from) = bench(|b| b.layer.part());
        let picture = picture.ok_or("nothing goes along")?;
        self.hand.enter()?;
        let said = [self.hand.answered(Answer::TakenAs("1".into()))?, self.hand.was_read()?];
        let drawn = |words: &String| {
            let window = app::notice_window(words, None, self.main);
            let content = window.contentView().ok_or("the notice is empty")?;
            content.layoutSubtreeIfNeeded();
            grounded(&content)
        };
        let words = [drawn(&said[0])?, drawn(&said[1])?];
        self.told = Some(Told { t: 0.0, picture, from, words });
        Ok(())
    }

    /// The pointer goes from number to number, and comes back to the first.
    fn three(&mut self) -> Result<(), String> {
        for one in [SUM, BUTTON, CUP] {
            self.write(one)?;
            self.hand.enter()?;
            self.rest(1.0)?;
        }
        self.go(0.4, BETWEEN)?;
        let tags = bench(|b| b.flow().view().tags);
        let on = |number: usize| {
            let tag = tags.iter().find(|tag| tag.number == number).ok_or("no such number")?;
            Ok::<_, String>(point(tag.place.x + 21.0, tag.place.y + 10.0))
        };
        self.go(0.4, on(1)?)?;
        self.rest(1.0)?;
        self.films = true;
        self.rest(0.6)?;
        for (way, next) in [(BELOW, 2), (LEFT, 3), (BETWEEN, 1)] {
            self.go(0.4, way)?;
            self.rest(0.3)?;
            self.go(0.4, on(next)?)?;
            self.rest(1.2)?;
        }
        Ok(())
    }

    /// The app's part of the short film: two things, two comments, and Robin is told. The times are
    /// the film's; nobody moves here, since the film has a pointer of its own.
    fn tell(&mut self) -> Result<(), String> {
        const TWO: [(Point, &str, [f64; 4]); 2] =
            [(SUM.0, SUM.1, [1.3, 0.055, 0.6, 0.0]), (BUTTON.0, "Bigger.", [1.5, 0.075, 0.5, 1.6])];
        self.films = true;
        for (at, text, [before, letter, after, end]) in TWO {
            let at = at - point(0.0, DOWN);
            self.pointer = at;
            self.rest(before)?;
            self.hand.click(at)?;
            self.landing = Some((bench(|b| b.flow().marks().len()), 0.0));
            self.rest(0.55)?;
            for one in text.chars() {
                self.hand.typed(&one.to_string())?;
                self.rest(letter)?;
            }
            self.rest(after)?;
            self.hand.enter()?;
            if end > 0.0 {
                self.rest(end)?;
            }
        }
        self.send()?;
        self.rest(2.3)
    }

    /// The picture that comes of it.
    fn told(&mut self) -> Result<(), String> {
        for (at, text) in [(SUM.0, SUM.1), (BUTTON.0, "Bigger.")] {
            self.hand.click(at)?;
            self.hand.typed(text)?;
            self.hand.enter()?;
        }
        let (frame, marks) = bench(|b| (b.layer.frame, b.flow().marks().to_vec()));
        let crop = marks::frame_of(&marks, marks::MARGIN, &frame);
        let origin = Origin { when: Some("24 December, 11:42"), program: Some("Browser") };
        let done = bench(|b| finish::render(&b.image, frame, &marks, crop, &origin));
        let png = done.ok_or("no picture is made")?.marked;
        std::io::stdout().write_all(&png).map_err(|e| e.to_string())
    }

    /// What the window server would show now.
    fn take(&mut self) -> Result<(), String> {
        let stage = bench(|b| b.layer.stage.clone());
        let (now, tags) = bench(|b| {
            let flow = b.flow();
            let view = flow.view();
            (view.note.map(|note| note.index), view.tags)
        });
        let place = |index: usize| {
            let tag = tags.iter().find(|tag| tag.number == index + 1);
            tag.map_or(NSRect::ZERO, |tag| rect(tag.place))
        };
        if now != self.open.map(|open| open.0) {
            if let Some((before, _)) = self.open {
                self.flying = Some((self.place, place(before), before + 1, 0.0));
            }
            self.open = now.map(|index| (index, 0.0));
        }
        if let Some((from, to, number, t)) = self.flying {
            stage.fly_at(from, to, number, t.min(CLOSE_TIME));
            self.flying = (t < CLOSE_TIME).then_some((from, to, number, t + self.step));
        }
        if let Some((which, t)) = self.landing {
            stage.size_number(which, number(t));
            self.landing = (t < NUMBER_TIME).then_some((which, t + self.step));
        }
        if let Some((index, t)) = self.open {
            self.place = stage.note().frame();
            motion::hold_open(stage.note(), middle(place(index)), t);
            self.open = Some((index, t + self.step));
        }
        let dark = ease(self.up, DIM_TIME);
        self.up += self.step;
        if self.films {
            let mut bytes = match self.told {
                Some(_) => self.page.clone(),
                None => self.cut_out(&through_layers(&stage, self.scale)?),
            };
            if dark < 1.0 {
                for (now, page) in bytes.iter_mut().zip(&self.page) {
                    let (new, old) = (f64::from(*now), f64::from(*page));
                    *now = (old + (new - old) * dark).round() as u8;
                }
            }
            if self.shows_pointer || self.cut == LOW_CUT {
                self.draw_over(&mut bytes, dark)?;
            }
            std::io::stdout().write_all(&bytes).map_err(|e| e.to_string())?;
        }
        if let Some(told) = &mut self.told {
            told.t += self.step;
        }
        Ok(())
    }

    /// The part that is filmed.
    fn cut_out(&self, all: &selftest::Pixels) -> Vec<u8> {
        let px = |points: f32| points as usize * self.scale;
        let mut bytes = Vec::with_capacity(px(self.cut.width) * px(self.cut.height) * 4);
        for row in 0..px(self.cut.height) {
            let from = ((px(self.cut.y) + row) * all.wide() + px(self.cut.x)) * 4;
            bytes.extend_from_slice(&all.bytes()[from..from + px(self.cut.width) * 4]);
        }
        bytes
    }

    /// What is not on the layer: the menu bar, and the pointer.
    fn draw_over(&self, bytes: &mut [u8], dark: f64) -> Result<(), String> {
        let size = NSSize::new(self.cut.width.into(), self.cut.height.into());
        let picture = bitmap_at(size, self.scale)?;
        // SAFETY: the bitmap has just this many pixels, of four bytes each, and outlives this.
        let drawn = unsafe { std::slice::from_raw_parts_mut(picture.bitmapData(), bytes.len()) };
        drawn.copy_from_slice(bytes);
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&picture);
        NSGraphicsContext::setCurrentContext(context.as_deref());
        // Here everything counts from the bottom.
        let (wide, high) = (f64::from(self.cut.width), f64::from(self.cut.height));
        if self.cut == LOW_CUT {
            menu_bar(self.told.as_ref(), dark, wide, high);
        }
        if let (Some(told), Some(context)) = (&self.told, &context) {
            told.draw(context, f64::from(self.cut.x), high);
        }
        if self.shows_pointer {
            let at = self.pointer - point(self.cut.x, self.cut.y);
            arrow(at.x.into(), high - f64::from(at.y));
        }
        NSGraphicsContext::setCurrentContext(None);
        bytes.copy_from_slice(drawn);
        Ok(())
    }
}

/// A plain one, dark as far as the screen under it is.
fn menu_bar(told: Option<&Told>, dark: f64, wide_all: f64, high: f64) {
    const CLOCK: &str = "Thu 24 Dec  11:42";
    let (bar, middle) = (area(0.0, high - BAR, wide_all, BAR), high - BAR / 2.0);
    flat(bar, 0xF8FAFA);
    let letters = font(13.0, Face::Plain);
    write(CLOCK, wide_all - 16.0 - wide(CLOCK, &letters), middle, &letters, 0x111111);
    let pose = told.map_or(Pose::default(), |told| telling(told.t));
    sign::image(pose).drawInRect(area(HAT - 9.0, middle - 12.0, 18.0, 24.0));
    if told.is_none() {
        color(DARK).colorWithAlphaComponent(DIM * dark).setFill();
        NSBezierPath::fillRect(bar);
    }
}

impl Told {
    /// The picture on its way into the hat, and the notice that hangs under it.
    fn draw(&self, context: &NSGraphicsContext, left: f64, high: f64) {
        if let Some(note) = telling(self.t).note {
            // As `Teller` finds it: the sign's picture is 24 high and stands in the middle.
            let hat = NSPoint::new(left + HAT, high - BAR / 2.0 + 12.0 - sign::UNDER_THE_HAT.y);
            let mut place = teller::on_the_way(self.from, hat, note);
            place.origin.x -= left;
            CGContext::draw_image(Some(&context.CGContext()), place, Some(&self.picture));
        }
        let now = WORDS.iter().position(|there| there.contains(&self.t));
        let Some(words) = now.map(|which| &self.words[which]) else { return };
        // macOS's bubble with its tip, which cannot be drawn without a window on the screen.
        let (size, top) = (words.size(), high - BAR - 10.0);
        let place = area(HAT - size.width / 2.0, top - size.height, size.width, size.height);
        let tip = NSBezierPath::bezierPath();
        tip.moveToPoint(NSPoint::new(HAT - 11.0, top - 1.0));
        tip.lineToPoint(NSPoint::new(HAT, top + 9.0));
        tip.lineToPoint(NSPoint::new(HAT + 11.0, top - 1.0));
        color(look::CARD).setFill();
        tip.fill();
        context.saveGraphicsState();
        round(place, 10.0).addClip();
        words.drawInRect(place);
        context.restoreGraphicsState();
    }
}

/// A pointer of our own, with its tip here.
fn arrow(x: f64, y: f64) {
    const SHAPE: [(f64, f64); 7] =
        [(0.0, 0.0), (0.0, 16.4), (4.1, 12.7), (6.8, 18.8), (9.6, 17.6), (6.9, 11.6), (12.4, 11.6)];
    let path = NSBezierPath::bezierPath();
    for (i, (across, down)) in SHAPE.into_iter().enumerate() {
        let at = NSPoint::new(x + across, y - down);
        if i == 0 { path.moveToPoint(at) } else { path.lineToPoint(at) }
    }
    path.closePath();
    path.setLineWidth(2.4);
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    look::color(0xFFFFFF).setStroke();
    path.stroke();
    look::color(0x111111).setFill();
    path.fill();
}

pub fn run(scene: &str, file: &Path, main: MainThreadMarker) -> Result<(), String> {
    // The notice asks the app, and that looks into the person's folder: here into an empty one.
    // SAFETY: no other thread runs yet.
    unsafe { std::env::set_var("HOME", "/var/empty") };
    let (video, low) = (scene == "tell", scene == "write" || scene == "tell");
    let hand = selftest::hand(file, low.then_some(LOW), main)?;
    let mut camera = Camera {
        hand: &hand,
        main,
        cut: if low { LOW_CUT } else { CUT },
        pointer: if low { BELOW - point(0.0, DOWN) } else { BELOW },
        open: None,
        place: NSRect::ZERO,
        flying: None,
        landing: None,
        films: false,
        step: if video { 1.0 / 60.0 } else { STEP },
        scale: bench(|b| b.layer.frame.scale) as usize,
        shows_pointer: !video,
        page: Vec::new(),
        up: 0.0,
        told: None,
    };
    camera.begin()?;
    match scene {
        "write" => camera.one(),
        "hover" => camera.three(),
        "tell" => camera.tell(),
        "told" => camera.told(),
        _ => Err(format!("there is no scene {scene}, only write, hover, tell and told")),
    }
}

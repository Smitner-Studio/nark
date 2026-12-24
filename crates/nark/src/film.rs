//! `nark --film FILE.png`: how the comments move, as raw pictures on standard output, 120 for each
//! second, RGBA, 1600 by 1000. It is made step by step with no window on the screen, so it shows
//! every step, however busy the machine is. FILE.png is crates/nark/test/page.png.

use crate::layer::middle;
use crate::motion;
use crate::paint::{area, rect};
use crate::selftest::{self, Hand, THREE, bench, bitmap, feed, through_layers};
use flow::Input;
use flow::motion::{CLOSE_TIME, NUMBER_TIME, number};
use marks::{Point, Rect, point};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSCursor, NSGraphicsContext};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::io::Write;
use std::path::Path;

const STEP: f64 = 1.0 / 120.0;
const SCALE: usize = 2;
/// The part of the page that is filmed, in points.
const CUT: Rect = Rect { x: 560.0, y: 120.0, width: 800.0, height: 500.0 };

/// A comment on its way into its number: from where, to where, which, and for how long.
type Flying = (NSRect, NSRect, usize, f64);

struct Camera<'a> {
    hand: &'a Hand,
    pointer: Point,
    /// The comment that is open, and since when.
    open: Option<(usize, f64)>,
    place: NSRect,
    flying: Option<Flying>,
    landing: Option<(usize, f64)>,
}

impl Camera<'_> {
    /// Let `seconds` go by, with the pointer on its way to `to`.
    fn go(&mut self, seconds: f64, to: Point) -> Result<(), String> {
        let (from, steps) = (self.pointer, (seconds / STEP).round().max(1.0));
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

    fn draw(&mut self, (place, text): &(Rect, &str)) -> Result<(), String> {
        let (from, to) =
            (point(place.x, place.y), point(place.x + place.width, place.y + place.height));
        self.go(0.4, from)?;
        self.hand.press(from)?;
        for step in 1..=40_u8 {
            self.pointer = from + (to - from) * (f32::from(step) / 40.0);
            self.hand.pull(self.pointer)?;
            self.take()?;
        }
        self.hand.let_go(to)?;
        let count = bench(|b| b.flow.marks().len());
        self.landing = Some((count, 0.0));
        self.rest(0.35)?;
        for letter in text.chars() {
            self.hand.typed(&letter.to_string())?;
            self.rest(0.025)?;
        }
        self.rest(0.3)
    }

    /// What the window server would show now.
    fn take(&mut self) -> Result<(), String> {
        let stage = bench(|b| b.layer.stage.clone());
        let (now, tags) = bench(|b| {
            let view = b.flow.view();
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
            self.flying = (t < CLOSE_TIME).then_some((from, to, number, t + STEP));
        }
        if let Some((which, t)) = self.landing {
            stage.size_number(which, number(t));
            self.landing = (t < NUMBER_TIME).then_some((which, t + STEP));
        }
        if let Some((index, t)) = self.open {
            self.place = stage.note().frame();
            motion::hold_open(stage.note(), middle(place(index)), t);
            self.open = Some((index, t + STEP));
        }
        self.develop(&through_layers(&stage, SCALE)?)
    }

    fn develop(&self, all: &selftest::Pixels) -> Result<(), String> {
        let px = |points: f32| points as usize * SCALE;
        let (wide, high) = (px(CUT.width) * 4, px(CUT.height));
        let picture = bitmap(NSSize::new(CUT.width.into(), CUT.height.into()))?;
        // SAFETY: the bitmap has just this many pixels, of four bytes each, and outlives this.
        let bytes = unsafe { std::slice::from_raw_parts_mut(picture.bitmapData(), wide * high) };
        for (row, line) in bytes.chunks_exact_mut(wide).enumerate() {
            let from = ((px(CUT.y) + row) * all.wide() + px(CUT.x)) * 4;
            line.copy_from_slice(&all.bytes()[from..from + wide]);
        }
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&picture);
        NSGraphicsContext::setCurrentContext(context.as_deref());
        let (cursor, at) = (NSCursor::arrowCursor(), self.pointer);
        let (image, tip) = (cursor.image(), cursor.hotSpot());
        let size = image.size();
        let left = f64::from(at.x - CUT.x) - tip.x;
        // Here everything counts from the bottom.
        let bottom = f64::from(CUT.y + CUT.height - at.y) + tip.y - size.height;
        image.drawInRect(area(left, bottom, size.width, size.height));
        NSGraphicsContext::setCurrentContext(None);
        std::io::stdout().write_all(bytes).map_err(|e| e.to_string())
    }
}

pub fn run(file: &Path, main: MainThreadMarker) -> Result<(), String> {
    let hand = selftest::hand(file, main)?;
    hand.key_down();
    hand.picture_comes();
    let place = NSRect::new(NSPoint::ZERO, NSSize::ZERO);
    let (hand, pointer) = (&hand, point(700.0, 420.0));
    let mut camera = Camera { hand, pointer, open: None, place, flying: None, landing: None };
    camera.rest(0.3)?;
    for one in &THREE[1..] {
        camera.draw(one)?;
        hand.enter()?;
        camera.rest(1.0)?;
    }
    let aside = point(700.0, 420.0);
    camera.go(0.5, aside)?;
    camera.rest(0.7)?;
    let tags = bench(|b| b.flow.view().tags);
    for tag in [1, 2, 1] {
        let place = tags.iter().find(|t| t.number == tag).ok_or("no such number")?.place;
        // Its right end, where it once slipped away from the pointer.
        camera.go(0.35, point(place.x + place.width - 3.0, place.y + 12.0))?;
        camera.rest(0.8)?;
        camera.go(0.3, aside)?;
        camera.rest(0.6)?;
    }
    Ok(())
}

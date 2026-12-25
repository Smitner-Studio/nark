//! A walk through every state of the layer, for the self-test. After each step the sheet with the
//! regions is painted as on a screen, only the parts the app asks for and over what was there, and
//! must look as if painted afresh. The other sheets are asked for a second time and must not change
//! either. From each state a cut-out goes into a picture, twice the size, for whoever looks at it.

use crate::layer::Stage;
use crate::paint::area;
use crate::selftest::{Hand, bench, bitmap, feed, save, through_layers};
use flow::Input;
use marks::{Point, Rect, point};
use objc2::rc::Retained;
use objc2_app_kit::{
    NSEventModifierFlags, NSGraphicsContext, NSStandardKeyBindingResponding, NSTextInputClient,
    NSTextView, NSView,
};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSRange, NSRect, NSSize};
use std::path::Path;

/// Where the edge of a part crosses a round corner, macOS paints it this much of 255 off at most.
/// Nobody sees that.
const SHADE: u8 = 3;
/// Pixels to a point, in each direction.
const SCALE: usize = 2;
/// A cut-out in points, and how many stand beside and under each other in one picture.
const CUT: (usize, usize) = (420, 200);
const SHEET: (usize, usize) = (3, 5);

/// A sheet that is painted bit by bit.
struct Patchwork {
    wide: usize,
    high: usize,
    // The context writes in here, so it goes first.
    context: CFRetained<CGContext>,
    bytes: Box<[u8]>,
}

impl Patchwork {
    fn new(size: NSSize) -> Result<Patchwork, String> {
        let (wide, high) = (size.width as usize * SCALE, size.height as usize * SCALE);
        let mut bytes = vec![0_u8; wide * high * 4].into_boxed_slice();
        // SAFETY: the memory has the size that is named, does not move, and outlives the context.
        let context = unsafe {
            let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).ok_or("no colours")?;
            CGBitmapContextCreate(
                bytes.as_mut_ptr().cast(),
                wide,
                high,
                8,
                wide * 4,
                Some(&space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }
        .ok_or("no bitmap")?;
        CGContext::translate_ctm(Some(&context), 0.0, high as f64);
        CGContext::scale_ctm(Some(&context), SCALE as f64, -(SCALE as f64));
        Ok(Patchwork { wide, high, context, bytes })
    }

    /// What AppKit does with a part that is no longer right.
    fn paint(&self, stage: &Stage, part: NSRect) {
        let (low, high) = (part.origin, part.size);
        let whole = |v: f64| (v * SCALE as f64) / SCALE as f64;
        let (x, y) = (whole(low.x).floor(), whole(low.y).floor());
        let (right, bottom) = ((low.x + high.width).ceil(), (low.y + high.height).ceil());
        let part = area(x, y, right - x, bottom - y);
        let cg = Some(&*self.context);
        let context = NSGraphicsContext::graphicsContextWithCGContext_flipped(&self.context, true);
        NSGraphicsContext::setCurrentContext(Some(&context));
        CGContext::save_g_state(cg);
        CGContext::clip_to_rect(cg, part);
        CGContext::clear_rect(cg, part);
        stage.draw_ink(part);
        CGContext::restore_g_state(cg);
        NSGraphicsContext::setCurrentContext(None);
    }
}

/// The box in points around all that differs by more than `shade`.
fn difference(a: &[u8], b: &[u8], wide: usize, shade: u8) -> Option<Rect> {
    let mut found: Option<(usize, usize, usize, usize)> = None;
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        if a != b && a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > shade) {
            let (x, y) = (i % wide, i / wide);
            found = Some(
                found.map_or((x, y, x, y), |(l, t, r, b)| (l.min(x), t.min(y), r.max(x), b.max(y))),
            );
        }
    }
    let points = |px: usize| px as f32 / SCALE as f32;
    found.map(|(l, t, r, b)| Rect {
        x: points(l),
        y: points(t),
        width: points(r + 1 - l),
        height: points(b + 1 - t),
    })
}

struct Walk {
    stage: Retained<Stage>,
    ink: Patchwork,
    steps: usize,
    wrong: Vec<String>,
    /// The cut-outs, row by row.
    cuts: Vec<Vec<u8>>,
    names: Vec<String>,
}

impl Walk {
    /// Look at the state after a step, when all has come to rest.
    fn look(&mut self, name: &str, at: Point) -> Result<(), String> {
        bench(|b| b.layer.stop_for(&Input::Escape));
        self.look_moving(name, at)
    }

    /// In the middle of a movement. `at` is the middle of the cut-out.
    fn look_moving(&mut self, name: &str, at: Point) -> Result<(), String> {
        self.steps += 1;
        for part in self.stage.asked() {
            self.ink.paint(&self.stage, part);
        }
        let fresh = Patchwork::new(self.stage.bounds().size)?;
        fresh.paint(&self.stage, self.stage.bounds());
        if let Some(r) = difference(&self.ink.bytes, &fresh.bytes, self.ink.wide, SHADE) {
            let off = self.ink.bytes.iter().zip(&fresh.bytes).map(|(a, b)| a.abs_diff(*b)).max();
            self.wrong.push(format!("{name}: the regions, at {r:?}, by {off:?}"));
            // The next step is judged by itself.
            self.ink = fresh;
        }
        let stage: &NSView = &self.stage;
        let before = through_layers(stage, SCALE)?;
        fn again(view: &NSView) {
            view.setNeedsDisplay(true);
            view.subviews().iter().for_each(|view| again(&view));
        }
        again(stage);
        let after = through_layers(stage, SCALE)?;
        if let Some(r) = difference(before.bytes(), after.bytes(), self.ink.wide, 0) {
            self.wrong.push(format!("{name}: a sheet, at {r:?}"));
        }
        self.cut(after.bytes(), at);
        self.names.push(name.to_owned());
        Ok(())
    }

    fn cut(&mut self, bytes: &[u8], at: Point) {
        let (wide, high) = (CUT.0 * SCALE, CUT.1 * SCALE);
        let start = |middle: f32, size: usize, all: usize| {
            ((middle.max(0.0) as usize * SCALE).saturating_sub(size / 2)).min(all - size)
        };
        let (x, y) = (start(at.x, wide, self.ink.wide), start(at.y, high, self.ink.high));
        let row = |y: usize| {
            let from = (y * self.ink.wide + x) * 4;
            bytes[from..from + wide * 4].iter().copied()
        };
        let cut = (y..y + high).flat_map(row).collect();
        self.cuts.push(cut);
    }

    /// The cut-outs as pictures.
    fn save(&self, out: &Path) -> Result<(), String> {
        let (wide, high) = (CUT.0 * SCALE, CUT.1 * SCALE);
        const GAP: usize = 12;
        for (n, cuts) in self.cuts.chunks(SHEET.0 * SHEET.1).enumerate() {
            let size = ((wide + GAP) * SHEET.0, (high + GAP) * cuts.len().div_ceil(SHEET.0));
            let points = |px: usize| (px / 2) as f64;
            let rep = bitmap(NSSize::new(points(size.0), points(size.1)))?;
            // SAFETY: the bitmap has just this many pixels, of four bytes each.
            let all =
                unsafe { std::slice::from_raw_parts_mut(rep.bitmapData(), size.0 * size.1 * 4) };
            all.as_chunks_mut::<4>().0.fill([255, 0, 160, 255]);
            for (i, cut) in cuts.iter().enumerate() {
                let (x, y) = ((i % SHEET.0) * (wide + GAP), (i / SHEET.0) * (high + GAP));
                for (row, bytes) in cut.chunks_exact(wide * 4).enumerate() {
                    let from = ((y + row) * size.0 + x) * 4;
                    all[from..from + wide * 4].copy_from_slice(bytes);
                }
            }
            save(&rep, &out.join(format!("walk-{}.png", n + 1)))?;
        }
        let names = self.names.chunks(SHEET.0 * SHEET.1).enumerate().map(|(n, names)| {
            format!(
                "walk-{}.png, from the upper left, {} in a row:\n{}\n",
                n + 1,
                SHEET.0,
                names.join("\n")
            )
        });
        std::fs::write(out.join("walk.txt"), names.collect::<Vec<_>>().join("\n"))
            .map_err(|e| e.to_string())
    }
}

fn middle(r: Rect) -> Point {
    point(r.x + r.width / 2.0, r.y + r.height / 2.0)
}

pub fn walk(hand: &Hand, out: &Path) -> Result<usize, String> {
    let stage = bench(|b| b.layer.stage.clone());
    let ink = Patchwork::new(stage.bounds().size)?;
    let (steps, wrong, cuts, names) = (0, Vec::new(), Vec::new(), Vec::new());
    let mut walk = Walk { stage, ink, steps, wrong, cuts, names };
    walk.stage.asked();
    hand.key_down();
    let centre = point(800.0, 900.0);
    walk.look("the key", centre)?;
    hand.picture_comes();
    walk.look("the picture", centre)?;

    // One region through its whole life.
    let one = Rect { x: 500.0, y: 400.0, width: 260.0, height: 70.0 };
    let (at, low, end) =
        (point(620.0, 430.0), point(one.x, one.y), point(one.x + one.width, one.y + one.height));
    hand.press(low)?;
    hand.pull(point(600.0, 430.0))?;
    walk.look("drawing", at)?;
    hand.pull(end)?;
    walk.look("drawing on", at)?;
    hand.let_go(end)?;
    bench(|b| b.layer.stop_for(&Input::Escape));
    walk.stage.size_number(1, flow::motion::number(0.0));
    walk.look_moving("open, the number still small", at)?;
    walk.stage.size_number(1, flow::motion::number(0.07));
    walk.look_moving("open, the number at its largest", at)?;
    walk.stage.size_number(1, 1.0);
    walk.look("open and empty", at)?;
    hand.typed("Words")?;
    walk.look("typing", at)?;
    hand.typed(" that go on and on until there is no more room in the first line")?;
    walk.look("two lines", at)?;
    let open = walk.stage.note().frame();
    let words = through_layers(&walk.stage, SCALE)?;
    hand.enter()?;
    walk.look_moving("closing", at)?;
    // At first its picture lies just where the comment was, and must look the same.
    let closing = through_layers(&walk.stage, SCALE)?;
    for y in [open.origin.y + 3.0, open.origin.y + open.size.height - 4.0] {
        let place = point((open.origin.x + 100.0) as f32, y as f32);
        if words.at(place) != closing.at(place) {
            let (was, is) = (words.at(place), closing.at(place));
            walk.wrong.push(format!("closing: the comment changes its colour, {was:?} to {is:?}"));
        }
    }
    walk.look("closed", at)?;
    let off = point(100.0, 900.0);
    feed(Input::Hover(Some(off)));
    let tag = |n: usize| {
        let tags = bench(|b| b.flow().view().tags);
        tags.iter().find(|tag| tag.number == n).map(|tag| tag.place).ok_or("no such number")
    };
    for round in 0..2 {
        feed(Input::Hover(Some(middle(tag(1)?))));
        walk.look(if round == 0 { "hover on the number" } else { "and in again" }, at)?;
        feed(Input::Hover(Some(off)));
        walk.look(if round == 0 { "out of it" } else { "and out again" }, at)?;
    }
    feed(Input::Hover(Some(middle(one))));
    walk.look("hover on the region", at)?;
    hand.click(middle(tag(1)?))?;
    walk.look("open again", at)?;
    // The pointer in and out while the number still moves.
    walk.stage.size_number(1, 0.8);
    feed(Input::Hover(Some(off)));
    feed(Input::Hover(Some(middle(one))));
    walk.look_moving("the pointer in and out mid-movement", at)?;
    walk.stage.size_number(1, 1.0);
    hand.enter()?;
    feed(Input::Hover(Some(off)));

    // Two that touch, and one over both.
    let two = Rect { x: 500.0, y: 474.0, width: 260.0, height: 60.0 };
    let over = Rect { x: 700.0, y: 440.0, width: 120.0, height: 60.0 };
    let near = point(680.0, 460.0);
    hand.mark_over(two, "The second")?;
    walk.look("one below that touches it, open", near)?;
    hand.enter()?;
    walk.look("both closed", near)?;
    hand.mark_over(over, "Over both")?;
    walk.look("one over both, open", near)?;
    hand.enter()?;
    feed(Input::Hover(Some(off)));
    walk.look("all three closed", near)?;
    for n in [1, 2, 3, 1] {
        feed(Input::Hover(Some(middle(tag(n)?))));
        walk.look(&format!("from number to number: {n}"), near)?;
    }
    feed(Input::Hover(Some(off)));
    hand.key("\t", 48, NSEventModifierFlags::empty())?;
    walk.look("the names are open", point(1400.0, 800.0))?;
    hand.typed("stu")?;
    walk.look("a name is looked for", point(1400.0, 800.0))?;
    feed(Input::Escape);
    walk.look("the names are closed", point(1400.0, 800.0))?;
    feed(Input::Hover(Some(middle(tag(2)?))));
    hand.key("\u{7f}", 51, NSEventModifierFlags::empty())?;
    walk.look("the second is taken away", near)?;
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    walk.look("and back", near)?;
    hand.drag(middle(two), middle(two) + point(-140.0, 60.0))?;
    walk.look("moved", near)?;
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    walk.look("and moved back", near)?;

    // At each edge of the screen and in each corner, open and closed; the button makes way.
    let edges = [
        ("upper left corner", Rect { x: 0.0, y: 0.0, width: 200.0, height: 60.0 }),
        ("upper edge", Rect { x: 700.0, y: 0.0, width: 200.0, height: 60.0 }),
        ("just under the upper edge", Rect { x: 1000.0, y: 18.0, width: 160.0, height: 60.0 }),
        ("upper right corner", Rect { x: 1400.0, y: 0.0, width: 200.0, height: 60.0 }),
        ("left edge, thin", Rect { x: 0.0, y: 660.0, width: 240.0, height: 32.0 }),
        ("right edge, narrow", Rect { x: 1580.0, y: 300.0, width: 20.0, height: 90.0 }),
        ("lower left corner, the tenth", Rect { x: 0.0, y: 930.0, width: 200.0, height: 70.0 }),
    ];
    for (n, (name, place)) in (4..).zip(edges) {
        hand.mark(&(place, "At the edge"))?;
        walk.look(&format!("{name}, open"), middle(place))?;
        hand.enter()?;
        feed(Input::Hover(Some(point(400.0, 800.0))));
        walk.look(&format!("{name}, closed"), middle(place))?;
        feed(Input::Hover(Some(middle(tag(n)?))));
        walk.look(&format!("{name}, hover"), middle(place))?;
        feed(Input::Hover(Some(point(400.0, 800.0))));
    }
    let under = Rect { x: 1300.0, y: 900.0, width: 240.0, height: 70.0 };
    let there = point(1420.0, 880.0);
    hand.press(point(under.x, under.y))?;
    hand.pull(point(1400.0, 940.0))?;
    walk.look("under the button, which steps up", there)?;
    hand.let_go(point(under.x + under.width, under.y + under.height))?;
    hand.typed("Under the button")?;
    walk.look("under the button, open", there)?;
    hand.enter()?;
    walk.look("under the button, closed", there)?;
    feed(Input::ForgetProgram);
    walk.look("the name is hidden", there)?;

    // The whole screen, and many words at the end of what fits.
    feed(Input::Hover(Some(point(400.0, 800.0))));
    hand.key("W", 13, NSEventModifierFlags::empty())?;
    walk.look("the whole screen, open", point(1400.0, 700.0))?;
    hand.enter()?;
    walk.look("the whole screen, closed", point(100.0, 60.0))?;
    feed(Input::Hover(Some(middle(tag(12)?))));
    walk.look("the whole screen, hover", point(100.0, 60.0))?;
    hand.leave()?;
    walk.save(out)?;
    if walk.wrong.is_empty() {
        return Ok(walk.steps);
    }
    Err(format!(
        "{} of {} states are not painted right:\n{}",
        walk.wrong.len(),
        walk.steps,
        walk.wrong.join("\n")
    ))
}

/// Where the cursor stands: its box in the window.
fn cursor(writer: &NSTextView) -> NSRect {
    // SAFETY: no actual range is asked for.
    let on_screen = unsafe {
        NSTextInputClient::firstRectForCharacterRange_actualRange(
            writer,
            NSRange::new(0, 0),
            std::ptr::null_mut(),
        )
    };
    writer.window().map_or(on_screen, |window| window.convertRectFromScreen(on_screen))
}

/// In an empty field the cursor stands just where it stands before the first letter.
pub fn cursors(hand: &Hand) -> Result<(), String> {
    let mut wrong = Vec::new();
    let mut check = |name: &str, letter: &str| -> Result<(), String> {
        let writer = hand.writer()?;
        let empty = cursor(&writer);
        hand.typed(letter)?;
        let before_letter = cursor(&*hand.writer()?);
        let same = |a: f64, b: f64| (a - b).abs() < 0.01;
        let top = |r: NSRect| r.origin.y + r.size.height;
        if !same(empty.origin.x, before_letter.origin.x)
            || !same(top(empty), top(before_letter))
            || !same(empty.size.height, before_letter.size.height)
        {
            wrong.push(format!("{name}: {empty:?} in the empty field, then {before_letter:?}"));
        }
        Ok(())
    };
    hand.key_down();
    hand.picture_comes();
    hand.mark(&(Rect { x: 500.0, y: 400.0, width: 260.0, height: 70.0 }, ""))?;
    check("a new comment", "H")?;
    let clear = || -> Result<(), String> {
        let writer = hand.writer()?;
        // SAFETY: AppKit's own editing commands.
        unsafe {
            writer.selectAll(None);
            writer.deleteBackward(None);
        }
        Ok(())
    };
    clear()?;
    check("all deleted", "H")?;
    clear()?;
    check("all deleted, then a paste of a line", "Hello there")?;
    hand.key("z", 6, NSEventModifierFlags::Command)?;
    check("after a step back", "H")?;
    hand.enter()?;
    hand.key("\t", 48, NSEventModifierFlags::empty())?;
    check("the names", "s")?;
    clear()?;
    check("the names, all deleted", "s")?;
    feed(Input::Escape);
    feed(Input::Letters(String::new()));
    check("the whole screen, before a paste", "Hello")?;
    hand.leave()?;
    if wrong.is_empty() { Ok(()) } else { Err(format!("the cursor jumps:\n{}", wrong.join("\n"))) }
}

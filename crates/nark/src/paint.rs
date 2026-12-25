//! Drawing with AppKit: the shapes of `marks`, words, and the row of keys.

use crate::look::{self, Face, color};
use marks::{Point, Rect, Shape, lines_outlines, text_outlines};
use objc2::rc::Retained;
use objc2_app_kit::{NSBezierPath, NSFont, NSGraphicsContext, NSStringDrawing, NSView};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGContext, CGImage,
    CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

const KEY: f64 = 28.0;
const LETTERS: f64 = 14.0;

pub fn area(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

pub fn rect(r: Rect) -> NSRect {
    area(r.x.into(), r.y.into(), r.width.into(), r.height.into())
}

pub fn grown(r: NSRect, by: f64) -> NSRect {
    area(r.origin.x - by, r.origin.y - by, r.size.width + 2.0 * by, r.size.height + 2.0 * by)
}

pub fn inside(r: NSRect, at: NSPoint) -> bool {
    (r.origin.x..r.origin.x + r.size.width).contains(&at.x)
        && (r.origin.y..r.origin.y + r.size.height).contains(&at.y)
}

pub fn meet(a: NSRect, b: NSRect) -> bool {
    a.origin.x < b.origin.x + b.size.width
        && b.origin.x < a.origin.x + a.size.width
        && a.origin.y < b.origin.y + b.size.height
        && b.origin.y < a.origin.y + a.size.height
}

/// The box around both.
pub fn both(a: NSRect, b: NSRect) -> NSRect {
    let (x, y) = (a.origin.x.min(b.origin.x), a.origin.y.min(b.origin.y));
    let right = (a.origin.x + a.size.width).max(b.origin.x + b.size.width);
    let bottom = (a.origin.y + a.size.height).max(b.origin.y + b.size.height);
    area(x, y, right - x, bottom - y)
}

/// Where `shape` can leave a trace.
pub fn reach(shape: &Shape) -> NSRect {
    let around = |points: &mut dyn Iterator<Item = Point>| {
        let mut low = NSPoint::new(f64::MAX, f64::MAX);
        let mut high = NSPoint::new(f64::MIN, f64::MIN);
        for p in points {
            let (x, y) = (f64::from(p.x), f64::from(p.y));
            low = NSPoint::new(low.x.min(x), low.y.min(y));
            high = NSPoint::new(high.x.max(x), high.y.max(y));
        }
        if low.x > high.x {
            return NSRect::ZERO;
        }
        area(low.x, low.y, high.x - low.x, high.y - low.y)
    };
    let reach = match shape {
        Shape::Fill { outline, .. } => around(&mut outline.iter().copied()),
        Shape::Text { centre, size, text, .. } => {
            around(&mut text_outlines(*centre, *size, text).into_iter().flatten())
        }
        Shape::Lines { at, line_height, width, lines, .. } => {
            rect(Rect { x: at.x, y: at.y, width: *width, height: line_height * lines.len() as f32 })
        }
        Shape::Frame { rect: r, width, .. } => grown(rect(*r), f64::from(*width)),
        Shape::Block { rect: r, .. } => rect(*r),
    };
    grown(reach, 2.0)
}

pub fn shape(shape: &Shape) {
    match shape {
        Shape::Fill { outline, color } => fill(std::slice::from_ref(outline), *color),
        Shape::Text { centre, size, text, color } => {
            fill(&text_outlines(*centre, *size, text), *color);
        }
        Shape::Lines { at, size, line_height, lines, color, .. } => {
            fill(&lines_outlines(*at, *size, *line_height, lines), *color);
        }
        Shape::Frame { rect: r, radius, width, color: rgb } => {
            let radius = f64::from(*radius).min(f64::from(r.width.min(r.height)) / 2.0);
            let path = round(rect(*r), radius);
            path.setLineWidth(f64::from(*width));
            color(*rgb).setStroke();
            path.stroke();
        }
        Shape::Block { rect: r, color } => flat(rect(*r), *color),
    }
}

/// All that a number may cover, also while it is a little larger than at rest.
pub fn reach_of_tag(tag: &flow::Tag) -> NSRect {
    let r = rect(tag.place);
    grown(r, 2.0 + r.size.width * 0.05)
}

/// The same while it swings.
pub fn swing_of_tag(tag: &flow::Tag) -> NSRect {
    let r = rect(tag.place);
    let more = (r.size.width * flow::motion::ACROSS / 2.0).max(2.0) + flow::motion::PUSH;
    grown(r, more.ceil())
}

/// How a number is drawn while it moves: its size in each direction, and how far its upper left
/// corner is from its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub size: (f64, f64),
    pub shift: (f64, f64),
}

impl Pose {
    pub const REST: Pose = Pose { size: (1.0, 1.0), shift: (0.0, 0.0) };
}

/// A number on the edge of its region, with a small sign if there are words behind it.
pub fn tag(tag: &flow::Tag, pose: Pose) {
    let Some(context) = NSGraphicsContext::currentContext() else { return };
    let context = context.CGContext();
    let cg = Some(&*context);
    let r = rect(tag.place);
    let (ground, ink) =
        if tag.active { (look::ACCENT, look::PAGE) } else { (look::PAGE, look::HEAD) };
    CGContext::save_g_state(cg);
    CGContext::translate_ctm(cg, r.origin.x + pose.shift.0, r.origin.y + pose.shift.1);
    CGContext::scale_ctm(cg, pose.size.0, pose.size.1);
    plate(area(0.0, 0.0, r.size.width, r.size.height), 6.0, ground, look::PAGE);
    let (number, bold) = (tag.number.to_string(), look::font(16.0, Face::Strong));
    // Digits and sign are one group in the middle.
    let digits = wide(&number, &bold);
    let sign = if tag.signed { f64::from(flow::place::SIGN) + 6.0 } else { 0.0 };
    let left = ((r.size.width - sign - digits) / 2.0 * 2.0).round() / 2.0;
    write(&number, left, r.size.height / 2.0, &bold, ink);
    if tag.signed {
        // A speech bubble of 15 by 13.4, whose tail hangs at the left.
        let zoom = f64::from(flow::place::SIGN) / 15.0;
        CGContext::translate_ctm(cg, left + digits + 6.0, 8.0);
        CGContext::scale_ctm(cg, zoom, zoom);
        color(ink).setFill();
        round(area(0.0, 0.0, 15.0, 9.9), 1.8).fill();
        let tail = NSBezierPath::bezierPath();
        tail.moveToPoint(NSPoint::new(3.4, 9.0));
        tail.lineToPoint(NSPoint::new(3.4, 13.4));
        tail.lineToPoint(NSPoint::new(7.6, 9.0));
        tail.closePath();
        tail.fill();
    }
    CGContext::restore_g_state(cg);
}

/// Clear, and as large as this in pixels.
pub fn sheet(width: usize, height: usize) -> Option<CFRetained<CGContext>> {
    // SAFETY: a constant string of the system, and the context makes its own memory.
    unsafe {
        let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB))?;
        CGBitmapContextCreate(
            std::ptr::null_mut(),
            width,
            height,
            8,
            0,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
}

/// What a view shows now, as a picture in the very same colours: the picture AppKit makes by itself
/// has those of the screen, and is a shade off.
pub fn picture_of(view: &NSView) -> Option<Retained<CGImage>> {
    picture_at(view, view.window().map_or(2.0, |window| window.backingScaleFactor()))
}

/// The same with so many pixels to a point.
pub fn picture_at(view: &NSView, scale: f64) -> Option<Retained<CGImage>> {
    let size = view.bounds().size;
    let px = |side: f64| (side * scale).ceil().max(1.0) as usize;
    let context = sheet(px(size.width), px(size.height))?;
    CGContext::scale_ctm(Some(&context), scale, scale);
    let into = NSGraphicsContext::graphicsContextWithCGContext_flipped(&context, false);
    view.displayRectIgnoringOpacity_inContext(view.bounds(), &into);
    CGBitmapContextCreateImage(Some(&context)).map(Into::into)
}

pub fn flat(r: NSRect, rgb: u32) {
    color(rgb).setFill();
    NSBezierPath::fillRect(r);
}

/// All contours as one path, with the non-zero rule: the inner ones are holes.
fn fill(contours: &[Vec<Point>], rgb: u32) {
    let Some(context) = NSGraphicsContext::currentContext() else { return };
    let context = context.CGContext();
    let cg = Some(&*context);
    color(rgb).setFill();
    CGContext::begin_path(cg);
    for contour in contours {
        for (i, p) in contour.iter().enumerate() {
            let (x, y) = (f64::from(p.x), f64::from(p.y));
            if i == 0 {
                CGContext::move_to_point(cg, x, y);
            } else {
                CGContext::add_line_to_point(cg, x, y);
            }
        }
        CGContext::close_path(cg);
    }
    CGContext::fill_path(cg);
}

pub fn round(r: NSRect, radius: f64) -> Retained<NSBezierPath> {
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, radius, radius)
}

/// A plate with an edge.
pub fn plate(r: NSRect, radius: f64, inside: u32, edge: u32) {
    let path = round(grown(r, -0.5), radius);
    color(inside).setFill();
    path.fill();
    color(edge).setStroke();
    path.stroke();
}

pub fn wide(text: &str, font: &NSFont) -> f64 {
    let letters = look::letters(font, look::HEAD);
    // SAFETY: the letters are a font and a colour under their own names.
    unsafe { NSString::from_str(text).sizeWithAttributes(Some(&letters)) }.width.ceil()
}

/// `text` in one line, its middle at the height `middle`.
pub fn write(text: &str, x: f64, middle: f64, font: &NSFont, rgb: u32) {
    let letters = look::letters(font, rgb);
    let text = NSString::from_str(text);
    // SAFETY: the letters are a font and a colour under their own names.
    unsafe {
        let high = text.sizeWithAttributes(Some(&letters)).height;
        text.drawAtPoint_withAttributes(NSPoint::new(x, middle - high / 2.0), Some(&letters));
    }
}

/// `text` cut to `most` points, with an ellipsis where something is missing.
pub fn cut(text: &str, most: f64, font: &NSFont) -> String {
    if wide(text, font) <= most {
        return text.to_owned();
    }
    // Nothing longer than this fits, and measuring a whole essay letter by letter is slow.
    let mut short: String = text.chars().take(most as usize / 3).collect();
    while !short.is_empty() && wide(&format!("{short}…"), font) > most {
        short.pop();
    }
    short + "…"
}

/// The cap, what it does, and whether it is the one that matters most.
pub type Key<'a> = (&'a str, &'a str, bool);

fn cap(name: &str) -> f64 {
    (wide(name, &look::font(LETTERS, Face::Strong)) + 18.0).max(KEY)
}

const GAP: f64 = 24.0;

pub fn keys_wide(keys: &[Key]) -> f64 {
    let one =
        |(name, does, _): &Key| cap(name) + 8.0 + wide(does, &look::font(LETTERS, Face::Plain));
    keys.iter().map(one).sum::<f64>() + GAP * keys.len().saturating_sub(1) as f64
}

/// Key caps with what they do, from `left` on.
pub fn keys(keys: &[Key], mut left: f64, middle: f64) {
    let (bold, plain) = (look::font(LETTERS, Face::Strong), look::font(LETTERS, Face::Plain));
    for &(name, does, on) in keys {
        let width = cap(name);
        let (inside, edge, ink) = if on {
            (look::ACCENT, look::ACCENT, look::PAGE)
        } else {
            (look::RAIL, look::EDGE, look::HEAD)
        };
        plate(area(left, middle - KEY / 2.0, width, KEY), 6.5, inside, edge);
        write(name, left + (width - wide(name, &bold)) / 2.0, middle, &bold, ink);
        write(does, left + width + 8.0, middle, &plain, look::BODY);
        left += width + 8.0 + wide(does, &plain) + GAP;
    }
}

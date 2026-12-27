//! Drawing with GPUI, in points: boxes, words and pictures, and the colours for them.

use gpui::{
    App, BorderStyle, Bounds, ContentMask, Font, FontWeight, Pixels, RenderImage, SharedString,
    TextAlign, TextRun, TransformationMatrix, UnderlineStyle, Window, WrappedLine, font, px, rgb,
    rgba, size,
};
use marks::{Point, Rect};
use std::ops::Range;
use std::sync::Arc;

pub const PAGE: u32 = marks::look::INK;
pub const CARD: u32 = marks::look::CARD;
/// Under the cap of a key.
pub const RAIL: u32 = 0x171A1B;
pub const EDGE: u32 = 0x504945;
pub const LINE: u32 = marks::look::THIN_LINE;
pub const LABEL: u32 = 0xD5C4A1;
pub const HEAD: u32 = marks::look::PAPER;
pub const BODY: u32 = marks::look::BODY;
pub const MUTED: u32 = marks::look::MUTED;
pub const ACCENT: u32 = marks::look::ACCENT;
/// Behind letters that are chosen.
pub const CHOSEN: u32 = 0x7A4416;

pub const FONTS: [&[u8]; 2] = [
    include_bytes!("../../marks/font/inter-400.ttf"),
    include_bytes!("../../marks/font/inter-600.ttf"),
];
const SIGN: &[u8] = include_bytes!("../../nark/icon/large.svg");

/// A size in points, and how strong.
pub type Letters = (f32, FontWeight);

pub const fn area(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect { x, y, width, height }
}

pub fn grown(r: Rect, by: f32) -> Rect {
    area(r.x - by, r.y - by, r.width + 2.0 * by, r.height + 2.0 * by)
}

pub fn middle(r: Rect) -> Point {
    marks::point(r.x + r.width / 2.0, r.y + r.height / 2.0)
}

fn at(x: f32, y: f32) -> gpui::Point<Pixels> {
    gpui::point(px(x), px(y))
}

pub fn bounds(r: Rect) -> Bounds<Pixels> {
    Bounds::new(at(r.x, r.y), size(px(r.width), px(r.height)))
}

fn run(text: &str, weight: FontWeight, ink: u32) -> TextRun {
    TextRun {
        len: text.len(),
        font: Font { weight, ..font("Inter") },
        color: rgb(ink).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

pub struct Brush<'a> {
    pub window: &'a mut Window,
    pub cx: &'a mut App,
    glass: Glass,
}

/// What is painted is seen in this size, all of it moved so far, and more or less clear.
#[derive(Clone, Copy)]
struct Glass {
    size: f32,
    shift: Point,
    clear: f32,
}

impl<'a> Brush<'a> {
    pub fn new(window: &'a mut Window, cx: &'a mut App) -> Brush<'a> {
        let glass = Glass { size: 1.0, shift: marks::point(0.0, 0.0), clear: 1.0 };
        Brush { window, cx, glass }
    }

    /// What `draw` paints around the place `from` is seen around `to`, in this size.
    pub fn seen(
        &mut self,
        size: f32,
        (from, to): (Point, Point),
        clear: f32,
        draw: impl FnOnce(&mut Brush),
    ) {
        let shift = marks::point(to.x - from.x * size, to.y - from.y * size);
        let (window, cx) = (&mut *self.window, &mut *self.cx);
        draw(&mut Brush { window, cx, glass: Glass { size, shift, clear } });
    }

    pub fn is_plain(&self) -> bool {
        self.glass.size == 1.0 && self.glass.clear == 1.0
    }

    fn at(&self, x: f32, y: f32) -> gpui::Point<Pixels> {
        let Glass { size, shift, .. } = self.glass;
        at(x * size + shift.x, y * size + shift.y)
    }

    fn bounds(&self, r: Rect) -> Bounds<Pixels> {
        let size = self.glass.size;
        Bounds::new(self.at(r.x, r.y), gpui::size(px(r.width * size), px(r.height * size)))
    }

    fn px(&self, length: f32) -> Pixels {
        px(length * self.glass.size)
    }

    fn ink(&self, ink: u32) -> gpui::Rgba {
        gpui::Rgba { a: self.glass.clear, ..rgb(ink) }
    }

    /// Of what `draw` paints only the part in `r` is seen.
    pub fn within(&mut self, r: Rect, draw: impl FnOnce(&mut Brush)) {
        let (mask, cx, glass) = (ContentMask { bounds: self.bounds(r) }, &mut *self.cx, self.glass);
        self.window.with_content_mask(Some(mask), |window| draw(&mut Brush { window, cx, glass }));
    }

    pub fn flat(&mut self, r: Rect, rgb: u32, opacity: f64) {
        let color = gpui::Rgba { a: opacity as f32 * self.glass.clear, ..gpui::rgb(rgb) };
        self.window.paint_quad(gpui::fill(self.bounds(r), color));
    }

    /// A line of `width` just inside `r`, whose outer corners are round.
    pub fn frame(&mut self, r: Rect, corner: f32, width: f32, inside: Option<u32>, edge: u32) {
        let corner = corner.min(r.width.min(r.height) / 2.0);
        let inside = inside.map_or(rgba(0), |inside| self.ink(inside));
        let style = BorderStyle::Solid;
        let (corner, width, edge) = (self.px(corner), self.px(width), self.ink(edge));
        let quad = gpui::quad(self.bounds(r), corner, inside, width, edge, style);
        self.window.paint_quad(quad);
    }

    /// A plate with an edge.
    pub fn plate(&mut self, r: Rect, corner: f32, inside: u32, edge: u32) {
        self.frame(r, corner + 0.5, 1.0, Some(inside), edge);
    }

    pub fn fill(&mut self, outline: &[Point], ink: u32) {
        let points: Vec<_> = outline.iter().map(|p| self.at(p.x, p.y)).collect();
        let mut path = gpui::PathBuilder::fill();
        path.add_polygon(&points, true);
        if let Ok(path) = path.build() {
            self.window.paint_path(path, self.ink(ink));
        }
    }

    pub fn wide(&self, text: &str, (size, weight): Letters) -> f32 {
        let run = run(text, weight, HEAD);
        let text = SharedString::from(text.to_owned());
        self.window.text_system().shape_line(text, px(size), &[run], None).width().as_f32().ceil()
    }

    /// As much of `text` as there is room for, with a sign where there was more.
    pub fn cut(&self, text: &str, room: f32, letters: Letters) -> String {
        if self.wide(text, letters) <= room {
            return text.to_owned();
        }
        let mut short = text.to_owned();
        while short.pop().is_some() {
            let shown = format!("{}…", short.trim_end());
            if self.wide(&shown, letters) <= room {
                return shown;
            }
        }
        String::new()
    }

    /// `text` in one line, its middle at the height `middle`.
    pub fn write(&mut self, text: &str, x: f32, middle: f32, (size, weight): Letters, ink: u32) {
        let run = TextRun { color: self.ink(ink).into(), ..run(text, weight, ink) };
        let text = SharedString::from(text.to_owned());
        let line = self.window.text_system().shape_line(text, self.px(size), &[run], None);
        let high = 2.0 * size;
        let (origin, high) = (self.at(x, middle - high / 2.0), self.px(high));
        line.paint(origin, high, TextAlign::Left, None, self.window, self.cx)
            .expect("the letters are in the font");
    }

    /// `text` broken into lines of this width; each part may be several of them. What is `chosen` has a
    /// ground of its own, and under what is `open` there is a line.
    pub fn broken(
        &self,
        text: &str,
        width: f32,
        (size, weight): Letters,
        ink: u32,
        chosen: Range<usize>,
        open: Range<usize>,
    ) -> Vec<WrappedLine> {
        let mut ends = [0, chosen.start, chosen.end, open.start, open.end, text.len()];
        ends.sort_unstable();
        let runs = ends.windows(2).filter(|ends| ends[0] < ends[1]).map(|ends| {
            let mut run = run(&text[ends[0]..ends[1]], weight, ink);
            if chosen.contains(&ends[0]) {
                run.background_color = Some(rgb(CHOSEN).into());
            }
            if open.contains(&ends[0]) {
                run.underline = Some(UnderlineStyle { thickness: px(1.0), ..Default::default() });
            }
            run
        });
        let runs: Vec<_> = runs.collect();
        let text = SharedString::from(text.to_owned());
        let lines =
            self.window.text_system().shape_text(text, px(size), &runs, Some(px(width)), None);
        lines.expect("the letters are in the font").into_vec()
    }

    pub fn lines(&mut self, part: &WrappedLine, x: f32, y: f32, high: f32) {
        let place = self.at(x, y);
        part.paint_background(place, px(high), TextAlign::Left, None, self.window, self.cx)
            .and_then(|()| part.paint(place, px(high), TextAlign::Left, None, self.window, self.cx))
            .expect("the letters are in the font");
    }

    pub fn sign(&mut self, place: Rect, ink: u32) {
        let as_it_is = TransformationMatrix::unit();
        let (name, ink, place) = ("large.svg".into(), self.ink(ink).into(), self.bounds(place));
        self.window
            .paint_svg(place, name, Some(SIGN), as_it_is, ink, self.cx)
            .expect("the sign is part of the program");
    }

    /// What of `picture` lies in `r`, when all of it is laid over `whole`.
    pub fn picture(&mut self, r: Rect, whole: Rect, picture: &Arc<RenderImage>) {
        let (r, whole) = (self.bounds(r), self.bounds(whole));
        self.window
            .paint_image(r, whole, px(0.0).into(), picture.clone(), 0, false)
            .expect("the picture has one frame");
    }
}

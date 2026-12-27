//! Letters as outlines, from two faces of Inter with about a thousand Latin letters and signs.
//! Copyright 2016 The Inter Project Authors, SIL Open Font License 1.1: font/LICENSE-Inter.txt.

use crate::geometry::{Point, Rect, point};
use std::sync::LazyLock;
use ttf_parser::{Face, OutlineBuilder};

pub(crate) const PLAIN: &[u8] = include_bytes!("../font/inter-400.ttf");
static REGULAR: LazyLock<Face> = LazyLock::new(|| face(PLAIN));
static SEMI_BOLD: LazyLock<Face> = LazyLock::new(|| face(include_bytes!("../font/inter-600.ttf")));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    SemiBold,
}

impl Weight {
    fn face(self) -> &'static Face<'static> {
        match self {
            Weight::Regular => &REGULAR,
            Weight::SemiBold => &SEMI_BOLD,
        }
    }
}

fn face(bytes: &'static [u8]) -> Face<'static> {
    Face::parse(bytes, 0).expect("the font is part of the program")
}

/// A run of digits, semi-bold and centred on `centre` by its ink. Fill all contours as one path with
/// the non-zero rule: inner contours are holes.
pub fn text_outlines(centre: Point, size: f32, text: &str) -> Vec<Vec<Point>> {
    let mut contours = run(Weight::SemiBold, point(0.0, 0.0), size, text);
    let Some(ink) = Rect::around(contours.iter().flatten().copied()) else { return contours };
    let by = centre - ink.middle();
    contours.iter_mut().flatten().for_each(|p| *p = *p + by);
    contours
}

/// Lines of a comment, the first one's top left corner at `at`. Fill them like
/// [`text_outlines`].
pub fn lines_outlines(at: Point, size: f32, line_height: f32, lines: &[String]) -> Vec<Vec<Point>> {
    lines_in(Weight::Regular, at, size, line_height, lines)
}

pub(crate) fn lines_in(
    weight: Weight,
    at: Point,
    size: f32,
    line_height: f32,
    lines: &[String],
) -> Vec<Vec<Point>> {
    let first = at + point(0.0, baseline(weight, size, line_height));
    let place = |i: usize| first + point(0.0, i as f32 * line_height);
    lines.iter().enumerate().flat_map(|(i, line)| run(weight, place(i), size, line)).collect()
}

/// How far below the top of a line its letters stand, so that they are in its middle.
pub(crate) fn baseline(weight: Weight, size: f32, line_height: f32) -> f32 {
    let face = weight.face();
    let em = f32::from(face.units_per_em());
    let (up, down) = (f32::from(face.ascender()) / em, f32::from(face.descender()) / em);
    (line_height + (up + down) * size) / 2.0
}

pub(crate) fn line_width(line: &str, size: f32, weight: Weight) -> f32 {
    line.chars().map(|c| advance(weight.face(), c)).sum::<f32>() * size
}

/// Breaks between words, inside a word only when it is longer than a line.
pub(crate) fn wrap(text: &str, size: f32, width: f32) -> Vec<String> {
    let advance = |c: char| advance(&REGULAR, c) * size;
    let mut lines = Vec::new();
    for paragraph in text.trim_end().lines() {
        let (mut line, mut used) = (String::new(), 0.0);
        for word in paragraph.split_inclusive(char::is_whitespace) {
            let whole: f32 = word.trim_end().chars().map(advance).sum();
            if !line.is_empty() && used + whole > width {
                lines.push(std::mem::take(&mut line));
                used = 0.0;
            }
            for c in word.chars() {
                let wide = advance(c);
                if !c.is_whitespace() && !line.is_empty() && used + wide > width {
                    lines.push(std::mem::take(&mut line));
                    used = 0.0;
                }
                line.push(c);
                used += wide;
            }
        }
        lines.push(line);
    }
    lines.iter_mut().for_each(|line| line.truncate(line.trim_end().len()));
    lines
}

pub(crate) fn is_there(c: char) -> bool {
    REGULAR.glyph_index(known(c)).is_some()
}

fn known(c: char) -> char {
    match c {
        '\u{2010}' | '\u{2011}' => '-',
        c if c.is_whitespace() => ' ',
        c => c,
    }
}

fn advance(face: &Face, c: char) -> f32 {
    let glyph = face.glyph_index(known(c));
    let units = glyph.and_then(|glyph| face.glyph_hor_advance(glyph));
    units.map_or(0.0, |units| f32::from(units) / f32::from(face.units_per_em()))
}

pub(crate) fn run(weight: Weight, start: Point, size: f32, text: &str) -> Vec<Vec<Point>> {
    let face = weight.face();
    let scale = size / f32::from(face.units_per_em());
    let mut pen = Pen { origin: start, scale, contours: Vec::new() };
    for c in text.chars() {
        if let Some(glyph) = face.glyph_index(known(c)) {
            face.outline_glyph(glyph, &mut pen);
        }
        pen.origin.x += advance(face, c) * size;
    }
    pen.contours
}

struct Pen {
    origin: Point,
    scale: f32,
    contours: Vec<Vec<Point>>,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Point {
        self.origin + point(x, -y) * self.scale
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.contours.push(vec![self.at(x, y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        self.contours.last_mut().expect("a contour starts with move_to").push(to);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (bend, to) = (self.at(x1, y1), self.at(x, y));
        let contour = self.contours.last_mut().expect("a contour starts with move_to");
        let from = contour[contour.len() - 1];
        let off = (from - bend * 2.0 + to).length() / 4.0;
        let steps = (off / 0.04).sqrt().ceil().max(1.0) as usize;
        contour.extend((1..=steps).map(|step| {
            let t = step as f32 / steps as f32;
            from * ((1.0 - t) * (1.0 - t)) + bend * (2.0 * t * (1.0 - t)) + to * (t * t)
        }));
    }

    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        debug_assert!(false, "a TrueType face has no cubic curves");
        self.line_to(x, y);
    }

    fn close(&mut self) {}
}

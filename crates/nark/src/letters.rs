//! The letters of the comments as Core Text sets and draws them: Inter, and what Inter lacks from
//! the fonts of the Mac, emoji in colour and every script in its own order. CoreText.h calls its
//! functions safe on every thread; a line is made, drawn and dropped on the same one.

use crate::look::{Face, descriptor};
use marks::{Canvas, Letters, Line, Point, name};
use objc2_core_foundation::{
    CFAttributedString, CFBoolean, CFDictionary, CFRange, CFRetained, CFString, CFType,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColor, CGColorSpace, CGContext, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_core_text::{
    CTFont, CTFontUIFontType, CTLine, CTRun, CTTypesetter, kCTFontAttributeName,
    kCTForegroundColorFromContextAttributeName,
};
use std::ptr::{null, null_mut};

/// The hand of the Mac.
pub struct System;

/// One line, or none where nothing is written, and how far from the left edge it begins.
pub struct Row {
    pub line: Option<CFRetained<CTLine>>,
    pub left: f64,
}

impl Letters for System {
    fn set(&self, text: &str, size: f32, width: f32) -> Vec<Box<dyn Line>> {
        let rows = rows(text, size.into(), width.into());
        rows.into_iter().map(|row| Box::new(row) as Box<dyn Line>).collect()
    }
}

pub fn rows(text: &str, size: f64, width: f64) -> Vec<Row> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let text = text.trim_end().replace("\r\n", "\n");
    text.split(['\n', '\r', '\u{2029}']).flat_map(|text| paragraph(text, size, width)).collect()
}

/// It is broken and drawn as one, so that a line knows what stands before it.
fn paragraph(text: &str, size: f64, width: f64) -> Vec<Row> {
    let text = attributed(&named(text, size), size);
    let length = text.length();
    if length == 0 {
        return vec![Row { line: None, left: 0.0 }];
    }
    let to_the_left = reads_to_the_left(&text);
    let mut rows = Vec::new();
    let mut start = 0;
    // SAFETY: the text has only attributes of the right types, and every range lies in it.
    unsafe {
        let setter = CTTypesetter::with_attributed_string(&text);
        while start < length {
            let count = setter.suggest_line_break(start, width).max(1);
            let line = setter.line(CFRange::new(start, count));
            let left = if to_the_left { line.pen_offset_for_flush(1.0, width) } else { 0.0 };
            rows.push(Row { line: Some(line), left });
            start += count;
        }
    }
    rows
}

fn attributed(text: &str, size: f64) -> CFRetained<CFAttributedString> {
    let font = font(size);
    // SAFETY: constant strings of the system.
    let keys = unsafe { [kCTFontAttributeName, kCTForegroundColorFromContextAttributeName] };
    let values: [&CFType; 2] = [&font, CFBoolean::new(true)];
    let attributes = CFDictionary::<CFString, CFType>::from_slices(&keys, &values);
    let text = CFString::from_str(text);
    // SAFETY: the attributes are a font and a yes under their own names.
    let made = unsafe { CFAttributedString::new(None, Some(&text), Some(attributes.as_opaque())) };
    made.expect("only a text without memory is none")
}

/// Inter, or the system's letters where macOS refuses it, as in the field.
fn font(size: f64) -> CFRetained<CTFont> {
    // SAFETY: no matrix and no language are named, so none is wrong.
    unsafe {
        match descriptor(Face::Plain) {
            Some(inter) => CTFont::with_font_descriptor(&inter, size, null()),
            None => CTFont::new_ui_font_for_language(CTFontUIFontType::System, size, None)
                .expect("the system has a font"),
        }
    }
}

/// `text`, and each letter in it that no font of this Mac has as its name. Core Text would draw a
/// box, from a font made for just that.
fn named(text: &str, size: f64) -> String {
    // SAFETY: the text has only attributes of the right types.
    let line = unsafe { CTLine::with_attributed_string(&attributed(text, size)) };
    let boxes: Vec<CFRange> =
        runs(&line).iter().filter(|run| is_last_resort(run)).map(|run| place(run)).collect();
    let mut next = 0;
    let written = |letter: char| {
        let at = next;
        next += letter.len_utf16() as isize;
        let is_box = boxes.iter().any(|r| (r.location..r.location + r.length).contains(&at));
        if is_box { name(letter) } else { String::from(letter) }
    };
    text.chars().map(written).collect()
}

/// The pieces of a line, each in one font.
pub fn runs(line: &CTLine) -> Vec<CFRetained<CTRun>> {
    // SAFETY: the array holds just these.
    unsafe { line.glyph_runs().cast_unchecked::<CTRun>().to_vec() }
}

fn place(run: &CTRun) -> CFRange {
    // SAFETY: it only reads.
    unsafe { run.string_range() }
}

/// The name of the font that Core Text took.
pub fn font_of(run: &CTRun) -> String {
    // SAFETY: a run always has a font under this name, and `attributes` outlives the use of it.
    unsafe {
        let attributes = run.attributes();
        let font = attributes.value((&raw const *kCTFontAttributeName).cast()).cast::<CTFont>();
        font.as_ref().map(|font| font.post_script_name().to_string()).unwrap_or_default()
    }
}

pub fn is_last_resort(run: &CTRun) -> bool {
    font_of(run).contains("LastResort")
}

fn reads_to_the_left(text: &CFAttributedString) -> bool {
    let mut levels = vec![0_u8; text.length() as usize];
    let mut directions = levels.clone();
    let all = CFRange::new(0, text.length());
    let (deep, base) = (levels.as_mut_ptr(), directions.as_mut_ptr());
    // SAFETY: there is room for one of each for every letter; -1 lets the text itself decide.
    unsafe { text.bidi_levels_and_resolved_directions(all, -1, deep, base) };
    directions.first() == Some(&1)
}

impl Line for Row {
    fn width(&self) -> f32 {
        let Some(line) = &self.line else { return 0.0 };
        // SAFETY: it only reads, and what is not asked for may be null.
        let wide = unsafe {
            line.typographic_bounds(null_mut(), null_mut(), null_mut())
                - line.trailing_whitespace_width()
        };
        wide as f32
    }

    fn draw(&self, at: Point, color: u32, canvas: &mut Canvas) {
        let Some(line) = &self.line else { return };
        let (width, height) = (canvas.frame.width_px as usize, canvas.frame.height_px as usize);
        assert_eq!(canvas.rgba.len(), width * height * 4);
        // SAFETY: `rgba` has the size given here and outlives the context.
        let context = unsafe {
            let srgb = CGColorSpace::with_name(Some(kCGColorSpaceSRGB));
            CGBitmapContextCreate(
                canvas.rgba.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * 4,
                srgb.as_deref(),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }
        .expect("the memory is there already");
        let cg = Some(&*context);
        let scale = f64::from(canvas.frame.scale);
        CGContext::scale_ctm(cg, scale, scale);
        // Every letter where it belongs and no fatter than it is, as our own hand draws them.
        CGContext::set_should_smooth_fonts(cg, false);
        CGContext::set_allows_font_subpixel_positioning(cg, true);
        CGContext::set_should_subpixel_position_fonts(cg, true);
        CGContext::set_should_subpixel_quantize_fonts(cg, false);
        let [_, r, g, b] = color.to_be_bytes().map(|part| f64::from(part) / 255.0);
        CGContext::set_fill_color_with_color(cg, Some(&CGColor::new_srgb(r, g, b, 1.0)));
        // Its rows are counted from below.
        let up = height as f64 / scale - f64::from(at.y);
        CGContext::set_text_position(cg, f64::from(at.x) + self.left, up);
        // SAFETY: the context is one for a bitmap.
        unsafe { line.draw(&context) };
    }
}

//! Colours, letters and the sign.

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSColor, NSCompositingOperation, NSFont, NSFontAttributeName, NSFontDescriptor,
    NSForegroundColorAttributeName, NSGraphicsContext, NSImage, NSMutableParagraphStyle,
    NSParagraphStyleAttributeName,
};
use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_text::{CTFontDescriptor, CTFontManagerCreateFontDescriptorFromData};
use objc2_foundation::{
    NSAttributedString, NSAttributedStringKey, NSData, NSDictionary, NSRect, NSString,
};
use std::cell::RefCell;

pub const PAGE: u32 = marks::look::INK;
pub const RAIL: u32 = 0x171A1B;
pub const CARD: u32 = marks::look::CARD;
pub const EDGE: u32 = 0x504945;
pub const LINE: u32 = marks::look::THIN_LINE;
pub const LABEL: u32 = 0xD5C4A1;
pub const HEAD: u32 = marks::look::PAPER;
pub const BODY: u32 = marks::look::BODY;
pub const MUTED: u32 = marks::look::MUTED;
pub const ACCENT: u32 = marks::look::ACCENT;

const INTER: &[u8] = include_bytes!("../../marks/font/inter-400.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../marks/font/inter-600.ttf");
const WORK_SANS: &[u8] = include_bytes!("../../marks/font/worksans-400.ttf");
const WORK_SANS_BOLD: &[u8] = include_bytes!("../../marks/font/worksans-700.ttf");

/// Inter, as in the pictures `marks` draws, and Work Sans for the made-up page, which is not ours
/// to look at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Plain,
    Strong,
    Shop,
    ShopStrong,
}

pub fn color(rgb: u32) -> Retained<NSColor> {
    let [_, r, g, b] = rgb.to_be_bytes().map(|v| f64::from(v) / 255.0);
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
}

thread_local! {
    static FONTS: RefCell<Vec<(f64, Face, Retained<NSFont>)>> = const { RefCell::new(Vec::new()) };
}

/// A face out of the program itself, or the system's letters where macOS refuses it. Made once for
/// each size.
pub fn font(size: f64, face: Face) -> Retained<NSFont> {
    FONTS.with_borrow_mut(|fonts| {
        if let Some((_, _, font)) = fonts.iter().find(|(s, f, _)| (*s, *f) == (size, face)) {
            return font.clone();
        }
        let font = make(size, face);
        fonts.push((size, face, font.clone()));
        font
    })
}

/// A face out of the program itself, unless macOS refuses it.
pub fn descriptor(face: Face) -> Option<CFRetained<CTFontDescriptor>> {
    let bytes = match face {
        Face::Plain => INTER,
        Face::Strong => INTER_SEMIBOLD,
        Face::Shop => WORK_SANS,
        Face::ShopStrong => WORK_SANS_BOLD,
    };
    // SAFETY: the bytes are a font, and never change.
    unsafe { CTFontManagerCreateFontDescriptorFromData(&CFData::from_static_bytes(bytes)) }
}

fn make(size: f64, face: Face) -> Retained<NSFont> {
    let made = descriptor(face).and_then(|descriptor| {
        // SAFETY: a CTFontDescriptor is an NSFontDescriptor.
        let descriptor = unsafe { &*(&raw const *descriptor).cast::<NSFontDescriptor>() };
        NSFont::fontWithDescriptor_size(descriptor, size)
    });
    made.unwrap_or_else(|| match face {
        Face::Plain | Face::Shop => NSFont::systemFontOfSize(size),
        Face::Strong | Face::ShopStrong => NSFont::boldSystemFontOfSize(size),
    })
}

/// How high a line of this font is by itself.
pub fn line_high(font: &NSFont) -> f64 {
    (font.ascender() - font.descender() + font.leading()).ceil()
}

/// As [`letters`], one line `high` under the other. What is more than the font needs stands between
/// the lines and not in them: macOS sets letters and cursor low in a high line, but the cursor of an
/// empty field knows of no line at all, and would jump with the first letter.
pub fn lines(
    font: &NSFont,
    rgb: u32,
    high: f64,
) -> Retained<NSDictionary<NSAttributedStringKey, AnyObject>> {
    let (color, style) = (color(rgb), NSMutableParagraphStyle::new());
    style.setLineSpacing(high - line_high(font));
    // SAFETY: constant strings of the system.
    let keys = unsafe {
        [NSFontAttributeName, NSForegroundColorAttributeName, NSParagraphStyleAttributeName]
    };
    let values: [&AnyObject; 3] = [font, &color, &style];
    NSDictionary::from_slices(&keys, &values)
}

/// What stands in an empty field.
pub fn hint(text: &str, size: f64) -> Retained<NSAttributedString> {
    let letters = letters(&font(size, Face::Plain), MUTED);
    // SAFETY: the letters are a font and a colour under their own names.
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(text),
            Some(&letters),
        )
    }
}

/// The sign of Nark in one colour, as it is drawn above the size of the menu bar.
pub fn sign(place: NSRect, rgb: u32) {
    thread_local! {
        static SIGNS: RefCell<Vec<(u32, Retained<NSImage>)>> = const { RefCell::new(Vec::new()) };
    }
    let image = SIGNS.with_borrow_mut(|signs| {
        if let Some((_, image)) = signs.iter().find(|(color, _)| *color == rgb) {
            return Some(image.clone());
        }
        // The file has no colour of its own, so the colour goes into its first tag.
        let file = include_str!("../icon/large.svg");
        let file = file.replacen("<svg ", &format!("<svg fill=\"#{rgb:06X}\" "), 1);
        let data = NSData::with_bytes(file.as_bytes());
        let image = NSImage::initWithData(NSImage::alloc(), &data)?;
        signs.push((rgb, image.clone()));
        Some(image)
    });
    let (Some(image), Some(context)) = (image, NSGraphicsContext::currentContext()) else { return };
    context.saveGraphicsState();
    // SAFETY: no hints, so none of a wrong type.
    unsafe {
        image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            place,
            NSRect::ZERO,
            NSCompositingOperation::SourceOver,
            1.0,
            true,
            None,
        );
    }
    context.restoreGraphicsState();
}

pub fn letters(
    font: &NSFont,
    rgb: u32,
) -> Retained<NSDictionary<NSAttributedStringKey, AnyObject>> {
    let color = color(rgb);
    // SAFETY: constant strings of the system.
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let values: [&AnyObject; 2] = [font, &color];
    NSDictionary::from_slices(&keys, &values)
}

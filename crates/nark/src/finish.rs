//! The end of a picture: for people on the clipboard, for agents as it was.

use crate::capture::Image;
use crate::letters::System;
use marks::edges::Edges;
use marks::{Frame, Mark, Origin, Picture, Rect};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSPasteboard, NSPasteboardContentsOptions, NSPasteboardItem, NSPasteboardTypePNG,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSArray, NSData};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;

/// The end of one picture.
#[derive(Clone)]
pub struct Finished {
    /// For people: with the regions, and the comments beside it.
    pub marked: Vec<u8>,
    /// For a letter: the whole screen, with nothing drawn on it, and the part that goes along.
    pub raw: Arc<Picture>,
    pub crop: Rect,
}

impl Finished {
    /// The part that goes along as PNG, nothing drawn on it.
    pub fn raw_png(&self) -> Vec<u8> {
        marks::render(&self.raw, &[], self.crop).png()
    }
}

/// None as well where the drawing breaks off.
pub fn render(
    image: &Image,
    frame: Frame,
    marks: &[Mark],
    crop: Rect,
    origin: &Origin,
) -> Option<Finished> {
    unbroken(|| {
        let raw = Arc::new(pixels(image, frame, crop)?);
        Some(Finished { marked: marks::render_png(&raw, marks, crop, origin, &System), raw, crop })
    })?
}

/// What `work` gives back, or None where it breaks off. On a thread of its own that would end in
/// silence, while the clipboard is empty already and somebody waits for a word.
pub fn unbroken<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// What the self-test asks of this file.
pub fn check() -> Result<(), String> {
    match unbroken::<()>(|| resume_unwind(Box::new("broken off"))) {
        None => Ok(()),
        Some(()) => Err("what broke off is taken for done".into()),
    }
}

/// The edges a frame can be caught by. It takes a while, so it is for a thread of its own.
pub fn edges(image: &Image, frame: Frame) -> Option<Edges> {
    Some(Edges::find(&pixels(image, frame, frame.bounds())?))
}

/// The pixels of `crop`; the others stay empty. Colours are turned into sRGB, which is what a PNG
/// without a colour profile is taken for.
fn pixels(image: &Image, frame: Frame, crop: Rect) -> Option<Picture> {
    let (width, height) = (frame.width_px as usize, frame.height_px as usize);
    // Only the pixels of the crop are ever touched, so the rest of this takes no memory.
    let mut rgba = vec![0_u8; width * height * 4];
    // SAFETY: a constant string of the system.
    let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // SAFETY: `rgba` has the size given here and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&srgb),
            CGImageAlphaInfo::NoneSkipLast.0,
        )
    }?;
    let cg = Some(&*context);
    let [x, y, w, h] = [crop.x, crop.y, crop.width, crop.height]
        .map(|side| f64::from(side) * f64::from(frame.scale));
    let part = CGRect::new(CGPoint::new(x, height as f64 - y - h), CGSize::new(w, h));
    CGContext::clip_to_rect(cg, part);
    let whole = CGRect::new(CGPoint::ZERO, CGSize::new(width as f64, height as f64));
    CGContext::draw_image(cg, whole, Some(&image.0));
    drop(context);
    let rows = (y.floor() as usize).min(height)..((y + h).ceil() as usize).min(height);
    // A screen has no holes: what the fourth byte holds here says nothing.
    for pixel in rgba[rows.start * width * 4..rows.end * width * 4].as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    Picture::new(frame.width_px, frame.height_px, frame.scale, rgba)
}

/// The clipboard, empty. Whoever pastes at once gets nothing, and not what lay there before. What
/// comes onto it stays on this Mac: macOS would offer it to the person's other devices.
pub fn clipboard() -> Retained<NSPasteboard> {
    let board = NSPasteboard::generalPasteboard();
    board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    board
}

/// The picture alone: a program that is offered the comments as text, too, may paste only those.
pub fn copy(picture: &[u8]) -> bool {
    let item = NSPasteboardItem::new();
    // SAFETY: a constant string of the system.
    let png = unsafe { NSPasteboardTypePNG };
    let whole = item.setData_forType(&NSData::with_bytes(picture), png);
    whole && clipboard().writeObjects(&NSArray::from_slice(&[ProtocolObject::from_ref(&*item)]))
}

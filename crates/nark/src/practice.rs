//! The first picture is made on a made-up page in the small window, before macOS is asked for
//! anything. This is the page, and what else is drawn beside the words there.

use crate::capture::Image;
use crate::look::{self, Face};
use crate::paint::{area, flat, picture_at, plate, round, sheet, wide, write};
use marks::{Frame, Rect};
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityImageRole, NSCompositingOperation, NSImage, NSResponder, NSView,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreateImage, CGContext};
use objc2_foundation::{NSData, NSRect, NSSize, NSString};

/// Whether the small window shows the made-up page.
#[derive(Clone, Default)]
pub enum Practice {
    #[default]
    No,
    Page,
    /// The picture that was made on it, as PNG.
    Made(Vec<u8>),
}

/// How large the page is, in points, and where on it the wrong total stands.
pub const PAGE: NSSize = NSSize::new(460.0, 280.0);
pub const TOTAL: (f32, f32) = (386.0, 189.0);
/// As much of the window as the finished picture may take.
const PICTURE: NSSize = NSSize::new(460.0, 240.0);
/// A key cap.
const CAP: f64 = 38.0;
const BETWEEN: f64 = 8.0;

// The colours of the shop in docs/tell.gif.
const GROUND: u32 = 0xE9EDED;
const WHITE: u32 = 0xFFFFFF;
const INK: u32 = 0x23313A;
const LINE: u32 = 0xDDE3E4;
const GREEN: u32 = 0x2E6A5A;

type Draw = Box<dyn Fn(NSRect)>;

define_class!(
    /// Something drawn, as large as it says.
    // SAFETY: a view may be subclassed, and `Drawing` has no `Drop`.
    #[unsafe(super(NSView, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = (NSSize, Draw)]
    struct Drawing;

    unsafe impl NSObjectProtocol for Drawing {}

    impl Drawing {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> NSSize {
            self.ivars().0
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            (self.ivars().1)(self.bounds());
        }
    }
);

/// `words` say what is seen, for whoever has the screen read out.
fn drawing(size: NSSize, words: &str, draw: Draw, main: MainThreadMarker) -> Retained<NSView> {
    let this = Drawing::alloc(main).set_ivars((size, draw));
    let place = area(0.0, 0.0, size.width, size.height);
    // SAFETY: NSView's own initialiser.
    let this: Retained<Drawing> = unsafe { msg_send![super(this), initWithFrame: place] };
    this.setAccessibilityElement(true);
    // SAFETY: a constant string of the system.
    this.setAccessibilityRole(Some(unsafe { NSAccessibilityImageRole }));
    this.setAccessibilityLabel(Some(&NSString::from_str(words)));
    this.into_super()
}

pub fn page(main: MainThreadMarker) -> Retained<NSView> {
    let words = "An order: Blue cup 18.00, Tea plate 12.00, Milk jug 24.00, Total 45.00";
    drawing(PAGE, words, Box::new(shop), main)
}

/// The shop of docs/tell.gif, as small as the window needs it.
fn shop(all: NSRect) {
    let (plain, bold) = (look::font(15.0, Face::Shop), look::font(15.0, Face::ShopStrong));
    look::color(GROUND).setFill();
    round(all, 10.0).fill();
    look::color(WHITE).setFill();
    round(area(36.0, 16.0, 388.0, 248.0), 8.0).fill();
    // The finished picture is this page alone, and the number of the total stands at the left of it.
    let (left, right) = (56.0, 404.0);
    let row = |name: &str, price: &str, middle: f64, font| {
        write(name, left, middle, font, INK);
        write(price, right - wide(price, font), middle, font, INK);
    };
    write("Your order", left, 48.0, &look::font(22.0, Face::ShopStrong), INK);
    row("Blue cup", "18.00", 86.0, &plain);
    row("Tea plate", "12.00", 117.0, &plain);
    row("Milk jug", "24.00", 148.0, &plain);
    flat(area(left, 101.0, right - left, 1.0), LINE);
    flat(area(left, 132.0, right - left, 1.0), LINE);
    look::color(GROUND).setFill();
    round(area(left - 12.0, 170.0, right - left + 24.0, 38.0), 6.0).fill();
    row("Total", "45.00", f64::from(TOTAL.1), &bold);
    let (pay, letters) = (area(322.0, 218.0, 82.0, 30.0), look::font(13.0, Face::ShopStrong));
    look::color(GREEN).setFill();
    round(pay, 5.0).fill();
    let inside = (pay.size.width - wide("Pay now", &letters)) / 2.0;
    write("Pay now", pay.origin.x + inside, 233.0, &letters, WHITE);
}

/// A picture as large as the screen with nothing on it but this page, at `place`.
pub fn on_screen(page: &NSView, place: Rect, frame: Frame) -> Option<Image> {
    let picture = picture_at(page, frame.scale.into())?;
    let context = sheet(frame.width_px as usize, frame.height_px as usize)?;
    let cg = Some(&*context);
    let [x, y, w, h] = [place.x, place.y, place.width, place.height]
        .map(|side| f64::from(side) * f64::from(frame.scale));
    let part = CGRect::new(CGPoint::new(x, f64::from(frame.height_px) - y - h), CGSize::new(w, h));
    // The window shows at the round corners of the page.
    let [_, r, g, b] = look::CARD.to_be_bytes().map(|v| f64::from(v) / 255.0);
    CGContext::set_rgb_fill_color(cg, r, g, b, 1.0);
    CGContext::fill_rect(cg, part);
    CGContext::draw_image(cg, part, Some(&picture));
    CGBitmapContextCreateImage(cg).map(Image)
}

/// Command, Shift and Y, as they lie on the keyboard.
pub fn keys(main: MainThreadMarker) -> Retained<NSView> {
    const KEYS: [&str; 3] = ["⌘", "⇧", "Y"];
    let size = NSSize::new(CAP * 3.0 + BETWEEN * 2.0, CAP);
    let draw = |_| {
        let font = look::font(17.0, Face::Strong);
        for (at, key) in (0_u8..).zip(KEYS) {
            let left = f64::from(at) * (CAP + BETWEEN);
            plate(area(left, 0.0, CAP, CAP), 8.0, look::RAIL, look::EDGE);
            write(key, left + (CAP - wide(key, &font)) / 2.0, CAP / 2.0, &font, look::HEAD);
        }
    };
    drawing(size, "Command, Shift and Y", Box::new(draw), main)
}

/// The finished picture, as large as the window has room for it, and no larger than it is.
pub fn picture(png: &[u8], main: MainThreadMarker) -> Option<Retained<NSView>> {
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png))?;
    let size = image.size();
    let zoom = (PICTURE.width / size.width).min(PICTURE.height / size.height).min(1.0);
    let size = NSSize::new((size.width * zoom).round(), (size.height * zoom).round());
    let draw = move |all| {
        // SAFETY: no hints, so none of a wrong type.
        unsafe {
            image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                all,
                NSRect::ZERO,
                NSCompositingOperation::SourceOver,
                1.0,
                true,
                None,
            );
        }
    };
    Some(drawing(size, "The picture you made", Box::new(draw), main))
}

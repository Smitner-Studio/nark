//! The telling as it is seen and heard: the picture shrinks into the menu bar and slips under the
//! hat, the hat drops, psst. If nobody was told, the hat lifts and the note comes out again.
//! Nothing waits for any of it, and with less motion asked for, only the sound is left.

use crate::layer::Still;
use crate::look::{self, color};
use crate::motion;
use crate::paint::{area, flat, round};
use crate::sign;
use crate::ticker::Ticker;
use flow::tell::{self, Pose, refused, telling};
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSImage, NSPanel, NSSound, NSStatusBarButton, NSWindow,
    NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSData, NSPoint, NSRect, NSSize};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

/// Over the menu bar (24) and what hangs in it (25).
const LEVEL: isize = 26;
/// The note as it slips under the hat, and as it hangs under the sign when it came back.
const NOTE: NSSize = NSSize { width: 10.0, height: 6.0 };
const BACK: NSSize = NSSize { width: 20.0, height: 12.0 };
/// So high it swings on its way.
const SWING: f64 = 28.0;

pub struct Teller {
    ticker: Ticker,
    stage: Rc<Stage>,
}

struct Stage {
    button: Retained<NSStatusBarButton>,
    /// The picture on its way, in a window of its own that takes neither mouse nor keyboard.
    window: Retained<NSWindow>,
    still: Retained<Still>,
    note: OnceCell<Retained<CGImage>>,
    psst: Option<Retained<NSSound>>,
    quiet: Cell<bool>,
    sounded: Cell<bool>,
}

impl Teller {
    pub fn new(button: Retained<NSStatusBarButton>, main: MainThreadMarker) -> Teller {
        button.setImage(Some(&sign::image(Pose::default())));
        let window = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(main),
            area(0.0, 0.0, 10.0, 10.0),
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: held by a `Retained`, so closing must not let go of it once more.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setLevel(LEVEL);
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setIgnoresMouseEvents(true);
        window.setHidesOnDeactivate(false);
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        let still = flying(main);
        window.setContentView(Some(&still));
        // Computed: noise through two filters under an envelope. Nobody was recorded.
        let sound = NSData::with_bytes(include_bytes!("../sound/psst.wav"));
        let psst = NSSound::initWithData(NSSound::alloc(), &sound);
        let stage = Stage {
            button,
            window: window.into_super(),
            still,
            note: OnceCell::new(),
            psst,
            quiet: Cell::new(false),
            sounded: Cell::new(false),
        };
        Teller { ticker: Ticker::default(), stage: Rc::new(stage) }
    }

    pub fn set_quiet(&self, quiet: bool) {
        self.stage.quiet.set(quiet);
    }

    /// The letter goes now. `picture` was at `from`, in the coordinates of the screens.
    pub fn tell(&self, picture: Option<Retained<CGImage>>, from: NSRect) {
        self.ticker.stop();
        let stage = self.stage.clone();
        stage.sounded.set(false);
        let to = stage.hat().filter(|_| !motion::less());
        if let (Some(picture), Some(_)) = (picture, to) {
            stage.still.show(Some(picture));
            stage.window.setFrame_display(from, false);
            stage.window.orderFrontRegardless();
        }
        self.ticker.start(tell::END, move |t| {
            let pose = if motion::less() { Pose::default() } else { telling(t) };
            stage.button.setImage(Some(&sign::image(pose)));
            match (pose.note, to) {
                (Some(note), Some(to)) => {
                    stage.window.setFrame_display(on_the_way(from, to, note), true);
                }
                _ => stage.land(),
            }
            if t >= tell::PSST && !stage.sounded.replace(true) {
                stage.sound();
            }
        });
    }

    /// Nobody was told, or nobody knows. A psst that has not sounded yet never does.
    pub fn refuse(&self) {
        self.stage.sounded.set(true);
        self.ticker.stop();
        let stage = self.stage.clone();
        let Some(hat) = stage.hat().filter(|_| !motion::less()) else { return };
        stage.still.show(stage.note());
        let out =
            NSRect::new(NSPoint::new(hat.x - BACK.width / 2.0, hat.y - 26.0 - BACK.height), BACK);
        stage.window.setFrame_display(on_the_way(out, hat, 1.0), false);
        stage.window.orderFrontRegardless();
        self.ticker.start(tell::OUT + 0.1, move |t| {
            let pose = refused(t);
            stage.button.setImage(Some(&sign::image(pose)));
            match pose.note {
                Some(note) => stage.window.setFrame_display(on_the_way(out, hat, note), true),
                None => stage.land(),
            }
        });
    }
}

/// The picture that flies. It is alone in its window, so it has to ask for a layer itself: only
/// that can hold a picture and stretch it.
pub fn flying(main: MainThreadMarker) -> Retained<Still> {
    let still = Still::new(area(0.0, 0.0, 10.0, 10.0), main);
    still.setWantsLayer(true);
    still
}

/// From the place of the whole picture (0) to a note under the hat (1).
pub fn on_the_way(from: NSRect, hat: NSPoint, note: f64) -> NSRect {
    let between = |a: f64, b: f64| a * (1.0 - note) + b * note;
    let to = area(hat.x - NOTE.width / 2.0, hat.y - NOTE.height / 2.0, NOTE.width, NOTE.height);
    // It swings a little below the straight way; on the screen y runs up.
    let swing = (note * std::f64::consts::PI).sin() * SWING.min(from.size.height / 4.0);
    area(
        between(from.origin.x, to.origin.x),
        between(from.origin.y, to.origin.y) - swing,
        between(from.size.width, to.size.width).max(1.0),
        between(from.size.height, to.size.height).max(1.0),
    )
}

impl Stage {
    /// Where the hat is on the screen, if the menu bar has room for the sign now.
    fn hat(&self) -> Option<NSPoint> {
        let window = self.button.window()?;
        let bounds = self.button.bounds();
        let place = window.convertRectToScreen(self.button.convertRect_toView(bounds, None));
        let sees = window.screen().is_some_and(|screen| {
            let f = screen.frame();
            place.origin.x >= f.origin.x && place.origin.x < f.origin.x + f.size.width
        });
        sees.then(|| {
            let high = place.origin.y + place.size.height / 2.0;
            NSPoint::new(
                place.origin.x + place.size.width / 2.0,
                high + 12.0 - sign::UNDER_THE_HAT.y,
            )
        })
    }

    /// The picture has arrived, or none was on its way. Nothing of it stays in the window.
    fn land(&self) {
        self.window.orderOut(None);
        self.still.show(None);
    }

    fn sound(&self) {
        if !self.quiet.get()
            && let Some(psst) = &self.psst
        {
            psst.stop();
            psst.play();
        }
    }

    fn note(&self) -> Option<Retained<CGImage>> {
        if self.note.get().is_none() {
            let _ = self.note.set(note()?);
        }
        self.note.get().cloned()
    }
}

/// The note that comes back: two lines on a small orange sheet.
fn note() -> Option<Retained<CGImage>> {
    let image = NSImage::imageWithSize_flipped_drawingHandler(
        BACK,
        true,
        &block2::RcBlock::new(|r: NSRect| {
            color(look::ACCENT).setFill();
            round(r, 1.5).fill();
            flat(area(3.0, 3.6, 14.0, 1.5), look::PAGE);
            flat(area(3.0, 7.2, 9.0, 1.5), look::PAGE);
            objc2::runtime::Bool::YES
        }),
    );
    let mut place = area(0.0, 0.0, BACK.width * 4.0, BACK.height * 4.0);
    // SAFETY: `place` is alive for the call, and there are no hints.
    unsafe { image.CGImageForProposedRect_context_hints(&mut place, None, None) }
}

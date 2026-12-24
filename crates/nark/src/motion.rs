//! What moves, by the numbers of `flow::motion`. The window server runs it: no key, click or drag
//! ever waits for a movement, and [`stop`] puts everything into its place at once.

use flow::motion::{self, Spring};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, MessageReceiver};
use objc2::{class, msg_send, sel};
use objc2_app_kit::{NSView, NSWorkspace};
use objc2_foundation::{NSNumber, NSPoint, NSString};

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

pub fn layer(view: &NSView) -> Option<Retained<AnyObject>> {
    // SAFETY: a view has a `layer`, which is an object or nil.
    unsafe { msg_send![view, layer] }
}

/// Whether the owner has asked macOS for less motion.
pub fn less() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub fn stop(view: &NSView) {
    if let Some(layer) = layer(view) {
        // SAFETY: a CALayer has it, without arguments.
        let _: () = unsafe { msg_send![&layer, removeAllAnimations] };
    }
}

pub fn dim(view: &NSView) {
    if let Some(layer) = layer(view) {
        run(&layer, "opacity", 0.0, motion::DIM, Pace::Ease(motion::DIM_TIME));
    }
}

/// What opens is there at once, and springs out of `root`, a point beside it on the same sheet.
pub fn open(view: &NSView, root: NSPoint) {
    if less() {
        return;
    }
    let Some(layer) = layer(view) else { return };
    run(&layer, "opacity", 0.3, 1.0, Pace::Ease(motion::OPEN_TIME));
    for (what, from, to) in opening(view, root) {
        run(&layer, what, from, to, Pace::Spring(motion::OPEN_SPRING));
    }
}

/// What moves while it opens, from where to where. A view's layer hangs by its corner, so it has to
/// be moved as well for the root to stay where it is.
fn opening(view: &NSView, root: NSPoint) -> [(&'static str, f64, f64); 4] {
    let (corner, less) = (view.frame().origin, 1.0 - motion::OPEN);
    [
        ("transform.scale.x", motion::OPEN, 1.0),
        ("transform.scale.y", motion::OPEN, 1.0),
        ("transform.translation.x", (root.x - corner.x) * less, 0.0),
        ("transform.translation.y", (root.y - corner.y) * less, 0.0),
    ]
}

/// For the film: just as it is `t` seconds after [`open`].
pub fn hold_open(view: &NSView, root: NSPoint, t: f64) {
    let Some(layer) = layer(view) else { return };
    let set = |what: &str, value: f64| {
        // SAFETY: these are numbers of a CALayer under the names it has for them.
        let _: () = unsafe {
            msg_send![&layer, setValue: &*NSNumber::new_f64(value), forKeyPath: &*NSString::from_str(what)]
        };
    };
    set("opacity", 0.3 + 0.7 * motion::ease(t, motion::OPEN_TIME));
    let way = motion::OPEN_SPRING.at(t);
    for (what, from, to) in opening(view, root) {
        set(what, from + (to - from) * way);
    }
}

/// `ring` lies exactly on the frame of a new region: it springs out a little, sits, and is gone.
pub fn land(ring: &NSView) {
    if less() {
        return;
    }
    let Some(layer) = layer(ring) else { return };
    let (frame, half) = (ring.frame(), NSPoint::new(0.5, 0.5));
    let middle = NSPoint::new(
        frame.origin.x + frame.size.width / 2.0,
        frame.origin.y + frame.size.height / 2.0,
    );
    // SAFETY: both are points of a CALayer. It grows around its middle; a view's hangs by a corner.
    unsafe {
        let _: () = msg_send![&layer, setAnchorPoint: half];
        let _: () = msg_send![&layer, setPosition: middle];
    }
    let wider = |side: f64| (side + 2.0 * motion::LAND) / side.max(1.0);
    let pace = || Pace::Spring(motion::LAND_SPRING);
    run(&layer, "transform.scale.x", wider(frame.size.width), 1.0, pace());
    run(&layer, "transform.scale.y", wider(frame.size.height), 1.0, pace());
    // Its own opacity is 0, so without a movement there is no ring.
    run(&layer, "opacity", 1.0, 1.0, Pace::Ease(0.2));
}

enum Pace {
    /// Seconds.
    Ease(f64),
    Spring(Spring),
}

fn run(layer: &AnyObject, what: &str, from: f64, to: f64, pace: Pace) {
    let what = NSString::from_str(what);
    // SAFETY: the selectors and their types are as QuartzCore's headers have them.
    unsafe {
        let kind = match pace {
            Pace::Ease(_) => class!(CABasicAnimation),
            Pace::Spring(_) => class!(CASpringAnimation),
        };
        let movement: Retained<AnyObject> = msg_send![kind, animationWithKeyPath: &*what];
        let _: () = msg_send![&movement, setFromValue: &*NSNumber::new_f64(from)];
        let _: () = msg_send![&movement, setToValue: &*NSNumber::new_f64(to)];
        let seconds: f64 = match pace {
            Pace::Ease(seconds) => {
                // The curve of `flow::motion::ease`.
                let curve: *mut AnyObject = class!(CAMediaTimingFunction).send_message(
                    sel!(functionWithControlPoints::::),
                    (0.215_f32, 0.61_f32, 0.355_f32, 1.0_f32),
                );
                let _: () = msg_send![&movement, setTimingFunction: curve];
                seconds
            }
            Pace::Spring(Spring(speed, damping)) => {
                let _: () = msg_send![&movement, setMass: 1.0_f64];
                let _: () = msg_send![&movement, setStiffness: speed * speed];
                let _: () = msg_send![&movement, setDamping: 2.0 * damping * speed];
                msg_send![&movement, settlingDuration]
            }
        };
        let _: () = msg_send![&movement, setDuration: seconds];
        let _: () = msg_send![layer, addAnimation: &*movement, forKey: &*what];
    }
}

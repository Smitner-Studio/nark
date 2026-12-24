//! The sign of Nark in the menu bar: a hat over a face, drawn anew for each pose. macOS colours
//! it, so only its shape counts.

use block2::RcBlock;
use flow::tell::Pose;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_app_kit::{NSBezierPath, NSColor, NSGraphicsContext, NSImage, NSWindingRule};
use objc2_core_graphics::CGContext;
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// The sign is 18 by 18 in its own units, which are points here. The picture is as high as the
/// menu bar, so that the hat has room to rise.
const SIGN: f64 = 18.0;
const HIGH: f64 = 24.0;
const ABOVE: f64 = 4.0;
/// So far the hat may rise in there.
const MOST_LIFT: f64 = 2.6;

pub fn image(pose: Pose) -> Retained<NSImage> {
    let draw = RcBlock::new(move |_: NSRect| {
        draw(pose);
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(SIGN, HIGH), true, &draw);
    image.setTemplate(true);
    image
}

/// Where the hat holds the note, in the picture of the sign.
pub const UNDER_THE_HAT: NSPoint = NSPoint { x: 9.0, y: ABOVE + 7.4 };

fn draw(pose: Pose) {
    let Some(context) = NSGraphicsContext::currentContext() else { return };
    let cg = context.CGContext();
    let cg = Some(&*cg);
    NSColor::blackColor().setFill();
    CGContext::translate_ctm(cg, 0.0, ABOVE);

    CGContext::save_g_state(cg);
    // It gives way downwards, and stands on its tip.
    CGContext::translate_ctm(cg, 9.0, 17.0);
    CGContext::scale_ctm(cg, 1.0 + pose.squash * 0.7, 1.0 - pose.squash);
    CGContext::translate_ctm(cg, -9.0, -17.0);
    let face = path(&FACE);
    // The small sign has no pupils: the eyes move as a whole.
    for middle in [6.8, 11.9] {
        eye(&face, middle + pose.eyes * 0.75);
    }
    face.setWindingRule(NSWindingRule::EvenOdd);
    face.fill();
    CGContext::restore_g_state(cg);

    CGContext::save_g_state(cg);
    // What would leave the menu bar is less, in the same movement.
    let less = MOST_LIFT / 3.4;
    CGContext::translate_ctm(cg, 0.0, -pose.hat * less + pose.squash * 5.0);
    CGContext::translate_ctm(cg, 4.0, 6.0);
    CGContext::rotate_ctm(cg, (-7.0 + pose.tilt * less).to_radians());
    CGContext::translate_ctm(cg, -4.0, -6.0);
    path(&CROWN).fill();
    path(&BRIM).fill();
    CGContext::restore_g_state(cg);
}

/// A step of a contour from `small.svg`: a line, or a curve with its two handles.
enum To {
    Line(f64, f64),
    Curve([f64; 6]),
}
use To::{Curve, Line};

struct Contour<const N: usize>(f64, f64, [To; N]);

const CROWN: Contour<7> = Contour(
    5.3,
    4.9,
    [
        Line(5.9, 2.1),
        Curve([6.1, 1.2, 7.0, 0.8, 7.8, 1.1]),
        Line(9.0, 1.6),
        Line(10.2, 1.1),
        Curve([11.0, 0.8, 11.9, 1.2, 12.1, 2.1]),
        Line(12.7, 4.9),
        Line(5.3, 4.9),
    ],
);
const BRIM: Contour<4> = Contour(
    2.2,
    5.7,
    [
        Line(15.8, 5.7),
        Curve([16.6, 5.7, 16.7, 6.8, 15.9, 6.9]),
        Curve([11.5, 7.5, 6.5, 7.5, 2.1, 6.9]),
        Curve([1.3, 6.8, 1.4, 5.7, 2.2, 5.7]),
    ],
);
const FACE: Contour<6> = Contour(
    2.9,
    8.2,
    [
        Line(15.1, 8.2),
        Curve([15.8, 11.6, 14.2, 14.4, 11.3, 15.5]),
        Curve([10.5, 16.1, 10.1, 17.0, 9.0, 17.0]),
        Curve([7.9, 17.0, 7.5, 16.1, 6.7, 15.5]),
        Curve([3.8, 14.4, 2.2, 11.6, 2.9, 8.2]),
        Line(2.9, 8.2),
    ],
);

fn path<const N: usize>(Contour(x, y, steps): &Contour<N>) -> Retained<NSBezierPath> {
    let path = NSBezierPath::bezierPath();
    path.moveToPoint(NSPoint::new(*x, *y));
    for step in steps {
        match *step {
            Line(x, y) => path.lineToPoint(NSPoint::new(x, y)),
            Curve([ax, ay, bx, by, x, y]) => path.curveToPoint_controlPoint1_controlPoint2(
                NSPoint::new(x, y),
                NSPoint::new(ax, ay),
                NSPoint::new(bx, by),
            ),
        }
    }
    path.closePath();
    path
}

/// Half a disc, flat at the top.
fn eye(face: &NSBezierPath, middle: f64) {
    const RADIUS: f64 = 1.8;
    const TOP: f64 = 9.85;
    face.moveToPoint(NSPoint::new(middle + RADIUS, TOP));
    // In a picture whose y runs down, from the right over the lowest point to the left.
    face.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle(
        NSPoint::new(middle, TOP),
        RADIUS,
        0.0,
        180.0,
    );
    face.closePath();
}

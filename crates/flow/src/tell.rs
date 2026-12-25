//! The moment Nark tells: the picture shrinks to a note, slips under the hat, the hat drops, and
//! the eyes look aside as if nothing had been. The letter goes when `t` is 0; all this only shows
//! it, and nothing waits for it.

/// Until the note is under the hat, in seconds.
pub const FLY: f64 = 0.17;
/// When the sound begins.
pub const PSST: f64 = 0.21;
/// When everything stands still again.
pub const END: f64 = 1.72;
/// So long the note takes to come out again if nobody was told.
pub const OUT: f64 = 0.17;

const LIFT_UP: f64 = 3.4;
const LIFT_TILT: f64 = -11.0;
const LIFT: (f64, f64) = (0.05, 0.13);
const DROP: (f64, f64) = (0.17, 0.22);
const SQUASH: f64 = 0.1;
const SQUASH_SLOW: f64 = 22.0;
const SQUASH_SWING: f64 = 62.0;
const ASIDE: (f64, f64) = (0.24, 0.30);
const HOME: (f64, f64) = (1.6, 1.72);

/// The sign at one moment. Lengths are in its own units, of which it is 18 wide and high.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// 0 is the whole picture, 1 the note under the hat. None: there is no note.
    pub note: Option<f64>,
    /// How far the hat is lifted, and turned in degrees.
    pub hat: f64,
    pub tilt: f64,
    /// How much the face gives way under the hat.
    pub squash: f64,
    /// -1 looks at the note, 1 aside, 0 straight on.
    pub eyes: f64,
}

/// From 0 to 1 between the two times.
fn over(t: f64, (from, to): (f64, f64)) -> f64 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

fn soft(v: f64) -> f64 {
    v * v * (3.0 - 2.0 * v)
}

/// `t` seconds after Enter.
pub fn telling(t: f64) -> Pose {
    if t < 0.0 {
        return Pose::default();
    }
    let fly = (t / FLY).min(1.0);
    let up = 1.0 - (1.0 - over(t, LIFT)).powi(3);
    let hat = up * (1.0 - over(t, DROP).powi(2));
    let after = t - DROP.1;
    let squash = if after < 0.0 {
        0.0
    } else {
        SQUASH * (-SQUASH_SLOW * after).exp() * (SQUASH_SWING * after).cos()
    };
    let aside = soft(over(t, ASIDE));
    Pose {
        note: (fly < 1.0).then_some(fly * fly * (1.6 - 0.6 * fly)),
        hat: LIFT_UP * hat,
        tilt: LIFT_TILT * hat,
        squash,
        eyes: aside * (1.0 - soft(over(t, HOME))) - soft(over(t, (0.0, 0.06))) * (1.0 - aside),
    }
}

/// `t` seconds after it is known that nobody was told: the hat lifts again and the note comes out.
pub fn refused(t: f64) -> Pose {
    let up = 1.0 - (1.0 - over(t, (0.0, 0.08))).powi(3);
    let hat = up * (1.0 - over(t, (OUT, OUT + 0.05)).powi(2));
    Pose {
        note: (t < OUT).then(|| 1.0 - soft(over(t, (0.0, OUT)))),
        hat: LIFT_UP * hat,
        tilt: LIFT_TILT * hat,
        squash: 0.0,
        eyes: -soft(over(t, (0.0, 0.06))) * (1.0 - soft(over(t, (OUT, OUT + 0.1)))),
    }
}

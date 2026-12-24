//! How things settle. All of it stands in its first picture and only settles afterwards; any new
//! input ends every movement at once. `t` is seconds since it began.

/// Speed in radians a second, and damping below 1.
#[derive(Clone, Copy, Debug)]
pub struct Spring(pub f64, pub f64);

/// Black over the frozen screen, and the seconds in which it comes.
pub const DIM: f64 = 0.52;
pub const DIM_TIME: f64 = 0.09;
/// The frame of a new region begins this many points outside its place.
pub const LAND: f64 = 3.0;
pub const LAND_SPRING: Spring = Spring(60.0, 0.7);
/// The number of a new region begins at this part of its size.
pub const NUMBER: f64 = 0.6;
pub const NUMBER_SPRING: Spring = Spring(55.0, 0.6);
/// After so many seconds nobody sees it move any more.
pub const NUMBER_TIME: f64 = 0.2;
/// A comment springs out of its number from this part of its size, and is seen in this time.
pub const OPEN: f64 = 0.78;
pub const OPEN_SPRING: Spring = Spring(36.0, 0.58);
pub const OPEN_TIME: f64 = 0.06;
/// Done, it flies into its number in this time. The number takes the blow and swings until the end.
pub const FLY_TIME: f64 = 0.17;
pub const CLOSE_TIME: f64 = FLY_TIME + 0.42;
const SWING_SPRING: Spring = Spring(34.0, 0.3);
/// It leans back before it goes, and is drawn long on its way.
const LEAN: f64 = 1.3;
const LONG: f64 = 0.5;
/// So far the blow pushes the number, in points, and so much it grows across and along the way.
pub const PUSH: f64 = 9.0;
pub const ACROSS: f64 = 0.42;
pub const ALONG: f64 = 0.12;
/// The button steps up.
pub const STEP_TIME: f64 = 0.09;

impl Spring {
    /// From 0 to 1, in closed form.
    pub fn at(self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        let Spring(speed, damping) = self;
        let turn = speed * (1.0 - damping * damping).sqrt();
        let fade = (-damping * speed * t).exp();
        1.0 - fade * ((turn * t).cos() + damping * speed / turn * (turn * t).sin())
    }
}

/// A comment on its way into its number.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    /// 0 where it was open, 1 at its number, and a little below 0 while it leans back.
    pub way: f64,
    /// 0 as large as it was, 1 as small as its number.
    pub small: f64,
    /// So much longer it is along its way.
    pub long: f64,
}

pub fn flight(t: f64) -> Flight {
    let u = (t / FLY_TIME).clamp(0.0, 1.0);
    let speed = ((3.0 * (1.0 + LEAN) * u - 2.0 * LEAN) * u / (3.0 + LEAN)).max(0.0);
    Flight {
        way: ((1.0 + LEAN) * u - LEAN) * u * u,
        small: u * u,
        long: LONG * speed * 4.0 * (1.0 - u),
    }
}

/// How far the number has swung out at `t`, 0 at rest and before the comment has arrived.
pub fn swing(t: f64) -> f64 {
    if t <= FLY_TIME || t >= CLOSE_TIME {
        return 0.0;
    }
    let (Spring(speed, damping), t) = (SWING_SPRING, t - FLY_TIME);
    (-damping * speed * t).exp() * (speed * (1.0 - damping * damping).sqrt() * t).sin()
}

/// The size of the number of a new region, 1 at rest.
pub fn number(t: f64) -> f64 {
    if t >= NUMBER_TIME { 1.0 } else { NUMBER + (1.0 - NUMBER) * NUMBER_SPRING.at(t) }
}

/// From 0 to 1 in `time` seconds, fast at first.
pub fn ease(t: f64, time: f64) -> f64 {
    1.0 - (1.0 - (t / time).clamp(0.0, 1.0)).powi(3)
}

/// From 0 to 1 in `time` seconds, slow at both ends.
pub fn smooth(t: f64, time: f64) -> f64 {
    let v = (t / time).clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

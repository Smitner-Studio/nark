//! Where everything stands that belongs to a comment: its number on the upper edge of the region,
//! the field beside the region, and the button at the lower right, which steps up for a region
//! once. Nothing here changes while somebody types.

use marks::{Frame, Point, Rect};

/// Everything keeps so far from the edge of the screen, in points.
pub const EDGE: f32 = 16.0;
/// The field from its region, and the button from a region it has made way for.
const AWAY: f32 = 12.0;

/// A number: how high it is, and how much of that lies on the region.
const TAG: f32 = 28.0;
const ON_REGION: f32 = 6.0;
/// It begins where the frame of the active region does, with its dark line.
const TAG_LEFT: f32 = 5.5;
/// Between two numbers side by side.
const BETWEEN: f32 = 4.0;
const TAG_SIDE: f32 = 9.0;
/// One digit; the small sign, and the gap before it.
const DIGIT: f32 = 10.5;
pub const SIGN: f32 = 14.0;
const SIGN_GAP: f32 = 6.0;

/// The field is so wide, and wants to grow at least so high.
pub const FIELD: f32 = 360.0;
const ENOUGH: f32 = 130.0;
/// So far it stands to the side of the number, beside the hand that points there.
const BESIDE_HAND: f32 = 34.0;

/// The button with the line under it that says what goes along: as wide as a field.
pub const BUTTON: f32 = FIELD;
pub const BUTTON_HIGH: f32 = 60.0;
pub const LINE_HIGH: f32 = 32.0;

/// One name in the list that opens over the button, and above them the field that looks for one.
pub const NAME: f32 = 34.0;
pub const FIND: f32 = 48.0;
const BELOW_NAMES: f32 = 8.0;
/// Between the names and the button, and to the edge of the screen.
const APART: f32 = 8.0;

/// A click where nothing is found makes a region of this size, and what is found may be no larger
/// than this part of the screen: else it is hardly what the pointer means.
const CLICKED: (f32, f32) = (160.0, 96.0);
const LARGEST: f32 = 0.25;

/// The region for a click: what was found there, or a small box around the pointer.
pub fn clicked(found: Option<Rect>, at: Point, frame: &Frame) -> Rect {
    let largest = LARGEST * frame.width() * frame.height();
    found.filter(|r| r.width * r.height <= largest).unwrap_or_else(|| {
        let (width, height) = (CLICKED.0.min(frame.width()), CLICKED.1.min(frame.height()));
        let x = (at.x - width / 2.0).clamp(0.0, frame.width() - width);
        let y = (at.y - height / 2.0).clamp(0.0, frame.height() - height);
        Rect { x, y, width, height }
    })
}

/// The list with so many names on a screen of this height: over the button, and under it where the
/// button has gone far up.
pub fn names(button: &Rect, count: usize, screen: f32) -> Rect {
    let height = FIND + NAME * count as f32 + BELOW_NAMES;
    let over = button.y - APART - height;
    let y = if over >= APART { over } else { button.y + button.height + APART };
    Rect { y: y.min(screen - height), height, ..*button }
}

/// Which name of that list lies here, from 0. There may be none so far down.
pub fn name_at(names: &Rect, at: Point) -> Option<usize> {
    let row = ((at.y - names.y - FIND) / NAME).floor();
    (names.contains(at) && row >= 0.0).then_some(row as usize)
}

pub fn meet(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn grown(r: &Rect, by: f32) -> Rect {
    Rect { x: r.x - by, y: r.y - by, width: r.width + 2.0 * by, height: r.height + 2.0 * by }
}

/// The places of all numbers, the same whether a region is active or not. Each lies on the upper
/// edge of its region, as far up as the screen goes. Where one would cover another it stands beside
/// it. The flag is for the small sign that says that there are words.
pub fn tags(regions: &[(Rect, bool)], frame: &Frame) -> Vec<Rect> {
    let wide = |number: usize, signed: bool| {
        let sign = if signed { SIGN_GAP + SIGN } else { 0.0 };
        (DIGIT * number.to_string().len() as f32 + sign + 2.0 * TAG_SIDE).max(TAG)
    };
    // The room each one needs with its sign, so that none moves when a sign comes or goes.
    let mut taken: Vec<Rect> = Vec::new();
    for (i, (region, _)) in regions.iter().enumerate() {
        let width = wide(i + 1, true);
        let last = (frame.width() - width).max(0.0);
        let mut place = Rect {
            x: (region.x - TAG_LEFT).clamp(0.0, last),
            y: (region.y - (TAG - ON_REGION)).max(0.0),
            width,
            height: TAG,
        };
        // To the right of who is there already, and to the left if the screen ends.
        let home = place.x;
        while let Some(other) = taken.iter().find(|other| meet(other, &place)) {
            place.x = other.x + other.width + BETWEEN;
        }
        if place.x > last {
            place.x = home;
            while let Some(other) = taken.iter().find(|other| meet(other, &place)) {
                place.x = other.x - BETWEEN - width;
            }
        }
        place.x = place.x.clamp(0.0, last);
        taken.push(place);
    }
    let own = |(i, (place, (_, signed))): (usize, (Rect, &(Rect, bool)))| Rect {
        width: wide(i + 1, *signed),
        ..place
    };
    taken.into_iter().zip(regions).enumerate().map(own).collect()
}

/// The field for a comment. It grows away from its region, so the line that is written stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub left: f32,
    /// Its lower edge if it grows upwards, else its upper one.
    pub edge: f32,
    pub up: bool,
    pub most: f32,
}

impl Field {
    /// The place it takes while there is little in it.
    fn least(&self) -> Rect {
        let y = if self.up { self.edge - ENOUGH } else { self.edge };
        Rect { x: self.left, y, width: FIELD, height: ENOUGH }
    }
}

/// Below or above the region, where there is more room; beside it if neither is enough or the
/// button stands there; on it if nothing else is left.
pub fn field(region: &Rect, tag: &Rect, button: &Rect, frame: &Frame) -> Field {
    let (wide, high) = (frame.width(), frame.height());
    let (right, bottom) = (region.x + region.width, region.y + region.height);
    let left = (region.x + BESIDE_HAND).clamp(EDGE, (wide - EDGE - FIELD).max(EDGE));
    let below = Field { left, edge: bottom + AWAY, up: false, most: high - EDGE - bottom - AWAY };
    let top = region.y.min(tag.y) - AWAY;
    let above = Field { left, edge: top, up: true, most: top - EDGE };
    let beside = |left: f32| {
        let down = high - EDGE - region.y;
        if down >= ENOUGH {
            Field { left, edge: region.y.max(EDGE), up: false, most: down }
        } else {
            Field { left, edge: bottom.min(high - EDGE), up: true, most: bottom - EDGE }
        }
    };
    let (at_right, at_left) = (beside(right + AWAY), beside(region.x - AWAY - FIELD));
    let upright = if below.most >= above.most { [below, above] } else { [above, below] };
    let level = if wide - right >= region.x { [at_right, at_left] } else { [at_left, at_right] };
    let past_button = [beside(button.x - AWAY - FIELD)];
    let button = grown(button, AWAY / 2.0);
    let fits = |field: &Field| {
        let is_seen = field.left >= EDGE && field.left + FIELD <= wide - EDGE;
        is_seen && field.most >= ENOUGH && !meet(&field.least(), &button)
    };
    let mut best =
        upright.into_iter().chain(level).chain(past_button).find(fits).unwrap_or(Field {
            left,
            edge: bottom.min(high - EDGE) - AWAY,
            up: true,
            most: bottom.min(high - EDGE) - AWAY - EDGE,
        });
    // It never grows over the button.
    let least = best.least();
    if least.x < button.x + button.width && button.x < least.x + least.width {
        if best.up && button.y + button.height <= best.edge {
            best.most = best.most.min(best.edge - button.y - button.height);
        } else if !best.up && button.y >= best.edge {
            best.most = best.most.min(button.y - best.edge);
        }
    }
    best
}

/// The field for the whole screen, over the button.
pub fn field_for_all(button: &Rect) -> Field {
    let edge = button.y - AWAY;
    Field { left: button.x + button.width - FIELD, edge, up: true, most: edge - EDGE }
}

/// The button by itself, or with its upper edge at `top`.
pub fn button(top: Option<f32>, frame: &Frame) -> Rect {
    let height = BUTTON_HIGH + LINE_HIGH;
    let y = top.unwrap_or(frame.height() - EDGE - height);
    Rect { x: frame.width() - EDGE - BUTTON, y, width: BUTTON, height }
}

/// Where the button goes for a region that comes under it: up, just over that region. None if it
/// is in nobody's way, or there is no room over the region.
pub fn button_over(region: &Rect, frame: &Frame) -> Option<f32> {
    let home = button(None, frame);
    if !meet(&grown(&home, AWAY / 2.0), region) {
        return None;
    }
    let top = (region.y - (TAG - ON_REGION)).max(0.0) - AWAY - home.height;
    (top >= EDGE).then_some(top)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Frame = Frame { width_px: 3200, height_px: 2000, scale: 2.0 };

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect { x, y, width, height }
    }

    fn tag(region: &Rect, signed: bool) -> Rect {
        tags(&[(*region, signed)], &FRAME)[0]
    }

    #[test]
    fn a_number_lies_on_the_upper_edge() {
        let own = rect(200.0, 300.0, 100.0, 40.0);
        let (bare, signed) = (tag(&own, false), tag(&own, true));
        assert_eq!((bare.x, bare.y), (signed.x, signed.y), "the sign moves nothing");
        assert!(bare.y < own.y && bare.y + bare.height > own.y);
        assert_eq!(tag(&rect(0.0, 10.0, 90.0, 90.0), true).y, 0.0, "as far up as the screen goes");
        let last = tag(&rect(1590.0, 300.0, 10.0, 90.0), true);
        assert!(last.x + last.width <= 1600.0);
    }

    #[test]
    fn no_number_covers_another() {
        // Three from one corner, the whole screen among them, and three at the right end.
        let corner = rect(0.0, 0.0, 200.0, 60.0);
        let end = rect(1590.0, 300.0, 10.0, 90.0);
        let all = [corner, rect(0.0, 0.0, 1600.0, 1000.0), corner, end, end, end];
        for signed in [false, true] {
            let places = tags(&all.map(|r| (r, signed)), &FRAME);
            for (i, a) in places.iter().enumerate() {
                assert!(a.x >= 0.0 && a.x + a.width <= 1600.0, "{places:?}");
                assert!(places[..i].iter().all(|b| !meet(a, b)), "{places:?}");
            }
        }
    }

    #[test]
    fn a_field_stands_beside_its_region_and_never_on_the_button() {
        let mut seed = 7_u64;
        let mut roll = |most: f32| {
            seed = seed * 16807 % 2_147_483_647;
            (seed as f64 / 2_147_483_647.0) as f32 * most
        };
        let mut on_region = 0;
        for _ in 0..4000 {
            let (wide, high) = (10.0 + roll(700.0), 10.0 + roll(400.0));
            let own = rect(roll(1600.0 - wide), roll(1000.0 - high), wide, high);
            let number = tag(&own, false);
            let button = button(button_over(&own, &FRAME), &FRAME);
            let field = field(&own, &number, &button, &FRAME);
            for tall in [48.0, field.most] {
                let y = if field.up { field.edge - tall } else { field.edge };
                let place = rect(field.left, y, FIELD, tall);
                assert!(place.x >= 0.0 && place.x + FIELD <= 1600.0, "{own:?} {field:?}");
                assert!(place.y >= 0.0 && place.y + tall <= 1000.0, "{own:?} {field:?}");
                assert!(!meet(&place, &button), "{own:?} {field:?} {button:?}");
                on_region += usize::from(tall < 50.0 && meet(&place, &own));
            }
        }
        assert!(on_region < 40, "on its own region: {on_region} of 4000");
    }

    #[test]
    fn the_button_goes_up_only_for_who_is_under_it() {
        assert_eq!(button_over(&rect(100.0, 900.0, 300.0, 60.0), &FRAME), None);
        let under = rect(1216.0, 884.0, 330.0, 62.0);
        let up = button(button_over(&under, &FRAME), &FRAME);
        assert!(up.y + up.height < under.y && !meet(&up, &tag(&under, true)));
        assert_eq!(up.x, button(None, &FRAME).x, "along its own edge");
        assert_eq!(button_over(&rect(1300.0, 40.0, 200.0, 940.0), &FRAME), None, "no room");
    }
}

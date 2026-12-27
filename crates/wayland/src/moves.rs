//! What moves on the layer, by the numbers of `flow::motion`. All is in its place at once, for the hand
//! and for the flow, and only seen on its way: nothing waits for a movement, and any new input ends
//! all but a comment that flies home.

use crate::brush::{area, grown, middle};
use crate::field::Field;
use ashpd::desktop::settings::{ReducedMotion, Settings};
use flow::motion::{self, ACROSS, ALONG, CLOSE_TIME, DIM_TIME, FLY_TIME, PUSH, STEP_TIME};
use flow::{Input, View, place};
use marks::{Point, Rect, point};
use std::time::{Duration, Instant};

/// So long the frame around a new region is seen to settle.
const RING_TIME: f64 = 0.2;
/// Then a comment that sprang open stands still to the eye.
const OPEN_TIME: f64 = 0.35;
const ONE_PICTURE: Duration = Duration::from_millis(16);

pub struct Moves {
    /// The moment that is painted: one for all that moves.
    now: Instant,
    /// The person has asked the desk for less of it.
    pub less: bool,
    dark: Option<Start>,
    landed: Option<(Rect, usize, Start)>,
    opened: Option<Start>,
    step: Option<(Rect, Start)>,
    flies: Option<Flies>,
}

/// When a movement was painted for the first time: from then on it runs, so that nobody misses its beginning
/// where that one picture takes long.
#[derive(Clone, Copy, Default)]
struct Start(Option<Instant>);

/// A comment that is closed already, on its way into its number.
pub struct Flies {
    pub number: usize,
    pub place: place::Field,
    pub text: String,
    /// As it was written, if it was.
    pub field: Option<Field>,
    since: Start,
}

/// What the layer showed before an input.
pub struct Before {
    note: Option<(usize, place::Field, String)>,
    count: usize,
    button: Option<Rect>,
}

/// How a thing is seen on its way: its size along and across the sheet, and how far it is from its place.
#[derive(Clone, Copy)]
pub struct Pose {
    pub size: (f32, f32),
    pub shift: Point,
}

impl Pose {
    const REST: Pose = Pose { size: (1.0, 1.0), shift: Point { x: 0.0, y: 0.0 } };

    pub fn of(self, r: Rect) -> Rect {
        area(r.x + self.shift.x, r.y + self.shift.y, r.width * self.size.0, r.height * self.size.1)
    }
}

impl Before {
    pub fn of(view: &View) -> Before {
        let note = view.note.as_ref().map(|note| (note.index, note.place, note.text.to_owned()));
        let button = view.button.as_ref().map(|button| button.place);
        Before { note, count: view.tags.len(), button }
    }
}

impl Moves {
    pub fn new() -> Moves {
        let (now, less) = (Instant::now(), false);
        Moves { now, less, dark: None, landed: None, opened: None, step: None, flies: None }
    }

    /// The seconds since then, as the moment is that is painted.
    fn since(&self, Start(begun): Start) -> f64 {
        // In its first picture it has moved already.
        begun.map_or(0.0, |begun| {
            (self.now.saturating_duration_since(begun) + ONE_PICTURE).as_secs_f64()
        })
    }

    fn runs(&self, begun: Option<Start>, time: f64) -> bool {
        !self.less && begun.is_some_and(|begun| self.since(begun) < time)
    }

    /// The picture is there, and gets dark.
    pub fn begin(&mut self) {
        self.dark = Some(Start::default());
    }

    pub fn stop_for(&mut self, input: &Input) {
        let by_itself =
            matches!(input, Input::Hover(_) | Input::People { .. } | Input::Edges { .. });
        // The second half of the click that closes a comment does not end its flight.
        let of_a_click = matches!(input, Input::Drag { .. } | Input::Release { .. });
        if !by_itself {
            let flies = self.flies.take().filter(|_| of_a_click);
            *self = Moves { less: self.less, flies, ..Moves::new() };
        }
    }

    pub fn land(&mut self, r: Rect, number: usize) {
        self.landed = Some((r, number, Start::default()));
    }

    /// What an input has changed: the comment that opens springs out of its number, and the one that is
    /// gone flies back. `field` is what was being written.
    pub fn follow(&mut self, before: Before, view: &View, field: Option<Field>) {
        if let (Some(from), Some(button)) = (before.button, &view.button)
            && from != button.place
        {
            self.step = Some((from, Start::default()));
        }
        let open = view.note.as_ref().map(|note| note.index);
        if before.note.as_ref().map(|(index, ..)| *index) == open {
            return;
        }
        // The number is that of the comment that opens, and nothing else flies there.
        self.opened = open.map(|_| Start::default());
        self.flies = before
            .note
            // After one is taken away the numbers mean others.
            .filter(|_| open.is_none() && before.count == view.tags.len())
            .map(|(index, place, text)| Flies {
                number: index + 1,
                place,
                text,
                field,
                since: Start::default(),
            });
    }

    /// Now a picture is painted. Whether there will be something else to see in the next one.
    pub fn tick(&mut self) -> bool {
        self.now = Instant::now();
        let starts = [
            self.dark.as_mut(),
            self.landed.as_mut().map(|(.., start)| start),
            self.opened.as_mut(),
            self.step.as_mut().map(|(_, start)| start),
            self.flies.as_mut().map(|flies| &mut flies.since),
        ];
        for Start(begun) in starts.into_iter().flatten() {
            begun.get_or_insert(self.now);
        }
        let landed = self.landed.map(|(.., begun)| begun);
        let step = self.step.map(|(_, begun)| begun);
        self.runs(self.dark, DIM_TIME)
            || self.runs(landed, RING_TIME)
            || self.runs(self.opened, OPEN_TIME)
            || self.runs(step, STEP_TIME)
            || self.runs(self.flies.as_ref().map(|flies| flies.since), CLOSE_TIME)
    }

    /// How dark it is around the regions.
    pub fn dark(&self) -> f64 {
        let part =
            self.dark.filter(|_| !self.less).map_or(1.0, |t| motion::ease(self.since(t), DIM_TIME));
        motion::DIM * part
    }

    /// The frame that settles on the newest region.
    pub fn ring(&self) -> Option<Rect> {
        let (r, _, begun) = self.landed.filter(|(.., t)| self.runs(Some(*t), RING_TIME))?;
        let out = motion::LAND * (1.0 - motion::LAND_SPRING.at(self.since(begun)));
        Some(grown(r, 4.0 + out as f32))
    }

    /// The size of the open comment and how clear it is, while it springs out of its number.
    pub fn open(&self) -> Option<(f32, f32)> {
        let t = self.since(self.opened.filter(|t| self.runs(Some(*t), OPEN_TIME))?);
        let size = motion::OPEN + (1.0 - motion::OPEN) * motion::OPEN_SPRING.at(t);
        Some((size as f32, (0.3 + 0.7 * motion::ease(t, motion::OPEN_TIME)) as f32))
    }

    pub fn button(&self, r: Rect) -> Rect {
        let Some((from, begun)) = self.step.filter(|_| !self.less) else { return r };
        let way = motion::smooth(self.since(begun), STEP_TIME) as f32;
        let between = |a: f32, b: f32| a + (b - a) * way;
        area(
            between(from.x, r.x),
            between(from.y, r.y),
            between(from.width, r.width),
            between(from.height, r.height),
        )
    }

    /// The comment that flies, until it has arrived.
    pub fn flies(&self) -> Option<&Flies> {
        self.flies.as_ref().filter(|flies| self.runs(Some(flies.since), FLY_TIME))
    }

    /// The number of a new region grows out of its corner, and one that a comment has flown into swings.
    /// `from` is where that comment was open.
    pub fn number(&self, number: usize, r: Rect, from: impl Fn(&Flies) -> Rect) -> Pose {
        if self.less {
            return Pose::REST;
        }
        let lands = |(_, newest, begun): &(Rect, usize, Start)| {
            *newest == number && self.runs(Some(*begun), motion::NUMBER_TIME)
        };
        if let Some((.., begun)) = self.landed.filter(lands) {
            let size = motion::number(self.since(begun)) as f32;
            return Pose { size: (size, size), ..Pose::REST };
        }
        let Some(flies) = self.flies.as_ref().filter(|flies| flies.number == number) else {
            return Pose::REST;
        };
        let out = motion::swing(self.since(flies.since)) as f32;
        if out == 0.0 {
            return Pose::REST;
        }
        let ((x, y), _) = way(from(flies), r);
        let size = |along: f32| 1.0 + out * (ACROSS as f32 + (ALONG - ACROSS) as f32 * along.abs());
        let (wide, high) = (size(x), size(y));
        let shift = |along: f32, side: f32, size: f32| {
            along * PUSH as f32 * out + side * (1.0 - size) / 2.0
        };
        let shift = point(shift(x, r.width, wide), shift(y, r.height, high));
        Pose { size: (wide, high), shift }
    }
}

impl Flies {
    /// Where it is now between its place and its number.
    pub fn at(&self, moves: &Moves, from: Rect, to: Rect) -> Rect {
        let ((x, y), far) = way(from, to);
        let now = motion::flight(moves.since(self.since));
        let side = |from: f32, to: f32, along: f32| {
            (from + (to - from) * now.small as f32) * (1.0 + now.long as f32 * along.abs())
        };
        let (wide, high) = (side(from.width, to.width, x), side(from.height, to.height, y));
        let (start, gone) = (middle(from), now.way as f32 * far);
        area(start.x + x * gone - wide / 2.0, start.y + y * gone - high / 2.0, wide, high)
    }
}

/// Which part of the way goes sideways and which up or down, and how far it is.
fn way(from: Rect, to: Rect) -> ((f32, f32), f32) {
    let (start, end) = (middle(from), middle(to));
    let far = start.distance(end).max(1.0);
    (((end.x - start.x) / far, (end.y - start.y) / far), far)
}

/// Whether the person has asked the desk for less motion. A desk that does not say has nobody who did.
pub async fn wants_less() -> bool {
    let Ok(desk) = Settings::new().await else { return false };
    let moves = desk.read::<bool>("org.gnome.desktop.interface", "enable-animations").await;
    matches!(desk.reduced_motion().await, Ok(ReducedMotion::ReducedMotion))
        || matches!(moves, Ok(false))
}

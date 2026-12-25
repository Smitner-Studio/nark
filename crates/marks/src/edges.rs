//! The strong straight edges of a picture, level and upright, for a frame that finds the side of a
//! button by itself. Found once for a picture; asked again in each step of a drag.

use crate::geometry::{Point, Rect, point};
use crate::render::Picture;
use std::thread;

/// How much lighter or darker, of 255, it is beyond an edge.
const STEP: u8 = 5;
/// The shortest straight piece that counts, in points.
const SHORTEST: f32 = 8.0;
/// The upright piece at the end of a round button, whose two long sides must be there.
const SHORTEST_END: f32 = 5.0;
/// Two edges so near to each other are the two sides of one thin line.
const THIN: f32 = 2.0;
/// Pieces of one edge with no more between them are one.
const GAP: f32 = 4.0;
/// An edge shorter than this counts only as the side of a box: else it is a part of a letter.
const ALONE_FROM: f32 = 40.0;

const CATCHES: f32 = 6.0;
const LETS_GO: f32 = 9.0;
/// The part of the frame's side that must lie on an edge to be caught, and to stay.
const CAUGHT_PART: f32 = 0.5;
const KEPT_PART: f32 = 0.35;
/// A side shorter than this is not caught: at the start of a drag every letter would do it.
const SHORTEST_SIDE: f32 = 16.0;

const LEAST_BOX: Point = point(24.0, 16.0);
/// How far the two edges at a corner may be from meeting: by chance, when it is round, and how far
/// before the side of a table the line between two rows may end.
const SHARP: f32 = 3.0;
const ROUND: f32 = 28.0;
const INSET: f32 = 96.0;
/// A box larger than this part of the picture is the screen itself.
const WHOLE: f32 = 0.9;

/// One edge or one thin line. `low` and `high` are its two sides across, in points; they are the
/// same for a plain edge. It runs from `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub low: f32,
    pub high: f32,
    pub from: f32,
    pub to: f32,
    /// The mean difference on both sides of it, of 255.
    pub strength: f32,
    /// Whether it is the same again behind it: a line, and not the edge of something.
    pub is_thin: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Edges {
    width: f32,
    height: f32,
    /// Both by `low`.
    upright: Vec<Line>,
    level: Vec<Line>,
}

/// The sides of a frame that follow the hand: -1 is left or top, 1 is right or bottom, 0 neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moving {
    pub x: i8,
    pub y: i8,
}

/// The edges that hold the frame, to be given back in the next step of the same drag.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub x: Option<f32>,
    pub y: Option<f32>,
}

impl Edges {
    /// On two threads. For a picture of 3600 by 2338 it is meant to run beside the owner's hand.
    pub fn find(picture: &Picture) -> Edges {
        let frame = *picture.frame();
        let (wide, high) = (frame.width_px as usize, frame.height_px as usize);
        let half = wide * high.div_ceil(2);
        let grey = plane(picture.rgba(), half, |[r, g, b]| (r * 77 + g * 150 + b * 29) >> 8);
        // Two colours may be equally bright; then they mostly differ in this.
        let warmth = plane(picture.rgba(), half, |[r, _, b]| (255 + r - b) / 2);
        let planes = [&grey, &warmth];
        let shortest = |points: f32| ((points * frame.scale) as usize).max(4);
        let (upright, level) = thread::scope(|scope| {
            let upright = scope.spawn(|| {
                lines(planes.map(|p| upright(p, wide, shortest(SHORTEST_END))), frame.scale)
            });
            let level = lines(planes.map(|p| level(p, wide, shortest(SHORTEST))), frame.scale);
            (upright.join().expect("it does not panic"), level)
        });
        let upright: Vec<Line> = upright
            .into_iter()
            .filter(|line| line.to - line.from >= SHORTEST || is_round_end(line, &level))
            .collect();
        let kept = |lines: &[Line], across: &[Line], least: f32| {
            let counts = |line: &&Line| {
                let length = line.to - line.from;
                length >= ALONE_FROM || length < SHORTEST || is_side(line, across, least)
            };
            lines.iter().filter(counts).copied().collect()
        };
        Edges {
            width: frame.width(),
            height: frame.height(),
            upright: kept(&upright, &level, LEAST_BOX.x - SHARP),
            level: kept(&level, &upright, LEAST_BOX.y - SHARP),
        }
    }

    pub fn upright(&self) -> &[Line] {
        &self.upright
    }

    pub fn level(&self) -> &[Line] {
        &self.level
    }

    /// `rect` with those of its moving sides that came near an edge laid onto it. `held` is what
    /// the last step of the same drag gave back.
    pub fn catch(&self, rect: Rect, moving: Moving, held: Held) -> (Rect, Held) {
        let [low, _, high, _] = rect.corners();
        let x = caught(&self.upright, moving.x, (low.x, high.x), (low.y, high.y), held.x);
        let y = caught(&self.level, moving.y, (low.y, high.y), (low.x, high.x), held.y);
        let (mut a, mut b) = (low, high);
        if let Some(x) = x {
            *(if moving.x < 0 { &mut a.x } else { &mut b.x }) = x;
        }
        if let Some(y) = y {
            *(if moving.y < 0 { &mut a.y } else { &mut b.y }) = y;
        }
        (Rect::between(a, b), Held { x, y })
    }

    /// The smallest box of edges around `at`. The end of the picture is an edge too, but the box is
    /// never the whole of it.
    pub fn box_at(&self, at: Point) -> Option<Rect> {
        let near = |line: &&Line, v: f32| line.from - INSET <= v && v <= line.to + INSET;
        let some = |lines: &[Line], ends: [Line; 2], across: f32, along: f32| {
            let there = || lines.iter().chain(&ends).filter(|line| near(line, along));
            let before: Vec<Line> = there().filter(|line| line.low < across).copied().collect();
            let after: Vec<Line> = there().filter(|line| line.high > across).copied().collect();
            (before, after)
        };
        let ends = |across: f32, along: f32| {
            [0.0, across].map(|at| Line {
                low: at,
                high: at,
                from: 0.0,
                to: along,
                strength: 0.0,
                is_thin: false,
            })
        };
        let (tops, bottoms) = some(&self.level, ends(self.height, self.width), at.y, at.x);
        let (lefts, rights) = some(&self.upright, ends(self.width, self.height), at.x, at.y);
        let whole = WHOLE * self.width * self.height;
        let mut best: Option<(f32, Rect)> = None;
        let is_better = |area: f32, best: &Option<(f32, Rect)>| {
            area < best.as_ref().map_or(whole, |best| best.0)
        };
        for top in &tops {
            for bottom in &bottoms {
                let height = bottom.high - top.low;
                if height < LEAST_BOX.y || !is_better(height * LEAST_BOX.x, &best) {
                    continue;
                }
                let beside = |line: &&Line| line.from < bottom.high && line.to > top.low;
                for left in lefts.iter().filter(beside) {
                    for right in rights.iter().filter(beside) {
                        let width = right.high - left.low;
                        if width >= LEAST_BOX.x
                            && is_better(width * height, &best)
                            && is_box(top, bottom, left, right)
                        {
                            let (x, y) = (left.low, top.low);
                            best = Some((width * height, Rect { x, y, width, height }));
                        }
                    }
                }
            }
        }
        best.map(|(_, rect)| rect)
    }
}

/// Whether the four meet at all corners.
fn is_box(top: &Line, bottom: &Line, left: &Line, right: &Line) -> bool {
    let width = right.high - left.low;
    [top, bottom].into_iter().all(|level| {
        let covers = shared(level, left.low, right.high) >= 0.7 * width;
        [left, right].into_iter().all(|upright| {
            let along = |line: &Line, is_first: bool, end: &Line| {
                if is_first { line.from - end.low } else { end.high - line.to }
            };
            let gap = along(level, std::ptr::eq(upright, left), upright);
            let other_gap = along(upright, std::ptr::eq(level, top), level);
            // A thin line between two rows ends before the side of its table, but not before the
            // end of the picture.
            let is_inset = level.is_thin
                && covers
                && gap <= INSET
                && other_gap <= SHARP
                && upright.strength > 0.0;
            meet(gap, other_gap) || is_inset
        })
    })
}

/// Two edges at a corner, by how far each ends before it, less than nothing if it runs past.
fn meet(gap: f32, other_gap: f32) -> bool {
    let is_sharp = gap <= SHARP && other_gap <= SHARP;
    let is_round = gap.max(other_gap) <= ROUND && (gap - other_gap).abs() <= SHARP;
    is_sharp || is_round
}

/// Whether the short upright `line` is the end of a round button between two long level sides.
fn is_round_end(line: &Line, level: &[Line]) -> bool {
    let middle = (line.from + line.to) / 2.0;
    let near = |low: f32, high: f32| {
        let first = level.partition_point(|other| other.low < low);
        level[first..].iter().take_while(move |other| other.low <= high)
    };
    near(middle - ROUND, line.from).any(|top| {
        let high = line.from - top.low;
        near(line.to, line.to + ROUND).any(|bottom| {
            let is_even = (bottom.high - line.to - high).abs() <= SHARP
                && (top.from - bottom.from).abs() <= THIN
                && (top.to - bottom.to).abs() <= THIN;
            let gap = (top.from - line.low).max(line.high - top.to);
            is_even && top.to - top.from >= LEAST_BOX.y && (gap - high).abs() <= SHARP
        })
    })
}

/// Whether both ends of `line` meet edges that go the same way for at least `least` points.
fn is_side(line: &Line, across: &[Line], least: f32) -> bool {
    let between = |low: f32, high: f32| {
        let first = across.partition_point(|other| other.low < low - THIN);
        across[first..].iter().take_while(move |other| other.low <= high)
    };
    [true, false].into_iter().any(|onwards| {
        let goes_on = |other: &Line, gap: f32| {
            let (other_gap, reach) = if onwards {
                (other.from - line.low, other.to - line.low)
            } else {
                (line.high - other.to, line.high - other.from)
            };
            reach >= least && meet(gap, other_gap)
        };
        between(line.from - ROUND, line.from + SHARP).any(|o| goes_on(o, line.from - o.low))
            && between(line.to - SHARP, line.to + ROUND).any(|o| goes_on(o, o.high - line.to))
    })
}

/// Where the moving side of a frame goes: `sides` are both its sides across the lines, `along` is
/// how it lies beside them.
fn caught(
    lines: &[Line],
    moving: i8,
    sides: (f32, f32),
    along: (f32, f32),
    held: Option<f32>,
) -> Option<f32> {
    if moving == 0 {
        return None;
    }
    let (at, other) = if moving < 0 { sides } else { (sides.1, sides.0) };
    // The frame takes a thin line in, whichever side it is.
    let edge = |line: &Line| if moving < 0 { line.low } else { line.high };
    let first = lines.partition_point(|line| line.low < at - LETS_GO - 2.0 * THIN);
    let near: Vec<&Line> = lines[first..]
        .iter()
        .take_while(|line| line.low <= at + LETS_GO + THIN)
        .filter(|line| shared(line, along.0, along.1) > 0.0)
        .collect();
    let part = |place: f32| {
        let on_it = near.iter().filter(|line| (edge(line) - place).abs() <= THIN / 2.0);
        let mut pieces: Vec<(f32, f32)> =
            on_it.map(|line| (line.from.max(along.0), line.to.min(along.1))).collect();
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut covered, mut end) = (0.0, along.0);
        for (from, to) in pieces {
            covered += (to - from.max(end)).max(0.0);
            end = end.max(to);
        }
        covered / (along.1 - along.0)
    };
    if let Some(place) = held
        && (place - at).abs() <= LETS_GO
        && part(place) >= KEPT_PART
    {
        return Some(place);
    }
    if along.1 - along.0 < SHORTEST_SIDE {
        return None;
    }
    let keeps_open = |place: f32| (other - place) * f32::from(moving) < -1.0;
    let mut best: Option<(f32, f32)> = None;
    for line in &near {
        let place = edge(line);
        let away = (place - at).abs();
        // A faint edge must be a little nearer than a strong one.
        let cost = away + 3.0 * (1.0 - (line.strength / 40.0).min(1.0));
        if away <= CATCHES
            && keeps_open(place)
            && best.is_none_or(|best| cost < best.0)
            && part(place) >= CAUGHT_PART
        {
            best = Some((cost, place));
        }
    }
    best.map(|(_, place)| place)
}

/// One value of 255 for each pixel, on two threads.
fn plane(rgba: &[u8], half: usize, value: impl Fn([i32; 3]) -> i32 + Sync) -> Vec<u8> {
    let mut plane = vec![0; rgba.len() / 4];
    let turn = |from: &[u8], to: &mut [u8]| {
        for (p, out) in from.as_chunks::<4>().0.iter().zip(to) {
            *out = value([p[0], p[1], p[2]].map(i32::from)) as u8;
        }
    };
    let (first, second) = plane.split_at_mut(half);
    let (upper, lower) = rgba.split_at(half * 4);
    thread::scope(|scope| {
        scope.spawn(|| turn(upper, first));
        turn(lower, second);
    });
    plane
}

/// A straight piece of an edge in pixels: it lies before the pixel `at`.
struct Run {
    way: u8,
    at: usize,
    from: usize,
    to: usize,
    strength: f32,
}

const LIGHTER: u8 = 1;
const DARKER: u8 = 2;

/// Where it gets lighter or darker from `before` to `after`.
fn steps(before: &[u8], after: &[u8], out: &mut [u8]) {
    for ((a, b), out) in before.iter().zip(after).zip(out) {
        let lighter = u8::from(b.saturating_sub(*a) >= STEP) * LIGHTER;
        let darker = u8::from(a.saturating_sub(*b) >= STEP) * DARKER;
        *out = lighter | darker;
    }
}

/// So many pixels in a row are looked at as one. A piece of the shortest length holds one such
/// block whole, wherever it begins.
const fn block(shortest: usize) -> usize {
    if shortest < 16 { shortest.div_ceil(2) } else { 8 }
}

fn level(grey: &[u8], wide: usize, shortest: usize) -> Vec<Run> {
    let block = block(shortest);
    let mut runs = Vec::new();
    let mut marks = vec![0; wide];
    for (y, rows) in grey.windows(2 * wide).step_by(wide).enumerate() {
        let (before, after) = rows.split_at(wide);
        steps(before, after, &mut marks);
        for way in [LIGHTER, DARKER] {
            let mut x = 0;
            while x + block <= wide {
                if marks[x..x + block].iter().fold(way, |all, mark| all & mark) == 0 {
                    x += block;
                    continue;
                }
                let is_on = |mark: &&u8| **mark & way != 0;
                let from = x - marks[..x].iter().rev().take_while(is_on).count();
                let to = x + marks[x..].iter().take_while(is_on).count();
                if to - from >= shortest {
                    let step = |x: usize| f32::from(before[x].abs_diff(after[x]));
                    let strength = mean((from..to).step_by(4).map(step));
                    runs.push(Run { way, at: y + 1, from, to, strength });
                }
                x = to.next_multiple_of(block).max(x + block);
            }
        }
    }
    runs
}

fn upright(grey: &[u8], wide: usize, shortest: usize) -> Vec<Run> {
    let block = block(shortest);
    let high = grey.len() / wide;
    let mut runs = Vec::new();
    let mut marks = vec![0; wide - 1];
    // For each place between two columns: what holds through this whole block, and since when.
    let mut now = vec![0_u8; wide - 1];
    let mut last = vec![0_u8; wide - 1];
    let mut since = vec![[0_u32; 2]; wide - 1];
    for start in (0..=high).step_by(block) {
        let is_whole = start + block <= high;
        now.fill(if is_whole { LIGHTER | DARKER } else { 0 });
        if is_whole {
            for row in grey[start * wide..(start + block) * wide].chunks_exact(wide) {
                steps(&row[..wide - 1], &row[1..], &mut marks);
                now.iter_mut().zip(&marks).for_each(|(now, mark)| *now &= mark);
            }
        }
        const GROUP: usize = 32;
        for (group, (new, old)) in now.chunks(GROUP).zip(last.chunks(GROUP)).enumerate() {
            if new.iter().chain(old).fold(0, |any, mark| any | mark) == 0 {
                continue;
            }
            for i in 0..new.len() {
                for (side, way) in [LIGHTER, DARKER].into_iter().enumerate() {
                    let x = group * GROUP + i;
                    match (old[i] & way != 0, new[i] & way != 0) {
                        (false, true) => since[x][side] = start as u32,
                        (true, false) => {
                            let held = (since[x][side] as usize, start);
                            runs.extend(whole_run(grey, wide, x, way, held, shortest));
                        }
                        _ => {}
                    }
                }
            }
        }
        std::mem::swap(&mut now, &mut last);
        if !is_whole {
            break;
        }
    }
    runs
}

/// The piece between column `x` and the next that holds in the rows of `held`, with its two ends.
fn whole_run(
    grey: &[u8],
    wide: usize,
    x: usize,
    way: u8,
    held: (usize, usize),
    shortest: usize,
) -> Option<Run> {
    let step = |y: usize| {
        let (a, b) = (grey[y * wide + x], grey[y * wide + x + 1]);
        if way == LIGHTER { b.saturating_sub(a) } else { a.saturating_sub(b) }
    };
    let is_on = |y: &usize| step(*y) >= STEP;
    let from = held.0 - (0..held.0).rev().take_while(is_on).count();
    let to = held.1 + (held.1..grey.len() / wide).take_while(is_on).count();
    let strength = || mean((from..to).step_by(4).map(|y| f32::from(step(y))));
    (to - from >= shortest).then(|| Run { way, at: x + 1, from, to, strength: strength() })
}

fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), v| (sum + v, count + 1.0));
    sum / f32::max(count, 1.0)
}

/// Pieces as lines in points: the two sides of a thin line, and the steps of a soft edge, are one.
fn lines(planes: [Vec<Run>; 2], scale: f32) -> Vec<Line> {
    let mut runs = planes.into_iter().flatten().collect::<Vec<Run>>();
    runs.sort_by_key(|run| (run.at, run.from));
    let mut lines: Vec<Line> = Vec::new();
    let mut ways: Vec<u8> = Vec::new();
    for run in runs {
        let at = run.at as f32 / scale;
        let (from, to) = (run.from as f32 / scale, run.to as f32 / scale);
        let same = |line: &Line| {
            let (one, other) = (line.to - line.from, to - from);
            let is_beside = shared(line, from, to) >= 0.8 * one.min(other)
                && one.min(other) >= 0.5 * one.max(other);
            let is_next = line.high == at && (-GAP..=0.0).contains(&shared(line, from, to));
            is_beside || is_next
        };
        let first = lines.iter().rev().take_while(|line| at - line.low <= THIN).count();
        let close = (lines.len() - first..lines.len()).rev().find(|&i| same(&lines[i]));
        if let Some(i) = close {
            let line = &mut lines[i];
            line.is_thin |= at > line.high && ways[i] + run.way == LIGHTER + DARKER;
            line.high = line.high.max(at);
            line.from = line.from.min(from);
            line.to = line.to.max(to);
            line.strength = line.strength.max(run.strength);
        } else {
            let strength = run.strength;
            lines.push(Line { low: at, high: at, from, to, strength, is_thin: false });
            ways.push(run.way);
        }
    }
    lines
}

/// How long both run beside each other; less than nothing is the gap between them.
fn shared(line: &Line, from: f32, to: f32) -> f32 {
    line.to.min(to) - line.from.max(from)
}
